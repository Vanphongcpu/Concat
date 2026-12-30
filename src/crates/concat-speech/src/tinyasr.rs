// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! TinyASR: small models, one a language or a few of them, that hear many
//! times faster than whisper. [`PACKS`] is all this build offers - today
//! Vietnamese, heard with half the mistakes of whisper's small model - and
//! another language is another row there, with a minute of speech to try its
//! newer versions on; nothing else here or around knows which there are.
//!
//! The library is github.com/dkaraush/tinyasr (Apache-2.0), kept as it was published
//! under `patches/tinyasr`; the weights are Telegram's (Apache-2.0), read by it and
//! never changed. Both are credited in THIRD_PARTY_NOTICES.md. All that is
//! ours is what surrounds them:
//!
//! 1. **Versions.** The weights are bettered upstream every few weeks. The
//!    first download is the one this file names, tried and measured. A newer
//!    one ([`look`]) goes to a folder of its own, hears the same minute of
//!    speech as the one in use, and is offered only when it hears it no
//!    worse. The person says yes or not now; what was in use is kept, and
//!    [`back`] returns to it.
//! 2. **Names.** The names a script holds ([`names`]) are handed over before
//!    it listens, which is what makes "Mike Wars" "Mike Waltz".
//!
//! It runs in the transcription's own process ([`crate::apart`]): a file it
//! cannot read may stop it outright, and must not stop the editor.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use concat_core::Halt;
use concat_host::AppDirs;
use serde::{Deserialize, Serialize};

use crate::DownloadProgress;
use crate::words::Word;

/// What a failure of the model itself, not of the sound, begins with.
pub const FAILED: &str = "the TinyASR model could not listen";

/// One file of a model, as the mirror and the table name it.
struct KnownModel {
    /// What it is called on the mirror.
    id: &'static str,
    upstream: &'static str,
    bytes: u64,
    sha256: &'static str,
}

/// What one download hears, and all that is particular to it.
pub struct Pack {
    /// Its id, as Settings and a request name it.
    pub id: &'static str,
    /// The languages it hears, by the codes of
    /// [`crate::transcribe::LANGUAGES`], which are the library's own.
    pub languages: &'static [&'static str],
    /// Its name and what it is good for, for whoever does not translate them.
    pub label: &'static str,
    /// See `label`.
    pub blurb: &'static str,
    /// The file upstream, by which a newer version of it is asked after.
    file: &'static str,
    /// The version downloaded first: the one that was measured.
    model: KnownModel,
    /// Speech in one of its languages - when each sentence begins and what
    /// it says - that a newer version is tried on.
    sample: &'static [u8],
    said: &'static str,
}

/// Every pack this build offers.
pub const PACKS: &[Pack] = &[Pack {
    id: "tinyasr-vi",
    languages: &["vi"],
    label: "Fast Vietnamese (TinyASR)",
    blurb: "Small and quick, for Vietnamese, every word timed.",
    file: "vi.tzf.gz",
    model: KnownModel {
        id: "tinyasr-vi.tzf.gz",
        upstream: "https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/vi.tzf.gz",
        bytes: 36_794_068,
        sha256: "57435cb0ccc03aabd571b15fe550dcb5474f7abc75d4e7f541aaa7d5cf6d25fe",
    },
    // A minute and a quarter, seven sentences of FLEURS (Google, CC BY 4.0)
    // one after another.
    sample: include_bytes!("../assets/tinyasr/vi.mp3"),
    said: include_str!("../assets/tinyasr/vi.json"),
}];

/// What finds the voice, the same for every pack.
const VAD: KnownModel = KnownModel {
    id: "tinyasr-silero_vad.onnx.gz",
    upstream: "https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/silero_vad.onnx.gz",
    bytes: 1_936_861,
    sha256: "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
};

impl Pack {
    /// Whether it hears `language`.
    pub fn covers(&self, language: &str) -> bool {
        self.languages.contains(&language)
    }

    /// The whole download's size, for the settings row.
    pub fn bytes(&self) -> u64 {
        self.model.bytes + VAD.bytes
    }

    /// The commit its first version is of, which its address names.
    fn commit(&self) -> &'static str {
        let after = self.model.upstream.split("/resolve/").nth(1);
        after.and_then(|rest| rest.split('/').next()).unwrap_or("")
    }

    /// The version `version` of it, as a request names it.
    pub fn id_of(&self, version: &Version) -> String {
        format!("{}@{}", self.id, version.mark())
    }
}

/// The pack of this very id.
pub fn pack(id: &str) -> Option<&'static Pack> {
    PACKS.iter().find(|pack| pack.id == id)
}

/// The pack on disk that hears `language`.
pub fn pack_for(dirs: &AppDirs, language: &str) -> Option<&'static Pack> {
    (PACKS.iter()).find(|pack| pack.covers(language) && installed(dirs, pack))
}

/// The pack a request's `id` names, and which version: none is the one in
/// use.
pub(crate) fn asked(id: &str) -> Option<(&'static Pack, Option<&str>)> {
    match id.split_once('@') {
        Some((id, version)) => Some((pack(id)?, Some(version))),
        None => Some((pack(id)?, None)),
    }
}

/// Where newer versions are asked after.
pub const HOME: &str = "https://huggingface.co";
const PATH: &str = "TelegramMessenger/TinyASR/resolve";

// ── What is on disk ──────────────────────────────────────────────────────

/// One version of the weights on disk.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    /// The commit upstream it is of.
    pub commit: String,
    /// The SHA-256 of the file it came as.
    pub sha256: String,
    /// How long the unpacked weights are, by which a torn file is known.
    pub length: u64,
    /// The day it was fetched, from the first of 1970.
    pub day: u64,
}

impl Version {
    /// Its folder's name, and how a request asks for it.
    fn mark(&self) -> &str {
        self.sha256.get(..16).unwrap_or(&self.sha256)
    }

    /// The commit, short enough to read.
    pub fn short(&self) -> &str {
        self.commit.get(..7).unwrap_or(&self.commit)
    }
}

/// How well a version heard the sample.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Marks {
    /// Words it got wrong.
    pub wrong: usize,
    /// Seconds a sentence is out by, on average.
    pub out: f64,
}

/// A newer version that hears no worse, waiting for a yes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Offer {
    /// The version offered.
    pub version: Version,
    /// How the one in use heard the sample.
    pub now: Marks,
    /// How this one heard it.
    pub new: Marks,
}

/// What is known of the versions, kept beside them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// The version in use.
    pub now: Option<Version>,
    /// The one before it, to go back to.
    pub before: Option<Version>,
    /// A better one, waiting for a yes.
    pub offer: Option<Offer>,
    /// The day newer versions were last asked after.
    pub looked: Option<u64>,
    /// Files not to be offered again, by their digest: heard worse, could
    /// not be read, or put off by the person.
    pub refused: Vec<String>,
    /// The version in use failed and the one before it was returned to:
    /// said once.
    pub went_back: bool,
}

/// Where they live: beside the whisper models, in a folder of their own.
fn root(dirs: &AppDirs) -> PathBuf {
    dirs.data.join("whisper-models").join("tinyasr")
}

/// Where `pack` lives.
fn folder(dirs: &AppDirs, pack: &Pack) -> PathBuf {
    root(dirs).join(pack.id)
}

fn vad(dirs: &AppDirs) -> PathBuf {
    root(dirs).join("silero_vad.onnx")
}

impl State {
    /// What is known, nothing where the file is not there or is not one.
    pub fn read(dirs: &AppDirs, pack: &Pack) -> State {
        std::fs::read(folder(dirs, pack).join("state.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Written whole or not at all.
    fn keep(&self, dirs: &AppDirs, pack: &Pack) -> Result<(), String> {
        let dir = folder(dirs, pack);
        let (part, whole) = (dir.join("state.json.part"), dir.join("state.json"));
        let told = |error: &dyn std::fmt::Display| format!("could not write {whole:?}: {error}");
        let bytes = serde_json::to_vec_pretty(self).map_err(|error| told(&error))?;
        std::fs::write(&part, bytes).map_err(|error| told(&error))?;
        std::fs::rename(&part, &whole).map_err(|error| told(&error))
    }
}

fn weights(dirs: &AppDirs, pack: &Pack, version: &Version) -> PathBuf {
    folder(dirs, pack).join(version.mark()).join("model.tzf")
}

fn is_whole(dirs: &AppDirs, pack: &Pack, version: &Version) -> bool {
    std::fs::metadata(weights(dirs, pack, version)).is_ok_and(|meta| meta.len() == version.length)
}

/// Whether the version in use is on disk, whole.
pub fn installed(dirs: &AppDirs, pack: &Pack) -> bool {
    vad(dirs).is_file()
        && (State::read(dirs, pack).now).is_some_and(|now| is_whole(dirs, pack, &now))
}

/// The recogniser's file name and addresses, for a person who fetches it in
/// their browser; see [`crate::Transcriber::model_sources`].
pub fn sources(pack: &Pack) -> (String, Vec<String>) {
    let file = &pack.model;
    (
        file.id.to_owned(),
        concat_host::models::sources(file.id, file.upstream),
    )
}

/// The file at `packed` unpacked to `target`, whole or not at all.
fn unpack(packed: &Path, target: &Path) -> Result<u64, String> {
    let told = |error: std::io::Error| format!("could not unpack {}: {error}", packed.display());
    let part = target.with_extension("part");
    let mut from = flate2::read::MultiGzDecoder::new(std::io::BufReader::new(
        std::fs::File::open(packed).map_err(told)?,
    ));
    let mut to = std::fs::File::create(&part).map_err(told)?;
    let length = std::io::copy(&mut from, &mut to).map_err(told)?;
    drop(to);
    std::fs::rename(&part, target).map_err(told)?;
    Ok(length)
}

/// Fetches the measured version, reporting both files as one download.
/// Blocks: run it on its own thread.
pub fn download(
    dirs: &AppDirs,
    pack: &Pack,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(DownloadProgress),
) -> Result<(), Halt> {
    let dir = folder(dirs, pack);
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("could not create {}: {error}", dir.display()))?;
    let mut before = 0;
    let mut fetch = |file: &KnownModel| -> Result<PathBuf, Halt> {
        let partial = dir.join(format!("{}.part", file.id));
        crate::fetch_model(
            file.id,
            file.upstream,
            &partial,
            pack.id,
            file.bytes,
            file.sha256,
            cancel,
            &mut |report: DownloadProgress| {
                progress(DownloadProgress {
                    id: pack.id.to_owned(),
                    received: before + report.received.min(file.bytes),
                    total: pack.bytes(),
                    unpacking: false,
                    done: false,
                });
            },
        )?;
        before += file.bytes;
        Ok(partial)
    };
    let voice = fetch(&VAD)?;
    unpack(&voice, &vad(dirs))?;
    let packed = fetch(&pack.model)?;
    let version = unpacked(dirs, pack, &packed, pack.commit(), pack.model.sha256)?;
    for file in [voice, packed] {
        let _ = std::fs::remove_file(file);
    }
    let mut state = State::read(dirs, pack);
    state.now = Some(version);
    state.keep(dirs, pack)?;
    progress(DownloadProgress {
        id: pack.id.to_owned(),
        received: pack.bytes(),
        total: pack.bytes(),
        unpacking: false,
        done: true,
    });
    Ok(())
}

/// The weights at `packed` unpacked into the folder of their version.
fn unpacked(
    dirs: &AppDirs,
    pack: &Pack,
    packed: &Path,
    commit: &str,
    sha256: &str,
) -> Result<Version, String> {
    let mut version = Version {
        commit: commit.to_owned(),
        sha256: sha256.to_owned(),
        length: 0,
        day: concat_host::shop::today(),
    };
    let target = weights(dirs, pack, &version);
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|error| format!("could not create {}: {error}", dir.display()))?;
    }
    version.length = unpack(packed, &target)?;
    Ok(version)
}

/// Removes every version of `pack`, and what is shared with the last of them.
pub fn delete(dirs: &AppDirs, pack: &Pack) -> Result<(), String> {
    let dir = folder(dirs, pack);
    std::fs::remove_dir_all(&dir)
        .map_err(|error| format!("could not remove {}: {error}", dir.display()))?;
    if !PACKS.iter().any(|pack| folder(dirs, pack).is_dir()) {
        let _ = std::fs::remove_dir_all(root(dirs));
    }
    Ok(())
}

// ── Newer versions ───────────────────────────────────────────────────────

/// What came of asking after a newer version.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// The newest is in use, or was turned down before.
    None,
    /// There is one that hears no worse; [`State::offer`] holds it.
    Better(Offer),
    /// There is one, and it hears worse: left alone.
    Worse,
    /// There is one this build cannot read.
    Unreadable,
}

/// The newest file's commit, digest and size, by the headers of the way it
/// is at: nothing is downloaded, and nothing is told of who asks.
fn newest(home: &str, pack: &Pack) -> Result<(String, String, u64), String> {
    let answer = concat_host::net::head(&format!("{home}/{PATH}/main/models/{}", pack.file))?;
    let said = |name: &str| {
        (answer.header(name))
            .map(|value| value.trim_matches(['"', ' ']).to_ascii_lowercase())
            .ok_or_else(|| format!("no {name} in the answer"))
    };
    let (commit, sha256) = (said("x-repo-commit")?, said("x-linked-etag")?);
    let hex = |text: &str, length: usize| {
        text.len() == length && text.bytes().all(|byte| byte.is_ascii_hexdigit())
    };
    if !hex(&commit, 40) || !hex(&sha256, 64) {
        return Err("the answer names no version".into());
    }
    let size = said("x-linked-size")?
        .parse()
        .map_err(|_| "the answer names no size".to_owned())?;
    Ok((commit, sha256, size))
}

/// The most a newer version's file may weigh: past it, it is another model.
const MOST_BYTES: u64 = 200_000_000;

/// Asks `home` after a newer version; one there is, is fetched beside the
/// one in use and tried on the sample, `hear` being how a version (by its
/// [`Pack::id_of`]) hears a file. Blocks.
pub fn look(
    dirs: &AppDirs,
    pack: &Pack,
    home: &str,
    hear: &mut dyn FnMut(&str, &Path) -> Result<Vec<Word>, Halt>,
    cancel: &AtomicBool,
) -> Result<News, Halt> {
    let mut state = State::read(dirs, pack);
    let Some(now) = state.now.clone() else {
        return Ok(News::None);
    };
    let (commit, sha256, size) = newest(home, pack)?;
    state.looked = Some(concat_host::shop::today());
    state.keep(dirs, pack)?;
    let waiting = (state.offer.as_ref()).filter(|offer| offer.version.sha256 == sha256);
    if let Some(offer) = waiting {
        return Ok(News::Better(offer.clone()));
    }
    if sha256 == now.sha256 || state.refused.contains(&sha256) {
        return Ok(News::None);
    }
    if size > MOST_BYTES {
        return refused(dirs, pack, state, sha256, News::Unreadable);
    }
    log::info!(
        "tinyasr: a newer version of {}, {commit}, {size} bytes",
        pack.id
    );

    let dir = folder(dirs, pack);
    let packed = dir.join("newer.tzf.gz.part");
    let _ = std::fs::remove_file(&packed);
    let url = format!("{home}/{PATH}/{commit}/models/{}", pack.file);
    concat_host::models::download(&url, &packed, size, cancel, &mut |_, _| {})?;
    let checked = concat_host::models::verify(&packed, &sha256)
        .and_then(|()| unpacked(dirs, pack, &packed, &commit, &sha256));
    let _ = std::fs::remove_file(&packed);
    let version = checked?;

    if same(&weights(dirs, pack, &now), &weights(dirs, pack, &version)) {
        // Packed anew, and the same inside.
        drop_version(dirs, pack, &version);
        return refused(dirs, pack, state, sha256, News::None);
    }
    let sample = dir.join("sample.mp3");
    std::fs::write(&sample, pack.sample).map_err(|error| format!("could not write: {error}"))?;
    // The one in use failing here says nothing of the new one: another day.
    let mark_now = marks(pack, &hear(&pack.id_of(&now), &sample)?);
    let mark_new = match hear(&pack.id_of(&version), &sample) {
        Ok(words) => marks(pack, &words),
        Err(Halt::Cancelled) => {
            drop_version(dirs, pack, &version);
            return Err(Halt::Cancelled);
        }
        Err(Halt::Failed(why)) => {
            log::warn!("tinyasr: version {commit} cannot be used: {why}");
            drop_version(dirs, pack, &version);
            return refused(dirs, pack, state, sha256, News::Unreadable);
        }
    };
    log::info!("tinyasr: in use {mark_now:?}, newer {mark_new:?}");
    if mark_new.wrong > mark_now.wrong || mark_new.out > mark_now.out + 0.02 {
        drop_version(dirs, pack, &version);
        return refused(dirs, pack, state, sha256, News::Worse);
    }
    let offer = Offer {
        version,
        now: mark_now,
        new: mark_new,
    };
    if let Some(old) = state.offer.replace(offer.clone()) {
        drop_version(dirs, pack, &old.version);
    }
    state.keep(dirs, pack)?;
    Ok(News::Better(offer))
}

/// `state` with `sha256` not to be looked at again.
fn refused(
    dirs: &AppDirs,
    pack: &Pack,
    mut state: State,
    sha256: String,
    news: News,
) -> Result<News, Halt> {
    state.refused.push(sha256);
    state.keep(dirs, pack)?;
    Ok(news)
}

fn drop_version(dirs: &AppDirs, pack: &Pack, version: &Version) {
    if let Some(dir) = weights(dirs, pack, version).parent() {
        let _ = std::fs::remove_dir_all(dir);
    }
}

fn same(a: &Path, b: &Path) -> bool {
    let long = |path: &Path| std::fs::metadata(path).map(|meta| meta.len()).ok();
    long(a) == long(b) && matches!((std::fs::read(a), std::fs::read(b)), (Ok(a), Ok(b)) if a == b)
}

/// The version offered taken into use, the one before it kept.
pub fn accept(dirs: &AppDirs, pack: &Pack) -> Result<(), String> {
    let mut state = State::read(dirs, pack);
    let Some(offer) = state.offer.take() else {
        return Ok(());
    };
    if !is_whole(dirs, pack, &offer.version) {
        state.keep(dirs, pack)?;
        return Err("the newer version is no longer on disk".into());
    }
    let oldest = state.before.take();
    state.before = state.now.replace(offer.version);
    state.keep(dirs, pack)?;
    if let Some(oldest) = oldest {
        drop_version(dirs, pack, &oldest);
    }
    Ok(())
}

/// The version offered put off: it is not asked about again.
pub fn put_off(dirs: &AppDirs, pack: &Pack) -> Result<(), String> {
    let mut state = State::read(dirs, pack);
    let Some(offer) = state.offer.take() else {
        return Ok(());
    };
    state.refused.push(offer.version.sha256.clone());
    state.keep(dirs, pack)?;
    drop_version(dirs, pack, &offer.version);
    Ok(())
}

/// The version before the one in use returned to, and the one left not
/// offered again. False where there is none.
pub fn back(dirs: &AppDirs, pack: &Pack) -> Result<bool, String> {
    let mut state = State::read(dirs, pack);
    let Some(before) = (state.before.take()).filter(|before| is_whole(dirs, pack, before)) else {
        return Ok(false);
    };
    if let Some(left) = state.now.replace(before) {
        state.refused.push(left.sha256.clone());
        state.keep(dirs, pack)?;
        drop_version(dirs, pack, &left);
    }
    Ok(true)
}

/// The version in use failed at real work: the one before it is returned
/// to, where there is one, and that is said at the next [`told_back`].
pub(crate) fn failed(dirs: &AppDirs, pack: &Pack) -> bool {
    let returned = back(dirs, pack).unwrap_or(false);
    if returned {
        let mut state = State::read(dirs, pack);
        state.went_back = true;
        let _ = state.keep(dirs, pack);
    }
    returned
}

/// Whether a version was gone back from since this was last asked.
pub fn told_back(dirs: &AppDirs, pack: &Pack) -> bool {
    let mut state = State::read(dirs, pack);
    let told = std::mem::take(&mut state.went_back);
    if told {
        let _ = state.keep(dirs, pack);
    }
    told
}

// ── The sample ───────────────────────────────────────────────────────────

/// How well the sample was heard.
fn marks(pack: &Pack, words: &[Word]) -> Marks {
    let said: Vec<(f64, String)> = serde_json::from_str(pack.said).unwrap_or_default();
    let of = |text: &str| -> Vec<String> {
        text.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let right: Vec<String> = said.iter().flat_map(|(_, text)| of(text)).collect();
    let heard: Vec<String> = words.iter().flat_map(|word| of(&word.text)).collect();
    let mut row: Vec<usize> = (0..=heard.len()).collect();
    for (nth, word) in right.iter().enumerate() {
        let mut across = row[0];
        row[0] = nth + 1;
        for (at, other) in heard.iter().enumerate() {
            let turned = across + usize::from(word != other);
            across = row[at + 1];
            row[at + 1] = turned.min(row[at] + 1).min(across + 1);
        }
    }
    let texts: Vec<&str> = said.iter().map(|(_, text)| text.as_str()).collect();
    let at: Vec<(f64, String)> = (words.iter())
        .map(|word| (word.start, word.text.clone()))
        .collect();
    let out = concat_host::script::timed(&texts, &at).map_or(f64::MAX, |begins| {
        let out = |(begins, (at, _)): (&f64, &(f64, String))| (begins - at).abs();
        begins.iter().zip(&said).map(out).sum::<f64>() / said.len().max(1) as f64
    });
    Marks {
        wrong: row.last().copied().unwrap_or(0),
        out,
    }
}

// ── Names ────────────────────────────────────────────────────────────────

/// The most names handed over.
const MOST_NAMES: usize = 200;

/// The names `text` holds: runs of words written with a capital that do not
/// begin a sentence. In Vietnamese one word alone is a name only when it is no
/// syllable of the language - "Trump", not "Hội" - since a capital is also
/// given in respect.
pub fn names(text: &str, language: &str) -> Vec<String> {
    let common = |word: &str| language == "vi" && is_syllable(word);
    let mut found: Vec<String> = Vec::new();
    let mut run: Vec<&str> = Vec::new();
    let mut close = |run: &mut Vec<&str>| {
        let name = run.join(" ");
        let is_one = match run.as_slice() {
            [] => false,
            [one] => one.chars().count() > 1 && !common(one),
            _ => true,
        };
        if is_one && !found.contains(&name) && found.len() < MOST_NAMES {
            found.push(name);
        }
        run.clear();
    };
    let mut first = true;
    for written in text.split_whitespace() {
        let word = written.trim_matches(|c: char| !c.is_alphanumeric());
        let opens = written.starts_with(|c: char| !c.is_alphanumeric());
        if opens {
            close(&mut run);
        }
        let big = word.starts_with(char::is_uppercase);
        // A word that begins a sentence has its capital from that.
        if big && (!first || language == "vi" && !common(word)) {
            run.push(word);
        } else {
            close(&mut run);
        }
        first = (word.is_empty() && first)
            || written
                .trim_end_matches(['"', '”', ')', '’'])
                .ends_with(['.', '!', '?', ':', '…']);
        if written.ends_with(|c: char| !c.is_alphanumeric()) {
            close(&mut run);
        }
    }
    close(&mut run);
    found
}

/// Whether `word` is spelt as one syllable of Vietnamese is.
fn is_syllable(word: &str) -> bool {
    const FIRST: [&str; 27] = [
        "ngh", "ch", "gh", "gi", "kh", "ng", "nh", "ph", "qu", "th", "tr", "b", "c", "d", "g", "h",
        "k", "l", "m", "n", "p", "r", "s", "t", "v", "x", "",
    ];
    const LAST: [&str; 9] = ["ng", "nh", "ch", "c", "m", "n", "p", "t", ""];
    const MIDDLE: [&str; 38] = [
        "a", "e", "i", "o", "u", "y", "ai", "ao", "au", "ay", "eo", "eu", "ia", "ie", "iu", "oa",
        "oe", "oi", "oo", "ua", "ue", "ui", "uo", "uu", "uy", "ye", "ieu", "yeu", "oai", "oay",
        "oao", "oeo", "uoi", "uou", "uay", "uya", "uye", "uyu",
    ];
    let plain: String = (word.to_lowercase().chars())
        .map(|c| match c {
            'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ'
            | 'ẩ' | 'ẫ' | 'ậ' => 'a',
            'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => {
                'e'
            }
            'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' => 'i',
            'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ'
            | 'ở' | 'ỡ' | 'ợ' => 'o',
            'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => {
                'u'
            }
            'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
            'đ' => 'd',
            other => other,
        })
        .collect();
    FIRST.iter().any(|first| {
        plain.strip_prefix(first).is_some_and(|rest| {
            (LAST.iter()).any(|last| {
                (rest.strip_suffix(last)).is_some_and(|middle| MIDDLE.contains(&middle))
            })
        })
    }) || matches!(plain.as_str(), "gi" | "gin" | "gio")
}

// ── Listening ────────────────────────────────────────────────────────────

/// Samples it is given between two looks at whether to stop: ten seconds.
pub const WINDOW: f64 = 10.0;
const RATE: usize = 16_000;

/// The model, open.
pub struct TinyAsr {
    models: tinyasr::Models,
    language: String,
}

impl TinyAsr {
    /// Opens the version of `pack` that `mark` names, or the one in use, to
    /// hear `language` - with none said, the first the pack hears.
    pub fn open(
        dirs: &AppDirs,
        pack: &Pack,
        mark: Option<&str>,
        language: Option<&str>,
        threads: usize,
    ) -> Result<TinyAsr, String> {
        let state = State::read(dirs, pack);
        let path = match mark {
            None => (state.now.as_ref())
                .filter(|now| is_whole(dirs, pack, now))
                .map(|now| weights(dirs, pack, now)),
            Some(mark) if mark.bytes().all(|byte| byte.is_ascii_hexdigit()) => {
                Some(folder(dirs, pack).join(mark).join("model.tzf"))
            }
            Some(_) => None,
        }
        .ok_or_else(|| format!("{FAILED}: it is not on disk, whole"))?;
        let mut models = tinyasr::Models::load_file(path, vad(dirs))
            .map_err(|why| format!("{FAILED}: {why}"))?;
        models.set_threads(threads);
        let language = (language.or(pack.languages.first().copied()))
            .unwrap_or_default()
            .to_owned();
        Ok(TinyAsr { models, language })
    }

    /// The words in `pcm` (16 kHz mono), timed from its start, `hints` being
    /// names that may be said. `progress` is told the seconds heard so far.
    pub fn hear(
        &self,
        pcm: &[f32],
        hints: &[String],
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(f64),
    ) -> Result<Vec<Word>, Halt> {
        let mut run =
            tinyasr::Transcription::new(&self.models, &self.language, tinyasr::DEFAULT_BEAM)
                .map_err(|why| format!("{FAILED}: {why}"))?;
        let hints: Vec<&str> = hints.iter().map(String::as_str).collect();
        run.set_context_phrases(&hints, 0.0);
        let mut words = Vec::new();
        let mut take = |run: &mut tinyasr::Transcription<'_>| -> Result<(), Halt> {
            for piece in run.by_ref() {
                if cancel.load(Ordering::Relaxed) {
                    return Err(Halt::Cancelled);
                }
                words.extend(piece.into_iter().map(|word| Word {
                    start: f64::from(word.start),
                    end: f64::from(word.end.max(word.start)),
                    text: word.text,
                    confidence: 1.0,
                    keyword: false,
                }));
            }
            Ok(())
        };
        let mut heard = 0;
        for piece in pcm.chunks(WINDOW as usize * RATE) {
            if cancel.load(Ordering::Relaxed) {
                return Err(Halt::Cancelled);
            }
            run.push(piece);
            take(&mut run)?;
            heard += piece.len();
            progress(heard as f64 / RATE as f64);
        }
        run.finish();
        take(&mut run)?;
        Ok(words)
    }
}

#[cfg(test)]
#[path = "tinyasr/tests.rs"]
mod tests;
