// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! A finished film sent to the user's own Google Drive or YouTube channel.
//!
//! The user makes a client of their own at Google and signs in in the
//! browser: this never sees a password. Drive and YouTube are signed in to
//! apart, for a channel is often another account than the one with the room.
//! What is asked for is the least there is: files this made on Drive, and
//! sending to YouTube.
//!
//! A film goes up in parts. One that is cut off is gone on with from what
//! Google says it has.

use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Where a client is made, and what has to be turned on for it.
pub const CLIENT_PAGE: &str = "https://console.cloud.google.com/auth/clients";
/// Where Drive is turned on for one.
pub const DRIVE_PAGE: &str = "https://console.cloud.google.com/apis/library/drive.googleapis.com";
/// Where YouTube is.
pub const YOUTUBE_PAGE: &str =
    "https://console.cloud.google.com/apis/library/youtube.googleapis.com";

/// What goes up at once: Google takes multiples of 256 KB.
const PART: u64 = 8 << 20;
/// How many times in a row a part may fail.
const TRIES: u32 = 7;
/// How long the browser is waited for.
const PATIENCE: Duration = Duration::from_secs(600);

/// Where a film can go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The user's Google Drive.
    Drive,
    /// The user's channel.
    YouTube,
}

impl Place {
    /// Both, as the page numbers them.
    pub const ALL: [Place; 2] = [Place::Drive, Place::YouTube];

    fn scope(self) -> &'static str {
        match self {
            Place::Drive => "https://www.googleapis.com/auth/drive.file",
            Place::YouTube => "https://www.googleapis.com/auth/youtube.upload",
        }
    }
}

/// Who may see a video.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Privacy {
    /// The user alone.
    #[default]
    Private,
    /// Whoever has the link.
    Unlisted,
    /// Everyone.
    Public,
}

impl Privacy {
    /// All, as the page numbers them.
    pub const ALL: [Privacy; 3] = [Privacy::Private, Privacy::Unlisted, Privacy::Public];

    fn word(self) -> &'static str {
        match self {
            Privacy::Private => "private",
            Privacy::Unlisted => "unlisted",
            Privacy::Public => "public",
        }
    }
}

/// What is said of a film where it goes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct About {
    /// Its name; empty for the file's.
    pub title: String,
    /// What is written under it.
    pub description: String,
    /// A comma between two.
    pub tags: String,
    /// Who may see it on YouTube.
    pub privacy: Privacy,
    /// The picture shown for it, for YouTube.
    pub picture: Option<PathBuf>,
    /// The folder on Drive, made where there is none.
    pub folder: String,
}

/// What came of it: where it is, and whether its picture was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    /// Its page.
    pub link: String,
    /// YouTube would not have the picture.
    pub pictureless: bool,
}

/// Why nothing came of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// There is no client yet, or what was given is none.
    Client,
    /// Nobody is signed in, or no longer.
    SignedOut,
    /// Signed in, but the box that allows it was not ticked.
    NotAllowed,
    /// The Drive or YouTube interface is not turned on for the client.
    Off,
    /// The day's sendings are used up.
    Spent,
    /// Drive is full.
    Full,
    /// The account has no channel.
    NoChannel,
    /// Google cannot be reached.
    Offline(String),
    /// The user stopped it.
    Stopped,
    /// Something on this machine cannot be read or kept.
    File(String),
    /// Whatever else Google said.
    Other(String),
}

/// The client and who is signed in, as kept on this machine alone.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Held {
    id: String,
    secret: String,
    drive: String,
    youtube: String,
    /// The folder on Drive: the name asked for, and what Google calls it.
    folder: (String, String),
}

impl Held {
    fn of(&mut self, place: Place) -> &mut String {
        match place {
            Place::Drive => &mut self.drive,
            Place::YouTube => &mut self.youtube,
        }
    }
}

/// Google, by way of what is kept in a file.
#[derive(Clone, Debug)]
pub struct Google {
    kept: PathBuf,
    /// Another in its place, for a test on this machine.
    base: Option<String>,
}

static WRITING: Mutex<()> = Mutex::new(());

impl Google {
    /// As kept for `dirs`.
    pub fn new(dirs: &crate::AppDirs) -> Google {
        Google {
            kept: dirs.config.join("google-sign-in"),
            base: std::env::var("CONCAT_GOOGLE_TEST_SERVER")
                .ok()
                .filter(|base| base.starts_with("http://127.0.0.1:")),
        }
    }

    fn url(&self, host: &str, path: &str) -> String {
        let base = self.base.clone();
        format!(
            "{}{path}",
            base.unwrap_or_else(|| format!("https://{host}"))
        )
    }

    fn held(&self) -> Held {
        (std::fs::read_to_string(&self.kept).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn change(&self, change: impl FnOnce(&mut Held)) -> Result<(), Trouble> {
        let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
        let mut held = self.held();
        change(&mut held);
        let text =
            serde_json::to_string(&held).map_err(|error| Trouble::File(error.to_string()))?;
        crate::account::Store::File(self.kept.clone())
            .save(&text)
            .map_err(Trouble::File)
    }

    /// Whether there is a client, and whether each of [`Place::ALL`] is
    /// signed in to.
    pub fn ready(&self) -> (bool, [bool; 2]) {
        let held = self.held();
        (
            !held.id.is_empty(),
            [!held.drive.is_empty(), !held.youtube.is_empty()],
        )
    }

    /// Keeps the client in `text`: the file Google gives, or its two words.
    /// Who was signed in through another is not any more.
    pub fn keep_client(&self, text: &str) -> Result<(), Trouble> {
        let (id, secret) = client_in(text).ok_or(Trouble::Client)?;
        self.change(|held| {
            if held.id != id {
                *held = Held::default();
            }
            (held.id, held.secret) = (id, secret);
        })
    }

    /// Forgets the client and whoever is signed in.
    pub fn forget_client(&self) {
        let _ = std::fs::remove_file(&self.kept);
    }

    /// Forgets who is signed in to `place`.
    pub fn sign_out(&self, place: Place) {
        let _ = self.change(|held| held.of(place).clear());
    }

    /// Signs in: `open` is given the page for the browser, and this waits
    /// until Google sends it back.
    pub fn sign_in(
        &self,
        place: Place,
        open: impl FnOnce(&str) -> Result<(), String>,
        stop: &AtomicBool,
    ) -> Result<(), Trouble> {
        let held = self.held();
        if held.id.is_empty() {
            return Err(Trouble::Client);
        }
        let listener = TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.set_nonblocking(true).map(|()| listener))
            .map_err(|error| Trouble::Other(error.to_string()))?;
        let port = (listener.local_addr()).map_err(|error| Trouble::Other(error.to_string()))?;
        let back = format!("http://127.0.0.1:{}", port.port());
        let (state, verifier) = (secret()?, secret()?);
        let challenge = letters(&Sha256::digest(verifier.as_bytes()));
        let page = format!(
            "{}?{}",
            self.url("accounts.google.com", "/o/oauth2/v2/auth"),
            form(&[
                ("client_id", &held.id),
                ("redirect_uri", &back),
                ("response_type", "code"),
                ("scope", place.scope()),
                ("state", &state),
                ("code_challenge", &challenge),
                ("code_challenge_method", "S256"),
                ("access_type", "offline"),
                ("prompt", "consent select_account"),
            ])
        );
        open(&page).map_err(Trouble::Other)?;
        let code = sent_back(&listener, &state, stop)?;
        let answer = self.token(&[
            ("client_id", &held.id),
            ("client_secret", &held.secret),
            ("code", &code),
            ("code_verifier", &verifier),
            ("grant_type", "authorization_code"),
            ("redirect_uri", &back),
        ])?;
        let allowed = answer["scope"].as_str().unwrap_or(place.scope());
        if !allowed.split(' ').any(|scope| scope == place.scope()) {
            return Err(Trouble::NotAllowed);
        }
        let token = (answer["refresh_token"].as_str())
            .ok_or_else(|| Trouble::Other("no refresh token".into()))?;
        self.change(|now| token.clone_into(now.of(place)))
    }

    fn token(&self, asked: &[(&str, &str)]) -> Result<Value, Trouble> {
        let url = self.url("oauth2.googleapis.com", "/token");
        let request = agent(&url)
            .post(&url)
            .set("Content-Type", "application/x-www-form-urlencoded");
        match request.send_string(&form(asked)) {
            Ok(answer) => read(answer),
            Err(error) => Err(refused(error)),
        }
    }

    /// What lets `place` be asked for the next hour.
    fn pass(&self, place: Place) -> Result<String, Trouble> {
        let mut held = self.held();
        if held.id.is_empty() {
            return Err(Trouble::Client);
        }
        let kept = held.of(place).clone();
        if kept.is_empty() {
            return Err(Trouble::SignedOut);
        }
        let answer = self.token(&[
            ("client_id", &held.id),
            ("client_secret", &held.secret),
            ("refresh_token", &kept),
            ("grant_type", "refresh_token"),
        ]);
        if answer == Err(Trouble::SignedOut) {
            self.sign_out(place);
        }
        (answer?["access_token"].as_str().map(str::to_owned))
            .ok_or_else(|| Trouble::Other("no access token".into()))
    }

    /// Sends the film at `path`, saying how far it is.
    pub fn send(
        &self,
        place: Place,
        path: &Path,
        about: &About,
        told: &dyn Fn(f32),
        stop: &AtomicBool,
    ) -> Result<Sent, Trouble> {
        let wrong = |error: std::io::Error| Trouble::File(error.to_string());
        let mut film = std::fs::File::open(path).map_err(wrong)?;
        let size = film.metadata().map_err(wrong)?.len();
        if size == 0 {
            return Err(Trouble::File("0 B".into()));
        }
        let pass = self.pass(place)?;
        let (url, first) = match place {
            Place::Drive => {
                let folder = self.folder(&about.folder, &pass)?;
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let mut first = json!({ "name": name, "description": about.description });
                if let Some(folder) = folder {
                    first["parents"] = json!([folder]);
                }
                let url = self.url(
                    "www.googleapis.com",
                    "/upload/drive/v3/files?uploadType=resumable&fields=id,webViewLink",
                );
                (url, first)
            }
            Place::YouTube => (
                self.url(
                    "www.googleapis.com",
                    "/upload/youtube/v3/videos?uploadType=resumable&part=snippet,status",
                ),
                video(path, about),
            ),
        };
        let started = agent(&url)
            .post(&url)
            .set("Authorization", &format!("Bearer {pass}"))
            .set("Content-Type", "application/json; charset=UTF-8")
            .set("X-Upload-Content-Length", &size.to_string())
            .set("X-Upload-Content-Type", kind_of(path))
            .send_string(&first.to_string())
            .map_err(refused)?;
        let to = started.header("Location").unwrap_or_default().to_owned();
        // The film and the pass go there: nowhere but to Google.
        let known = match &self.base {
            Some(base) => to.starts_with(base.as_str()),
            None => to.starts_with("https://www.googleapis.com/"),
        };
        if !known {
            return Err(Trouble::Other("no place to send to".into()));
        }
        let answer = self.parts(place, &to, pass, &mut film, size, told, stop)?;
        let id = (answer["id"].as_str())
            .ok_or_else(|| Trouble::Other("no answer to the film".into()))?;
        log::info!("share: a film is on {place:?}");
        match place {
            Place::Drive => Ok(Sent {
                link: (answer["webViewLink"].as_str())
                    .filter(|link| link.starts_with("https://"))
                    .map_or_else(
                        || format!("https://drive.google.com/file/d/{id}/view"),
                        str::to_owned,
                    ),
                pictureless: false,
            }),
            Place::YouTube => {
                let pictured = (about.picture.as_ref()).is_none_or(|picture| {
                    self.picture(id, picture)
                        .inspect_err(|why| log::warn!("share: the picture was refused: {why:?}"))
                        .is_ok()
                });
                Ok(Sent {
                    link: format!("https://studio.youtube.com/video/{id}/edit"),
                    pictureless: !pictured,
                })
            }
        }
    }

    /// The film, part by part, and Google's answer to the last.
    #[expect(clippy::too_many_arguments, reason = "one film on its way")]
    fn parts(
        &self,
        place: Place,
        to: &str,
        mut pass: String,
        film: &mut std::fs::File,
        size: u64,
        told: &dyn Fn(f32),
        stop: &AtomicBool,
    ) -> Result<Value, Trouble> {
        let (mut at, mut failed) = (0_u64, 0_u32);
        // After a failure Google is asked what it has before more is sent.
        let mut unsure = false;
        let mut renewed = false;
        loop {
            if stop.load(Ordering::Relaxed) {
                return Err(Trouble::Stopped);
            }
            let request = agent(to)
                .put(to)
                .set("Authorization", &format!("Bearer {pass}"));
            let answer = if unsure {
                request
                    .set("Content-Range", &format!("bytes */{size}"))
                    .send_bytes(&[])
            } else {
                let mut part = vec![0; PART.min(size - at) as usize];
                film.seek(SeekFrom::Start(at))
                    .and_then(|_| film.read_exact(&mut part))
                    .map_err(|error| Trouble::File(error.to_string()))?;
                let range = format!("bytes {at}-{}/{size}", at + part.len() as u64 - 1);
                request.set("Content-Range", &range).send_bytes(&part)
            };
            let trouble = match answer {
                Ok(answer) if answer.status() == 308 => {
                    // `bytes=0-N`; without one it has nothing.
                    let has = (answer.header("Range"))
                        .and_then(|range| range.rsplit('-').next()?.trim().parse::<u64>().ok())
                        .map_or(0, |last| last + 1);
                    if has >= size {
                        Trouble::Other("HTTP 308".into())
                    } else if has > at || unsure {
                        if has > at {
                            renewed = false;
                            failed = 0;
                        }
                        (at, unsure) = (has, false);
                        told(at as f32 / size as f32);
                        continue;
                    } else {
                        Trouble::Other("HTTP 308".into())
                    }
                }
                Ok(answer) => {
                    told(1.0);
                    return read(answer);
                }
                Err(ureq::Error::Status(401, _)) => {
                    // An hour is over.
                    pass = self.pass(place)?;
                    // That is no failure, unless the new one will not do
                    // either.
                    if !renewed {
                        (renewed, unsure) = (true, true);
                        continue;
                    }
                    Trouble::SignedOut
                }
                Err(error) => {
                    let passing = matches!(&error,
                        ureq::Error::Status(code, _) if *code == 429 || *code == 408 || *code >= 500)
                        || matches!(error, ureq::Error::Transport(_));
                    let trouble = refused(error);
                    if !passing {
                        return Err(trouble);
                    }
                    trouble
                }
            };
            failed += 1;
            unsure = true;
            if failed >= TRIES {
                return Err(trouble);
            }
            log::info!("share: cut off at {at} of {size}, once more: {trouble:?}");
            let until = Instant::now() + pause(failed, self.base.is_some());
            while Instant::now() < until && !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }

    /// The folder `name` on Drive as Google calls it, made where this has
    /// made none; one that was thrown away is made again.
    fn folder(&self, name: &str, pass: &str) -> Result<Option<String>, Trouble> {
        let name = name.trim();
        if name.is_empty() {
            return Ok(None);
        }
        let bearer = format!("Bearer {pass}");
        let (known, id) = self.held().folder;
        if known == name && !id.is_empty() {
            let url = self.url(
                "www.googleapis.com",
                &format!("/drive/v3/files/{id}?fields=id,trashed"),
            );
            match agent(&url).get(&url).set("Authorization", &bearer).call() {
                Ok(answer) => {
                    if read(answer)?["trashed"].as_bool() != Some(true) {
                        return Ok(Some(id));
                    }
                }
                Err(ureq::Error::Status(404, _)) => {}
                Err(error) => return Err(refused(error)),
            }
        }
        let url = self.url("www.googleapis.com", "/drive/v3/files?fields=id");
        let made = json!({"name": name, "mimeType": "application/vnd.google-apps.folder"});
        let answer = agent(&url)
            .post(&url)
            .set("Authorization", &bearer)
            .set("Content-Type", "application/json; charset=UTF-8")
            .send_string(&made.to_string())
            .map_err(refused)?;
        let id = (read(answer)?["id"].as_str())
            .ok_or_else(|| Trouble::Other("no folder".into()))?
            .to_owned();
        self.change(|held| held.folder = (name.to_owned(), id.clone()))?;
        Ok(Some(id))
    }

    fn picture(&self, id: &str, picture: &Path) -> Result<(), Trouble> {
        let bytes = std::fs::read(picture).map_err(|error| Trouble::File(error.to_string()))?;
        // Sent once the film is, which may be more than an hour after.
        let pass = self.pass(Place::YouTube)?;
        let url = self.url(
            "www.googleapis.com",
            &format!("/upload/youtube/v3/thumbnails/set?uploadType=media&videoId={id}"),
        );
        agent(&url)
            .post(&url)
            .set("Authorization", &format!("Bearer {pass}"))
            .set("Content-Type", kind_of(picture))
            .send_bytes(&bytes)
            .map(drop)
            .map_err(refused)
    }
}

fn pause(failed: u32, test: bool) -> Duration {
    if test {
        Duration::from_millis(20)
    } else {
        Duration::from_secs(1 << failed.min(6))
    }
}

/// What YouTube is told of the film at `path`, within what it takes.
fn video(path: &Path, about: &About) -> Value {
    let plain = |text: &str| text.replace(['<', '>'], " ");
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let title = match about.title.trim() {
        "" => stem.trim(),
        title => title,
    };
    let title: String = plain(title).chars().take(100).collect();
    let mut description = plain(about.description.trim());
    while description.len() > 5000 {
        description.pop();
    }
    let mut room = 450_usize;
    let tags: Vec<&str> = (about.tags.split([',', '\n']).map(str::trim))
        .filter(|tag| !tag.is_empty())
        .take_while(|tag| {
            // One with a space counts for two more.
            let takes = tag.chars().count() + 3;
            let fits = takes <= room;
            room = room.saturating_sub(takes);
            fits
        })
        .collect();
    json!({
        "snippet": {"title": title, "description": description, "tags": tags},
        "status": {"privacyStatus": about.privacy.word(), "selfDeclaredMadeForKids": false},
    })
}

fn kind_of(path: &Path) -> &'static str {
    let end = path.extension().unwrap_or_default().to_string_lossy();
    match end.to_lowercase().as_str() {
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        _ => "application/octet-stream",
    }
}

/// The client in `text`: the file Google gives for a desktop program, or its
/// name and its secret with a space between.
fn client_in(text: &str) -> Option<(String, String)> {
    let text = text.trim().trim_start_matches('\u{feff}');
    let (id, secret) = if text.starts_with('{') {
        let held: Value = serde_json::from_str(text).ok()?;
        let client = &held["installed"];
        let word = |name: &str| client[name].as_str().map(str::to_owned);
        (word("client_id")?, word("client_secret")?)
    } else {
        let mut words = text
            .split([' ', '\n', '\t', '\r', ','])
            .filter(|word| !word.is_empty());
        let pair = (words.next()?.to_owned(), words.next()?.to_owned());
        if words.next().is_some() {
            return None;
        }
        pair
    };
    let fits = |word: &str| !word.is_empty() && word.chars().all(|c| c.is_ascii_graphic());
    (id.ends_with(".apps.googleusercontent.com") && fits(&id) && fits(&secret))
        .then_some((id, secret))
}

/// The code the browser is sent back with.
fn sent_back(listener: &TcpListener, state: &str, stop: &AtomicBool) -> Result<String, Trouble> {
    let until = Instant::now() + PATIENCE;
    while Instant::now() < until {
        if stop.load(Ordering::Relaxed) {
            return Err(Trouble::Stopped);
        }
        let Ok((stream, _)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
        let mut line = String::new();
        let mut reader = BufReader::new(stream.take(16 << 10));
        if reader.read_line(&mut line).is_err() {
            continue;
        }
        // All of it is heard, or the browser takes the answer for a hang-up.
        let mut more = String::new();
        while reader.read_line(&mut more).is_ok_and(|read| read > 2) {
            more.clear();
        }
        let asked = line.split(' ').nth(1).unwrap_or_default();
        let told = asked.split_once('?').map_or("", |(_, told)| told);
        let word = |name: &str| {
            (told.split('&').filter_map(|pair| pair.split_once('=')))
                .find(|(key, _)| *key == name)
                .map(|(_, value)| plain(value))
        };
        // Whoever does not know the state was not sent by Google.
        let ours = word("state").as_deref() == Some(state);
        let (code, no) = (word("code"), word("error"));
        let done = ours && (code.is_some() || no.is_some());
        let said = if !done {
            "HBHStudio"
        } else if code.is_some() {
            "&#10004; HBHStudio: OK. H&atilde;y quay l&#7841;i &#7913;ng d&#7909;ng. / You can go back to the app."
        } else {
            "HBHStudio: ch&#432;a cho ph&eacute;p. / Not allowed."
        };
        let page = format!(
            "<!doctype html><meta charset=utf-8><title>HBHStudio</title><p style=\"font:20px sans-serif;margin:3em\">{said}"
        );
        let _ = write!(
            reader.get_mut().get_mut(),
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
            page.len()
        );
        if done {
            return code.ok_or(Trouble::NotAllowed);
        }
    }
    Err(Trouble::Stopped)
}

/// Words nobody can guess.
fn secret() -> Result<String, Trouble> {
    let mut bytes = [0_u8; 32];
    rustls::crypto::ring::default_provider()
        .secure_random
        .fill(&mut bytes)
        .map_err(|_| Trouble::Other("no random numbers".into()))?;
    Ok(letters(&bytes))
}

/// `bytes` in base64 as an address takes it.
fn letters(bytes: &[u8]) -> String {
    const ALL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut text = String::new();
    for part in bytes.chunks(3) {
        let whole = (0..3).fold(0_u32, |whole, nth| {
            whole << 8 | u32::from(part.get(nth).copied().unwrap_or(0))
        });
        for nth in 0..=part.len() {
            text.push(char::from(ALL[(whole >> (18 - 6 * nth) & 63) as usize]));
        }
    }
    text
}

fn form(pairs: &[(&str, &str)]) -> String {
    let safe = |text: &str| -> String {
        (text.bytes())
            .map(|byte| match byte {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    char::from(byte).to_string()
                }
                byte => format!("%{byte:02X}"),
            })
            .collect()
    };
    (pairs
        .iter()
        .map(|(key, value)| format!("{key}={}", safe(value))))
    .collect::<Vec<_>>()
    .join("&")
}

/// `text` out of an address.
fn plain(text: &str) -> String {
    let (mut bytes, mut rest) = (Vec::new(), text.as_bytes());
    while let Some((&first, after)) = rest.split_first() {
        let hex = (first == b'%')
            .then(|| std::str::from_utf8(after.get(..2)?).ok())
            .flatten()
            .and_then(|two| u8::from_str_radix(two, 16).ok());
        let (byte, left) = match hex {
            Some(byte) => (byte, &after[2..]),
            None => (if first == b'+' { b' ' } else { first }, after),
        };
        bytes.push(byte);
        rest = left;
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// One that takes a 308 for the answer it is here, not for a way elsewhere.
fn agent(url: &str) -> ureq::Agent {
    crate::net::steady(url, Duration::from_secs(20), Duration::from_secs(180))
}

fn read(answer: ureq::Response) -> Result<Value, Trouble> {
    let mut text = String::new();
    (answer.into_reader().take(1 << 20))
        .read_to_string(&mut text)
        .map_err(|error| Trouble::Offline(error.to_string()))?;
    serde_json::from_str(&text).map_err(|error| Trouble::Other(error.to_string()))
}

/// Why Google said no.
fn refused(error: ureq::Error) -> Trouble {
    let (code, answer) = match error {
        ureq::Error::Status(code, answer) => (code, answer),
        ureq::Error::Transport(error) => {
            return Trouble::Offline(
                (error.message()).map_or_else(|| error.kind().to_string(), str::to_owned),
            );
        }
    };
    let said = read(answer).unwrap_or_default();
    // The sign-in's are a word, the others' a word within.
    if let Some(word) = said["error"].as_str() {
        log::info!("share: refused, HTTP {code}, {word}");
        return match word {
            "invalid_grant" => Trouble::SignedOut,
            "invalid_client" | "unauthorized_client" => Trouble::Client,
            "access_denied" => Trouble::NotAllowed,
            word => Trouble::Other(format!("HTTP {code}, {word}")),
        };
    }
    let error = &said["error"];
    let reason = error["errors"][0]["reason"].as_str().unwrap_or_default();
    let message = error["message"].as_str().unwrap_or_default();
    log::info!("share: refused, HTTP {code}, {reason}, {message}");
    match reason {
        "accessNotConfigured" => Trouble::Off,
        "quotaExceeded" | "dailyLimitExceeded" | "uploadLimitExceeded" => Trouble::Spent,
        "storageQuotaExceeded" => Trouble::Full,
        "youtubeSignupRequired" => Trouble::NoChannel,
        "insufficientPermissions" => Trouble::NotAllowed,
        _ if code == 401 => Trouble::SignedOut,
        _ if message.is_empty() => Trouble::Other(format!("HTTP {code}")),
        _ => Trouble::Other(format!("HTTP {code}, {message}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    type Asked = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

    /// Answers with `answers` in turn; one of code 0 hangs up.
    fn google(answers: Vec<(u16, &'static str, String)>) -> (Google, Asked) {
        static NTH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let listener = TcpListener::bind("127.0.0.1:0").expect("binds");
        let at = format!("http://{}", listener.local_addr().expect("an address"));
        let asked: Asked = Arc::default();
        let (held, here) = (Arc::clone(&asked), at.clone());
        std::thread::spawn(move || {
            for (code, headers, body) in answers {
                let (stream, _) = listener.accept().expect("a caller");
                let mut reader = BufReader::new(stream);
                let (mut head, mut length) = (String::new(), 0);
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).expect("a line");
                    if let Some(count) = line.to_lowercase().strip_prefix("content-length:") {
                        length = count.trim().parse().expect("a number");
                    }
                    if line.trim().is_empty() {
                        break;
                    }
                    head.push_str(&line);
                }
                let mut bytes = vec![0; length];
                reader.read_exact(&mut bytes).expect("a body");
                held.lock().expect("held").push((head, bytes));
                if code == 0 {
                    continue;
                }
                let headers = headers.replace("HERE", &here);
                let _ = write!(
                    reader.get_mut(),
                    "HTTP/1.1 {code} X\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        let nth = NTH.fetch_add(1, Ordering::Relaxed);
        let folder =
            std::env::temp_dir().join(format!("concat-share-{}-{nth}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let kept = folder.join("google");
        (
            Google {
                kept,
                base: Some(at),
            },
            asked,
        )
    }

    const CLIENT: &str =
        r#"{"installed":{"client_id":"a1.apps.googleusercontent.com","client_secret":"s1"}}"#;

    fn film(google: &Google, size: usize) -> (PathBuf, Vec<u8>) {
        let bytes: Vec<u8> = (0..size).map(|nth| (nth % 251) as u8).collect();
        let path = google.kept.with_file_name("Bài mới.mp4");
        std::fs::write(&path, &bytes).expect("a film");
        (path, bytes)
    }

    fn pass() -> (u16, &'static str, String) {
        (200, "", r#"{"access_token":"now"}"#.into())
    }

    #[test]
    fn a_client_is_read_from_the_file_or_from_its_two_words() {
        let one = ("a1.apps.googleusercontent.com".to_owned(), "s1".to_owned());
        assert_eq!(client_in(CLIENT), Some(one.clone()));
        assert_eq!(client_in(" a1.apps.googleusercontent.com\n s1 "), Some(one));
        // One made for a web page cannot be used, nor can half of one.
        assert_eq!(client_in(&CLIENT.replace("installed", "web")), None);
        assert_eq!(client_in("a1.apps.googleusercontent.com"), None);
        assert_eq!(client_in("AIzaSomething else"), None);
    }

    #[test]
    fn letters_and_addresses_go_there_and_back() {
        assert_eq!(letters(b"hello?>"), "aGVsbG8_Pg");
        assert_eq!(form(&[("a", "x y/ế")]), "a=x%20y%2F%E1%BA%BF");
        assert_eq!(plain("x%20y%2F%E1%BA%BF+z%"), "x y/ế z%");
        assert_ne!(secret(), secret());
    }

    #[test]
    fn what_youtube_is_told_stays_within_what_it_takes() {
        let about = About {
            title: "a<b".repeat(60),
            description: "ế".repeat(4000),
            tags: format!("Nhật Bản, , kinh tế,{}", "x".repeat(600)),
            ..About::default()
        };
        let told = video(Path::new("x.mp4"), &about);
        let title = told["snippet"]["title"].as_str().expect("a title");
        assert!(title.chars().count() == 100 && !title.contains('<'));
        assert!(told["snippet"]["description"].as_str().expect("one").len() <= 5000);
        assert_eq!(told["snippet"]["tags"], json!(["Nhật Bản", "kinh tế"]));
        assert_eq!(
            told["status"]["privacyStatus"], "private",
            "unless it is asked for"
        );
        let told = video(Path::new("Bài mới.mp4"), &About::default());
        assert_eq!(told["snippet"]["title"], "Bài mới");
    }

    #[test]
    fn signing_in_opens_the_browser_and_takes_only_what_google_sends_back() {
        let grant = json!({"refresh_token": "r1", "access_token": "n",
            "scope": Place::Drive.scope()});
        let (google, asked) = google(vec![(200, "", grant.to_string())]);
        let stop = AtomicBool::new(false);
        assert_eq!(
            google.sign_in(Place::Drive, |_| Ok(()), &stop),
            Err(Trouble::Client)
        );
        google.keep_client(CLIENT).expect("kept");
        let browser = |page: &str| {
            assert!(page.contains("code_challenge_method=S256"));
            let word = |name: &str| {
                let from = page.split(&format!("{name}=")).nth(1).expect("there");
                plain(from.split('&').next().expect("there"))
            };
            let (back, state) = (word("redirect_uri"), word("state"));
            std::thread::spawn(move || {
                let get = |told: &str| ureq::get(&format!("{back}/?{told}")).call().is_ok();
                // One who does not know the state is not listened to.
                assert!(get("state=other&code=bad"));
                assert!(get(&format!("state={state}&code=4%2Fgood")));
            });
            Ok(())
        };
        assert_eq!(google.sign_in(Place::Drive, browser, &stop), Ok(()));
        let form = String::from_utf8_lossy(&asked.lock().expect("held")[0].1).into_owned();
        assert!(form.contains("code=4%2Fgood") && form.contains("code_verifier="));
        assert_eq!(google.ready(), (true, [true, false]), "Drive alone");
        // Another client is another start.
        google
            .keep_client("b2.apps.googleusercontent.com s2")
            .expect("kept");
        assert_eq!(google.ready(), (true, [false, false]));
        let stop = AtomicBool::new(true);
        assert_eq!(
            google.sign_in(Place::Drive, |_| Ok(()), &stop),
            Err(Trouble::Stopped)
        );
    }

    #[test]
    fn a_film_cut_off_goes_on_from_what_arrived() {
        let half = PART as usize;
        let done = json!({"id": "v1"}).to_string();
        let (google, asked) = google(vec![
            pass(),
            (200, "Location: HERE/up/1\r\n", String::new()),
            (308, "Range: bytes=0-8388607\r\n", String::new()),
            // The line drops, and half of what was sent had arrived.
            (0, "", String::new()),
            (308, "Range: bytes=0-8389631\r\n", String::new()),
            (503, "", String::new()),
            (308, "Range: bytes=0-8389631\r\n", String::new()),
            (200, "", done),
        ]);
        google.keep_client(CLIENT).expect("kept");
        google
            .change(|held| held.youtube = "r1".into())
            .expect("kept");
        let (path, bytes) = film(&google, half + 5000);
        let about = About {
            title: "Tên".into(),
            ..About::default()
        };
        let told = Mutex::new(Vec::new());
        let stop = AtomicBool::new(false);
        let sent = google.send(
            Place::YouTube,
            &path,
            &about,
            &|far| told.lock().expect("held").push(far),
            &stop,
        );
        let link = "https://studio.youtube.com/video/v1/edit".to_owned();
        assert_eq!(
            sent,
            Ok(Sent {
                link,
                pictureless: false
            })
        );
        let asked = asked.lock().expect("held");
        assert!(asked[1].0.contains("X-Upload-Content-Type: video/mp4"));
        assert_eq!(asked[2].1, bytes[..half]);
        assert!(
            asked[4]
                .0
                .contains(&format!("Content-Range: bytes */{}", bytes.len()))
        );
        assert!(asked[7].0.contains(&format!(
            "bytes {}-{}/{}",
            half + 1024,
            bytes.len() - 1,
            bytes.len()
        )));
        assert_eq!(asked[7].1, bytes[half + 1024..]);
        assert_eq!(told.lock().expect("held").last(), Some(&1.0));
    }

    #[test]
    fn an_hour_being_over_is_no_failure() {
        let mut answers = vec![pass(), (200, "Location: HERE/up/1\r\n", String::new())];
        // One more and it would be given up.
        answers.extend((1..TRIES).map(|_| (503, "", String::new())));
        answers.extend([
            (401, "", String::new()),
            pass(),
            (308, "", String::new()),
            (200, "", json!({"id": "v1"}).to_string()),
        ]);
        let (google, _) = google(answers);
        google.keep_client(CLIENT).expect("kept");
        google
            .change(|held| held.youtube = "r1".into())
            .expect("kept");
        let (path, _) = film(&google, 1000);
        let stop = AtomicBool::new(false);
        let sent = google.send(Place::YouTube, &path, &About::default(), &|_| (), &stop);
        assert!(sent.is_ok(), "{sent:?}");
    }

    #[test]
    fn a_film_goes_into_a_folder_of_its_own_on_drive() {
        let link = "https://drive.google.com/file/d/d1/view?usp=x";
        let done = json!({"id": "d1", "webViewLink": link}).to_string();
        let place = || (200, "Location: HERE/up/1\r\n", String::new());
        let (google, asked) = google(vec![
            pass(),
            (200, "", r#"{"id":"f1"}"#.into()),
            place(),
            (200, "", done.clone()),
            // The second time it is there, the third it was thrown away.
            pass(),
            (200, "", r#"{"id":"f1","trashed":false}"#.into()),
            place(),
            (200, "", done.clone()),
            pass(),
            (200, "", r#"{"id":"f1","trashed":true}"#.into()),
            (200, "", r#"{"id":"f2"}"#.into()),
            place(),
            (200, "", done),
        ]);
        google.keep_client(CLIENT).expect("kept");
        google
            .change(|held| held.drive = "r1".into())
            .expect("kept");
        let (path, _) = film(&google, 1000);
        let about = About {
            folder: "Concat".into(),
            ..About::default()
        };
        let stop = AtomicBool::new(false);
        for _ in 0..3 {
            let sent = google
                .send(Place::Drive, &path, &about, &|_| (), &stop)
                .expect("sent");
            assert_eq!(sent.link, link);
        }
        let asked = asked.lock().expect("held");
        let first = |nth: usize| -> Value { serde_json::from_slice(&asked[nth].1).expect("json") };
        assert_eq!(first(2)["parents"], json!(["f1"]));
        assert_eq!(first(2)["name"], "Bài mới.mp4");
        assert_eq!(first(6)["parents"], json!(["f1"]));
        assert_eq!(first(11)["parents"], json!(["f2"]));
    }

    #[test]
    fn why_google_said_no_is_told_apart() {
        let no = |reason: &str| {
            json!({"error": {"message": "m", "errors": [{"reason": reason}]}}).to_string()
        };
        let gone = r#"{"error":"invalid_grant"}"#.to_owned();
        let (google, _) = google(vec![
            pass(),
            (403, "", no("accessNotConfigured")),
            pass(),
            (403, "", no("quotaExceeded")),
            pass(),
            (
                200,
                "Location: https://elsewhere.example/up\r\n",
                String::new(),
            ),
            (400, "", gone),
        ]);
        google.keep_client(CLIENT).expect("kept");
        let (path, _) = film(&google, 1000);
        let stop = AtomicBool::new(false);
        let send = || google.send(Place::YouTube, &path, &About::default(), &|_| (), &stop);
        assert_eq!(send(), Err(Trouble::SignedOut), "nobody yet");
        google
            .change(|held| held.youtube = "r1".into())
            .expect("kept");
        assert_eq!(send(), Err(Trouble::Off));
        assert_eq!(send(), Err(Trouble::Spent));
        assert!(
            matches!(send(), Err(Trouble::Other(_))),
            "sent nowhere but to Google"
        );
        assert_eq!(send(), Err(Trouble::SignedOut));
        assert_eq!(
            google.ready(),
            (true, [false, false]),
            "and asked to sign in again"
        );
    }
}
