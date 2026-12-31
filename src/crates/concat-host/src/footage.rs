// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Scenes out of YouTube: found, looked over and cut without the whole
//! video ever being fetched. The Footage page's first shelf.
//!
//! The finding is yt-dlp's, which knows how YouTube is asked: a search, and
//! for one video its files' addresses, the graph of which parts are played
//! again most, and the sheets of small pictures the player shows over its
//! bar. The cutting is FFmpeg's, on those addresses: it reads the seconds
//! asked for and no others, and writes them exact to the frame rather than
//! from the keyframe before.
//!
//! yt-dlp changes whenever YouTube does, weekly at times, so it is not in
//! the installer: it is fetched on first use, checked against the digests
//! its release carries, and looked at again every few days. Deno comes with
//! it once, since YouTube's addresses are worked out by running YouTube's
//! own script. FFmpeg's program is beside Concat's.

#![allow(missing_docs, reason = "each field is what its name says")]

use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use concat_core::Halt;
use concat_core::frame::Frame;
use serde_json::Value;

use crate::AppDirs;
use crate::stock::{encoded, file_name, folder, kept};

/// How long a yt-dlp serves before a newer one is looked for.
const FRESH: Duration = Duration::from_secs(4 * 24 * 60 * 60);
/// How long the addresses of a video's files are used: they stop answering
/// after some six hours.
const ANSWERS_FOR: Duration = Duration::from_secs(3 * 60 * 60);

/// Which videos a search keeps to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Form {
    #[default]
    Any,
    Long,
    Shorts,
}

/// How long ago they were put up, at most.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Age {
    #[default]
    Any,
    Week,
    Month,
    Year,
}

/// What comes first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    #[default]
    Relevance,
    Views,
}

/// One search.
#[derive(Clone, Debug, Default)]
pub struct Search {
    /// Words, or the address of one video.
    pub words: String,
    /// A channel to keep to: its `@handle` or its address.
    pub channel: String,
    pub form: Form,
    pub age: Age,
    pub order: Order,
    /// Only those their makers let others use.
    pub commons: bool,
    /// Only those in high definition.
    pub hd: bool,
    pub count: usize,
}

/// One video found.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Video {
    pub id: String,
    pub title: String,
    pub channel: String,
    pub duration: f64,
    pub views: u64,
    pub short: bool,
    /// Its channel's handle and number, as YouTube writes them: a name is
    /// anybody's.
    pub handle: String,
    pub channel_id: String,
    /// Found among those their makers let others use.
    pub commons: bool,
    /// Of a channel the user asked for by name: taken whatever it lets
    /// others do.
    pub chosen: bool,
    /// The part of its picture a scene of it keeps; none for all of it.
    pub crop: Option<Crop>,
    /// Along which side of what is kept words are to be out of focus, and how
    /// much of it they take: somebody's that cannot be cut away.
    pub soft: Option<(Edge, f32)>,
    /// A scene of it is shown a little slower than it was filmed.
    pub slow: bool,
    /// It is no video but a photograph, shown with the camera moving over
    /// it.
    pub still: Option<Still>,
}

/// A photograph that stands in for a video.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Still {
    pub url: String,
    /// More photographs under the same words, after that one.
    pub more: Vec<String>,
    pub thumb: String,
    /// The page it is on, whose it is, and on what terms.
    pub page: String,
    pub license: String,
    /// A newspaper's: not one that anyone may use.
    pub press: bool,
    /// It is no photograph but drawn here.
    pub card: Option<crate::drawn::Card>,
}

/// How fast a slow scene goes: enough to be calmer, too little to be seen
/// to be slowed.
pub const SLOW: f64 = 0.9;

/// A part of a picture, its shape kept: where its corner is and how long
/// its sides are, as parts of the whole's.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Crop {
    pub x: f32,
    pub y: f32,
    pub part: f32,
}

/// Where on a picture something is that is to be left out of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Edge {
    TopLeft,
    Top,
    TopRight,
    Left,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl Crop {
    /// Enough for a rim, and for what sits right on the edge.
    pub const SLIGHT: Crop = Crop {
        x: 0.037,
        y: 0.037,
        part: 0.926,
    };
    /// Less than this of a picture is too little of it.
    pub const LEAST: f32 = 0.72;
    /// The same where it is that or somebody's words over it.
    pub const LEAST_WORDS: f32 = 0.62;

    /// What is left of `held` without what is at its `edge`; none where that
    /// is too little.
    pub fn without(held: Option<Crop>, edge: Edge) -> Option<Crop> {
        Crop::less(held, edge, 0.14, Crop::LEAST)
    }

    /// The same without `much` of it, where `least` is left.
    pub fn less(held: Option<Crop>, edge: Edge, much: f32, least: f32) -> Option<Crop> {
        let held = held.unwrap_or(Crop {
            x: 0.0,
            y: 0.0,
            part: 1.0,
        });
        let part = held.part * (1.0 - much);
        if part < least {
            return None;
        }
        let gone = held.part - part;
        // Away from the edge it is at, and from the middle of one.
        let (across, down) = match edge {
            Edge::TopLeft => (1.0, 1.0),
            Edge::Top => (0.5, 1.0),
            Edge::TopRight => (0.0, 1.0),
            Edge::Left => (1.0, 0.5),
            Edge::Right => (0.0, 0.5),
            Edge::BottomLeft => (1.0, 0.0),
            Edge::Bottom => (0.5, 0.0),
            Edge::BottomRight => (0.0, 0.0),
        };
        Some(Crop {
            x: held.x + gone * across,
            y: held.y + gone * down,
            part,
        })
    }
}

impl Video {
    /// Whether it is from one of `channels`, each a name, a handle or an
    /// address as a person writes it.
    pub fn is_by(&self, channels: &[String]) -> bool {
        let own = [&self.channel, &self.handle, &self.channel_id].map(|name| plain(name));
        (channels.iter())
            .map(|channel| plain(channel))
            .any(|channel| !channel.is_empty() && own.contains(&channel))
    }

    /// Its small picture.
    pub fn thumb(&self) -> String {
        match &self.still {
            Some(still) => still.thumb.clone(),
            None => format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", self.id),
        }
    }
}

/// A channel's name with what people write differently taken out: "VTV 24",
/// "@vtv24" and its address are one.
fn plain(name: &str) -> String {
    let name = unescaped(name.trim());
    let name = name.split_once("youtube.com/").map_or(&*name, |(_, path)| {
        let path = path.split(['?', '#']).next().unwrap_or(path);
        let mut parts = path.split('/').filter(|part| !part.is_empty());
        match parts.next() {
            Some("channel" | "c" | "user") => parts.next().unwrap_or(""),
            first => first.unwrap_or(""),
        }
    });
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// A stretch of a video and how much it is played again, `0..=1`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heat {
    pub start: f64,
    pub end: f64,
    pub value: f64,
}

/// The sheets of small pictures along a video.
#[derive(Clone, Debug, PartialEq)]
pub struct Board {
    sheets: Vec<String>,
    rows: u32,
    columns: u32,
    width: u32,
    height: u32,
    /// Seconds from one picture to the next.
    step: f64,
}

impl Board {
    /// Seconds from one picture to the next.
    pub fn step(&self) -> f64 {
        self.step
    }

    /// The moment the picture for `seconds` is of.
    pub fn moment(&self, seconds: f64) -> f64 {
        self.nth(seconds) as f64 * self.step
    }

    /// A sheet of them, whole.
    pub(crate) fn whole(&self, dirs: &AppDirs, sheet: usize) -> Result<Frame, String> {
        let path = kept(dirs, self.sheets.get(sheet).ok_or("no sheet")?)?;
        crate::media::still_at(&path.to_string_lossy(), 0.0, self.width * self.columns)
    }

    /// One picture of a sheet; none past its end: the last sheet stops at
    /// its last row.
    pub(crate) fn cut(&self, whole: &Frame, column: u32, row: u32) -> Option<Frame> {
        let (width, height) = (self.width as usize, self.height as usize);
        let (left, top) = (column as usize * width, row as usize * height);
        let (across, down) = (whole.width() as usize, whole.height() as usize);
        if left + width > across || top + height > down {
            return None;
        }
        let mut pixels = Vec::with_capacity(width * height * 4);
        for y in top..top + height {
            let from = (y * across + left) * 4;
            pixels.extend_from_slice(&whole.pixels()[from..from + width * 4]);
        }
        Frame::from_rgba(self.width, self.height, pixels)
    }

    /// Which picture is the one for `seconds`.
    pub fn nth(&self, seconds: f64) -> usize {
        let last = self.sheets.len() * (self.rows * self.columns) as usize;
        ((seconds.max(0.0) / self.step) as usize).min(last.saturating_sub(1))
    }

    /// Where the picture for `seconds` is: its sheet, its column, its row.
    pub(crate) fn place(&self, seconds: f64) -> (usize, u32, u32) {
        let each = (self.rows * self.columns) as usize;
        let nth = self.nth(seconds);
        let cell = (nth % each) as u32;
        (nth / each, cell % self.columns, cell / self.columns)
    }
}

/// One of a video's files.
#[derive(Clone, Debug, PartialEq)]
struct Stream {
    url: String,
    headers: Vec<(String, String)>,
    /// The shorter side; nought for sound alone.
    lines: u32,
    fps: f64,
    sound: bool,
    /// H.264, which every card decodes and which YouTube keeps to 1080.
    avc: bool,
    rate: f64,
    /// How much it is the language the video was made in.
    native: i64,
}

/// Everything a cut needs to know of one video.
#[derive(Clone, Debug)]
pub struct Details {
    pub video: Video,
    pub heat: Vec<Heat>,
    pub license: String,
    /// The opening of what its page says of it, and the day it was put up,
    /// `2026-11-04`; empty where not told.
    pub about: String,
    pub day: String,
    pub board: Option<Board>,
    /// Where what is said in it is written, the likeliest to be right first.
    captions: Vec<Caption>,
    streams: Vec<Stream>,
    /// None for a video only known by its name: asked before it is cut.
    asked: Option<Instant>,
}

impl Stream {
    /// What it is, for the log.
    fn kind(&self) -> String {
        format!(
            "{} lines {}{}",
            self.lines,
            if self.avc { "h264" } else { "other" },
            if self.sound { " with sound" } else { "" }
        )
    }
}

impl Details {
    /// Whether its maker lets others use it.
    pub fn commons(&self) -> bool {
        self.video.commons || self.license.contains("Creative Commons")
    }

    /// The most lines its picture can be had in.
    pub fn lines(&self) -> u32 {
        (self.streams.iter())
            .map(|stream| stream.lines)
            .max()
            .unwrap_or(0)
    }

    /// `video` as it was kept from another day: enough to name and to place
    /// a scene of it, and YouTube is asked for the rest when it is cut.
    pub fn kept(video: Video) -> Details {
        Details {
            video,
            heat: Vec::new(),
            license: String::new(),
            about: String::new(),
            day: String::new(),
            board: None,
            captions: Vec::new(),
            streams: Vec::new(),
            asked: None,
        }
    }
}

/// A language words are looked for in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tongue {
    Vietnamese,
    English,
}

/// A file of what is said in a video, in one language.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Caption {
    tongue: Tongue,
    url: String,
}

/// Why something came to nothing, as the page tells it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    Cancelled,
    /// YouTube wants to be shown a person is there.
    Verify,
    /// The video is private, gone, or not for this country or age.
    Unavailable,
    Busy,
    Offline(String),
    /// No FFmpeg program to cut with.
    NoCutter,
    Other(String),
}

impl From<Halt> for Trouble {
    fn from(halt: Halt) -> Self {
        match halt {
            Halt::Cancelled => Trouble::Cancelled,
            Halt::Failed(why) => Trouble::Offline(why),
        }
    }
}

// ── the programs ─────────────────────────────────────────────────────────────

/// yt-dlp's file for this machine, and Deno's.
fn builds() -> Option<(&'static str, &'static str)> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => Some(("yt-dlp.exe", "deno-x86_64-pc-windows-msvc.zip")),
        ("windows", "aarch64") => Some(("yt-dlp_arm64.exe", "deno-aarch64-pc-windows-msvc.zip")),
        ("linux", "x86_64") => Some(("yt-dlp_linux", "deno-x86_64-unknown-linux-gnu.zip")),
        ("macos", "aarch64") => Some(("yt-dlp_macos", "deno-aarch64-apple-darwin.zip")),
        ("macos", "x86_64") => Some(("yt-dlp_macos", "deno-x86_64-apple-darwin.zip")),
        _ => None,
    }
}

/// yt-dlp as it comes unpacked, for the systems it is had so for: the one
/// file unpacks itself anew each time it is run, and it is run two hundred
/// times for a narration.
fn unpacked_build() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => Some("yt-dlp_win.zip"),
        ("windows", "aarch64") => Some("yt-dlp_win_arm64.zip"),
        _ => None,
    }
}

/// The two programs that ask YouTube.
#[derive(Clone, Debug)]
pub struct Kit {
    finder: PathBuf,
    deno: PathBuf,
}

fn kit_in(dirs: &AppDirs) -> (Kit, PathBuf) {
    let folder = dirs.data.join("tools");
    let suffix = std::env::consts::EXE_SUFFIX;
    (
        Kit {
            finder: unpacked_in(&folder).unwrap_or_else(|| one_file_in(&folder)),
            deno: folder.join(format!("deno{suffix}")),
        },
        folder,
    )
}

/// Where yt-dlp is where it is one file.
fn one_file_in(tools: &Path) -> PathBuf {
    tools.join(format!("yt-dlp{}", std::env::consts::EXE_SUFFIX))
}

/// What says which of the folders is the one to be used.
fn current_in(tools: &Path) -> PathBuf {
    tools.join("yt-dlp.folder")
}

/// The folder of the release with `digest`.
fn folder_of(tools: &Path, digest: &str) -> PathBuf {
    let short: String = digest.chars().take(16).collect();
    tools.join(format!("{UNPACKED}{short}"))
}

/// How the folders yt-dlp is unpacked to begin.
const UNPACKED: &str = "yt-dlp-";

/// yt-dlp unpacked, where one that ran is here.
fn unpacked_in(tools: &Path) -> Option<PathBuf> {
    let digest = std::fs::read_to_string(current_in(tools)).ok()?;
    let digest = digest.trim();
    // It is a name of a folder from here on.
    if digest.len() != 64 || !digest.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let program = folder_of(tools, digest).join(format!("yt-dlp{}", std::env::consts::EXE_SUFFIX));
    program.is_file().then_some(program)
}

/// The folders of older releases, and what was left half unpacked, gone. Only
/// before anybody here was given one: another Concat may be running one, and
/// that will not be moved, and stays whole.
fn tidied(tools: &Path) {
    let current = unpacked_in(tools).and_then(|program| program.parent().map(Path::to_owned));
    for entry in std::fs::read_dir(tools).into_iter().flatten().flatten() {
        let path = entry.path();
        let ours = entry.file_name().to_string_lossy().starts_with(UNPACKED);
        if !ours || !path.is_dir() || current.as_ref() == Some(&path) {
            continue;
        }
        let gone = path.with_extension("gone");
        if path == gone || std::fs::rename(&path, &gone).is_ok() {
            let _ = std::fs::remove_dir_all(&gone);
        }
    }
}

/// Whether both programs are here: the first use of the page fetches some
/// sixty megabytes, and says so beforehand.
pub fn ready(dirs: &AppDirs) -> bool {
    let (kit, _) = kit_in(dirs);
    kit.finder.is_file() && kit.deno.is_file()
}

/// The programs, fetched when they are not here, and yt-dlp anew when the
/// one here is old, or `renew` says it no longer does. A newer one that
/// cannot be had leaves the old one.
pub fn kit(
    dirs: &AppDirs,
    renew: bool,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Kit, Trouble> {
    /// One fetch at a time: a search and a cut may both find it missing.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (kit, folder) = kit_in(dirs);
    let (finder, deno) = builds().ok_or_else(|| Trouble::Other("unsupported system".into()))?;
    std::fs::create_dir_all(&folder).map_err(|error| Trouble::Other(error.to_string()))?;
    static TIDIED: std::sync::Once = std::sync::Once::new();
    TIDIED.call_once(|| tidied(&folder));
    let looked = folder.join("yt-dlp.sha256");
    let age = (std::fs::metadata(&looked)
        .and_then(|meta| meta.modified())
        .ok())
    .and_then(|at| at.elapsed().ok());
    let stale = renew || age.is_none_or(|age| age > FRESH);
    // One that is one file gives way to one that is unpacked as soon as that
    // can be had, but where it stands in for the tests.
    let tried = std::env::var_os("CONCAT_PRESS_TEST_SERVER").is_some();
    let unpacked = unpacked_build().filter(|_| !tried && !put_off(&folder));
    let one_file = one_file_in(&folder);
    let old = unpacked.is_some() && kit.finder == one_file;
    if !kit.finder.is_file() || stale || old {
        let had = kit.finder.is_file();
        let mut got = match unpacked {
            Some(file) => fetch_unpacked(FINDER, file, &folder, &looked, cancel, progress),
            None => fetch_one_file(finder, &folder, &looked, cancel, progress),
        };
        // It is not for every machine: what guards one may take a part of it.
        if let Err(why) = &got
            && unpacked.is_some()
            && !had
            && *why != Trouble::Cancelled
        {
            log::warn!("footage: yt-dlp would not be had unpacked: {why:?}; the one file, then");
            got = fetch_one_file(finder, &folder, &looked, cancel, progress);
        }
        match got {
            Err(Trouble::Cancelled) => return Err(Trouble::Cancelled),
            Err(trouble) if !had => return Err(trouble),
            Err(trouble) => {
                log::warn!(
                    "footage: could not look for a newer yt-dlp: {trouble:?}; the one here stays"
                );
            }
            Ok(()) => {}
        }
    }
    if !kit.deno.is_file() {
        fetch_deno(deno, &kit.deno, cancel, progress)?;
    }
    Ok(kit_in(dirs).0)
}

const FINDER: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download";
const DENO: &str = "https://github.com/denoland/deno/releases/latest/download";

fn asked(url: &str) -> Result<String, Trouble> {
    let bytes = crate::stock::get(url, None, 1 << 20).map_err(|trouble| match trouble {
        crate::stock::Trouble::Busy => Trouble::Busy,
        crate::stock::Trouble::Key => Trouble::Other("HTTP 403".into()),
        crate::stock::Trouble::Offline(why) => Trouble::Offline(why),
        crate::stock::Trouble::Other(why) => Trouble::Other(why),
    })?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// The digest of `file` in a list of them, `digest  name` a line.
fn digest_of(list: &str, file: &str) -> Option<String> {
    list.lines().find_map(|line| {
        let (digest, name) = line.trim().split_once(char::is_whitespace)?;
        (name.trim().trim_start_matches('*') == file && digest.len() == 64)
            .then(|| digest.to_ascii_lowercase())
    })
}

fn fetch_finder(
    file: &str,
    to: &Path,
    looked: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<(), Trouble> {
    let list = asked(&format!("{FINDER}/SHA2-256SUMS"))?;
    let digest = digest_of(&list, file)
        .ok_or_else(|| Trouble::Other(format!("no digest for {file} in yt-dlp's release")))?;
    let held = std::fs::read_to_string(looked).unwrap_or_default();
    if held.trim() != digest || !to.is_file() {
        let partial = to.with_extension("part");
        // A partial of an older release would only spoil this one.
        let _ = std::fs::remove_file(&partial);
        crate::models::download(&format!("{FINDER}/{file}"), &partial, 0, cancel, progress)?;
        install(&partial, to, &digest)?;
        log::info!("footage: yt-dlp fetched · {digest}");
    }
    std::fs::write(looked, &digest).map_err(|error| Trouble::Other(error.to_string()))
}

/// yt-dlp in one file, and that is the one to be used from then on.
fn fetch_one_file(
    file: &str,
    tools: &Path,
    looked: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<(), Trouble> {
    fetch_finder(file, &one_file_in(tools), looked, cancel, progress)?;
    let _ = std::fs::remove_file(current_in(tools));
    Ok(())
}

/// What says that it would not be had unpacked, and when: it is not tried
/// again each time something is looked for.
fn put_off_in(tools: &Path) -> PathBuf {
    tools.join("yt-dlp.put-off")
}

fn put_off(tools: &Path) -> bool {
    (std::fs::metadata(put_off_in(tools))
        .and_then(|meta| meta.modified())
        .ok())
    .and_then(|at| at.elapsed().ok())
    .is_some_and(|age| age < FRESH)
}

/// The release at `from` in `file`, a zip, unpacked to a folder of its own
/// beside the one in use, which nobody is given before it ran here.
fn fetch_unpacked(
    from: &str,
    file: &str,
    tools: &Path,
    looked: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<(), Trouble> {
    let other = |error: std::io::Error| Trouble::Other(error.to_string());
    let list = asked(&format!("{from}/SHA2-256SUMS"))?;
    let digest = digest_of(&list, file)
        .ok_or_else(|| Trouble::Other(format!("no digest for {file} in yt-dlp's release")))?;
    let folder = folder_of(tools, &digest);
    let here = unpacked_in(tools).is_some_and(|program| program.starts_with(&folder));
    if !here {
        let partial = tools.join(format!("{file}.part"));
        // A partial of an older release would only spoil this one.
        let _ = std::fs::remove_file(&partial);
        let done = (|| {
            crate::models::download(&format!("{from}/{file}"), &partial, 0, cancel, progress)?;
            crate::models::verify(&partial, &digest).map_err(Trouble::Other)?;
            let bytes = std::fs::read(&partial).map_err(other)?;
            unpacked_to(&bytes, tools, &folder, cancel)
        })();
        let _ = std::fs::remove_file(&partial);
        if let Err(why) = done {
            if !matches!(why, Trouble::Cancelled | Trouble::Offline(_)) {
                let _ = std::fs::write(put_off_in(tools), "");
            }
            return Err(why);
        }
        // In one go: whoever reads it finds the one before, or this one.
        let fresh = current_in(tools).with_extension("part");
        std::fs::write(&fresh, &digest).map_err(other)?;
        std::fs::rename(&fresh, current_in(tools)).map_err(other)?;
        log::info!("footage: yt-dlp fetched and unpacked · {digest}");
    }
    std::fs::write(looked, &digest).map_err(other)
}

/// `zip` unpacked to `folder`, which is there only once all of it is and
/// yt-dlp says from it which it is.
fn unpacked_to(
    zip: &[u8],
    tools: &Path,
    folder: &Path,
    cancel: &AtomicBool,
) -> Result<(), Trouble> {
    let other = |error: std::io::Error| Trouble::Other(error.to_string());
    let suffix = std::env::consts::EXE_SUFFIX;
    let files =
        all_unzipped(zip).ok_or_else(|| Trouble::Other("yt-dlp does not read as a zip".into()))?;
    let fresh = folder.with_extension("part");
    /// What is half done gone however this ends.
    struct Half<'a>(&'a Path);
    impl Drop for Half<'_> {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.0);
        }
    }
    let _ = std::fs::remove_dir_all(&fresh);
    let _half = Half(&fresh);
    std::fs::create_dir_all(tools).map_err(other)?;
    for (name, bytes) in files {
        if cancel.load(Ordering::Relaxed) {
            return Err(Trouble::Cancelled);
        }
        let to = fresh.join(name);
        if let Some(folder) = to.parent() {
            std::fs::create_dir_all(folder).map_err(other)?;
        }
        std::fs::write(&to, bytes).map_err(other)?;
    }
    let program = fresh.join(format!("yt-dlp{suffix}"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755));
    }
    if !runs(&program, cancel) {
        return Err(if cancel.load(Ordering::Relaxed) {
            Trouble::Cancelled
        } else {
            Trouble::Other("yt-dlp does not run as it was unpacked".into())
        });
    }
    // One of the same release that did not run, or was not finished.
    let _ = std::fs::remove_dir_all(folder);
    // What looks through new programs may hold one a moment longer.
    for wait in [100, 400, 1500] {
        if std::fs::rename(&fresh, folder).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(wait));
    }
    std::fs::rename(&fresh, folder).map_err(other)
}

fn fetch_deno(
    file: &str,
    to: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<(), Trouble> {
    let list = asked(&format!("{DENO}/{file}.sha256sum"))?;
    let digest = digest_in(&list)
        .ok_or_else(|| Trouble::Other(format!("no digest for {file} in Deno's release")))?;
    let partial = to.with_extension("zip.part");
    let _ = std::fs::remove_file(&partial);
    crate::models::download(&format!("{DENO}/{file}"), &partial, 0, cancel, progress)?;
    if let Err(why) = crate::models::verify(&partial, &digest) {
        let _ = std::fs::remove_file(&partial);
        return Err(Trouble::Other(why));
    }
    let bytes = std::fs::read(&partial).map_err(|error| Trouble::Other(error.to_string()))?;
    let program =
        unzipped(&bytes).ok_or_else(|| Trouble::Other(format!("{file} does not read as a zip")))?;
    let fresh = to.with_extension("part");
    std::fs::write(&fresh, program).map_err(|error| Trouble::Other(error.to_string()))?;
    let _ = std::fs::remove_file(&partial);
    in_place(&fresh, to)
}

/// The one digest somewhere in `text`: Deno's Windows release writes it as
/// PowerShell prints it, the others as `sha256sum` does.
fn digest_in(text: &str) -> Option<String> {
    text.split(|c: char| !c.is_ascii_hexdigit())
        .find(|word| word.len() == 64)
        .map(str::to_ascii_lowercase)
}

fn install(partial: &Path, to: &Path, digest: &str) -> Result<(), Trouble> {
    if let Err(why) = crate::models::verify(partial, digest) {
        let _ = std::fs::remove_file(partial);
        return Err(Trouble::Other(why));
    }
    in_place(partial, to)
}

fn in_place(fresh: &Path, to: &Path) -> Result<(), Trouble> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(fresh, std::fs::Permissions::from_mode(0o755));
    }
    std::fs::rename(fresh, to).map_err(|error| Trouble::Other(error.to_string()))
}

/// The first file of a zip.
fn unzipped(zip: &[u8]) -> Option<Vec<u8>> {
    let entry = entries_of(zip)?.0;
    entry_at(zip, entry).map(|entry| entry.bytes)
}

/// Every file of a zip and what it is called. None where one does not read,
/// or is called something that would put it elsewhere.
fn all_unzipped(zip: &[u8]) -> Option<Vec<(PathBuf, Vec<u8>)>> {
    let (mut at, count) = entries_of(zip)?;
    let mut files = Vec::with_capacity(count);
    for _ in 0..count {
        let entry = entry_at(zip, at)?;
        at = entry.next;
        if entry.name.ends_with('/') {
            continue;
        }
        let plain = entry.name.split('/').all(|part| {
            !part.is_empty() && part != "." && part != ".." && !part.contains(['\\', ':', '\0'])
        });
        if !plain {
            return None;
        }
        files.push((entry.name.split('/').collect(), entry.bytes));
    }
    Some(files)
}

/// Where the list of a zip's files begins, and how many there are.
fn entries_of(zip: &[u8]) -> Option<(usize, usize)> {
    let end = zip.len().checked_sub(22)?;
    let end = (end.saturating_sub(0xffff)..=end)
        .rev()
        .find(|at| zip[*at..].starts_with(b"PK\x05\x06"))?;
    let count = u16::from_le_bytes(zip.get(end + 10..end + 12)?.try_into().ok()?);
    let entry = u32::from_le_bytes(zip.get(end + 16..end + 20)?.try_into().ok()?);
    Some((entry as usize, usize::from(count)))
}

/// A file of a zip.
struct Entry {
    name: String,
    bytes: Vec<u8>,
    /// Where the next one is told of.
    next: usize,
}

/// The file of a zip that is told of at `entry`.
fn entry_at(zip: &[u8], entry: usize) -> Option<Entry> {
    let half = |at: usize| {
        let bytes = zip.get(at..at + 2)?;
        Some(u16::from_le_bytes(bytes.try_into().ok()?) as usize)
    };
    let word = |at: usize| {
        let bytes = zip.get(at..at + 4)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?) as usize)
    };
    zip.get(entry..)?.starts_with(b"PK\x01\x02").then_some(())?;
    let (method, packed, size, local) = (
        half(entry + 10)?,
        word(entry + 20)?,
        word(entry + 24)?,
        word(entry + 42)?,
    );
    let from = local + 30 + half(local + 26)? + half(local + 28)?;
    let packed = zip.get(from..from + packed)?;
    let bytes = match method {
        0 => packed.to_vec(),
        8 => {
            let mut bytes = Vec::with_capacity(size);
            flate2::read::DeflateDecoder::new(packed)
                .read_to_end(&mut bytes)
                .ok()?;
            bytes
        }
        _ => return None,
    };
    let named = half(entry + 28)?;
    let name = String::from_utf8(zip.get(entry + 46..entry + 46 + named)?.to_vec()).ok()?;
    let next = entry + 46 + named + half(entry + 30)? + half(entry + 32)?;
    (bytes.len() == size).then_some(Entry { name, bytes, next })
}

/// FFmpeg's program: beside this one, as the installer puts it, or on the
/// path.
pub fn cutter() -> Option<PathBuf> {
    let name = format!("ffmpeg{}", std::env::consts::EXE_SUFFIX);
    let beside = std::env::current_exe().ok()?.parent()?.join(&name);
    if beside.is_file() {
        return Some(beside);
    }
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .map(|folder| folder.join(&name))
        .find(|path| path.is_file())
}

fn command(program: &Path) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: no console flashing up over the editor.
        command.creation_flags(0x0800_0000);
    }
    command
}

/// Ends `child` and does not leave it half ended.
fn stop(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Runs yt-dlp with `args` and reads the JSON it writes.
/// Refused so many times on end, YouTube is let be for a while: asking on
/// gets nothing, takes time, and has it refuse for longer.
#[derive(Default)]
struct Shut {
    times: u32,
    until: Option<Instant>,
    /// When it was last begun to be let be.
    last: Option<Instant>,
}

impl Shut {
    const TIMES: u32 = 4;
    const WHILE: Duration = Duration::from_secs(240);

    fn is(&self, now: Instant) -> bool {
        self.until.is_some_and(|until| now < until)
    }

    /// Told what came of asking; whether it is let be from now.
    fn told(&mut self, refused: bool, now: Instant) -> bool {
        if !refused {
            (self.times, self.until) = (0, None);
            return false;
        }
        self.times += 1;
        let shut = self.times >= Shut::TIMES && !self.is(now);
        if shut {
            self.until = Some(now + Shut::WHILE);
            self.last = Some(now);
        }
        shut
    }
}

/// Whether YouTube is let be just now, for having refused time and again.
pub fn youtube_is_shut() -> bool {
    SHUT.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is(Instant::now())
}

/// Whether YouTube turned this machine away for a while since this was last
/// asked.
pub fn youtube_was_shut() -> bool {
    SHUT.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .last
        .take()
        .is_some()
}

static SHUT: std::sync::Mutex<Shut> = std::sync::Mutex::new(Shut {
    times: 0,
    until: None,
    last: None,
});

fn ask(kit: &Kit, args: &[String], cancel: &AtomicBool) -> Result<Value, Trouble> {
    let shut = || {
        SHUT.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    };
    if shut().is(Instant::now()) {
        return Err(Trouble::Verify);
    }
    let answer = ask_now(kit, args, cancel);
    let refused = match &answer {
        Ok(_) => false,
        Err(Trouble::Verify) => true,
        // Says nothing either way.
        Err(_) => return answer,
    };
    if shut().told(refused, Instant::now()) {
        log::warn!("footage: YouTube takes this for a robot, and is let be for a while");
    }
    answer
}

fn ask_now(kit: &Kit, args: &[String], cancel: &AtomicBool) -> Result<Value, Trouble> {
    let mut runtime = std::ffi::OsString::from("deno:");
    runtime.push(&kit.deno);
    let mut program = command(&kit.finder);
    // It puts what it tries out where it is run from, and where Concat is
    // installed nobody may write: a video tried so was passed over.
    if let Some(folder) = kit.finder.parent() {
        program.current_dir(folder);
    }
    let mut child = program
        .args(["--ignore-config", "--no-warnings", "--no-progress"])
        .args(["--socket-timeout", "20", "--retries", "2"])
        // Else what it complains of comes in Windows' own letters.
        .args(["--encoding", "utf-8"])
        .arg("--js-runtimes")
        .arg(runtime)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| Trouble::Other(format!("{}: {error}", kit.finder.display())))?;
    let mut out = child.stdout.take().expect("piped");
    let mut err = child.stderr.take().expect("piped");
    // Both read as they come: a pipe left full stops the writer.
    let out = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = out.read_to_end(&mut bytes);
        bytes
    });
    let err = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = err.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    });
    let begun = Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            stop(&mut child);
            return Err(Trouble::Cancelled);
        }
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if begun.elapsed() > Duration::from_secs(120) => {
                stop(&mut child);
                return Err(Trouble::Offline(
                    "yt-dlp gave no answer in two minutes".into(),
                ));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(40)),
            Err(error) => return Err(Trouble::Other(error.to_string())),
        }
    }
    let bytes = out.join().unwrap_or_default();
    let said = err.join().unwrap_or_default();
    match serde_json::from_slice(&bytes) {
        Ok(value @ Value::Object(_)) => Ok(value),
        _ => Err(understood(&said)),
    }
}

/// How many seconds yt-dlp takes to begin here: to say which it is, and no
/// more. None where it does not.
pub fn opens_in(kit: &Kit, cancel: &AtomicBool) -> Option<f64> {
    let begun = Instant::now();
    runs(&kit.finder, cancel).then(|| begun.elapsed().as_secs_f64())
}

/// Whether the program at `finder` says which it is.
fn runs(finder: &Path, cancel: &AtomicBool) -> bool {
    /// The first time what guards a machine looks through all of it.
    const LONG: Duration = Duration::from_secs(60);
    let mut program = command(finder);
    if let Some(folder) = finder.parent() {
        program.current_dir(folder);
    }
    program
        .args(["--ignore-config", "--version"])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // One that was only just written may be held a moment longer.
    let child = (0..5).find_map(|nth| {
        std::thread::sleep(Duration::from_millis(nth * 100));
        program.spawn().ok()
    });
    let Some(mut child) = child else {
        return false;
    };
    let begun = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if begun.elapsed() < LONG && !cancel.load(Ordering::Relaxed) => {
                std::thread::sleep(Duration::from_millis(20));
            }
            _ => {
                stop(&mut child);
                return false;
            }
        }
    }
}

/// What yt-dlp's complaint comes to.
fn understood(said: &str) -> Trouble {
    let line = (said.lines().rev())
        .find(|line| line.starts_with("ERROR"))
        .unwrap_or_else(|| said.lines().last().unwrap_or("yt-dlp said nothing"));
    let has = |words: &[&str]| words.iter().any(|word| said.contains(word));
    log::warn!("footage: yt-dlp: {line}");
    // Without its mark in "you're": Windows has it written another way, and
    // for as long as it was looked for this was never understood there.
    if said.to_lowercase().contains("not a bot") {
        Trouble::Verify
    } else if has(&["HTTP Error 429", "Too Many Requests"]) {
        Trouble::Busy
    } else if has(&[
        "Private video",
        "Video unavailable",
        "This video is not available",
        "This video has been removed",
        "confirm your age",
        "members-only",
        "This live event",
        "Premieres in",
    ]) {
        Trouble::Unavailable
    } else if has(&[
        "getaddrinfo",
        "timed out",
        "Connection refused",
        "URLError",
        "Failed to resolve",
    ]) {
        Trouble::Offline(line.to_owned())
    } else {
        Trouble::Other(
            line.trim_start_matches("ERROR: ")
                .chars()
                .take(200)
                .collect(),
        )
    }
}

// ── finding ──────────────────────────────────────────────────────────────────

/// The id of the video `text` is the address of.
pub fn id_in(text: &str) -> Option<String> {
    let text = text.trim();
    let rest = ["youtu.be/", "/shorts/", "/live/", "/embed/", "?v=", "&v="]
        .iter()
        .find_map(|mark| text.split_once(mark).map(|(_, rest)| rest))
        .filter(|_| text.contains("youtu"))?;
    let id: String = (rest.chars())
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .collect();
    (id.len() == 11).then_some(id)
}

/// YouTube's own word for a search's filters: a small protocol buffer, in
/// base64, in the address.
fn filters(search: &Search) -> String {
    let mut inside: Vec<u8> = Vec::new();
    let age = match search.age {
        Age::Any => 0,
        Age::Week => 3,
        Age::Month => 4,
        Age::Year => 5,
    };
    if age > 0 {
        inside.extend([0x08, age]);
    }
    match search.form {
        Form::Any => {}
        Form::Long => inside.extend([0x10, 1]),
        Form::Shorts => inside.extend([0x10, 9]),
    }
    if search.hd {
        inside.extend([0x20, 1]);
    }
    if search.commons {
        inside.extend([0x30, 1]);
    }
    let mut whole = Vec::new();
    if search.order == Order::Views {
        whole.extend([0x08, 3]);
    }
    if !inside.is_empty() {
        whole.extend([0x12, inside.len() as u8]);
        whole.extend(inside);
    }
    base64(&whole)
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for three in bytes.chunks(3) {
        let word = (0..3).fold(0_u32, |word, at| {
            word << 8 | u32::from(three.get(at).copied().unwrap_or(0))
        });
        for at in 0..4 {
            if at <= three.len() {
                out.push(LETTERS[(word >> (18 - 6 * at) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The channel `text` names, as it is kept: `@handle`, or the part of an
/// address that says which. None for what is no channel.
pub fn channel_in(text: &str) -> Option<String> {
    let text = text.trim();
    let text = match text.split_once("youtube.com/") {
        Some((_, path)) => {
            let mut parts = path.split(['/', '?', '#']).filter(|part| !part.is_empty());
            let first = parts.next()?;
            if matches!(first, "channel" | "c" | "user") {
                format!("{first}/{}", parts.next()?)
            } else {
                first.strip_prefix('@')?.to_owned()
            }
        }
        None if text.contains("youtu.be") || text.contains("://") => return None,
        None => text.trim_start_matches('@').to_owned(),
    };
    let text = unescaped(&text);
    let fits = |part: &str| {
        !part.is_empty()
            && (part.chars()).all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '·'))
    };
    match text.split_once('/') {
        Some((_, name)) => fits(name).then(|| format!("https://www.youtube.com/{text}")),
        None => fits(&text).then(|| format!("@{text}")),
    }
}

/// `%C3%A0` as the letters it is, in an address copied from a browser.
fn unescaped(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((first, after)) = rest.split_first() {
        let pair = after
            .get(..2)
            .and_then(|pair| std::str::from_utf8(pair).ok());
        let byte = pair.and_then(|pair| u8::from_str_radix(pair, 16).ok());
        match byte.filter(|_| *first == b'%') {
            Some(byte) => {
                bytes.push(byte);
                rest = &after[2..];
            }
            None => {
                bytes.push(*first);
                rest = after;
            }
        }
    }
    String::from_utf8(bytes).unwrap_or_else(|_| text.to_owned())
}

/// Whether a video's name speaks of any of `words`, each a phrase: for
/// putting those that do before those that do not.
pub fn names(title: &str, words: &str, tongue: Tongue) -> bool {
    let title = heard(title);
    let title: Vec<&str> = title.iter().map(String::as_str).collect();
    match Wanted::new(words, tongue) {
        Wanted::Phrases(phrases) => phrases.iter().any(|phrase| share(phrase, &title) > 0),
        Wanted::Words(words) => title.iter().any(|word| words.contains(&stem(word))),
    }
}

/// How much of `words` a video's name has, in thousandths.
pub fn named(title: &str, words: &str, tongue: Tongue) -> usize {
    let title = heard(title);
    let title: Vec<&str> = title.iter().map(String::as_str).collect();
    Wanted::new(words, tongue).found(&title)
}

/// The address a search is made at.
fn address(search: &Search) -> String {
    let words = encoded(search.words.trim());
    let channel = search.channel.trim().trim_end_matches('/');
    if !channel.is_empty() {
        let base = if channel.contains("youtube.com/") {
            let base = channel.split(['?', '#']).next().unwrap_or(channel);
            (["/videos", "/shorts", "/featured", "/streams"].iter())
                .find_map(|tab| base.strip_suffix(tab))
                .unwrap_or(base)
                .to_owned()
        } else {
            format!(
                "https://www.youtube.com/@{}",
                channel.trim_start_matches('@')
            )
        };
        // Without words, the channel's own list, newest first.
        return if words.is_empty() {
            let tab = if search.form == Form::Shorts {
                "shorts"
            } else {
                "videos"
            };
            format!("{base}/{tab}")
        } else {
            format!("{base}/search?query={words}")
        };
    }
    let filters = filters(search);
    let filters = if filters.is_empty() {
        String::new()
    } else {
        format!("&sp={}", encoded(&filters))
    };
    format!("https://www.youtube.com/results?search_query={words}{filters}")
}

/// The videos `search` finds, or the one it is the address of.
pub fn search(kit: &Kit, search: &Search, cancel: &AtomicBool) -> Result<Vec<Video>, Trouble> {
    if let Some(id) = id_in(&search.words) {
        return Ok(vec![Video {
            id,
            title: search.words.trim().to_owned(),
            short: search.words.contains("/shorts/"),
            ..Video::default()
        }]);
    }
    let count = search.count.clamp(1, 100);
    let args = [
        "--flat-playlist".to_owned(),
        "-J".to_owned(),
        "--playlist-items".to_owned(),
        // Some of what comes is no video, and is dropped.
        format!("1:{}", count + 6),
        address(search),
    ];
    let asked = crate::clock::span(crate::clock::Kind::Search);
    let answer = ask(kit, &args, cancel);
    asked.over(answer.is_ok());
    let answer = answer?;
    let mut videos = found(&answer);
    if !search.channel.trim().is_empty() {
        // A channel's own search takes no filters.
        videos.retain(|video| match search.form {
            Form::Any => true,
            Form::Long => !video.short,
            Form::Shorts => video.short,
        });
    }
    for video in &mut videos {
        video.chosen = !search.channel.trim().is_empty();
        video.commons = search.commons && !video.chosen;
    }
    videos.truncate(count);
    Ok(videos)
}

fn word(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_owned()
}

/// The videos in a list yt-dlp wrote: no playlists, no channels, and
/// nothing live, which has no length to cut from.
fn found(answer: &Value) -> Vec<Video> {
    (answer["entries"].as_array().into_iter().flatten())
        .filter(|entry| entry["ie_key"] == "Youtube" || entry["_type"] == "video")
        .filter(|entry| {
            !matches!(
                entry["live_status"].as_str(),
                Some("is_live" | "is_upcoming")
            )
        })
        .filter_map(|entry| {
            let short = word(entry, "url").contains("/shorts/");
            let duration = entry["duration"].as_f64().unwrap_or(0.0);
            // A short in a list may come without its length.
            (duration > 0.0 || short).then_some(())?;
            Some(Video {
                id: entry["id"].as_str()?.to_owned(),
                title: word(entry, "title"),
                channel: entry["channel"]
                    .as_str()
                    .or(entry["uploader"].as_str())
                    .or(answer["channel"].as_str())
                    .unwrap_or_default()
                    .to_owned(),
                duration,
                views: entry["view_count"].as_f64().unwrap_or(0.0) as u64,
                short,
                handle: word(entry, "uploader_id"),
                channel_id: (entry["channel_id"].as_str())
                    .or(answer["channel_id"].as_str())
                    .unwrap_or_default()
                    .to_owned(),
                commons: false,
                chosen: false,
                crop: None,
                soft: None,
                slow: false,
                still: None,
            })
        })
        .collect()
}

/// Everything there is to know of one video, short of its picture.
pub fn inspect(kit: &Kit, id: &str, cancel: &AtomicBool) -> Result<Details, Trouble> {
    let args = [
        "-J".to_owned(),
        "--no-playlist".to_owned(),
        format!("https://www.youtube.com/watch?v={id}"),
    ];
    let asked = crate::clock::span(crate::clock::Kind::Page);
    let answer = ask(kit, &args, cancel);
    asked.over(answer.is_ok());
    let details = details(&answer?);
    if details.streams.is_empty() {
        return Err(Trouble::Unavailable);
    }
    Ok(details)
}

fn details(answer: &Value) -> Details {
    let formats = answer["formats"].as_array().map_or(&[][..], Vec::as_slice);
    let duration = answer["duration"].as_f64().unwrap_or(0.0);
    let short = word(answer, "original_url").contains("/shorts/")
        || word(answer, "webpage_url").contains("/shorts/")
        || answer["media_type"] == "short";
    Details {
        video: Video {
            id: word(answer, "id"),
            title: word(answer, "title"),
            channel: answer["channel"]
                .as_str()
                .or(answer["uploader"].as_str())
                .unwrap_or_default()
                .to_owned(),
            duration,
            views: answer["view_count"].as_f64().unwrap_or(0.0) as u64,
            short,
            handle: word(answer, "uploader_id"),
            channel_id: word(answer, "channel_id"),
            commons: false,
            chosen: false,
            crop: None,
            soft: None,
            slow: false,
            still: None,
        },
        heat: (answer["heatmap"].as_array().into_iter().flatten())
            .filter_map(|part| {
                Some(Heat {
                    start: part["start_time"].as_f64()?,
                    end: part["end_time"].as_f64()?,
                    value: part["value"].as_f64()?.clamp(0.0, 1.0),
                })
            })
            .collect(),
        license: word(answer, "license"),
        about: word(answer, "description").chars().take(800).collect(),
        day: day(&word(answer, "upload_date")),
        board: formats
            .iter()
            .filter_map(board)
            .max_by_key(|board| board.width),
        captions: captions(answer),
        streams: formats.iter().filter_map(stream).collect(),
        asked: Some(Instant::now()),
    }
}

/// `20261104` as `2026-11-04`.
fn day(text: &str) -> String {
    if text.len() == 8 && text.bytes().all(|c| c.is_ascii_digit()) {
        format!("{}-{}-{}", &text[..4], &text[4..6], &text[6..])
    } else {
        String::new()
    }
}

/// The files of what is said, as `json3`, in the two languages words are
/// looked for in: written by hand, then heard in the video's own language,
/// then what YouTube translates from that.
fn captions(answer: &Value) -> Vec<Caption> {
    let mut found: Vec<(usize, Caption)> = Vec::new();
    for (nth, list) in ["subtitles", "automatic_captions"].iter().enumerate() {
        for (language, files) in answer[*list].as_object().into_iter().flatten() {
            let tongue = match language.split('-').next() {
                Some("vi") => Tongue::Vietnamese,
                Some("en") => Tongue::English,
                _ => continue,
            };
            let file = (files.as_array().into_iter().flatten())
                .find(|file| file["ext"] == "json3")
                .and_then(|file| file["url"].as_str());
            if let Some(url) = file {
                let made = nth * 2 + usize::from(nth == 1 && !language.ends_with("-orig"));
                let url = url.to_owned();
                found.push((made, Caption { tongue, url }));
            }
        }
    }
    found.sort_by(|a, b| (a.0, &a.1.url).cmp(&(b.0, &b.1.url)));
    found.into_iter().map(|(_, caption)| caption).collect()
}

/// What is said in a video, in one language, and when.
#[derive(Clone, Debug)]
pub struct Transcript {
    pub tongue: Tongue,
    lines: Vec<(f64, Vec<String>)>,
}

impl Transcript {
    /// One out of what a captions file holds, for a test of what is done
    /// with it.
    #[doc(hidden)]
    pub fn sample(answer: &Value, tongue: Tongue) -> Option<Transcript> {
        Transcript::read(answer, tongue)
    }

    fn read(answer: &Value, tongue: Tongue) -> Option<Transcript> {
        let lines: Vec<(f64, Vec<String>)> = (answer["events"].as_array()?.iter())
            .filter_map(|event| {
                let text: String = (event["segs"].as_array()?.iter())
                    .filter_map(|part| part["utf8"].as_str())
                    .collect();
                let line = heard(&text);
                // An automatic caption has a bare line's end between its lines.
                (!line.is_empty()).then_some(())?;
                Some((event["tStartMs"].as_f64()? / 1000.0, line))
            })
            .collect();
        (!lines.is_empty()).then_some(Transcript { tongue, lines })
    }

    /// What is being said at `at`: the few words before it and after it.
    pub fn around(&self, at: f64) -> String {
        const WORDS: usize = 18;
        let words: Vec<&str> = (self.lines.iter())
            .filter(|(start, _)| (at - 4.0..at + 6.0).contains(start))
            .flat_map(|(_, words)| words.iter().map(String::as_str))
            .take(WORDS)
            .collect();
        words.join(" ")
    }

    /// All that is said, `step` seconds or so to a line, each with when it
    /// begins.
    pub fn told(&self, step: f64) -> Vec<(f64, String)> {
        let mut found: Vec<(f64, String)> = Vec::new();
        for (at, words) in &self.lines {
            match found.last_mut().filter(|(from, _)| at - *from < step) {
                Some((_, said)) => {
                    said.push(' ');
                    said.push_str(&words.join(" "));
                }
                None => found.push((*at, words.join(" "))),
            }
        }
        found
    }

    /// Which of `names`, a comma between two, is spoken within `near`
    /// seconds of `at`.
    pub fn speaks(&self, names: &str, at: f64, near: f64) -> Option<String> {
        let said: Vec<&str> = (self.lines.iter())
            .filter(|(start, _)| (start - at).abs() <= near)
            .flat_map(|(_, words)| words.iter().map(String::as_str))
            .collect();
        name_in(names, &said)
    }

    /// Where any of `names` is spoken, each time.
    pub fn times(&self, names: &str) -> Vec<f64> {
        (0..self.lines.len())
            .filter(|nth| {
                let few = &self.lines[*nth..(nth + 2).min(self.lines.len())];
                let said: Vec<&str> = (few.iter())
                    .flat_map(|(_, words)| words.iter().map(String::as_str))
                    .collect();
                name_in(names, &said).is_some()
            })
            .map(|nth| self.lines[nth].0)
            .collect()
    }

    /// Where `words` are spoken of most, and how well, `1000` for all of
    /// them. `text`, the narration they are for, settles between two such
    /// places, and finds one alone when much of it is said there. Nothing
    /// of `seconds` from there is in `taken`. `None` where not enough is
    /// said to go by.
    pub fn moment(
        &self,
        words: &str,
        text: &str,
        seconds: f64,
        taken: &[(f64, f64)],
    ) -> Option<(f64, usize)> {
        let wanted = Wanted::new(words, self.tongue);
        let narrated = heard(text);
        let pairs: std::collections::BTreeSet<(&str, &str)> = (narrated.windows(2))
            .filter(|_| self.tongue == Tongue::Vietnamese && crate::script::vietnamese(text))
            .map(|pair| (pair[0].as_str(), pair[1].as_str()))
            .filter(|(a, b)| !crate::script::loose(a) && !crate::script::loose(b))
            .collect();
        let score = |nth: usize| {
            let start = self.lines[nth].0;
            if (taken.iter()).any(|(from, to)| start < *to && start + seconds > *from) {
                return 0;
            }
            let said: Vec<&str> = (self.lines[nth..].iter())
                .take_while(|(at, _)| at - start < STRETCH)
                .flat_map(|(_, words)| words.iter().map(String::as_str))
                .collect();
            let base = wanted.found(&said);
            let there: std::collections::BTreeSet<(&str, &str)> = (said.windows(2))
                .map(|pair| (pair[0], pair[1]))
                .filter(|pair| pairs.contains(pair))
                .collect();
            if base == 0 && there.len() < 3 {
                return 0;
            }
            base + there.len() * 500 / pairs.len().max(1)
        };
        let scores: Vec<usize> = (0..self.lines.len()).map(score).collect();
        let best = *scores.iter().max().filter(|best| **best > 0)?;
        // The first of the best, and in it the last line that still has it
        // all: where they are said, not some seconds before.
        let first = scores.iter().position(|score| *score == best)?;
        let long = (scores[first..].iter())
            .take_while(|score| **score == best)
            .count();
        let within = (first..first + long)
            .take_while(|nth| self.lines[*nth].0 - self.lines[first].0 < STRETCH)
            .last()?;
        Some((self.lines[within].0, best))
    }
}

/// The first of `names`, a comma between two, that `text` speaks of.
pub fn speaks_of(names: &str, text: &str) -> Option<String> {
    let said = heard(text);
    let said: Vec<&str> = said.iter().map(String::as_str).collect();
    name_in(names, &said)
}

/// A word in its bare letters: what is heard of a name loses its tones
/// first.
fn bare(word: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    word.nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .map(|c| if c == 'đ' { 'd' } else { c })
        .collect()
}

/// How many letters are to be changed to make one of the other.
fn apart(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, one) in a.chars().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, other) in b.iter().enumerate() {
            let least = (corner + usize::from(one != *other))
                .min(row[j] + 1)
                .min(row[j + 1] + 1);
            corner = row[j + 1];
            row[j + 1] = least;
        }
    }
    row[b.len()]
}

/// The first of `names` that is in `said`. A Vietnamese name is several
/// short words, which are to be there one after another, the last two at
/// least: "Phan Văn Giang" is "đại tướng Văn Giang" too. A foreign one has
/// a long word that is enough alone, near as it may have been heard.
fn name_in(names: &str, said: &[&str]) -> Option<String> {
    let said: Vec<String> = said.iter().map(|word| bare(word)).collect();
    let like = |wanted: &str, there: &str| {
        let slack = match wanted.chars().count() {
            0..=4 => 0,
            5..=6 => 1,
            _ => 2,
        };
        wanted == there || slack > 0 && apart(wanted, there) <= slack
    };
    names
        .split([',', ';'])
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .find(|name| {
            let words: Vec<String> = heard(name).iter().map(|word| bare(word)).collect();
            let run = |words: &[String]| {
                said.windows(words.len()).any(|part| {
                    part.iter()
                        .zip(words)
                        .all(|(there, word)| like(word, there))
                })
            };
            if words.is_empty() {
                return false;
            }
            // A word of six letters is no Vietnamese syllable worth missing
            // for another.
            let long = (words.iter())
                .filter(|word| word.chars().count() >= 6 && !vietnamese_syllable(word))
                .any(|word| run(std::slice::from_ref(word)));
            long || run(&words[words
                .len()
                .saturating_sub(if words.len() > 3 { 3 } else { 2 })..])
        })
        .map(str::to_owned)
}

/// Whether bare `word` could be one Vietnamese syllable, "truong" or
/// "nghieng": one run of vowels, and an end such a word has.
fn vietnamese_syllable(word: &str) -> bool {
    let vowel = |c: char| "aeiouy".contains(c);
    let from = word.find(vowel).unwrap_or(word.len());
    let rest = &word[from..];
    let to = rest.find(|c| !vowel(c)).unwrap_or(rest.len());
    ["", "c", "ch", "m", "n", "ng", "nh", "p", "t"].contains(&&rest[to..])
}

/// What is said in a video in each of `tongues`, those that have it.
pub fn transcripts(details: &Details, tongues: &[Tongue]) -> Vec<Transcript> {
    (tongues.iter())
        .filter_map(|tongue| {
            (details.captions.iter())
                .filter(|caption| caption.tongue == *tongue)
                .take(2)
                .find_map(|caption| {
                    let bytes = crate::stock::get(&caption.url, None, 8 << 20).ok()?;
                    Transcript::read(&serde_json::from_slice(&bytes).ok()?, *tongue)
                })
        })
        .collect()
}

/// The moment of a video where words are spoken of most, by what is said
/// in it. Each of `wanted` is held against the captions of its own language
/// alone, the first of them first. `None` for a video with nothing written,
/// or that does not say enough of them.
pub fn said(details: &Details, wanted: &[(Tongue, String)]) -> Option<f64> {
    wanted.iter().find_map(|(tongue, words)| {
        let said = transcripts(details, &[*tongue]);
        said.first()?.moment(words, "", 0.0, &[]).map(|(at, _)| at)
    })
}

/// How long a stretch is read together.
const STRETCH: f64 = 12.0;

/// `text` in words, small, each letter written one way.
pub(crate) fn heard(text: &str) -> Vec<String> {
    use unicode_normalization::UnicodeNormalization;
    let text: String = text.to_lowercase().nfc().collect();
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(toned)
        .collect()
}

/// The two ways of placing a tone, `hoà` and `hòa`, brought to one.
fn toned(word: &str) -> String {
    const PAIRS: [(&str, &str); 15] = [
        ("oà", "òa"),
        ("oá", "óa"),
        ("oả", "ỏa"),
        ("oã", "õa"),
        ("oạ", "ọa"),
        ("oè", "òe"),
        ("oé", "óe"),
        ("oẻ", "ỏe"),
        ("oẽ", "õe"),
        ("oẹ", "ọe"),
        ("uỳ", "ùy"),
        ("uý", "úy"),
        ("uỷ", "ủy"),
        ("uỹ", "ũy"),
        ("uỵ", "ụy"),
    ];
    (PAIRS.iter())
        // After a q the u is the consonant's: "quý" has one spelling.
        .filter(|_| !word.starts_with('q'))
        .find_map(|(old, new)| Some(format!("{}{new}", word.strip_suffix(old)?)))
        .unwrap_or_else(|| word.to_owned())
}

/// What is looked for in what is said.
enum Wanted {
    /// English: words, each on its own, less their plurals.
    Words(std::collections::BTreeSet<String>),
    /// Vietnamese: phrases of syllables, which say nothing one by one -
    /// "tàu sân bay" is no "bay".
    Phrases(Vec<Vec<String>>),
}

fn stem(word: &str) -> String {
    let short = word.strip_suffix('s').filter(|short| short.len() > 2);
    short.unwrap_or(word).to_owned()
}

impl Wanted {
    fn new(words: &str, tongue: Tongue) -> Wanted {
        match tongue {
            Tongue::English => Wanted::Words(
                (heard(words).iter())
                    .filter(|word| word.chars().count() > 2)
                    .map(|word| stem(word))
                    .collect(),
            ),
            Tongue::Vietnamese => Wanted::Phrases(
                (words.split([',', ';', '|']))
                    .map(heard)
                    .filter(|phrase| !phrase.is_empty())
                    .collect(),
            ),
        }
    }

    /// How much of it is in `said`, in thousandths; nought where that is
    /// not enough to go by.
    fn found(&self, said: &[&str]) -> usize {
        match self {
            Wanted::Words(wanted) => {
                let held = (wanted.iter())
                    .filter(|word| said.iter().any(|said| stem(said) == **word))
                    .count();
                // Half of them at least, and two where there are two.
                let least = wanted.len().div_ceil(2).max(wanted.len().min(2)).max(1);
                if held < least {
                    0
                } else {
                    held * 1000 / wanted.len()
                }
            }
            Wanted::Phrases(wanted) => {
                let shares = wanted.iter().map(|phrase| share(phrase, said));
                shares.sum::<usize>() / wanted.len().max(1)
            }
        }
    }
}

/// How much of `phrase` is said, in thousandths: all of a short one or
/// nothing; of a longer one the runs of two syllables and more that are
/// there, when they come to more than half.
fn share(phrase: &[String], said: &[&str]) -> usize {
    let run = |part: &[String]| {
        said.windows(part.len())
            .any(|window| window.iter().zip(part).all(|(a, b)| *a == b))
    };
    if run(phrase) {
        return 1000;
    }
    if phrase.len() <= 3 {
        return 0;
    }
    let (mut at, mut held) = (0, 0);
    while at < phrase.len() {
        let long = (2..=phrase.len() - at)
            .rev()
            .find(|long| run(&phrase[at..at + long]));
        held += long.unwrap_or(0);
        at += long.unwrap_or(1);
    }
    if held * 2 > phrase.len() {
        held * 1000 / phrase.len()
    } else {
        0
    }
}

/// The sheets, of a format that is them.
fn board(format: &Value) -> Option<Board> {
    let count = |key: &str| Some(format[key].as_f64()? as u32).filter(|count| *count > 0);
    let (rows, columns) = (count("rows")?, count("columns")?);
    let fragments = format["fragments"].as_array()?;
    let first = fragments.first()?["duration"].as_f64()?;
    // A whole sheet is as long as its pictures; a video of one sheet that
    // is not full says how far apart they are.
    let step = match format["fps"].as_f64() {
        Some(fps) if fps > 0.0 => 1.0 / fps,
        _ => first / f64::from(rows * columns),
    };
    (step > 0.0).then_some(())?;
    Some(Board {
        sheets: (fragments.iter())
            .filter_map(|part| Some(part["url"].as_str()?.to_owned()))
            .collect(),
        rows,
        columns,
        width: count("width")?,
        height: count("height")?,
        step,
    })
}

fn stream(format: &Value) -> Option<Stream> {
    let protocol = format["protocol"].as_str().unwrap_or_default();
    if !(protocol.starts_with("http") || protocol.starts_with("m3u8")) {
        return None;
    }
    let codec = |key: &str| {
        let codec = format[key].as_str().unwrap_or("none");
        (codec != "none").then(|| codec.to_owned())
    };
    let (picture, sound) = (codec("vcodec"), codec("acodec"));
    if picture.is_none() && sound.is_none() {
        return None;
    }
    // A wide-gamut copy would come out grey on a plain timeline.
    if !matches!(format["dynamic_range"].as_str(), None | Some("SDR")) {
        return None;
    }
    let side = |key: &str| format[key].as_f64().unwrap_or(0.0) as u32;
    Some(Stream {
        url: format["url"].as_str()?.to_owned(),
        headers: (format["http_headers"].as_object().into_iter().flatten())
            .filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())))
            .collect(),
        lines: match &picture {
            Some(_) => side("width").min(side("height")),
            None => 0,
        },
        fps: format["fps"].as_f64().unwrap_or(0.0),
        sound: sound.is_some(),
        avc: picture.is_some_and(|codec| codec.starts_with("avc")),
        rate: (format["tbr"].as_f64())
            .or(format["abr"].as_f64())
            .unwrap_or(0.0),
        native: format["language_preference"].as_i64().unwrap_or(0),
    })
}

impl Details {
    /// One of nothing but a length, for a test of what is done with it.
    #[doc(hidden)]
    pub fn sample(duration: f64) -> Details {
        let answer = serde_json::json!({"id": "sample", "title": "Sample", "duration": duration});
        details(&answer)
    }

    /// The address of the video, at `seconds`.
    pub fn page(&self, seconds: f64) -> String {
        if let Some(still) = &self.video.still {
            return still.page.clone();
        }
        format!(
            "https://www.youtube.com/watch?v={}&t={}s",
            self.video.id,
            seconds.max(0.0) as u64
        )
    }

    /// Whether the files' addresses still answer.
    pub fn fresh(&self) -> bool {
        let answers = |asked: Instant| asked.elapsed() < ANSWERS_FOR;
        self.video.still.is_some() || self.asked.is_some_and(answers)
    }

    /// The files a cut of at most `lines` reads: the picture, and the sound
    /// where it is apart.
    fn chosen(&self, lines: u32) -> Option<(&Stream, Option<&Stream>)> {
        let better = |a: &&Stream, b: &&Stream| {
            // The most lines, then H.264, then the most frames.
            (a.lines, a.avc)
                .cmp(&(b.lines, b.avc))
                .then(a.fps.total_cmp(&b.fps))
                .then(a.rate.total_cmp(&b.rate))
        };
        let pictures = || self.streams.iter().filter(|stream| stream.lines > 0);
        let picture = pictures()
            .filter(|stream| stream.lines <= lines)
            .max_by(better)
            .or_else(|| pictures().min_by_key(|stream| stream.lines))?;
        if picture.sound {
            return Some((picture, None));
        }
        let sound = (self.streams.iter())
            .filter(|stream| stream.lines == 0 && stream.sound)
            .max_by(|a, b| a.native.cmp(&b.native).then(a.rate.total_cmp(&b.rate)));
        Some((picture, sound))
    }

    /// The files to try where those would not be read: H.264 of an ordinary
    /// size, which everything reads.
    fn plainest(&self) -> Option<(&Stream, Option<&Stream>)> {
        let picture = (self.streams.iter())
            .filter(|stream| stream.avc && (1..=1080).contains(&stream.lines))
            .max_by(|a, b| a.lines.cmp(&b.lines).then(a.rate.total_cmp(&b.rate)))?;
        if picture.sound {
            return Some((picture, None));
        }
        let (_, sound) = self.chosen(picture.lines)?;
        Some((picture, sound))
    }
}

/// The parts of a video most played again: at most `count`, each `length`
/// seconds about its peak, the most played first, none over another.
///
/// The opening is passed over while there is anything else: every video's
/// first seconds are played the most, for no better reason than that every
/// viewing starts there.
pub fn peaks(heat: &[Heat], duration: f64, count: usize, length: f64) -> Vec<(f64, f64)> {
    let length = length.min(duration).max(0.5);
    let apart = length.max(duration * 0.03);
    let opening = (duration * 0.02).max(3.0);
    let is_top = |at: usize| {
        let value = heat[at].value;
        (at == 0 || heat[at - 1].value <= value)
            && heat.get(at + 1).is_none_or(|next| next.value <= value)
    };
    let mut tops: Vec<&Heat> = (0..heat.len())
        .filter(|at| is_top(*at))
        .map(|at| &heat[at])
        .collect();
    tops.sort_by(|a, b| {
        b.value
            .total_cmp(&a.value)
            .then(a.start.total_cmp(&b.start))
    });
    let (late, early): (Vec<&Heat>, Vec<&Heat>) =
        (tops.into_iter()).partition(|top| top.start >= opening);
    let mut taken: Vec<(f64, f64)> = Vec::new();
    for top in late.into_iter().chain(early) {
        if taken.len() == count {
            break;
        }
        let start = (top.start + top.end) / 2.0 - length / 2.0;
        let start = start.clamp(0.0, (duration - length).max(0.0));
        if taken.iter().all(|(held, _)| (held - start).abs() >= apart) {
            taken.push((start, start + length));
        }
    }
    taken
}

/// The small picture at `seconds` along a video.
pub fn picture(dirs: &AppDirs, board: &Board, seconds: f64) -> Result<Frame, String> {
    let (sheet, column, row) = board.place(seconds);
    let whole = board.whole(dirs, sheet)?;
    (board.cut(&whole, column, row)).ok_or_else(|| "past the sheet".into())
}

// ── cutting ──────────────────────────────────────────────────────────────────

/// Where the cut from `start` to `end` of `video` is, or will be.
pub fn path_of(dirs: &AppDirs, video: &Video, start: f64, end: f64, lines: u32) -> PathBuf {
    let clock = |seconds: f64| {
        let tenths = (seconds * 10.0).round() as u64;
        let (whole, tenth) = (tenths / 10, tenths % 10);
        format!("{:02}m{:02}.{tenth}", whole / 60, whole % 60)
    };
    folder(dirs).join("youtube").join(format!(
        "{} [{} {}-{} {lines}{}{}{}].mp4",
        file_name(&video.title),
        video.id,
        clock(start),
        clock(end),
        if video.crop.is_some() { "x" } else { "" },
        if video.soft.is_some() { "m" } else { "" },
        if video.slow { "s" } else { "" }
    ))
}

/// The encoders tried, the card's first: each is there or is not by the
/// machine, and one that opened is kept to.
const ENCODERS: [&str; 5] = [
    "h264_nvenc",
    "h264_amf",
    "h264_qsv",
    "h264_mf",
    "libopenh264",
];
static ENCODER: AtomicUsize = AtomicUsize::new(0);
/// How many cuts in a row the one kept to would not make.
static BALKED: AtomicUsize = AtomicUsize::new(0);

/// Whether an encoder is given up for good: it is not on this machine, or it
/// would not cut time after time. Once may be the film, or the card with too
/// much to do at once, and the next would be slow for nothing.
fn given_up(said: &str, balked: usize) -> bool {
    const ABSENT: [&str; 7] = [
        "Unknown encoder",
        "Cannot load",
        "No capable devices",
        "not found",
        "Error creating a MFX session",
        "DLL",
        "driver does not support",
    ];
    balked >= 3 || ABSENT.iter().any(|sign| said.contains(sign))
}

/// What `encoder` is told, for a picture of `lines` at `fps`: a cut is
/// encoded once more when the project is, so it is not saved on.
fn encoding(encoder: &str, lines: u32, fps: f64) -> Vec<String> {
    let size = f64::from(lines.max(240)).powi(2) * 16.0 / 9.0;
    let rate = (size * fps.clamp(24.0, 60.0) * 0.16 / 1000.0)
        .round()
        .max(2000.0);
    let words: Vec<String> = match encoder {
        "h264_nvenc" => ["-preset", "p4", "-rc", "vbr", "-cq", "19", "-b:v", "0"]
            .map(str::to_owned)
            .to_vec(),
        "h264_amf" => [
            "-quality", "balanced", "-rc", "cqp", "-qp_i", "19", "-qp_p", "21",
        ]
        .map(str::to_owned)
        .to_vec(),
        "h264_qsv" => ["-global_quality", "19"].map(str::to_owned).to_vec(),
        _ => vec!["-b:v".into(), format!("{rate}k")],
    };
    words
}

/// How a file is asked for over the network; nothing for one that is here.
fn reached(stream: &Stream) -> Vec<String> {
    if !stream.url.starts_with("http") {
        return Vec::new();
    }
    let mut args: Vec<String> = [
        "-rw_timeout",
        "20000000",
        "-reconnect",
        "1",
        "-reconnect_delay_max",
        "5",
        // A piece at a time over one connection: asked for all that is left
        // of a file, YouTube sends it at the speed it is played, or lets it
        // hang.
        "-request_size",
        "2097152",
        "-multiple_requests",
        "1",
    ]
    .map(str::to_owned)
    .to_vec();
    let headers: String = (stream.headers.iter())
        .map(|(name, value)| format!("{name}: {value}\r\n"))
        .collect();
    if !headers.is_empty() {
        args.extend(["-headers".into(), headers]);
    }
    args
}

/// The arguments of one cut: of a picture and its sound, or of a piece that
/// is here, by its own times.
fn cut_args(
    streams: &[&Stream],
    (start, end): (f64, f64),
    encoder: &str,
    (filter, pace): (&str, f64),
    to: &Path,
) -> Vec<std::ffi::OsString> {
    let mut args: Vec<String> = ["-hide_banner", "-nostdin", "-y", "-loglevel", "error"]
        .map(str::to_owned)
        .to_vec();
    args.extend(["-progress", "pipe:1"].map(str::to_owned));
    for stream in streams {
        args.extend(reached(stream));
        if !stream.url.starts_with("http") {
            args.extend(["-seek_timestamp", "1"].map(str::to_owned));
        }
        // Before the input: what is not asked for is not read.
        args.extend(["-ss".into(), format!("{start:.3}")]);
        args.extend(["-t".into(), format!("{:.3}", end - start)]);
        args.extend(["-i".into(), stream.url.clone()]);
    }
    let picture = streams[0];
    let from = if streams.len() > 1 {
        "1:a:0?"
    } else {
        "0:a:0?"
    };
    args.extend(["-map", "0:v:0", "-map", from, "-c:v", encoder].map(str::to_owned));
    let slowed = if pace == 1.0 {
        String::new()
    } else {
        args.extend(["-af".into(), format!("atempo={pace}")]);
        format!("setpts=PTS/{pace}")
    };
    let filters: Vec<&str> = [filter, &slowed]
        .into_iter()
        .filter(|filter| !filter.is_empty())
        .collect();
    if !filters.is_empty() {
        args.extend(["-vf".into(), filters.join(",")]);
    }
    args.extend(encoding(encoder, picture.lines, picture.fps));
    args.extend(
        [
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-movflags",
            "+faststart",
            "-f",
            "mp4",
        ]
        .map(str::to_owned),
    );
    let mut args: Vec<std::ffi::OsString> = args.into_iter().map(Into::into).collect();
    args.push(to.into());
    args
}

/// Cuts `start` to `end` out of a video, at most `lines` high, to where
/// [`path_of`] says. Only those seconds are fetched. `progress` is how far,
/// `0..=1`.
pub fn cut(
    dirs: &AppDirs,
    details: &Details,
    (start, end): (f64, f64),
    lines: u32,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f32),
) -> Result<PathBuf, Trouble> {
    let to = path_of(dirs, &details.video, start, end, lines);
    if to.is_file() {
        return Ok(to);
    }
    let cutter = cutter().ok_or(Trouble::NoCutter)?;
    let (picture, sound) = details.chosen(lines).ok_or(Trouble::Unavailable)?;
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder).map_err(|error| Trouble::Other(error.to_string()))?;
    }
    let args = |encoder: &str, partial: &Path| {
        let streams: Vec<&Stream> = std::iter::once(picture).chain(sound).collect();
        cut_args(&streams, (start, end), encoder, ("", 1.0), partial)
    };
    encoded_to(&cutter, &to, &args, end - start, cancel, progress)?;
    log::info!("footage: {:.1} s of {} lines", end - start, picture.lines);
    Ok(to)
}

/// Runs `args` with one encoder after another until one takes the picture.
fn encoded_to(
    cutter: &Path,
    to: &Path,
    args: &dyn Fn(&str, &Path) -> Vec<std::ffi::OsString>,
    length: f64,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f32),
) -> Result<(), Trouble> {
    let partial = to.with_extension("part");
    let first = ENCODER.load(Ordering::Relaxed);
    let mut why = String::new();
    let mut keep = first;
    for (at, encoder) in ENCODERS.iter().enumerate().skip(first) {
        let encoding = crate::clock::span(crate::clock::Kind::Encode);
        let ended = run_cutter(
            cutter,
            &args(encoder, &partial),
            (0.0, length),
            cancel,
            progress,
        );
        encoding.over(ended.is_ok());
        match ended {
            Ok(()) => {
                if at == first {
                    BALKED.store(0, Ordering::Relaxed);
                }
                // Several cut at once: whoever got further down stays there.
                ENCODER.fetch_max(keep, Ordering::Relaxed);
                std::fs::rename(&partial, to).map_err(|error| Trouble::Other(error.to_string()))?;
                log::info!("footage: {length:.1} s cut with {encoder}");
                return Ok(());
            }
            Err(None) => {
                let _ = std::fs::remove_file(&partial);
                return Err(Trouble::Cancelled);
            }
            Err(Some(said)) => {
                let _ = std::fs::remove_file(&partial);
                // The network's failure is every encoder's.
                if said == STALLED || network(&said) {
                    return Err(Trouble::Offline(short(&said)));
                }
                log::info!("footage: {encoder} would not cut: {}", short(&said));
                let balked = if at == first {
                    BALKED.fetch_add(1, Ordering::Relaxed) + 1
                } else {
                    0
                };
                if keep == at && given_up(&said, balked) {
                    keep = (at + 1).min(ENCODERS.len() - 1);
                    BALKED.store(0, Ordering::Relaxed);
                }
                why = said;
            }
        }
    }
    Err(Trouble::Other(short(&why)))
}

/// How the camera goes over a photograph: told by its number, so that it is
/// the same each time and not the same for all.
fn over(id: &str) -> (&'static str, &'static str) {
    // `N` is how many frames there are. A little: it is to be calm.
    const IN: &str = "1+0.07*on/N";
    const OUT: &str = "1.07-0.07*on/N";
    const MIDDLE: &str = "iw/2-iw/zoom/2";
    match crate::media::fnv1a(id.as_bytes()) % 4 {
        0 | 1 => (IN, MIDDLE),
        2 => (OUT, MIDDLE),
        _ => ("1.07", "(iw-iw/zoom)*on/N"),
    }
}

/// The filters that make `frames` frames of a photograph `size` large.
///
/// The camera goes by whole points of what it goes over, so that is three
/// times as large as what is seen. Measured: at twice it stutters twice as
/// much, and at four times no less, for two thirds more work.
pub(crate) fn moving(
    id: &str,
    size: (u32, u32),
    crop: Option<Crop>,
    lines: u32,
    frames: u64,
) -> String {
    let (width, height) = (lines * 16 / 9 / 2 * 2, lines);
    let (wide, high) = (width * 3, height * 3);
    let mut filters = String::new();
    if let Some(crop) = crop {
        filters.push_str(&format!(
            "crop=trunc(iw*{0}/2)*2:trunc(ih*{0}/2)*2:iw*{1}:ih*{2},",
            crop.part, crop.x, crop.y
        ));
    }
    let cover = |width: u32, height: u32| {
        // What is cut off is more of the bottom: heads are at the top.
        format!(
            "scale={width}:{height}:force_original_aspect_ratio=increase:flags=lanczos,\
             crop={width}:{height}:(iw-ow)/2:(ih-oh)*0.18"
        )
    };
    if f64::from(size.0) >= f64::from(size.1) * 1.25 {
        filters.push_str(&cover(wide, high));
    } else {
        // Whole, on itself out of focus.
        filters.push_str(&format!(
            "split[a][b];[a]{},gblur=sigma=14,lutyuv=y=val*0.65,scale={wide}:{high}[c];\
             [b]scale=-2:{high}:flags=lanczos[d];[c][d]overlay=(W-w)/2:0",
            cover(480, 270)
        ));
    }
    let (zoom, across) = over(id);
    let told = |what: &str| what.replace('N', &frames.to_string());
    format!(
        "{filters},format=yuv444p,zoompan=z='{}':x='{}':y='(ih-ih/zoom)*0.3':d={frames}:s={width}x{height}:fps=30",
        told(zoom),
        told(across)
    )
}

/// A scene of a photograph: fetched, and the camera taken over it.
#[allow(clippy::too_many_arguments)]
fn shown_moving(
    dirs: &AppDirs,
    video: &Video,
    still: &Still,
    length: f64,
    lines: u32,
    to: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f32),
) -> Result<(), Trouble> {
    let cutter = cutter().ok_or(Trouble::NoCutter)?;
    if let Some(card) = &still.card {
        return drawn(
            dirs,
            (&cutter, card, still),
            length,
            lines,
            to,
            cancel,
            progress,
        );
    }
    let photo = crate::stock::kept(dirs, &still.url).map_err(Trouble::Other)?;
    let size = crate::stock::size_of(&photo).ok_or(Trouble::Unavailable)?;
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder).map_err(|error| Trouble::Other(error.to_string()))?;
    }
    let frames = (length * 30.0).round().max(1.0) as u64;
    let filter = moving(&video.id, size, video.crop, lines, frames);
    let args = |encoder: &str, partial: &Path| {
        let mut args: Vec<std::ffi::OsString> =
            ["-hide_banner", "-nostdin", "-y", "-loglevel", "error"]
                .map(Into::into)
                .to_vec();
        args.extend(["-progress", "pipe:1", "-i"].map(Into::into));
        args.push(photo.clone().into());
        args.extend(["-vf", &filter, "-frames:v", &frames.to_string()].map(Into::into));
        args.extend(["-c:v", encoder].map(Into::into));
        args.extend(encoding(encoder, lines, 30.0).into_iter().map(Into::into));
        args.extend(
            [
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
                "-f",
                "mp4",
            ]
            .map(Into::into),
        );
        args.push(partial.into());
        args
    };
    encoded_to(&cutter, to, &args, length, cancel, progress)?;
    log::info!(
        "footage: {} is a photograph, {}x{}",
        video.id,
        size.0,
        size.1
    );
    Ok(())
}

/// A scene drawn here.
fn drawn(
    dirs: &AppDirs,
    (cutter, card, still): (&Path, &crate::drawn::Card, &Still),
    length: f64,
    lines: u32,
    to: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f32),
) -> Result<(), Trouble> {
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder).map_err(|error| Trouble::Other(error.to_string()))?;
    }
    let frames = (length * f64::from(crate::drawn::RATE)).round().max(1.0);
    // Without its photograph it is as true.
    let photos: Vec<PathBuf> = std::iter::once(&still.url)
        .chain(&still.more)
        .filter(|url| !url.is_empty())
        .filter_map(|url| {
            crate::stock::kept(dirs, url)
                .map_err(|why| log::info!("footage: no photograph under the words: {why}"))
                .ok()
        })
        .collect();
    // A frame more is drawn than is taken.
    let film =
        crate::drawn::film(dirs, card, &photos, length + 0.1, lines, cancel).map_err(|why| {
            if cancel.load(Ordering::Relaxed) {
                Trouble::Cancelled
            } else {
                Trouble::Other(why)
            }
        })?;
    let args = |encoder: &str, partial: &Path| {
        let mut args: Vec<std::ffi::OsString> =
            ["-hide_banner", "-nostdin", "-y", "-loglevel", "error"]
                .map(Into::into)
                .to_vec();
        args.extend(["-progress", "pipe:1"].map(Into::into));
        args.extend(film.inputs.iter().cloned());
        args.extend(["-filter_complex", &film.filter, "-map", "[out]"].map(Into::into));
        args.extend(["-frames:v", &frames.to_string(), "-c:v", encoder].map(Into::into));
        let rate = f64::from(crate::drawn::RATE);
        args.extend(encoding(encoder, lines, rate).into_iter().map(Into::into));
        args.extend(["-movflags", "+faststart", "-f", "mp4"].map(Into::into));
        args.push(partial.into());
        args
    };
    encoded_to(cutter, to, &args, length, cancel, progress)?;
    log::info!("footage: drawn here, {length:.1} s of {card:?}");
    Ok(())
}

/// The filters that put a band along one side of a picture out of focus, and
/// a little darker, for no letter in it to be read; none for a corner.
fn softened((edge, much): (Edge, f32)) -> Option<String> {
    let much = f64::from(much.clamp(0.02, 0.4));
    let (part, at) = match edge {
        Edge::Top => (format!("iw:trunc(ih*{much:.3}/2)*2:0:0"), "0:0".to_owned()),
        Edge::Bottom => (
            format!("iw:trunc(ih*{much:.3}/2)*2:0:ih-oh"),
            "0:H-h".to_owned(),
        ),
        Edge::Left => (format!("trunc(iw*{much:.3}/2)*2:ih:0:0"), "0:0".to_owned()),
        Edge::Right => (
            format!("trunc(iw*{much:.3}/2)*2:ih:iw-ow:0"),
            "W-w:0".to_owned(),
        ),
        _ => return None,
    };
    Some(format!(
        "split[whole][side];[side]crop={part},gblur=sigma=26:steps=3,lutyuv=y=val*0.86[soft];[whole][soft]overlay={at}"
    ))
}

/// How much is fetched on either side of a scene, to move it in.
const ROOM: f64 = 4.0;

/// [`cut`] for a scene chosen by one picture of it, `start`: the scene is
/// moved to lie within the shot that picture is of, it is without its sound,
/// which nobody asked for, and the video's crop is
/// left out of it. What is fetched is fetched as it is, a little more than
/// is wanted, and worked on here.
pub fn cut_within(
    dirs: &AppDirs,
    details: &Details,
    (start, end): (f64, f64),
    lines: u32,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f32),
) -> Result<PathBuf, Trouble> {
    let to = path_of(dirs, &details.video, start, end, lines);
    if to.is_file() {
        return Ok(to);
    }
    if let Some(still) = &details.video.still {
        let (video, length) = (&details.video, end - start);
        shown_moving(dirs, video, still, length, lines, &to, cancel, progress)?;
        return Ok(to);
    }
    let cutter = cutter().ok_or(Trouble::NoCutter)?;
    let crop = details.video.crop;
    let pace = if details.video.slow { SLOW } else { 1.0 };
    // What is enlarged is had larger where there is more.
    let most = crop.map_or(lines, |crop| (lines as f32 / crop.part * 1.1) as u32);
    let best = details.chosen(most).ok_or(Trouble::Unavailable)?;
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder).map_err(|error| Trouble::Other(error.to_string()))?;
    }
    /// The fetched piece gone however this ends.
    struct Piece(PathBuf);
    impl Drop for Piece {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let piece = Piece(to.with_extension("mkv.part"));
    // How long it is shown, and how much of the video that is.
    let shown = end - start;
    let length = shown * pace;
    let from = (start - ROOM).max(0.0);
    let until = start + length + ROOM;
    // Told as moments of the video, not of the piece.
    let span = (from, until - from);
    let mut fetched = None;
    let mut tried = vec![best];
    if let Some(plain) = details.plainest()
        && plain.0.url != best.0.url
    {
        tried.push(plain);
    }
    // It was not once: it will not be another time either.
    static ODD: std::sync::Mutex<std::collections::BTreeSet<String>> =
        std::sync::Mutex::new(std::collections::BTreeSet::new());
    let odd = || {
        ODD.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    };
    let is_odd = odd().contains(&details.video.id);
    for (nth, (picture, _)) in tried.iter().enumerate() {
        if is_odd {
            break;
        }
        let args = fetch_args(picture, (from, until), &piece.0);
        let fetching = crate::clock::span(crate::clock::Kind::Fetch);
        let ended = run_cutter(&cutter, &args, span, cancel, &mut |done| {
            progress(done * 0.8)
        });
        fetching.over(ended.is_ok());
        match ended {
            Ok(()) => {
                fetched = Some(*picture);
                break;
            }
            Err(None) => return Err(Trouble::Cancelled),
            // One size may be out of reach and another not.
            Err(Some(said)) if (said == STALLED || network(&said)) && nth + 1 == tried.len() => {
                return Err(Trouble::Offline(short(&said)));
            }
            // Not every kind of file can be kept as it is.
            Err(Some(said)) => {
                log::warn!(
                    "footage: {} would not be fetched as it is, {}: {}",
                    details.video.id,
                    picture.kind(),
                    all_of(&said)
                );
                if nth + 1 == tried.len() && said.contains("unknown timestamp") {
                    odd().insert(details.video.id.clone());
                }
            }
        }
    }
    let high = |picture: &Stream| match crop {
        // Enlarged to what was asked for, and never past it for nothing.
        Some(_) => lines.min(picture.lines.max(720)),
        None => picture.lines.min(lines),
    };
    let filter = |picture: &Stream| {
        let framed = crop.map_or(String::new(), |crop| {
            // In steps that keep the shape of it: a hair narrower than the
            // frame, it has a black line down its side.
            format!(
                "crop=trunc(iw*{0}/32)*32:trunc(ow*ih/iw/2)*2:iw*{1}:ih*{2},scale=-2:{3}:flags=lanczos",
                crop.part,
                crop.x,
                crop.y,
                high(picture)
            )
        });
        match details.video.soft.and_then(softened) {
            Some(soft) if framed.is_empty() => soft,
            Some(soft) => format!("{framed},{soft}"),
            None => framed,
        }
    };
    let (picture, at) = match fetched {
        Some(picture) => {
            let looking = crate::clock::span(crate::clock::Kind::Changes);
            let cuts = changes(&cutter, &piece.0, cancel);
            looking.over(true);
            let at = settled(
                start,
                length,
                &cuts,
                (from, until.min(details.video.duration)),
            );
            let local = Stream {
                url: piece.0.to_string_lossy().into_owned(),
                headers: Vec::new(),
                ..picture.clone()
            };
            let filter = filter(picture);
            let args = |encoder: &str, partial: &Path| {
                let span = (at, at + length);
                cut_args(&[&local], span, encoder, (&filter, pace), partial)
            };
            encoded_to(&cutter, &to, &args, shown, cancel, &mut |done| {
                progress(0.8 + done * 0.2);
            })?;
            (picture, at)
        }
        // Then read as it comes, where it was said to be.
        None => {
            let (picture, _) = tried[tried.len() - 1];
            let filter = filter(picture);
            let args = |encoder: &str, partial: &Path| {
                let span = (start, start + length);
                cut_args(&[picture], span, encoder, (&filter, pace), partial)
            };
            encoded_to(&cutter, &to, &args, shown, cancel, progress)?;
            (picture, start)
        }
    };
    log::info!(
        "footage: {} from {at:.1} s, asked for {start:.1}, {}{}{}",
        details.video.id,
        picture.kind(),
        match (crop, details.video.soft) {
            (_, Some(_)) => ", words along its side out of focus",
            (Some(_), None) => ", framed",
            _ => "",
        },
        if pace == 1.0 { "" } else { ", slowed" }
    );
    Ok(to)
}

/// The whole of a complaint in one line, without the long addresses in it.
fn all_of(said: &str) -> String {
    let words: Vec<&str> = (said.split_whitespace())
        .map(|word| if word.contains("://") { "…" } else { word })
        .collect();
    words.join(" ").chars().take(600).collect()
}

/// The arguments that fetch the picture of a piece of a video as it is, its
/// own times kept.
fn fetch_args(stream: &Stream, (from, until): (f64, f64), to: &Path) -> Vec<std::ffi::OsString> {
    let mut args: Vec<String> = ["-hide_banner", "-nostdin", "-y", "-loglevel", "error"]
        .map(str::to_owned)
        .to_vec();
    args.extend(["-progress", "pipe:1", "-copyts"].map(str::to_owned));
    // Some of YouTube's have pictures with half a time of their own, and
    // a file kept as it is takes none without.
    args.extend(["-fflags", "+genpts"].map(str::to_owned));
    args.extend(reached(stream));
    args.extend(["-ss".into(), format!("{from:.3}")]);
    args.extend(["-to".into(), format!("{until:.3}")]);
    args.extend(["-i".into(), stream.url.clone()]);
    args.extend(["-map", "0:v:0", "-an", "-c", "copy"].map(str::to_owned));
    args.extend(["-f", "matroska"].map(str::to_owned));
    let mut args: Vec<std::ffi::OsString> = args.into_iter().map(Into::into).collect();
    args.push(to.into());
    args
}

/// The longest that is looked for where one shot goes over into the next.
const CHANGES: Duration = Duration::from_secs(60);

/// When the picture of a scene that is here changes from one shot to another.
/// It is asked for the same one more than once: the file as it is now is gone
/// through one time.
pub fn shots_in(scene: &Path, cancel: &AtomicBool) -> Vec<f64> {
    use std::collections::HashMap;
    use std::sync::{Mutex, PoisonError};
    type Known = HashMap<(PathBuf, u64, Option<std::time::SystemTime>), Vec<f64>>;
    static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
    let known = || KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let told = std::fs::metadata(scene).ok();
    let key = told.map(|told| (scene.to_owned(), told.len(), told.modified().ok()));
    if let Some(key) = &key
        && let Some(held) = known().as_ref().and_then(|held| held.get(key))
    {
        return held.clone();
    }
    let found = cutter().map_or_else(Vec::new, |cutter| changes(&cutter, scene, cancel));
    if let Some(key) = key
        && !cancel.load(Ordering::Relaxed)
    {
        known().get_or_insert_default().insert(key, found.clone());
    }
    found
}

/// When the picture of `piece` changes from one shot to another; empty
/// where that cannot be told.
fn changes(cutter: &Path, piece: &Path, cancel: &AtomicBool) -> Vec<f64> {
    if cancel.load(Ordering::Relaxed) {
        return Vec::new();
    }
    let child = command(cutter)
        .args(["-hide_banner", "-nostdin", "-loglevel", "error", "-copyts"])
        .arg("-i")
        .arg(piece)
        .args(["-an", "-vf"])
        .arg("scale=320:-2,select='gt(scene,0.28)',metadata=print:file=-")
        .args(["-f", "null", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else {
        return Vec::new();
    };
    let mut out = child.stdout.take().expect("piped");
    let told = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = out.read_to_end(&mut bytes);
        bytes
    });
    // A piece of a few seconds on this disk: one that takes longer is broken,
    // and nobody waits for it once the user has stopped.
    let begun = Instant::now();
    loop {
        match child.try_wait() {
            Ok(None) if !cancel.load(Ordering::Relaxed) && begun.elapsed() < CHANGES => {
                std::thread::sleep(Duration::from_millis(30));
            }
            Ok(Some(_)) => break,
            _ => {
                stop(&mut child);
                let _ = told.join();
                return Vec::new();
            }
        }
    }
    String::from_utf8_lossy(&told.join().unwrap_or_default())
        .lines()
        .filter_map(|line| line.split_once("pts_time:")?.1.trim().parse().ok())
        .collect()
}

/// Where a scene of `length` seconds begins so that it lies within the shot
/// at `at`, which `cuts` bound, and within what there is: as near to `at`
/// as may be. A shot shorter than the scene is begun at its beginning.
fn settled(at: f64, length: f64, cuts: &[f64], (from, until): (f64, f64)) -> f64 {
    // A picture on the very edge is of the shot after it.
    let shown = at + 0.3;
    let begins = (cuts.iter().copied().filter(|cut| *cut <= shown)).fold(from, f64::max);
    let ends = (cuts.iter().copied().filter(|cut| *cut > shown)).fold(until, f64::min);
    // A change is told a picture late, and a dissolve has some to it.
    let begins = if begins > from { begins + 0.12 } else { begins };
    let ends = if ends < until { ends - 0.12 } else { ends };
    at.min(ends - length)
        .max(begins)
        .min((until - length).max(from))
}

/// Whether FFmpeg's complaint is of the network rather than an encoder.
fn network(said: &str) -> bool {
    [
        "HTTP error",
        "Server returned",
        "Connection",
        "Error opening input",
        "Failed to resolve",
        "timed out",
    ]
    .iter()
    .any(|word| said.contains(word))
}

/// The last line of a complaint, without the long addresses in it.
fn short(said: &str) -> String {
    let line = said.lines().rev().find(|line| !line.trim().is_empty());
    let line = line.unwrap_or("FFmpeg said nothing");
    let words: Vec<&str> = (line.split_whitespace())
        .map(|word| if word.contains("://") { "…" } else { word })
        .collect();
    words.join(" ").chars().take(200).collect()
}

/// What a cut that stopped coming is given up with.
const STALLED: &str = "the video stopped coming";
/// How long nothing new may come before it is: longer before the first
/// picture, which has the most to be fetched for it.
const QUIET: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 20 });
const QUIET_AT_FIRST: Duration = Duration::from_secs(if cfg!(test) { 5 } else { 35 });

/// How far along FFmpeg is, as a part of what is asked for: its clock is of
/// what it writes, which begins at nought - and at the video's own moment
/// in the builds that keep the times they were given.
fn along(clock: f64, from: f64, length: f64) -> f32 {
    let done = if from > 0.0 && clock > length * 1.5 {
        clock - from
    } else {
        clock
    };
    (done / length.max(0.1)).clamp(0.0, 1.0) as f32
}

/// Runs FFmpeg to its end. `Err(None)` when it was stopped, else what it
/// complained of. What it writes begins at `from` and is `length` long.
fn run_cutter(
    cutter: &Path,
    args: &[std::ffi::OsString],
    (from, length): (f64, f64),
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f32),
) -> Result<(), Option<String>> {
    // One that only trickles is asked for anew as well.
    let most = Duration::from_secs_f64(45.0 + length.max(0.0) * 6.0);
    let begun = Instant::now();
    // What came last, and when: that something comes is told by the bytes
    // as well as by the clock, and not by how far along either is.
    let (mut furthest, mut held, mut moved) = (0.0_f32, None, None::<Instant>);
    let mut child = command(cutter)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| Some(format!("{}: {error}", cutter.display())))?;
    let mut err = child.stderr.take().expect("piped");
    let err = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = err.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    });
    let out = child.stdout.take().expect("piped");
    let (say, hear) = std::sync::mpsc::channel::<(u64, i64)>();
    let lines = std::thread::spawn(move || {
        let mut bytes = 0;
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if let Some(size) = line.strip_prefix("total_size=") {
                bytes = size.trim().parse().unwrap_or(bytes);
            }
            let clock = (line.strip_prefix("out_time_us="))
                .and_then(|clock| clock.trim().parse::<i64>().ok());
            if let Some(clock) = clock
                && say.send((bytes, clock)).is_err()
            {
                break;
            }
        }
    });
    let ended = loop {
        if cancel.load(Ordering::Relaxed) {
            stop(&mut child);
            let _ = lines.join();
            return Err(None);
        }
        if let Some(told) = hear.try_iter().last() {
            // The first says only that it runs.
            if held.replace(told).is_some_and(|before| before != told)
                || told.1 > 0 && moved.is_none()
            {
                moved = Some(Instant::now());
            }
            furthest = furthest.max(along(told.1 as f64 / 1e6, from, length));
            progress(furthest);
        }
        let quiet = match moved {
            Some(at) => at.elapsed() > QUIET,
            None => begun.elapsed() > QUIET_AT_FIRST,
        };
        if quiet || begun.elapsed() > most {
            log::info!(
                "footage: a cut stopped at {:.0}% after {:.0} s, {} bytes in",
                furthest * 100.0,
                begun.elapsed().as_secs_f64(),
                held.map_or(0, |(bytes, _)| bytes)
            );
            stop(&mut child);
            let _ = lines.join();
            return Err(Some(STALLED.to_owned()));
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => std::thread::sleep(Duration::from_millis(60)),
            Err(error) => return Err(Some(error.to_string())),
        }
    };
    let _ = lines.join();
    let said = err.join().unwrap_or_default();
    if ended.success() {
        Ok(())
    } else {
        Err(Some(if said.trim().is_empty() {
            format!("FFmpeg ended with {ended}")
        } else {
            said
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A zip of `files`, nothing in it made smaller.
    fn zipped(files: &[(&str, &[u8])]) -> Vec<u8> {
        let half = |n: usize| (n as u16).to_le_bytes();
        let word = |n: usize| (n as u32).to_le_bytes();
        let (mut all, mut list) = (Vec::new(), Vec::new());
        for (name, bytes) in files {
            let at = all.len();
            all.extend(b"PK\x03\x04");
            all.extend([0; 14]);
            all.extend([word(bytes.len()), word(bytes.len())].concat());
            all.extend([half(name.len()), half(0)].concat());
            all.extend(name.as_bytes());
            all.extend(*bytes);
            list.extend(b"PK\x01\x02");
            list.extend([0; 16]);
            list.extend([word(bytes.len()), word(bytes.len())].concat());
            list.extend(half(name.len()));
            list.extend([0; 12]);
            list.extend(word(at));
            list.extend(name.as_bytes());
        }
        let (from, size) = (all.len(), list.len());
        all.extend(list);
        all.extend(b"PK\x05\x06\0\0\0\0");
        all.extend([half(files.len()), half(files.len())].concat());
        all.extend([word(size), word(from)].concat());
        all.extend(half(0));
        all
    }

    #[test]
    fn a_whole_zip_is_unpacked_and_nothing_goes_elsewhere() {
        let zip = zipped(&[
            ("a.exe", b"one"),
            ("_internal/", b""),
            ("_internal/b/c.pyd", b""),
        ]);
        let files = all_unzipped(&zip).expect("reads");
        let names: Vec<&Path> = files.iter().map(|(name, _)| name.as_path()).collect();
        assert_eq!(names, [Path::new("a.exe"), Path::new("_internal/b/c.pyd")]);
        assert_eq!(unzipped(&zip).expect("the first"), b"one");
        for bad in ["../a", "/a", "a/../../b", "C:/a", "a\\..\\b", "a//b"] {
            assert!(
                all_unzipped(&zipped(&[("ok", b""), (bad, b"x")])).is_none(),
                "{bad}"
            );
        }
        assert!(all_unzipped(&zip[..zip.len() - 30]).is_none(), "cut off");
    }

    /// Answers `answers` one after another, whatever is asked for.
    #[cfg(unix)]
    fn gives(answers: Vec<Vec<u8>>) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("binds");
        let at = format!("http://{}", listener.local_addr().expect("an address"));
        std::thread::spawn(move || {
            for body in answers {
                let (mut stream, _) = listener.accept().expect("a caller");
                let mut lines = BufReader::new(stream.try_clone().expect("a copy")).lines();
                while lines
                    .next()
                    .is_some_and(|line| line.is_ok_and(|line| !line.is_empty()))
                {}
                let head = format!(
                    "HTTP/1.1 200 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = std::io::Write::write_all(&mut stream, &[head.as_bytes(), &body].concat());
            }
        });
        at
    }

    #[cfg(unix)]
    #[test]
    fn yt_dlp_unpacked_is_used_only_once_it_ran_and_a_bad_one_leaves_the_old() {
        use sha2::{Digest, Sha256};
        let root = std::env::temp_dir().join(format!("công cụ của tôi {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let tools = root.join("tools");
        std::fs::create_dir_all(&tools).expect("made");
        let looked = tools.join("yt-dlp.sha256");
        let release = |code: u8| {
            let program = format!("#!/bin/sh\ntest -f _internal/base || exit 9\nexit {code}\n");
            zipped(&[("yt-dlp", program.as_bytes()), ("_internal/base", b"x")])
        };
        let list = |zip: &[u8]| {
            let digest: String = (Sha256::digest(zip).iter())
                .map(|byte| format!("{byte:02x}"))
                .collect();
            format!("{digest}  yt-dlp_win.zip\n").into_bytes()
        };
        let no = AtomicBool::new(false);
        let fetch =
            |at: &str| fetch_unpacked(at, "yt-dlp_win.zip", &tools, &looked, &no, &mut |_, _| {});
        // One in one file is here, as it is with whoever had Concat before.
        std::fs::write(one_file_in(&tools), "old").expect("written");
        assert_eq!(unpacked_in(&tools), None);

        let good = release(0);
        fetch(&gives(vec![list(&good), good.clone()])).expect("fetched");
        let first = unpacked_in(&tools).expect("unpacked");
        assert!(first.is_file() && first.with_file_name("_internal").join("base").is_file());
        assert_eq!(
            kit_in(&AppDirs::under(&root)).0.finder.file_name(),
            first.file_name()
        );
        // The same release again: only the list is asked for.
        fetch(&gives(vec![list(&good)])).expect("the same");

        // Not what its digest says, cut off, or one that does not run.
        let bad = release(3);
        let half = zipped(&[("yt-dlp", b"x")])[..20].to_vec();
        for (list, zip) in [
            (list(&bad), good.clone()),
            (list(&half), half.clone()),
            (list(&bad), bad.clone()),
        ] {
            assert!(fetch(&gives(vec![list, zip])).is_err());
            assert_eq!(
                unpacked_in(&tools).as_ref(),
                Some(&first),
                "the old one stays"
            );
        }
        assert!(put_off(&tools));
        // Nobody there.
        assert!(fetch("http://127.0.0.1:9").is_err());
        assert!(first.is_file());

        // A newer one, while somebody has the old one: that stays until the
        // next time Concat is opened.
        let newer = zipped(&[
            ("yt-dlp", b"#!/bin/sh\nexit 0\n"),
            ("_internal/base", b"newer"),
        ]);
        fetch(&gives(vec![list(&newer), newer.clone()])).expect("fetched");
        let second = unpacked_in(&tools).expect("unpacked");
        assert!(second != first && first.is_file());
        tidied(&tools);
        assert!(second.is_file() && !first.exists() && one_file_in(&tools).is_file());
        let left = std::fs::read_dir(&tools).expect("read").flatten();
        let folders = left.filter(|entry| entry.path().is_dir()).count();
        assert_eq!(folders, 1, "nothing half done is left");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn one_film_that_will_not_be_cut_does_not_cost_the_card() {
        let film = "Error while filtering: Invalid data found when processing input";
        assert!(!given_up(film, 1));
        assert!(!given_up(
            "OpenEncodeSessionEx failed: out of memory (10)",
            2
        ));
        assert!(given_up(film, 3), "time after time");
        assert!(given_up("Cannot load nvcuda.dll", 1));
        assert!(given_up("Unknown encoder 'h264_qsv'", 1));
    }

    #[test]
    fn youtube_is_let_be_once_it_has_refused_time_and_again() {
        let (mut shut, now) = (Shut::default(), Instant::now());
        assert!(!(1..Shut::TIMES).any(|_| shut.told(true, now)));
        assert!(!shut.is(now) && shut.told(true, now) && shut.is(now));
        let after = now + Shut::WHILE;
        assert!(!shut.is(after), "asked again");
        assert!(shut.told(true, after), "one more no is enough");
        shut.told(false, after);
        assert!(!shut.is(after) && !shut.told(true, after));
        assert!(shut.last.is_some(), "told of when all is done");
    }

    #[test]
    fn a_photograph_is_covered_or_stands_on_itself() {
        let wide = moving("a", (3000, 2000), None, 1080, 150);
        assert!(wide.starts_with("scale=5760:3240:") && !wide.contains("split"));
        assert!(wide.contains("d=150:s=1920x1080:fps=30") && !wide.contains('N'));
        let tall = moving("a", (800, 1200), Some(Crop::SLIGHT), 720, 90);
        assert!(tall.starts_with("crop=") && tall.contains("overlay"));
        assert!(tall.contains("s=1280x720"));
        // Not all of them the same way.
        let ways: std::collections::HashSet<_> =
            (0..20).map(|nth| over(&format!("p{nth}")).0).collect();
        assert_eq!(ways.len(), 3);
    }

    #[test]
    fn a_scene_is_moved_into_its_shot() {
        let within = (96.0, 113.0);
        // Nothing changes: where it was asked for.
        assert_eq!(settled(100.0, 5.0, &[], within), 100.0);
        // The shot ends too soon after it: begun earlier.
        let at = settled(100.0, 5.0, &[97.0, 103.0], within);
        assert!((at - 97.88).abs() < 1e-6, "{at}");
        // Only just begun, and a change right after the moment asked for.
        let at = settled(100.0, 5.0, &[100.2], within);
        assert!((at - 100.32).abs() < 1e-6, "{at}");
        // A shot shorter than the scene is begun at its beginning.
        let at = settled(100.0, 5.0, &[99.0, 102.0], within);
        assert!((at - 99.12).abs() < 1e-6, "{at}");
        // Never past what there is.
        assert_eq!(settled(111.0, 5.0, &[], within), 108.0);
    }

    #[test]
    fn a_channel_is_known_however_it_is_written() {
        let video = Video {
            channel: "Đài VTV 24".into(),
            handle: "@vtv24".into(),
            channel_id: "UCabs3QZ".into(),
            ..Video::default()
        };
        for by in [
            "đài vtv 24",
            "ĐÀI VTV24",
            "vtv24",
            "@VTV24",
            "https://www.youtube.com/@vtv24/videos",
            "https://www.youtube.com/channel/UCabs3QZ",
        ] {
            assert!(video.is_by(&[by.to_owned()]), "{by}");
        }
        for by in ["VTV", "vtv24 news", "", "  ", "https://www.youtube.com/"] {
            assert!(!video.is_by(&[by.to_owned()]), "{by}");
        }
        assert!(!Video::default().is_by(&["@vtv24".into()]));
    }

    #[test]
    fn an_address_is_told_from_words() {
        for (text, id) in [
            (
                "https://www.youtube.com/watch?v=UeiCf6FAETM&t=5s",
                "UeiCf6FAETM",
            ),
            ("https://youtu.be/UeiCf6FAETM?si=x", "UeiCf6FAETM"),
            (
                " https://www.youtube.com/shorts/9ZQhem2BdHU ",
                "9ZQhem2BdHU",
            ),
            (
                "https://m.youtube.com/watch?app=desktop&v=9ZQhem2BdHU",
                "9ZQhem2BdHU",
            ),
        ] {
            assert_eq!(id_in(text).as_deref(), Some(id), "{text}");
        }
        for text in [
            "thung lũng hoa",
            "https://vimeo.com/?v=12345678901",
            "youtu.be/short",
        ] {
            assert_eq!(id_in(text), None, "{text}");
        }
    }

    #[test]
    fn the_filters_are_the_ones_youtubes_own_page_makes() {
        let search = |form, age, order, commons| Search {
            words: "a b".into(),
            form,
            age,
            order,
            commons,
            ..Search::default()
        };
        assert_eq!(
            filters(&search(Form::Any, Age::Any, Order::Relevance, false)),
            ""
        );
        assert_eq!(
            filters(&search(Form::Long, Age::Any, Order::Relevance, false)),
            "EgIQAQ=="
        );
        assert_eq!(
            filters(&search(Form::Any, Age::Any, Order::Relevance, true)),
            "EgIwAQ=="
        );
        assert_eq!(
            filters(&Search {
                hd: true,
                ..search(Form::Long, Age::Any, Order::Relevance, false)
            }),
            "EgQQASAB"
        );
        assert_eq!(
            filters(&search(Form::Long, Age::Week, Order::Relevance, false)),
            "EgQIAxAB"
        );
        assert_eq!(
            filters(&search(Form::Long, Age::Any, Order::Views, false)),
            "CAMSAhAB"
        );
        assert_eq!(
            address(&search(Form::Long, Age::Any, Order::Relevance, false)),
            "https://www.youtube.com/results?search_query=a%20b&sp=EgIQAQ%3D%3D"
        );
    }

    #[test]
    fn a_channel_is_a_handle_or_an_address() {
        let at = |channel: &str, words: &str| {
            address(&Search {
                channel: channel.into(),
                words: words.into(),
                ..Search::default()
            })
        };
        assert_eq!(
            at("@NASA", "moon"),
            "https://www.youtube.com/@NASA/search?query=moon"
        );
        assert_eq!(at("NASA", ""), "https://www.youtube.com/@NASA/videos");
        assert_eq!(
            at("https://www.youtube.com/@NASA/videos?x=1", "moon"),
            "https://www.youtube.com/@NASA/search?query=moon"
        );
    }

    #[test]
    fn a_list_keeps_videos_with_a_length() {
        let answer = serde_json::json!({"entries": [
            {"ie_key": "Youtube", "id": "a", "title": "One", "channel": "C", "duration": 1428.0, "view_count": 1700220, "url": "https://www.youtube.com/watch?v=a"},
            {"ie_key": "YoutubeTab", "id": "PL", "title": "A list", "url": "https://www.youtube.com/playlist?list=PL"},
            {"ie_key": "Youtube", "id": "live", "title": "Live", "duration": null, "live_status": "is_live", "url": "https://www.youtube.com/watch?v=live"},
            {"ie_key": "Youtube", "id": "s", "title": "Short", "duration": null, "url": "https://www.youtube.com/shorts/s"},
        ]});
        let videos = found(&answer);
        let ids: Vec<&str> = videos.iter().map(|video| video.id.as_str()).collect();
        assert_eq!(ids, ["a", "s"]);
        assert_eq!(
            (videos[0].views, videos[0].short, videos[1].short),
            (1_700_220, false, true)
        );
    }

    fn answer() -> Value {
        let heat: Vec<Value> = (0..100)
            .map(|at| {
                let value = match at {
                    0 => 1.0,
                    40 => 0.9,
                    41 => 0.85,
                    75 => 0.7,
                    20 => 0.6,
                    _ => 0.1,
                };
                serde_json::json!({"start_time": f64::from(at) * 6.0, "end_time": f64::from(at + 1) * 6.0, "value": value})
            })
            .collect();
        let agent = serde_json::json!({"User-Agent": "UA"});
        serde_json::json!({
        "id": "UeiCf6FAETM", "title": "Valley: of Flowers", "channel": "Hiking Planet",
        "duration": 600, "view_count": 5, "heatmap": heat, "license": null,
        "formats": [
            {"format_id": "sb0", "protocol": "mhtml", "vcodec": "none", "acodec": "none", "rows": 3, "columns": 3, "width": 320, "height": 180, "fps": 0.1,
             "fragments": [{"url": "https://i/0.jpg", "duration": 90.0}, {"url": "https://i/1.jpg", "duration": 90.0}]},
            {"format_id": "140", "protocol": "https", "url": "https://v/140", "vcodec": "none", "acodec": "mp4a.40.2", "abr": 129.5, "language_preference": 10, "http_headers": agent},
            {"format_id": "140-1", "protocol": "https", "url": "https://v/dub", "vcodec": "none", "acodec": "mp4a.40.2", "abr": 130.5, "language_preference": -1},
            {"format_id": "137", "protocol": "https", "url": "https://v/137", "vcodec": "avc1.640028", "acodec": "none", "width": 1920, "height": 1080, "fps": 30, "tbr": 3000.0, "dynamic_range": "SDR"},
            {"format_id": "248", "protocol": "https", "url": "https://v/248", "vcodec": "vp9", "acodec": "none", "width": 1920, "height": 1080, "fps": 30, "tbr": 9000.0},
            {"format_id": "313", "protocol": "https", "url": "https://v/313", "vcodec": "vp9", "acodec": "none", "width": 3840, "height": 2160, "fps": 30, "tbr": 9000.0},
            {"format_id": "337", "protocol": "https", "url": "https://v/337", "vcodec": "vp9.2", "acodec": "none", "width": 3840, "height": 2160, "fps": 60, "tbr": 19000.0, "dynamic_range": "HDR10"},
            {"format_id": "18", "protocol": "https", "url": "https://v/18", "vcodec": "avc1", "acodec": "mp4a", "width": 640, "height": 360, "fps": 30, "tbr": 500.0},
        ]})
    }

    #[test]
    fn a_cut_reads_the_best_picture_and_the_videos_own_sound() {
        let details = details(&answer());
        let at = |lines| {
            let (picture, sound) = details.chosen(lines).expect("a picture");
            (picture.url.as_str(), sound.map(|sound| sound.url.as_str()))
        };
        assert_eq!(at(1080), ("https://v/137", Some("https://v/140")));
        assert_eq!(
            at(2160),
            ("https://v/313", Some("https://v/140")),
            "and no HDR"
        );
        assert_eq!(at(480), ("https://v/18", None));
        assert_eq!(at(100), ("https://v/18", None));
        assert!(details.fresh());
    }

    #[test]
    fn the_board_is_read_across_then_down() {
        let board = details(&answer()).board.expect("a board");
        assert_eq!(board.place(0.0), (0, 0, 0));
        assert_eq!(board.place(35.0), (0, 0, 1));
        assert_eq!(board.place(95.0), (1, 0, 0));
        assert_eq!(board.place(9999.0), (1, 2, 2));
    }

    #[test]
    fn peaks_are_the_tops_apart_from_each_other_and_not_the_opening() {
        let heat = details(&answer()).heat;
        let found = peaks(&heat, 600.0, 3, 5.0);
        let middles: Vec<f64> = found.iter().map(|(start, _)| start + 2.5).collect();
        assert_eq!(middles, [243.0, 453.0, 123.0]);
        assert!(
            found
                .iter()
                .all(|(start, end)| (end - start - 5.0).abs() < 1e-9)
        );
        // One longer than the stretch between two tops takes only one.
        assert_eq!(peaks(&heat, 600.0, 2, 300.0).len(), 1);
        // Nothing but an opening is an opening.
        let opening = [Heat {
            start: 0.0,
            end: 6.0,
            value: 1.0,
        }];
        assert_eq!(peaks(&opening, 600.0, 3, 5.0), [(0.5, 5.5)]);
        assert!(peaks(&[], 600.0, 3, 5.0).is_empty());
    }

    #[test]
    fn a_complaint_is_understood() {
        let bot = "ERROR: [youtube] x: Sign in to confirm you’re not a bot. Use --cookies";
        assert_eq!(understood(bot), Trouble::Verify);
        // As it comes on Windows, where the mark is no letter that is known.
        let bytes = b"ERROR: [youtube] x: Sign in to confirm you\x92re not a bot. Use --cookies";
        assert_eq!(understood(&String::from_utf8_lossy(bytes)), Trouble::Verify);
        assert_eq!(
            understood("ERROR: [youtube] x: Private video. Sign in"),
            Trouble::Unavailable
        );
        assert!(matches!(
            understood("ERROR: <urlopen error [Errno 11001] getaddrinfo failed>"),
            Trouble::Offline(_)
        ));
        assert!(network(
            "Error opening input files: Server returned 403 Forbidden"
        ));
        assert!(!network("[h264_nvenc @ 0x] Cannot load nvcuda.dll"));
        assert_eq!(
            short("x\nhttps://a/b?c: Server returned 403\n"),
            "… Server returned 403"
        );
    }

    #[test]
    fn digests_are_read_as_each_release_writes_them() {
        let digest = "4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6";
        let list = format!("{}  yt-dlp\n{digest}  yt-dlp.exe\n", "0".repeat(64));
        assert_eq!(digest_of(&list, "yt-dlp.exe").as_deref(), Some(digest));
        assert_eq!(digest_of(&list, "other"), None);
        let shell = format!(
            "\r\nAlgorithm : SHA256\r\nHash      : {}\r\nPath : D:\\a\r\n",
            digest.to_uppercase()
        );
        assert_eq!(digest_in(&shell).as_deref(), Some(digest));
    }

    /// A cut out of the middle of a file, on whatever encoder is here: the
    /// length asked for, both streams, and the frame that was there.
    #[test]
    fn a_cut_is_exact() {
        let Some(program) = cutter() else {
            eprintln!("no ffmpeg on the path: nothing to test with");
            return;
        };
        let root = std::env::temp_dir().join(format!("concat-cut-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("a folder");
        let whole = root.join("whole.mp4");
        // A keyframe every ten seconds: a copy would have to start at one.
        let made = Command::new(&program)
            .args([
                "-v",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=320x180:r=30:d=30",
            ])
            .args([
                "-f",
                "lavfi",
                "-i",
                "sine=f=440:d=30",
                "-c:v",
                "libopenh264",
                "-g",
                "300",
            ])
            .args(["-b:v", "2M", "-c:a", "aac"])
            .arg(&whole)
            .status()
            .expect("runs");
        assert!(made.success());
        let dirs = AppDirs::under(&root);
        let mut from = details(&answer());
        from.streams = vec![Stream {
            url: whole.to_string_lossy().into_owned(),
            headers: Vec::new(),
            lines: 180,
            fps: 30.0,
            sound: true,
            avc: true,
            rate: 0.0,
            native: 0,
        }];
        let mut last = 0.0;
        let out = cut(
            &dirs,
            &from,
            (13.4, 18.4),
            1080,
            &AtomicBool::new(false),
            &mut |done| last = done,
        )
        .expect("cuts");
        assert!(
            out.ends_with("Valley of Flowers [UeiCf6FAETM 00m13.4-00m18.4 1080].mp4"),
            "{}",
            out.display()
        );
        let summary = crate::media::probe(&out.to_string_lossy()).expect("probes");
        assert!(
            (summary.duration.unwrap_or(0.0) - 5.0).abs() < 0.12,
            "{:?}",
            summary.duration
        );
        assert!(summary.audio.is_some());
        let near = |a: &Frame, b: &Frame| {
            let sum: u64 = (a.pixels().iter().zip(b.pixels()))
                .map(|(a, b)| u64::from(a.abs_diff(*b)))
                .sum();
            sum as f64 / a.pixels().len() as f64
        };
        let first = crate::media::still_at(&out.to_string_lossy(), 0.0, 320).expect("a frame");
        let there = crate::media::still_at(&whole.to_string_lossy(), 13.4, 320).expect("a frame");
        let before = crate::media::still_at(&whole.to_string_lossy(), 10.0, 320).expect("a frame");
        assert!(near(&first, &there) < 4.0, "{}", near(&first, &there));
        assert!(near(&first, &before) > near(&first, &there) * 2.0);
        // Stopped, it leaves nothing behind.
        let stopped = cut(
            &dirs,
            &from,
            (1.0, 9.0),
            1080,
            &AtomicBool::new(true),
            &mut |_| {},
        );
        assert_eq!(stopped, Err(Trouble::Cancelled));
        let left = std::fs::read_dir(out.parent().expect("a folder"))
            .expect("lists")
            .count();
        assert_eq!(left, 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    fn line(at: u32, text: &str) -> Value {
        serde_json::json!({"tStartMs": at, "segs": [{"utf8": text}]})
    }

    fn spoken(answer: &Value, words: &str, tongue: Tongue) -> Option<f64> {
        let said = Transcript::read(answer, tongue)?;
        said.moment(words, "", 0.0, &[]).map(|(at, _)| at)
    }

    #[test]
    fn the_narration_settles_which_place_and_none_is_used_twice() {
        let answer = serde_json::json!({"events": [
            line(10_000, "tàu sân bay Mỹ thăm cảng Đà Nẵng"),
            line(60_000, "tàu sân bay Mỹ bị tên lửa Houthi bắn trượt ngoài khơi Yemen"),
            line(120_000, "bảng tin thời tiết hôm nay"),
        ]});
        let said = Transcript::read(&answer, Tongue::Vietnamese).expect("reads");
        let text = "Houthi nói đã phóng tên lửa vào tàu sân bay Mỹ ngoài khơi Yemen.";
        let (at, score) = said
            .moment("tàu sân bay Mỹ", text, 5.0, &[])
            .expect("found");
        assert_eq!(at, 60.0);
        assert!(score > 1000);
        // That one used: the other place, then none.
        let once = [(58.0, 63.0)];
        assert_eq!(
            said.moment("tàu sân bay Mỹ", text, 5.0, &once)
                .map(|one| one.0),
            Some(10.0)
        );
        let twice = [(58.0, 63.0), (10.0, 15.0)];
        assert_eq!(said.moment("tàu sân bay Mỹ", text, 5.0, &twice), None);
        // The words are not said, and much of the narration is.
        assert_eq!(
            said.moment("chiến hạm", text, 5.0, &[]).map(|one| one.0),
            Some(60.0)
        );
        assert_eq!(said.moment("chiến hạm", "Trời đẹp.", 5.0, &[]), None);
    }

    #[test]
    fn a_moment_is_found_by_what_is_said_there() {
        let answer = serde_json::json!({"events": [
            line(0, "welcome to the channel"),
            {"tStartMs": 500, "dDurationMs": 10},
            line(35_000, "and then one day"),
            line(40_000, "the aircraft"), line(44_000, "carriers left port"),
            line(90_000, "an aircraft landed"),
        ]});
        let at = |words| spoken(&answer, words, Tongue::English);
        assert_eq!(at("aircraft carrier"), Some(40.0));
        assert_eq!(at("aircraft carrier red sea"), Some(40.0));
        assert_eq!(at("deep whales"), None);
        assert_eq!(at(""), None);
    }

    #[test]
    fn vietnamese_is_heard_by_the_phrase() {
        let answer = serde_json::json!({"events": [
            line(0, "xin chào các bạn"),
            // Each syllable of "tàu sân bay", and no aircraft carrier.
            line(10_000, "con tàu rời bến ra sân ga rồi chim bay"),
            line(30_000, "đường phố"), line(33_000, "nước Mỹ"),
            line(50_000, "đèn đỏ thì dừng"),
            line(70_000, "chiếc tàu sân"), {"tStartMs": 71_000, "segs": [{"utf8": "\n"}]},
            line(72_000, "bay của Mỹ tới Biển Đỏ"),
            // The tone placed the old way, and letters in two characters.
            line(100_000, "vua hoà bình"),
            line(120_000, "ca\u{301} mâ\u{323}p tră\u{301}ng"),
        ]});
        let at = |words| spoken(&answer, words, Tongue::Vietnamese);
        assert_eq!(at("tàu sân bay"), Some(70.0));
        assert_eq!(at("tàu sân bay Mỹ, Biển Đỏ"), Some(70.0));
        assert_eq!(at("Mỹ"), Some(33.0), "two letters are a word");
        assert_eq!(at("đỏ"), Some(50.0));
        assert_eq!(at("hòa bình"), Some(100.0));
        assert_eq!(at("cá mập trắng"), Some(120.0));
        assert_eq!(at("sân bay quốc tế"), None);
        assert_eq!(at("ma"), None, "a syllable is not a part of another");
    }

    #[test]
    fn each_language_has_its_own_captions() {
        let file = |url: &str| serde_json::json!([{"ext": "vtt", "url": "x"}, {"ext": "json3", "url": url}]);
        let answer = serde_json::json!({
            "subtitles": {"fr": file("f"), "vi": file("hand")},
            "automatic_captions": {
                "vi-orig": file("own"), "vi": file("a-again"), "en": file("translated"), "de": file("g"),
            },
        });
        let of = |tongue| -> Vec<String> {
            (captions(&answer).into_iter())
                .filter(|caption| caption.tongue == tongue)
                .map(|caption| caption.url)
                .collect()
        };
        assert_eq!(of(Tongue::Vietnamese), ["hand", "own", "a-again"]);
        assert_eq!(of(Tongue::English), ["translated"]);
    }

    #[test]
    fn a_favourite_channel_is_kept_by_its_handle() {
        for (text, kept) in [
            ("VTV24", Some("@VTV24")),
            (" @VTV24 ", Some("@VTV24")),
            ("https://www.youtube.com/@VTV24/videos", Some("@VTV24")),
            ("youtube.com/@VTV24?si=abc", Some("@VTV24")),
            (
                "https://www.youtube.com/@b%C3%A1o-m%E1%BB%9Bi",
                Some("@báo-mới"),
            ),
            (
                "https://www.youtube.com/channel/UCabseRyTV24OA/featured",
                Some("https://www.youtube.com/channel/UCabseRyTV24OA"),
            ),
            ("https://www.youtube.com/watch?v=UeiCf6FAETM", None),
            ("https://vimeo.com/abc", None),
            ("Báo Thanh Niên", None),
            ("", None),
        ] {
            assert_eq!(channel_in(text).as_deref(), kept, "{text}");
        }
        assert!(names(
            "Siêu tàu sân bay Mỹ áp sát",
            "tàu sân bay",
            Tongue::Vietnamese
        ));
        assert!(!names(
            "Sân ga và chuyến bay",
            "tàu sân bay",
            Tongue::Vietnamese
        ));
    }

    /// The programs really fetched, a search really made, and seconds out of
    /// a file on the network really cut.
    #[test]
    #[ignore = "asks the network"]
    fn youtube_answers() {
        let root = std::env::temp_dir().join("concat-footage-live");
        let dirs = AppDirs::under(&root);
        let never = AtomicBool::new(false);
        let kit = kit(&dirs, false, &never, &mut |_, _| {}).expect("the programs");
        for commons in [false, true] {
            let asked = Search {
                words: "ocean waves".into(),
                form: Form::Long,
                commons,
                count: 5,
                ..Search::default()
            };
            let videos = search(&kit, &asked, &never).expect("answers");
            assert_eq!(videos.len(), 5);
            eprintln!("{videos:#?}");
            let small = crate::stock::picture(&dirs, &videos[0].thumb(), 160);
            assert_eq!(small.expect("a picture").width(), 160);
        }
        let id = "UeiCf6FAETM";
        match inspect(&kit, id, &never) {
            Err(trouble) => eprintln!("the video itself: {trouble:?}"),
            Ok(details) => {
                eprintln!("{:?} · {} heat", details.video, details.heat.len());
                let begun = Instant::now();
                let out = cut(&dirs, &details, (60.0, 65.0), 1080, &never, &mut |_| {});
                eprintln!("{out:?} in {:?}", begun.elapsed());
            }
        }
    }

    /// A server of one file, `each` bytes twenty times a second; after
    /// `most` of them, where that is said, nothing more.
    fn slow(path: &Path, each: usize, most: Option<usize>) -> String {
        use std::io::{Read as _, Write as _};
        let whole = std::fs::read(path).expect("a file");
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("binds");
        let at = format!(
            "http://{}/v.mp4",
            listener.local_addr().expect("an address")
        );
        std::thread::spawn(move || {
            for stream in listener.incoming().map_while(Result::ok) {
                let whole = whole.clone();
                std::thread::spawn(move || {
                    let mut stream = stream;
                    let mut held = Vec::new();
                    loop {
                        let mut part = [0_u8; 2048];
                        while !held.windows(4).any(|four| four == b"\r\n\r\n") {
                            match stream.read(&mut part) {
                                Ok(read) if read > 0 => held.extend(&part[..read]),
                                _ => return,
                            }
                        }
                        let head = String::from_utf8_lossy(&held).to_lowercase();
                        held.clear();
                        let range = (head.split("range: bytes=").nth(1))
                            .and_then(|rest| rest.lines().next())
                            .unwrap_or("0-");
                        let (from, to) = range.trim().split_once('-').unwrap_or(("0", ""));
                        let from: usize = from.parse().unwrap_or(0);
                        let last = whole.len() - 1;
                        let to = to.parse().unwrap_or(last).min(last);
                        if from > last {
                            let _ =
                                stream.write_all(b"HTTP/1.1 416 X\r\nContent-Length: 0\r\n\r\n");
                            continue;
                        }
                        let head = format!(
                            "HTTP/1.1 206 X\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\n\
                             Content-Range: bytes {from}-{to}/{}\r\n\r\n",
                            to + 1 - from,
                            whole.len()
                        );
                        if stream.write_all(head.as_bytes()).is_err() {
                            return;
                        }
                        let mut sent = 0;
                        for few in whole[from..=to].chunks(each) {
                            if most.is_some_and(|most| from > 0 && sent >= most) {
                                std::thread::sleep(Duration::from_secs(60));
                                return;
                            }
                            if stream.write_all(few).is_err() {
                                return;
                            }
                            sent += few.len();
                            std::thread::sleep(Duration::from_millis(50));
                        }
                    }
                });
            }
        });
        at
    }

    /// One that comes slowly from far into a video is waited for: it was
    /// once taken for one that had stopped, whatever came of it. One that
    /// did stop is given up.
    #[test]
    fn a_slow_video_is_waited_for_and_a_stopped_one_is_not() {
        let Some(program) = cutter() else {
            eprintln!("no ffmpeg on the path: nothing to test with");
            return;
        };
        let root = std::env::temp_dir().join(format!("concat-slow-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("a folder");
        let whole = root.join("whole.mp4");
        let made = Command::new(&program)
            .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
            .arg("testsrc2=s=640x360:r=30:d=60")
            .args(["-c:v", "libopenh264", "-g", "60", "-b:v", "2M"])
            .args(["-movflags", "+faststart"])
            .arg(&whole)
            .status()
            .expect("runs");
        assert!(made.success());
        let dirs = AppDirs::under(&root);
        let of = |url: String| {
            let mut from = details(&answer());
            from.streams = vec![Stream {
                url,
                headers: Vec::new(),
                lines: 360,
                fps: 30.0,
                sound: false,
                avc: true,
                rate: 0.0,
                native: 0,
            }];
            from
        };
        let from = of(slow(&whole, 16 << 10, None));
        let (begun, mut told) = (Instant::now(), Vec::new());
        let cut = cut_within(
            &dirs,
            &from,
            (40.0, 45.0),
            1080,
            &AtomicBool::new(false),
            &mut |done| told.push(done),
        );
        let took = begun.elapsed();
        assert!(cut.is_ok(), "{cut:?} after {took:?}");
        assert!(took > QUIET_AT_FIRST, "too fast to say anything: {took:?}");
        // It is told how far it is all along.
        assert!(
            told.iter().any(|done| (0.2..0.7).contains(done)),
            "{told:?}"
        );
        let summary = crate::media::probe(&cut.expect("cut").to_string_lossy()).expect("probes");
        assert!((summary.duration.unwrap_or(0.0) - 5.0).abs() < 0.12);

        let from = of(slow(&whole, 16 << 10, Some(400 << 10)));
        let begun = Instant::now();
        let cut = cut_within(
            &dirs,
            &from,
            (20.0, 25.0),
            1080,
            &AtomicBool::new(false),
            &mut |_| {},
        );
        assert!(matches!(cut, Err(Trouble::Offline(_))), "{cut:?}");
        assert!(
            begun.elapsed() < Duration::from_secs(20),
            "{:?}",
            begun.elapsed()
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn how_far_a_fetch_is_does_not_hang_on_whose_clock_it_is() {
        assert_eq!(along(7.0, 100.0, 14.0), 0.5);
        assert_eq!(along(107.0, 100.0, 14.0), 0.5);
        assert_eq!(along(0.0, 100.0, 14.0), 0.0);
        assert_eq!(along(20.0, 0.0, 14.0), 1.0);
    }

    #[test]
    fn a_name_is_heard_as_captions_write_it() {
        let speaks = |names: &str, said: &str| speaks_of(names, said);
        let giang = "Phan Văn Giang, Koizumi Shinjiro";
        assert_eq!(
            speaks(giang, "đại tướng phan văn giang đã tiếp"),
            Some("Phan Văn Giang".into())
        );
        // Tones lost, and a foreign name heard as it may be.
        assert!(speaks(giang, "dai tuong van giang hoi dam").is_some());
        assert_eq!(
            speaks(giang, "bộ trưởng quốc phòng nhật bản koizumy sinjiro"),
            Some("Koizumi Shinjiro".into())
        );
        assert_eq!(speaks(giang, "ông giang nói về phan thiết"), None);
        assert_eq!(
            speaks("Nguyễn Trường Thắng", "nhà trường nghỉ, đội nhà thắng"),
            None
        );
        assert_eq!(speaks("", "gì cũng được"), None);
        assert!(speaks("ADMM+", "hội nghị admm mở rộng").is_some());
        assert!(vietnamese_syllable("nghieng") && !vietnamese_syllable("koizumi"));
    }

    #[test]
    fn what_is_said_beside_a_picture_is_known() {
        let answer = serde_json::json!({"events": [
            {"tStartMs": 10_000, "segs": [{"utf8": "Đại tướng Phan Văn"}]},
            {"tStartMs": 12_000, "segs": [{"utf8": "Giang tới Tokyo"}]},
            {"tStartMs": 90_000, "segs": [{"utf8": "thời tiết hôm nay"}]},
        ]});
        let said = Transcript::read(&answer, Tongue::Vietnamese).expect("read");
        assert_eq!(said.around(13.0), "đại tướng phan văn giang tới tokyo");
        assert_eq!(said.around(50.0), "");
        assert!(said.speaks("Phan Văn Giang", 30.0, 30.0).is_some());
        assert!(said.speaks("Phan Văn Giang", 90.0, 30.0).is_none());
        assert_eq!(said.times("Phan Văn Giang"), [10.0]);
    }

    /// `CONCAT_CARDS` is a folder to keep them in, to be looked at.
    #[test]
    #[ignore = "needs ffmpeg, a browser and the network"]
    fn cards_are_drawn() {
        use crate::drawn::Card;
        use crate::motion::Moving;
        let folder = PathBuf::from(std::env::var("CONCAT_CARDS").expect("a folder"));
        let dirs = AppDirs {
            config: folder.join("config"),
            data: folder.join("data"),
        };
        let point = |day: &str, what: &str| (day.to_owned(), what.to_owned());
        let cards = [
            (
                "so",
                5.0,
                Card::Said {
                    lead: "Nhật Bản rót vào Việt Nam".into(),
                    main: "trên 81 tỷ USD".into(),
                    tail: "gần 6.000 dự án".into(),
                },
            ),
            (
                "cau",
                5.0,
                Card::Said {
                    lead: "Nhật Bản ủng hộ Việt Nam".into(),
                    main: "đăng cai Hội nghị Cấp cao APEC 2027".into(),
                    tail: String::new(),
                },
            ),
            (
                "chu",
                10.0,
                Card::Lines {
                    head: "Bốn Không".into(),
                    lines: vec![
                        "Không liên minh quân sự".into(),
                        "Không theo nước này chống nước kia".into(),
                        "Không cho đặt căn cứ".into(),
                        "Không dùng vũ lực".into(),
                    ],
                },
            ),
            (
                "moc",
                8.0,
                Card::Dates {
                    points: vec![
                        point("Tháng 7", "Hai bộ trưởng hội đàm"),
                        point("9/11", "Chốt lịch đối thoại"),
                        point("23/12", "Đối thoại quốc phòng"),
                    ],
                },
            ),
            (
                "bao",
                9.0,
                Card::Page {
                    link: std::env::var("CONCAT_PAGE").unwrap_or_default(),
                    quote: std::env::var("CONCAT_QUOTE").unwrap_or_default(),
                },
            ),
            ("gach", 6.0, Card::Struck {}),
            (
                "noi",
                5.0,
                Card::Moving(Moving::Place {
                    word: "Đà Nẵng".into(),
                    under: "nơi đặt nhà máy điện lớn nhất vùng".into(),
                    mark: "lớn nhất vùng".into(),
                }),
            ),
            (
                "nguoi",
                5.0,
                Card::Moving(Moving::Speaker {
                    name: "Nguyễn Văn A".into(),
                    role: "Bộ trưởng".into(),
                    says: "Dự án sẽ xong trước cuối năm nay".into(),
                    day: String::new(),
                    news: Vec::new(),
                }),
            ),
            (
                "hai-phe",
                5.0,
                Card::Moving(Moving::Sides {
                    left: ("Bên mua".into(), "muốn hạ giá ngay trong quý này".into()),
                    right: ("Bên bán".into(), "chỉ hạ khi có hợp đồng dài hạn".into()),
                }),
            ),
            (
                "nhip",
                5.0,
                Card::Moving(Moving::Beats {
                    beats: vec![
                        ("hết".into(), "điện".into()),
                        ("hết".into(), "nước".into()),
                        ("và".into(), "hết đường về".into()),
                    ],
                }),
            ),
            (
                "loi",
                6.0,
                Card::Moving(Moving::Quote {
                    says: "Chúng tôi không có lý do gì để chờ thêm nữa".into(),
                    mark: "không có lý do gì".into(),
                    by: "Nguyễn Văn A".into(),
                    source: "Tokyo, 23/12".into(),
                }),
            ),
        ];
        // Over `CONCAT_PHOTO` where there is one, and on paper as well.
        let photo = std::env::var("CONCAT_PHOTO").unwrap_or_default();
        let page = std::env::var("CONCAT_PAGE").is_ok();
        let ways = (cards.iter()).flat_map(|(name, length, card)| {
            let paper = (name.to_string(), *length, card, String::new());
            let over = (format!("{name}-anh"), *length, card, photo.clone());
            [paper, over]
        });
        let ways: Vec<_> = ways
            .filter(|(name, _, _, photo)| !name.ends_with("-anh") || !photo.is_empty())
            .filter(|(name, ..)| !name.starts_with("bao") || name == "bao" && page)
            // Nothing is struck through but a photograph.
            .filter(|(name, _, card, photo)| {
                name != "gach" && !(matches!(card, Card::Moving(_)) && photo.is_empty())
            })
            .collect();
        std::thread::scope(|scope| {
            for (name, length, card, photo) in &ways {
                let (dirs, folder) = (&dirs, &folder);
                scope.spawn(move || {
                    let begun = Instant::now();
                    let still = Still {
                        card: Some((*card).clone()),
                        url: photo.clone(),
                        more: vec![photo.clone()],
                        ..Still::default()
                    };
                    let to = folder.join(format!("{name}.mp4"));
                    let _ = std::fs::remove_file(&to);
                    let made = shown_moving(
                        dirs,
                        &Video::default(),
                        &still,
                        *length,
                        1080,
                        &to,
                        &AtomicBool::new(false),
                        &mut |_| {},
                    );
                    println!("{name}: {made:?} in {:.1} s", begun.elapsed().as_secs_f64());
                    assert!(made.is_ok());
                });
            }
        });
    }
}
