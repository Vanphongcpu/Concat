// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The library's Footage page: pictures from elsewhere, found, looked at
//! and laid down without leaving the editor.
//!
//! One shelf is YouTube: a video opens on the graph of which parts are
//! played again most, its peaks are marked as scenes, scenes are added and
//! moved by hand, and only a scene's own seconds are fetched when it is cut
//! (see `concat_host::footage`). The others are libraries of free footage
//! and photographs (see `concat_host::stock`). The last is what was fetched
//! before, in any project.
//!
//! A thing is a card with an id - `scene-3`, `item-pexels-v-12`, `kept-…` -
//! and one payload, `footage:<card>:<name>`, drags any of them. One not
//! fetched yet is fetched first and lands where it was dropped. What goes
//! into a project is copied into the project's own folder, and who made it
//! into the list beside it.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use concat_core::Halt;
use concat_core::frame::Frame;
use concat_doc::commands::Command;
use concat_doc::model::{Media, MediaId};
use concat_host::AppDirs;
use concat_host::footage::{self, Age, Board, Details, Form, Heat, Order, Search, Video};
use concat_host::stock::{self, Item, Kind, Query, Shape, Source};
use slint::SharedString;

use crate::i18n::{t, tf};
use crate::panes::Msg;
use crate::prefs::Service;
use crate::studio::Studio;
mod auto;
mod script;
mod share;
pub use script::ScriptMsg;
pub use share::{FILMS, PICTURES, ShareMsg};

use crate::ui::{FootageCardData, FootageSceneData, FootageVideoData, HeatMarkData, KeyData};

/// Seconds a still stays when it is dropped, for the drag's ghost.
const STILL: f64 = 3.0;
/// The shelf of what was fetched before; those between it and YouTube, the
/// first, are `Source::ALL`.
const KEPT: usize = Source::ALL.len() + 1;
/// The narration's.
const SCRIPT: usize = KEPT + 1;
/// The user's keys, all of them.
const KEYS: usize = SCRIPT + 1;
/// Where a finished film is sent from.
const SHARE: usize = KEYS + 1;
/// How many of what was fetched before are shown.
const KEPT_SHOWN: usize = 300;
/// How many videos a search brings, and how many more each time.
const VIDEOS: usize = 20;

/// What to do with a thing once it is here.
#[derive(Clone, Debug, PartialEq)]
pub enum Then {
    /// Nothing: it is on the shelf.
    Keep,
    /// Show it on the monitor.
    Look,
    /// Into the project's bin.
    Bin,
    /// Onto this lane, or the first with room, at this moment.
    Place(Option<String>, f64),
    /// One of a script's: laid at its moment and held to its length.
    Lay {
        /// Which time of laying it is of.
        run: u64,
        /// The passage it shows.
        passage: i32,
        start: f64,
        seconds: f64,
    },
}

/// How much room the library of footage may take, in gigabytes, as the page
/// lists it, and which it is until someone picks; nought for any.
const ROOMS: [u64; 4] = [5, 10, 20, 0];
const ROOM_AT_FIRST: usize = 1;

fn room_of(studio: &Studio) -> usize {
    let held = studio.prefs.footage_room.map(usize::from);
    held.filter(|nth| *nth < ROOMS.len())
        .unwrap_or(ROOM_AT_FIRST)
}

/// Why something came to nothing, in the page's words.
type Failed = Option<String>;

/// Everything that can happen to the page.
#[derive(Clone, Debug)]
pub enum FootageMsg {
    /// To the narration's shelf.
    Script(ScriptMsg),
    /// To the shelf that sends a finished film.
    Share(ShareMsg),
    /// A library is showing the page.
    Shown(bool),
    Shelf(i32),
    WordsEdited(String),
    Search,
    More,
    KindPicked(i32),
    ShapePicked(i32),
    LinesPicked(i32),
    /// Keys pasted, one or several, to a place in `Service::ALL`.
    KeysAdded(i32, String),
    KeyRemoved(i32, i32),
    KeyPage(i32),
    /// Where the keys bought of a shop go.
    RelayBase(String),
    /// What they call their models.
    RelayModels(String),
    /// And the one asked what is hard.
    RelayHard(String),
    /// The shop's models are held against each other.
    Compare,
    /// Whether the keys to a place in `Service::ALL` open anything, and what
    /// came of asking.
    KeysTried(i32),
    KeysAnswered(i32, String),
    /// Whether the free keys to Gemini, those paid for or a shop's are used.
    KeysUsed(i32, bool),
    /// In what order they are, a place in `Order::ALL`.
    KeysOrder(i32),
    ChannelEdited(String),
    FormPicked(i32),
    AgePicked(i32),
    OrderPicked(i32),
    Commons(bool),
    /// A search's worker is done; the number is the search's.
    Found(u64, Result<(Vec<Item>, bool), Failed>),
    Videos(u64, Result<Vec<Video>, Failed>),
    /// The programs being fetched, how far; none once they are here.
    Setup(Option<f32>),
    Open(String),
    Opened(String, Result<Arc<Details>, Failed>),
    Back,
    /// The open video in the browser, from its first scene.
    Watch,
    /// The pointer over the graph, as a part of its width; below nought
    /// when it has gone.
    Hover(f32),
    PeaksWanted(i32),
    LengthWanted(i32),
    /// A press on the graph.
    AddScene(f32),
    SceneStart(i32, String),
    SceneNudge(i32, f32),
    SceneLength(i32, i32),
    RemoveScene(i32),
    /// One thing onto the shelf, and no further.
    Fetch(String),
    CutAll,
    BinAll,
    Preview(String),
    Add(String),
    Bin(String),
    Page(String),
    Remove(String),
    /// One of the kept ones marked, or no longer; all shown or none; and the
    /// marked ones gone.
    Mark(String),
    MarkAll(bool),
    RemoveMarked,
    /// Files of these names were taken out of the project: out of the library
    /// with them, where that is wanted.
    Dropped(Vec<std::ffi::OsString>),
    DropBoth(bool),
    /// How much room the library may take: a place in [`ROOMS`].
    Room(i32),
    /// Another place for the library: asked for, picked, and all of it there.
    MoveKept,
    MoveTo(PathBuf),
    Moved(PathBuf, Result<(), String>),
    /// All of the library gone, and what the open project has and does not
    /// use.
    ClearKept,
    /// How much room the library takes, and how much was cleared of it.
    Weighed(u64, u64),
    Cancel(String),
    Progress(String, f32),
    Fetched(String, Result<PathBuf, Failed>),
    /// The kept shelf read off the disk.
    Kept(Vec<Kept>, usize),
    /// A small picture, by its key.
    Picture(String, Option<Frame>),
    /// A file copied into the project and read, and what to do with it.
    Adopted(Then, Result<Media, String>),
}

/// A thing fetched before.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub path: PathBuf,
    pub name: String,
    pub duration: f64,
    pub video: bool,
}

impl Kept {
    fn card(&self) -> String {
        format!("kept-{:016x}", marked(&self.path))
    }
}

/// A stretch of the open video.
#[derive(Clone, Debug, PartialEq)]
struct Scene {
    id: i32,
    start: f64,
    end: f64,
    /// Which peak it is, from 1; nought for one added by hand.
    peak: usize,
}

/// A fetch under way: how far, what for, and its stop.
struct Job {
    done: f32,
    then: Vec<Then>,
    cancel: Arc<AtomicBool>,
    /// The project it was asked for in: it is not laid in another.
    project: Option<String>,
}

/// Where a small picture is had from.
#[derive(Clone, Debug)]
enum From {
    Url(String),
    Board(Board, f64),
    File(PathBuf, f64),
}

/// The page's state.
#[derive(Default)]
pub struct FootagePane {
    dirs: Option<AppDirs>,
    tidied: bool,
    /// The shelf up: 0 YouTube, then `Source::ALL`, then [`KEPT`].
    pub shelf: usize,
    /// What is typed, kept from shelf to shelf.
    words: String,
    kind: Kind,
    shape: usize,
    /// 0 is 1080 lines, 1 is 720, 2 is 2160.
    lines: usize,
    /// The key was refused, or there is none.
    keyless: bool,
    channel: String,
    form: usize,
    age: usize,
    order: usize,
    commons: bool,
    /// Counts searches: an answer to one no longer on screen is dropped.
    serial: u64,
    stop: Arc<AtomicBool>,
    busy: bool,
    asked: bool,
    note: String,
    items: Vec<Item>,
    page: usize,
    more: bool,
    videos: Vec<Video>,
    setup: Option<f32>,
    /// The video opening, or open.
    opening: Option<Video>,
    details: Option<Arc<Details>>,
    scenes: Vec<Scene>,
    next_scene: i32,
    peaks: usize,
    length: usize,
    hover: Option<f64>,
    jobs: HashMap<String, Job>,
    kept: Vec<Kept>,
    /// How many there are, shown or not, and the cards of those marked.
    kept_whole: usize,
    marked: HashSet<String>,
    share: share::Share,
    /// How many bytes the library takes, as it was last weighed.
    weight: u64,
    script: script::Script,
    /// The keys that were paid for are being tried, and what came of it.
    trying: bool,
    tried: (i32, String),
    /// The small pictures here, and those asked for. Behind a cell, since
    /// a picture is asked for by the row that shows it.
    pictures: RefCell<HashMap<String, slint::Image>>,
    wanted: RefCell<HashSet<String>>,
    queue: Arc<Mutex<VecDeque<(String, From)>>>,
    drawing: Arc<Mutex<usize>>,
    graph: RefCell<Option<(String, SharedString)>>,
    /// Something changed since the rows were last made: they are made on
    /// every publish otherwise, and a publish is every frame of playback.
    dirty: Cell<bool>,
}

/// What the keys to Gemini were used for since the narration was cut, a line
/// for each kind; nothing before that.
fn spent() -> String {
    let [free, paid, relay] = concat_host::gemini::used();
    let mut lines = Vec::new();
    if free.questions > 0 {
        lines.push(tf("footage.usedFree", &[&free.questions]));
    }
    if paid.questions > 0 {
        let cost = format!("{:.2}", paid.cost);
        lines.push(tf("footage.usedBought", &[&paid.questions, &cost]));
    }
    if relay.questions > 0 {
        let tokens = format!("{:.2}", relay.tokens as f64 / 1e6);
        lines.push(tf("footage.usedRelay", &[&relay.questions, &tokens]));
    }
    lines.join("\n")
}

fn marked(path: &Path) -> u64 {
    concat_host::media::fnv1a(path.to_string_lossy().as_bytes())
}

impl FootagePane {
    pub fn open(dirs: &AppDirs) -> FootagePane {
        FootagePane {
            dirs: Some(dirs.clone()),
            next_scene: 1,
            peaks: 3,
            length: 5,
            dirty: Cell::new(true),
            ..FootagePane::default()
        }
    }

    /// Whether the rows are to be made again; asking is being told once.
    pub fn changed(&self) -> bool {
        self.dirty.replace(false)
    }

    fn source(&self) -> Option<Source> {
        Source::ALL.get(self.shelf.checked_sub(1)?).copied()
    }

    /// Films or pictures: what was picked, where the shelf has both.
    fn kind(&self) -> Kind {
        match self.source() {
            Some(source) if !source.has_video() => Kind::Photo,
            _ => self.kind,
        }
    }

    /// The most lines asked for.
    fn most(&self) -> u32 {
        [1080, 720, 2160][self.lines.min(2)]
    }

    /// Applies one message. While this runs the studio's copy of the pane
    /// is a blank it must not read.
    pub fn update(&mut self, msg: FootageMsg, studio: &mut Studio) {
        self.dirty.set(true);
        self.come_home(studio);
        match msg {
            FootageMsg::Script(msg) => self.update_script(msg, studio),
            FootageMsg::Share(msg) => {
                self.update_share(msg, studio);
                if self.shelf == SHARE {
                    self.look_at_share(studio);
                }
            }
            FootageMsg::Shown(on) => {
                if on && !self.tidied {
                    self.tidied = true;
                    if let Some(dirs) = self.dirs.clone() {
                        apart(move || stock::tidy(&dirs), |_, ()| {});
                    }
                    self.read_kept();
                    self.tidy(studio);
                }
            }
            FootageMsg::Shelf(shelf) => {
                self.shelf = (shelf.max(0) as usize).min(SHARE);
                self.forget_results();
                self.keyless = false;
                if let Some(source) = self.source() {
                    self.keyless =
                        source.key_page().is_some() && keys_of(studio, source).is_empty();
                }
                if self.shelf == KEPT {
                    self.read_kept();
                    self.tidy(studio);
                } else if self.shelf == SHARE {
                    self.look_at_share(studio);
                } else if self.shelf < KEPT && !self.words.trim().is_empty() && !self.keyless {
                    self.search(studio, false);
                }
            }
            FootageMsg::WordsEdited(words) => self.words = words,
            FootageMsg::Search => self.search(studio, false),
            FootageMsg::More => self.search(studio, true),
            FootageMsg::KindPicked(kind) => {
                self.kind = if kind == 1 { Kind::Photo } else { Kind::Video };
                self.again(studio);
            }
            FootageMsg::ShapePicked(shape) => {
                self.shape = shape.max(0) as usize;
                self.again(studio);
            }
            FootageMsg::LinesPicked(lines) => self.lines = lines.max(0) as usize,
            FootageMsg::KeysAdded(service, text) => {
                let Some(service) = Service::ALL.get(service.max(0) as usize).copied() else {
                    return;
                };
                let Some(pasted) = concat_host::keys::parted(&text) else {
                    studio.notify(&t("footage.notAKey"), true);
                    return;
                };
                let mut keys = studio.prefs.keys(service);
                for key in pasted {
                    if !keys.contains(&key) {
                        keys.push(key);
                    }
                }
                studio.prefs.set_keys(service, keys, &studio.host.dirs);
                if self.source().and_then(service_of) == Some(service) {
                    self.keyless = false;
                    self.note.clear();
                    self.again(studio);
                }
            }
            FootageMsg::KeyRemoved(service, nth) => {
                let Some(service) = Service::ALL.get(service.max(0) as usize).copied() else {
                    return;
                };
                let mut keys = studio.prefs.keys(service);
                if (nth.max(0) as usize) < keys.len() {
                    keys.remove(nth.max(0) as usize);
                }
                let none = keys.is_empty();
                studio.prefs.set_keys(service, keys, &studio.host.dirs);
                if none && self.source().and_then(service_of) == Some(service) {
                    self.forget_results();
                    self.keyless = true;
                }
            }
            FootageMsg::KeyPage(service) => {
                let page = match Service::ALL.get(service.max(0) as usize) {
                    Some(Service::Gemini | Service::GeminiPaid) => {
                        Some(concat_host::gemini::KEY_PAGE)
                    }
                    Some(Service::Pexels) => Source::Pexels.key_page(),
                    Some(Service::Pixabay) => Source::Pixabay.key_page(),
                    Some(Service::GeminiRelay) | None => None,
                };
                if let Some(page) = page {
                    visit(page, studio);
                }
            }
            FootageMsg::RelayBase(text) => {
                let text = text.trim();
                if !text.is_empty() && concat_host::gemini::relay_at(text).is_none() {
                    studio.notify(&t("footage.relayBad"), true);
                    return;
                }
                self.tried.1.clear();
                studio.prefs.gemini_relay_base = (!text.is_empty()).then(|| text.to_owned());
                studio.prefs.save(&studio.host.dirs);
            }
            FootageMsg::RelayModels(text) => {
                self.tried.1.clear();
                text.trim()
                    .clone_into(&mut studio.prefs.gemini_relay_models);
                studio.prefs.save(&studio.host.dirs);
            }
            FootageMsg::RelayHard(text) => {
                self.tried.1.clear();
                text.trim().clone_into(&mut studio.prefs.gemini_relay_hard);
                studio.prefs.save(&studio.host.dirs);
            }
            FootageMsg::Compare => {
                if self.trying {
                    return;
                }
                const RELAY: i32 = 4;
                let mut held = studio.prefs.clone();
                held.gemini_off = [false; 3];
                let Some(key) = held.gemini().into_iter().find(|key| key.is_relayed()) else {
                    self.tried = (RELAY, t("footage.relayMissing"));
                    return;
                };
                let laid = self.chosen_here();
                if laid.len() < 3 {
                    self.tried = (RELAY, t("footage.compareNone"));
                    return;
                }
                let about = self.told_of();
                self.trying = true;
                self.tried = (RELAY, String::new());
                std::thread::spawn(move || {
                    let (said, picked) = auto::held_together(&key, &about, &laid);
                    crate::host::on_ui(move |studio, _, _| {
                        if let Some((ordinary, hard)) = picked {
                            studio.handle(Msg::Footage(FootageMsg::RelayModels(ordinary)));
                            studio.handle(Msg::Footage(FootageMsg::RelayHard(hard)));
                        }
                        studio.handle(Msg::Footage(FootageMsg::KeysAnswered(RELAY, said)));
                    });
                });
            }
            FootageMsg::KeysTried(service) => {
                if self.trying {
                    return;
                }
                let Some(of) = Service::ALL.get(service.max(0) as usize).copied() else {
                    return;
                };
                if let Some(source) = match of {
                    Service::Pexels => Some(Source::Pexels),
                    Service::Pixabay => Some(Source::Pixabay),
                    _ => None,
                } {
                    self.try_library(service, source, studio.prefs.keys(of));
                    return;
                }
                let relay = of == Service::GeminiRelay;
                // Whether they are used or not.
                let mut held = studio.prefs.clone();
                held.gemini_off = [false; 3];
                let keys: Vec<_> = (held.gemini().into_iter())
                    .filter(|key| match of {
                        Service::GeminiRelay => key.is_relayed(),
                        Service::GeminiPaid => key.is_paid(),
                        _ => !key.is_relayed() && !key.is_paid(),
                    })
                    .collect();
                if keys.is_empty() {
                    self.tried = (service, t("footage.relayMissing"));
                    return;
                }
                self.trying = true;
                self.tried = (service, String::new());
                std::thread::spawn(move || {
                    // A shop's key with each of the models it is to be used for.
                    let asked = (keys.iter()).flat_map(|key| {
                        if key.is_relayed() {
                            (key.models().into_iter())
                                .map(|model| concat_host::gemini::tried_with(key, model))
                                .collect()
                        } else {
                            vec![concat_host::gemini::tried(key)]
                        }
                    });
                    let asked: Vec<_> = asked.collect();
                    let many = asked.len() > 1;
                    let mut said: Vec<String> = (asked.into_iter())
                        .map(|tried| match tried {
                            Ok(tried) if tried.sees => tf("footage.keyWorks", &[&tried.model]),
                            Ok(tried) => tf("footage.keyWorksBlind", &[&tried.model]),
                            Err(why) if relay => script::relay_words(&why),
                            Err(why) => script::gemini_words(&why),
                        })
                        .enumerate()
                        .map(|(nth, said)| {
                            if many {
                                format!("{}. {said}", nth + 1)
                            } else {
                                said
                            }
                        })
                        .collect();
                    let sold = keys.first().map(concat_host::gemini::on_offer);
                    if let Some(sold) = sold.filter(|sold| !sold.is_empty()) {
                        said.push(tf("footage.onOffer", &[&sold.len(), &sold.join(", ")]));
                    }
                    crate::host::on_ui(move |studio, _, _| {
                        let msg = FootageMsg::KeysAnswered(service, said.join("\n"));
                        studio.handle(Msg::Footage(msg));
                    });
                });
            }
            FootageMsg::KeysUsed(kind, on) => {
                if let Some(off) = studio.prefs.gemini_off.get_mut(kind.max(0) as usize) {
                    *off = !on;
                    studio.prefs.save(&studio.host.dirs);
                }
            }
            FootageMsg::KeysOrder(order) => {
                studio.prefs.gemini_order = order.clamp(0, 2) as u8;
                studio.prefs.save(&studio.host.dirs);
            }
            FootageMsg::KeysAnswered(service, said) => {
                self.trying = false;
                self.tried = (service, said);
            }
            FootageMsg::ChannelEdited(channel) => self.channel = channel,
            FootageMsg::FormPicked(form) => {
                self.form = form.max(0) as usize;
                self.again(studio);
            }
            FootageMsg::AgePicked(age) => {
                self.age = age.max(0) as usize;
                self.again(studio);
            }
            FootageMsg::OrderPicked(order) => {
                self.order = order.max(0) as usize;
                self.again(studio);
            }
            FootageMsg::Commons(on) => {
                self.commons = on;
                self.again(studio);
            }
            FootageMsg::Found(serial, result) => {
                if serial != self.serial {
                    return;
                }
                self.busy = false;
                match result {
                    Ok((items, more)) => {
                        let held: HashSet<String> =
                            self.items.iter().map(|item| item.id.clone()).collect();
                        self.items
                            .extend(items.into_iter().filter(|item| !held.contains(&item.id)));
                        self.more = more;
                        self.note.clear();
                    }
                    Err(Some(why)) => self.note = why,
                    // Its key: the page asks for one.
                    Err(None) => self.keyless = true,
                }
            }
            FootageMsg::Videos(serial, result) => {
                if serial != self.serial {
                    return;
                }
                self.busy = false;
                self.setup = None;
                match result {
                    Ok(mut videos) => {
                        self.more = videos.len() >= self.page * VIDEOS && self.page < 5;
                        // One whose address was typed is shown all the same.
                        if footage::id_in(&self.words).is_none() {
                            videos.retain(|video| !video.is_by(&studio.prefs.footage_avoided));
                        }
                        self.videos = videos;
                        self.note.clear();
                        // An address is one video: opened at once.
                        if footage::id_in(&self.words).is_some()
                            && let Some(video) = self.videos.first().cloned()
                        {
                            self.open_video(video);
                        }
                    }
                    Err(Some(why)) => self.note = why,
                    Err(None) => {}
                }
            }
            FootageMsg::Setup(done) => self.setup = done,
            FootageMsg::Open(id) => {
                if let Some(video) = self.videos.iter().find(|video| video.id == id).cloned() {
                    self.open_video(video);
                }
            }
            FootageMsg::Opened(id, result) => {
                if self.opening.as_ref().is_none_or(|video| video.id != id) {
                    return;
                }
                self.busy = false;
                self.setup = None;
                match result {
                    Ok(details) => {
                        self.opening = Some(details.video.clone());
                        self.details = Some(details);
                        self.pick_peaks();
                    }
                    Err(Some(why)) => self.note = why,
                    Err(None) => {}
                }
            }
            FootageMsg::Back => {
                self.stop.store(true, Ordering::Relaxed);
                self.busy = false;
                self.opening = None;
                self.details = None;
                self.scenes.clear();
                self.hover = None;
                self.note.clear();
                self.setup = None;
            }
            FootageMsg::Watch => {
                if let Some(details) = &self.details {
                    let first = self.scenes.iter().map(|scene| scene.start);
                    let at = first.min_by(f64::total_cmp).unwrap_or(0.0);
                    visit(&details.page(at), studio);
                } else if let Some(video) = &self.opening {
                    let page = format!("https://www.youtube.com/watch?v={}", video.id);
                    visit(&page, studio);
                }
            }
            FootageMsg::Hover(part) => {
                let length = self.details.as_ref().map(|details| details.video.duration);
                self.hover = length
                    .filter(|_| part >= 0.0)
                    .map(|length| f64::from(part.min(1.0)) * length);
            }
            FootageMsg::PeaksWanted(count) => {
                self.peaks = count.clamp(1, 20) as usize;
                self.pick_peaks();
            }
            FootageMsg::LengthWanted(seconds) => {
                self.length = seconds.clamp(1, 120) as usize;
                self.pick_peaks();
            }
            FootageMsg::AddScene(part) => {
                let Some(length) = self.duration() else {
                    return;
                };
                let long = (self.length as f64).min(length);
                let start = (f64::from(part.clamp(0.0, 1.0)) * length).min(length - long);
                self.add_scene(start.max(0.0), start.max(0.0) + long, 0);
            }
            FootageMsg::SceneStart(id, text) => {
                if let Some(start) = seconds_in(&text) {
                    self.move_scene(id, start);
                }
            }
            FootageMsg::SceneNudge(id, by) => {
                let start = self.scene(id).map(|scene| scene.start);
                if let Some(start) = start {
                    self.move_scene(id, start + f64::from(by));
                }
            }
            FootageMsg::SceneLength(id, by) => {
                let Some(length) = self.duration() else {
                    return;
                };
                if let Some(scene) = self.scenes.iter_mut().find(|scene| scene.id == id) {
                    let long = (scene.end - scene.start + f64::from(by)).clamp(1.0, 600.0);
                    scene.end = (scene.start + long).min(length);
                }
            }
            FootageMsg::RemoveScene(id) => {
                self.scenes.retain(|scene| scene.id != id);
                if let Some(job) = self.jobs.get(&format!("scene-{id}")) {
                    job.cancel.store(true, Ordering::Relaxed);
                }
            }
            FootageMsg::Fetch(card) => {
                self.want(&card, Then::Keep, studio);
            }
            FootageMsg::CutAll => self.all_scenes(studio, &Then::Keep),
            FootageMsg::BinAll => self.all_scenes(studio, &Then::Bin),
            FootageMsg::Preview(card) => {
                self.want(&card, Then::Look, studio);
            }
            FootageMsg::Add(card) => {
                let start = f64::from(studio.playhead.max(0.0));
                self.want(&card, Then::Place(None, start), studio);
            }
            FootageMsg::Bin(card) => {
                self.want(&card, Then::Bin, studio);
            }
            FootageMsg::Page(card) => {
                let page = match card.strip_prefix("tube-") {
                    Some(id) => Some(format!("https://www.youtube.com/watch?v={id}")),
                    None => card
                        .strip_prefix("item-")
                        .and_then(|id| self.item(id))
                        .map(|item| item.page.clone()),
                };
                if let Some(page) = page {
                    visit(&page, studio);
                }
            }
            FootageMsg::Remove(card) => self.remove(&card, studio),
            FootageMsg::Cancel(card) => {
                if let Some(job) = self.jobs.get(&card) {
                    job.cancel.store(true, Ordering::Relaxed);
                }
            }
            FootageMsg::Progress(card, done) => {
                if let Some(job) = self.jobs.get_mut(&card) {
                    job.done = done;
                }
            }
            FootageMsg::Fetched(card, result) => {
                let Some(job) = self.jobs.remove(&card) else {
                    return;
                };
                match result {
                    Ok(path) => {
                        self.read_kept();
                        let here = job.project == project_of(studio);
                        for then in job.then.into_iter().filter(|_| here) {
                            self.finish(&card, &path, then, studio);
                        }
                    }
                    Err(why) => {
                        let (laid, rest): (Vec<Then>, Vec<Then>) = (job.then.into_iter())
                            .partition(|then| matches!(then, Then::Lay { .. }));
                        // Of many laid, the count at the end says it.
                        if !rest.is_empty()
                            && let Some(why) = &why
                        {
                            studio.notify(why, true);
                        }
                        for then in laid {
                            if !self.stand_in(&card, why.as_deref(), &then, studio)
                                && let Then::Lay { run, passage, .. } = then
                            {
                                self.scene_here(run, passage, None, studio);
                            }
                        }
                    }
                }
            }
            FootageMsg::Kept(kept, whole) => {
                let here: HashSet<String> = kept.iter().map(Kept::card).collect();
                self.marked.retain(|card| here.contains(card));
                (self.kept, self.kept_whole) = (kept, whole);
            }
            FootageMsg::Mark(card) => {
                if !self.marked.remove(&card) {
                    self.marked.insert(card);
                }
            }
            FootageMsg::MarkAll(on) => {
                self.marked.clear();
                if on {
                    self.marked = self.kept.iter().map(Kept::card).collect();
                }
            }
            FootageMsg::RemoveMarked => {
                let marked = std::mem::take(&mut self.marked);
                let paths: Vec<PathBuf> = (self.kept.iter())
                    .filter(|kept| marked.contains(&kept.card()))
                    .map(|kept| kept.path.clone())
                    .collect();
                self.throw_out(paths, true, studio);
            }
            FootageMsg::Dropped(names) => {
                let Some(dirs) = self.dirs.as_ref() else {
                    return;
                };
                if studio.prefs.footage_keep_dropped {
                    return;
                }
                let folder = stock::folder(dirs);
                let paths = (names.iter())
                    .flat_map(|name| ["files", "youtube"].map(|part| folder.join(part).join(name)))
                    .collect();
                self.throw_out(paths, false, studio);
            }
            FootageMsg::DropBoth(on) => {
                studio.prefs.footage_keep_dropped = !on;
                studio.prefs.save(&studio.host.dirs);
            }
            FootageMsg::Room(nth) => {
                studio.prefs.footage_room = Some(nth.clamp(0, ROOMS.len() as i32 - 1) as u8);
                studio.prefs.save(&studio.host.dirs);
                self.tidy(studio);
            }
            FootageMsg::ClearKept => self.clear_kept(studio),
            FootageMsg::MoveKept => {
                let title = t("footage.moveKept");
                let now = (self.dirs.as_ref())
                    .map(|dirs| stock::folder(dirs).to_string_lossy().into_owned())
                    .unwrap_or_default();
                apart(
                    move || crate::platform::pick_folder(&title, &now),
                    |studio, picked| {
                        if let Some(to) = picked {
                            studio.handle(Msg::Footage(FootageMsg::MoveTo(to)));
                        }
                    },
                );
            }
            FootageMsg::MoveTo(to) => {
                const NAME: &str = "Concat footage";
                let Some(dirs) = self.dirs.clone() else {
                    return;
                };
                let to = if to.ends_with(NAME) {
                    to
                } else {
                    to.join(NAME)
                };
                studio.close_source();
                studio.notify(&t("footage.moving"), false);
                apart(
                    move || {
                        let moved = stock::move_to(&dirs, &to);
                        (to, moved)
                    },
                    |studio, (to, moved)| {
                        studio.handle(Msg::Footage(FootageMsg::Moved(to, moved)));
                    },
                );
            }
            FootageMsg::Moved(to, moved) => {
                match moved {
                    Ok(()) => {
                        let to = to.to_string_lossy().into_owned();
                        studio.notify(&tf("footage.moved", &[&to]), false);
                        studio.prefs.footage_folder = Some(to);
                        studio.prefs.save(&studio.host.dirs);
                    }
                    Err(why) => studio.notify(&tf("footage.movedNot", &[&why]), true),
                }
                self.read_kept();
                self.tidy(studio);
            }
            FootageMsg::Weighed(weight, gone) => {
                self.weight = weight;
                if gone > 0 {
                    let gone = format!("{:.1}", gone as f64 / 1e9);
                    studio.notify(&tf("footage.cleared", &[&gone]), false);
                }
            }
            FootageMsg::Picture(key, picture) => {
                // One that would not come is not asked for again.
                let picture = picture.as_ref().map(crate::host::image_of);
                (self.pictures.borrow_mut()).insert(key, picture.unwrap_or_default());
            }
            FootageMsg::Adopted(
                Then::Lay {
                    run,
                    passage,
                    start,
                    seconds,
                },
                result,
            ) => {
                let scene = match result {
                    Ok(media) => Some(script::Laid {
                        media,
                        start,
                        seconds,
                    }),
                    Err(why) => {
                        log::warn!("footage: a scene did not reach the project: {why}");
                        None
                    }
                };
                self.scene_here(run, passage, scene, studio);
            }
            FootageMsg::Adopted(then, result) => match result {
                Ok(media) => studio.take_footage(media, then),
                Err(why) => studio.notify(&why, true),
            },
        }
    }

    fn duration(&self) -> Option<f64> {
        (self.details.as_ref())
            .map(|details| details.video.duration)
            .filter(|length| *length > 0.0)
    }

    fn scene(&self, id: i32) -> Option<&Scene> {
        self.scenes.iter().find(|scene| scene.id == id)
    }

    fn move_scene(&mut self, id: i32, start: f64) {
        let Some(length) = self.duration() else {
            return;
        };
        if let Some(scene) = self.scenes.iter_mut().find(|scene| scene.id == id) {
            let long = scene.end - scene.start;
            // To a tenth: what the page shows is what is cut.
            let start = (start.clamp(0.0, (length - long).max(0.0)) * 10.0).round() / 10.0;
            (scene.start, scene.end) = (start, start + long);
        }
    }

    fn add_scene(&mut self, start: f64, end: f64, peak: usize) {
        let start = (start * 10.0).round() / 10.0;
        let end = (end * 10.0).round() / 10.0;
        self.scenes.push(Scene {
            id: self.next_scene,
            start,
            end,
            peak,
        });
        self.next_scene += 1;
    }

    /// The peaks marked anew; the scenes added by hand stay.
    fn pick_peaks(&mut self) {
        let Some(details) = self.details.clone() else {
            return;
        };
        self.scenes.retain(|scene| scene.peak == 0);
        let found = footage::peaks(
            &details.heat,
            details.video.duration,
            self.peaks,
            self.length as f64,
        );
        for (nth, (start, end)) in found.into_iter().enumerate() {
            self.add_scene(start, end, nth + 1);
        }
    }

    fn forget_results(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.serial += 1;
        self.busy = false;
        self.asked = false;
        self.items.clear();
        self.videos.clear();
        self.more = false;
        self.note.clear();
        self.opening = None;
        self.details = None;
        self.scenes.clear();
        self.setup = None;
        // What was waiting to be drawn is no longer looked at.
        if let Ok(mut queue) = self.queue.lock() {
            for (key, _) in queue.drain(..) {
                self.wanted.borrow_mut().remove(&key);
            }
        }
    }

    /// The same search with another setting, if one was made.
    fn again(&mut self, studio: &mut Studio) {
        if self.asked || (self.source().is_some() && !self.words.trim().is_empty()) {
            self.search(studio, false);
        }
    }

    fn search(&mut self, studio: &mut Studio, more: bool) {
        let Some(dirs) = self.dirs.clone() else {
            return;
        };
        let words = self.words.trim().to_owned();
        let channel = self.channel.trim().to_owned();
        if words.is_empty() && (self.shelf != 0 || channel.is_empty()) {
            return;
        }
        if more {
            if self.busy {
                return;
            }
            self.page += 1;
        } else {
            self.forget_results();
            self.page = 1;
        }
        self.serial += 1;
        self.asked = true;
        let serial = self.serial;
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = Arc::clone(&stop);
        if let Some(source) = self.source() {
            let query = Query {
                source,
                kind: self.kind(),
                words,
                shape: [Shape::Any, Shape::Landscape, Shape::Portrait][self.shape.min(2)],
                page: self.page,
                key: String::new(),
            };
            let keys = keys_of(studio, source);
            if source.key_page().is_some() && keys.is_empty() {
                self.keyless = true;
                return;
            }
            self.busy = true;
            apart(
                move || {
                    stock::search_by(&query, &keys).map_err(|trouble| stock_words(source, &trouble))
                },
                move |studio, result| {
                    studio.handle(Msg::Footage(FootageMsg::Found(serial, result)));
                },
            );
            return;
        }
        let search = Search {
            words,
            channel,
            form: [Form::Any, Form::Long, Form::Shorts][self.form.min(2)],
            age: [Age::Any, Age::Week, Age::Month, Age::Year][self.age.min(3)],
            order: [Order::Relevance, Order::Views][self.order.min(1)],
            commons: self.commons,
            hd: false,
            count: self.page * VIDEOS,
        };
        self.busy = true;
        apart(
            move || {
                let kit = the_kit(&dirs, false, &stop)?;
                footage::search(&kit, &search, &stop).or_else(|trouble| {
                    // An old yt-dlp is the likeliest reason of all.
                    if !matches!(trouble, footage::Trouble::Other(_)) {
                        return Err(video_words(&trouble));
                    }
                    let kit = the_kit(&dirs, true, &stop)?;
                    footage::search(&kit, &search, &stop).map_err(|trouble| video_words(&trouble))
                })
            },
            move |studio, result| {
                studio.handle(Msg::Footage(FootageMsg::Videos(serial, result)));
            },
        );
    }

    fn open_video(&mut self, video: Video) {
        let Some(dirs) = self.dirs.clone() else {
            return;
        };
        self.stop.store(true, Ordering::Relaxed);
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = Arc::clone(&stop);
        self.busy = true;
        self.details = None;
        self.scenes.clear();
        self.note.clear();
        self.hover = None;
        let id = video.id.clone();
        self.opening = Some(video);
        let named = id.clone();
        apart(
            move || {
                let kit = the_kit(&dirs, false, &stop)?;
                footage::inspect(&kit, &id, &stop)
                    .or_else(|trouble| {
                        if !matches!(trouble, footage::Trouble::Other(_)) {
                            return Err(video_words(&trouble));
                        }
                        let kit = the_kit(&dirs, true, &stop)?;
                        footage::inspect(&kit, &id, &stop).map_err(|trouble| video_words(&trouble))
                    })
                    .map(Arc::new)
            },
            move |studio, result| {
                studio.handle(Msg::Footage(FootageMsg::Opened(named, result)));
            },
        );
    }

    fn all_scenes(&mut self, studio: &mut Studio, then: &Then) {
        let cards: Vec<String> = (self.scenes.iter())
            .map(|scene| format!("scene-{}", scene.id))
            .collect();
        for card in cards {
            if *then != Then::Keep || self.file_of(&card).is_none() {
                self.want(&card, then.clone(), studio);
            }
        }
    }

    /// The scene a card is, and the video it is of: one of the open
    /// video's, or a script's.
    fn cut_of(&self, card: &str) -> Option<(Scene, Arc<Details>)> {
        match card.strip_prefix("scene-") {
            Some(id) => {
                let scene = self.scene(id.parse().ok()?)?.clone();
                Some((scene, Arc::clone(self.details.as_ref()?)))
            }
            None => self.script_cut(card),
        }
    }

    /// An item of a free library, of the search or offered for a script.
    fn item(&self, id: &str) -> Option<&Item> {
        (self.items.iter())
            .find(|item| item.id == id)
            .or_else(|| self.script_item(id))
    }

    /// The file a card stands for, when it is here whole.
    fn file_of(&self, card: &str) -> Option<PathBuf> {
        let dirs = self.dirs.as_ref()?;
        let path = if let Some((scene, details)) = self.cut_of(card) {
            footage::path_of(dirs, &details.video, scene.start, scene.end, self.most())
        } else if let Some(id) = card.strip_prefix("item-") {
            let item = self.item(id)?;
            stock::path_of(dirs, item, self.most(), false)
        } else {
            let kept = self.kept.iter().find(|kept| kept.card() == card)?;
            kept.path.clone()
        };
        path.is_file().then_some(path)
    }

    /// A card's name, length and whether it moves, for a drag.
    pub fn summary(&self, card: &str) -> Option<(String, f64, bool)> {
        if let Some((scene, details)) = self.cut_of(card) {
            return Some((details.video.title.clone(), scene.end - scene.start, true));
        }
        if let Some(id) = card.strip_prefix("item-") {
            let item = self.item(id)?;
            let video = item.kind == Kind::Video;
            let long = if !video {
                STILL
            } else if item.duration > 0.0 {
                item.duration
            } else {
                10.0
            };
            return Some((item.title.clone(), long, video));
        }
        let kept = self.kept.iter().find(|kept| kept.card() == card)?;
        let long = if kept.video { kept.duration } else { STILL };
        Some((kept.name.clone(), long, kept.video))
    }

    /// Does `then` with a card's thing, fetching it first when it is not
    /// here.
    /// Whether there was anything to fetch.
    pub fn want(&mut self, card: &str, then: Then, studio: &mut Studio) -> bool {
        self.dirty.set(true);
        if then != Then::Keep && studio.session.is_none() {
            studio.notify(&t("sounds.openProjectFirst"), true);
            return false;
        }
        if let Some(path) = self.file_of(card) {
            self.finish(card, &path, then, studio);
            return true;
        }
        // To look at a film of a free shelf, its smallest copy will do.
        let small = then == Then::Look && card.starts_with("item-");
        let job = if small {
            format!("look-{card}")
        } else {
            card.to_owned()
        };
        if let Some(held) = self.jobs.get_mut(&job) {
            if !held.then.contains(&then) {
                held.then.push(then);
            }
            return true;
        }
        let Some(dirs) = self.dirs.clone() else {
            return false;
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let lines = self.most();
        let work: Box<dyn FnOnce() -> Result<PathBuf, Failed> + Send> =
            if let Some(id) = card.strip_prefix("item-") {
                let Some(item) = self.item(id).cloned() else {
                    return false;
                };
                let (cancel, job) = (Arc::clone(&cancel), job.clone());
                Box::new(move || {
                    in_turn(&cancel, || {
                        get_item(&dirs, &item, lines, small, &cancel, &job)
                    })
                })
            } else if let Some((scene, details)) = self.cut_of(card) {
                let (cancel, job) = (Arc::clone(&cancel), job.clone());
                Box::new(move || {
                    in_turn(&cancel, || {
                        get_scene(&dirs, &details, &scene, lines, &cancel, &job)
                    })
                })
            } else {
                return false;
            };
        if matches!(then, Then::Place(..)) {
            studio.notify(&t("footage.fetchingToPlace"), false);
        }
        self.jobs.insert(
            job.clone(),
            Job {
                done: 0.0,
                then: vec![then],
                cancel,
                project: project_of(studio),
            },
        );
        apart(work, move |studio, result| {
            studio.handle(Msg::Footage(FootageMsg::Fetched(job, result)));
        });
        true
    }

    /// The thing is at `path`: `then`.
    fn finish(&self, card: &str, path: &Path, then: Then, studio: &mut Studio) {
        match then {
            Then::Keep => {}
            Then::Look => {
                let card = card.strip_prefix("look-").unwrap_or(card);
                let name = self
                    .summary(card)
                    .map(|(name, ..)| name)
                    .unwrap_or_default();
                studio.preview_file(card, &name, path);
            }
            Then::Bin | Then::Place(..) | Then::Lay { .. } => adopt(path.to_owned(), then, studio),
        }
    }

    fn remove(&mut self, card: &str, studio: &mut Studio) {
        let Some(at) = self.kept.iter().position(|kept| kept.card() == card) else {
            return;
        };
        if (studio.source.as_ref()).is_some_and(|source| source.card == card) {
            studio.close_source();
        }
        let path = self.kept[at].path.clone();
        match std::fs::remove_file(&path) {
            Ok(()) => {
                let _ = std::fs::remove_file(credit_of(&path));
                let kept = self.kept.remove(at);
                studio.notify(&tf("sounds.removed", &[&kept.name]), false);
            }
            Err(error) => studio.notify(&error.to_string(), true),
        }
    }

    /// Lets the oldest of the library go where it takes more room than it may,
    /// and says how much it takes.
    fn tidy(&self, studio: &Studio) {
        let Some(dirs) = self.dirs.clone() else {
            return;
        };
        let most = ROOMS[room_of(studio)] * 1_000_000_000;
        apart(
            move || {
                // What came in the last hours may still be on its way.
                let fresh = std::time::Duration::from_secs(6 * 3600);
                let gone = if most > 0 {
                    stock::clear_to(&dirs, most, fresh)
                } else {
                    0
                };
                (stock::weight(&dirs), gone)
            },
            |studio, (weight, gone)| {
                studio.handle(Msg::Footage(FootageMsg::Weighed(weight, gone)));
            },
        );
    }

    /// All of the library gone, and of the open project's own what nothing in
    /// it is made of any more.
    fn clear_kept(&mut self, studio: &mut Studio) {
        let Some(dirs) = self.dirs.clone() else {
            return;
        };
        studio.close_source();
        self.kept.clear();
        self.kept_whole = 0;
        self.marked.clear();
        if let Some(session) = studio.session.as_ref() {
            // What nothing in the project names but the list of its media.
            let written = concat_doc::file::write(&session.document());
            let idle: Vec<MediaId> = (studio.footage_media().into_iter())
                .map(|(id, _)| id)
                .filter(|id| written.matches(&format!("\"{id}\"")).count() == 1)
                .collect();
            studio.drop_media(idle.into_iter());
        }
        let used: HashSet<PathBuf> = if studio.session.is_some() {
            (crate::doc_view::bin(studio.committed()))
                .map(|(_, media)| PathBuf::from(&media.path))
                .collect()
        } else {
            HashSet::new()
        };
        let own =
            (studio.session.as_ref()).map(|session| PathBuf::from(session.path()).join("footage"));
        apart(
            move || {
                let mut gone = stock::clear_to(&dirs, 0, std::time::Duration::ZERO);
                let files = own.and_then(|own| std::fs::read_dir(own).ok());
                for entry in files.into_iter().flatten().flatten() {
                    let path = entry.path();
                    let film = (path.extension().and_then(|end| end.to_str()))
                        .is_some_and(|end| ["mp4", "webm", "jpg", "jpeg", "png"].contains(&end));
                    let size = entry.metadata().map_or(0, |about| about.len());
                    if film && !used.contains(&path) && std::fs::remove_file(&path).is_ok() {
                        gone += size;
                    }
                }
                (stock::weight(&dirs), gone)
            },
            |studio, (weight, gone)| {
                studio.handle(Msg::Footage(FootageMsg::Weighed(weight, gone)));
            },
        );
    }

    fn read_kept(&self) {
        let Some(dirs) = self.dirs.clone() else {
            return;
        };
        apart(
            move || kept_in(&dirs),
            |studio, (kept, whole)| studio.handle(Msg::Footage(FootageMsg::Kept(kept, whole))),
        );
    }

    /// Takes `paths` out of the library, those of them that are there. A
    /// project keeps its own, so nothing goes from one.
    fn throw_out(&mut self, paths: Vec<PathBuf>, told: bool, studio: &mut Studio) {
        let (mut gone, mut stuck) = (0, None);
        for path in paths.iter().filter(|path| path.is_file()) {
            let card = format!("kept-{:016x}", marked(path));
            if (studio.source.as_ref()).is_some_and(|source| source.card == card) {
                studio.close_source();
            }
            match std::fs::remove_file(path) {
                Ok(()) => {
                    let _ = std::fs::remove_file(credit_of(path));
                    gone += 1;
                }
                Err(error) => stuck = Some(error.to_string()),
            }
        }
        if let Some(why) = stuck {
            studio.notify(&why, true);
        } else if told && gone > 0 {
            studio.notify(&tf("footage.markedGone", &[&gone]), false);
        }
        if gone > 0 {
            self.kept.retain(|kept| !paths.contains(&kept.path));
            self.read_kept();
            self.tidy(studio);
        }
    }

    /// Asks a free library for one picture with each of `keys`.
    fn try_library(&mut self, service: i32, source: Source, keys: Vec<String>) {
        if keys.is_empty() {
            self.tried = (service, t("footage.relayMissing"));
            return;
        }
        self.trying = true;
        self.tried = (service, String::new());
        apart(
            move || {
                let many = keys.len() > 1;
                let said = (keys.into_iter().enumerate()).map(|(nth, key)| {
                    let asked = stock::search(&Query {
                        source,
                        kind: Kind::Photo,
                        words: "tree".into(),
                        shape: Shape::default(),
                        page: 1,
                        key,
                    });
                    let said = match asked {
                        Ok(_) => t("footage.libraryKeyWorks"),
                        Err(why) => {
                            stock_words(source, &why).unwrap_or_else(|| t("footage.keyRefused"))
                        }
                    };
                    if many {
                        format!("{}. {said}", nth + 1)
                    } else {
                        said
                    }
                });
                said.collect::<Vec<_>>().join("\n")
            },
            move |studio, said| {
                studio.handle(Msg::Footage(FootageMsg::KeysAnswered(service, said)));
            },
        );
    }

    // ── what the page shows ──

    /// The picture `key` names, or nothing yet: it is then asked for.
    fn picture(&self, key: &str, from: impl FnOnce() -> Option<From>) -> slint::Image {
        if let Some(picture) = self.pictures.borrow().get(key) {
            return picture.clone();
        }
        if self.wanted.borrow_mut().insert(key.to_owned())
            && let (Some(from), Some(dirs)) = (from(), self.dirs.clone())
        {
            if let Ok(mut queue) = self.queue.lock() {
                queue.push_back((key.to_owned(), from));
            }
            draw(&self.queue, &self.drawing, &dirs);
        }
        slint::Image::default()
    }

    /// The picture of the open video at `seconds`.
    fn picture_at(&self, seconds: f64) -> slint::Image {
        (self.details.as_ref()).map_or_else(slint::Image::default, |details| {
            self.picture_of(details, seconds)
        })
    }

    /// The picture of `details`' video at `seconds`.
    fn picture_of(&self, details: &Details, seconds: f64) -> slint::Image {
        // Every place along one picture is that picture.
        let key = (details.board.as_ref())
            .map(|board| format!("board-{}-{}", details.video.id, board.nth(seconds)));
        match key {
            Some(key) => self.picture(&key, || Some(From::Board(details.board.clone()?, seconds))),
            None => self.thumb(&details.video),
        }
    }

    fn thumb(&self, video: &Video) -> slint::Image {
        self.picture(&format!("video-{}", video.id), || {
            Some(From::Url(video.thumb()))
        })
    }

    fn progress(&self, card: &str) -> f32 {
        self.jobs
            .get(card)
            .or_else(|| self.jobs.get(&format!("look-{card}")))
            .map_or(-1.0, |job| job.done)
    }

    /// The cards: a free shelf's results, or what is kept.
    pub fn cards(&self) -> Vec<FootageCardData> {
        if self.shelf == KEPT {
            return (self.kept.iter())
                .map(|kept| {
                    let card = kept.card();
                    FootageCardData {
                        thumb: self.picture(&card, || {
                            let at = (kept.duration / 3.0).min(2.0);
                            Some(From::File(
                                kept.path.clone(),
                                if kept.video { at } else { 0.0 },
                            ))
                        }),
                        id: card.into(),
                        name: kept.name.as_str().into(),
                        detail: SharedString::new(),
                        duration: kept.duration as f32,
                        video: kept.video,
                        ready: true,
                        kept: true,
                        chosen: self.marked.contains(&kept.card()),
                        tube: false,
                        progress: -1.0,
                    }
                })
                .collect();
        }
        if self.shelf == SCRIPT {
            return self.script_cards();
        }
        if self.shelf > KEPT {
            return Vec::new();
        }
        self.items.iter().map(|item| self.item_card(item)).collect()
    }

    fn item_card(&self, item: &Item) -> FootageCardData {
        let card = format!("item-{}", item.id);
        let detail = match (item.author.as_str(), item.license.as_str()) {
            ("", license) => license.to_owned(),
            (author, license) if license.starts_with("CC") => format!("{author} · {license}"),
            (author, _) => author.to_owned(),
        };
        FootageCardData {
            thumb: self.picture(&card, || Some(From::Url(item.thumb.clone()))),
            name: item.title.as_str().into(),
            detail: detail.into(),
            duration: item.duration as f32,
            video: item.kind == Kind::Video,
            ready: self.file_of(&card).is_some(),
            kept: false,
            chosen: false,
            tube: false,
            progress: self.progress(&card),
            id: card.into(),
        }
    }

    /// The videos a search found.
    pub fn video_rows(&self) -> Vec<FootageVideoData> {
        (self.videos.iter())
            .map(|video| FootageVideoData {
                id: video.id.as_str().into(),
                title: video.title.as_str().into(),
                detail: about(video).into(),
                duration: clock(video.duration, false).into(),
                short: video.short,
                thumb: self.thumb(video),
            })
            .collect()
    }

    /// The scenes, in the order they are in the video.
    pub fn scene_rows(&self) -> Vec<FootageSceneData> {
        let mut scenes: Vec<&Scene> = self.scenes.iter().collect();
        scenes.sort_by(|a, b| a.start.total_cmp(&b.start));
        (scenes.into_iter())
            .map(|scene| {
                let card = format!("scene-{}", scene.id);
                FootageSceneData {
                    id: scene.id,
                    peak: scene.peak as i32,
                    start: clock(scene.start, true).into(),
                    end: clock(scene.end, true).into(),
                    length: (scene.end - scene.start) as f32,
                    thumb: self.picture_at((scene.start + scene.end) / 2.0),
                    ready: self.file_of(&card).is_some(),
                    progress: self.progress(&card),
                    card: card.into(),
                }
            })
            .collect()
    }

    /// The scenes over the graph, as parts of its width.
    pub fn marks(&self) -> Vec<HeatMarkData> {
        let Some(length) = self.duration() else {
            return Vec::new();
        };
        (self.scenes.iter())
            .map(|scene| HeatMarkData {
                at: (scene.start / length) as f32,
                width: ((scene.end - scene.start) / length) as f32,
                peak: scene.peak as i32,
            })
            .collect()
    }

    /// Hands the page everything but its rows.
    pub fn publish(&self, page: &crate::ui::Footage<'_>, studio: &Studio) {
        page.set_shelf(self.shelf as i32);
        self.publish_script(page, studio);
        page.set_kept_count(self.kept_whole as i32);
        page.set_marked(self.marked.len() as i32);
        page.set_drop_both(!studio.prefs.footage_keep_dropped);
        self.publish_share(page, studio);
        page.set_busy(self.busy);
        page.set_asked(self.asked);
        page.set_note(self.note.as_str().into());
        page.set_more(self.more);
        page.set_setup(self.setup.unwrap_or(-1.0));
        page.set_first_use(self.dirs.as_ref().is_some_and(|dirs| !footage::ready(dirs)));
        page.set_kind(i32::from(self.kind == Kind::Photo));
        page.set_shape(self.shape as i32);
        page.set_lines(self.lines as i32);
        page.set_form(self.form as i32);
        page.set_age(self.age as i32);
        page.set_order(self.order as i32);
        page.set_commons(self.commons);
        let source = self.source();
        page.set_keyless(self.keyless);
        page.set_gemini_keys(key_rows(studio, Service::Gemini));
        page.set_bought_keys(key_rows(studio, Service::GeminiPaid));
        page.set_relay_keys(key_rows(studio, Service::GeminiRelay));
        page.set_relay_base(
            (studio.prefs.gemini_relay_base.clone())
                .unwrap_or_default()
                .into(),
        );
        page.set_relay_models(studio.prefs.gemini_relay_models.as_str().into());
        page.set_relay_hard(studio.prefs.gemini_relay_hard.as_str().into());
        let [free, paid, relay] = studio.prefs.gemini_off.map(|off| !off);
        page.set_uses_free(free);
        page.set_uses_bought(paid);
        page.set_uses_relay(relay);
        page.set_keys_order(i32::from(studio.prefs.gemini_order.min(2)));
        page.set_keys_off(
            studio.prefs.gemini().is_empty()
                && [Service::Gemini, Service::GeminiPaid, Service::GeminiRelay]
                    .iter()
                    .any(|service| !studio.prefs.keys(*service).is_empty()),
        );
        page.set_keys_spent(spent().into());
        page.set_trying(self.trying);
        page.set_tried(self.tried.1.as_str().into());
        page.set_tried_service(self.tried.0);
        page.set_pexels_keys(key_rows(studio, Service::Pexels));
        page.set_pixabay_keys(key_rows(studio, Service::Pixabay));
        page.set_room_taken(format!("{:.1}", self.weight as f64 / 1e9).into());
        page.set_room_place(
            (self.dirs.as_ref())
                .map(|dirs| stock::folder(dirs).to_string_lossy().into_owned())
                .unwrap_or_default()
                .into(),
        );
        page.set_room_most(room_of(studio) as i32);
        page.set_has_video(source.is_none_or(Source::has_video));
        page.set_source(source.map_or("", Source::name).into());
        page.set_opened(self.opening.is_some());
        page.set_loaded(self.details.is_some());
        page.set_peaks(self.peaks as i32);
        page.set_length(self.length as i32);
        if let Some(video) = &self.opening {
            page.set_title(video.title.as_str().into());
            page.set_detail(about(video).into());
        }
        if let Some(details) = &self.details {
            page.set_graph(self.graph_of(details));
            page.set_duration(clock(details.video.duration, false).into());
            page.set_shared(details.license.contains("Creative Commons"));
        } else {
            page.set_graph(SharedString::new());
        }
        match self.hover {
            Some(at) => {
                page.set_hover_time(clock(at, true).into());
                page.set_hover_picture(self.picture_at(at));
            }
            None => {
                page.set_hover_time(SharedString::new());
                let picture = self.opening.as_ref().map(|video| self.thumb(video));
                page.set_hover_picture(picture.unwrap_or_default());
            }
        }
    }

    /// The passages, for the shelf that has them.
    pub fn passages(&self) -> Vec<crate::ui::PassageData> {
        if self.shelf == SCRIPT {
            self.passage_rows()
        } else {
            Vec::new()
        }
    }

    fn graph_of(&self, details: &Details) -> SharedString {
        let mut held = self.graph.borrow_mut();
        match held.as_ref() {
            Some((id, graph)) if *id == details.video.id => graph.clone(),
            _ => {
                let graph = SharedString::from(graph(&details.heat, details.video.duration));
                *held = Some((details.video.id.clone(), graph.clone()));
                graph
            }
        }
    }
}

/// The graph as a filled path in a 1x1 box.
fn graph(heat: &[Heat], duration: f64) -> String {
    if heat.is_empty() || duration <= 0.0 {
        return String::new();
    }
    let mut path = String::from("M 0 1");
    for part in heat {
        let x = ((part.start + part.end) / 2.0 / duration).clamp(0.0, 1.0);
        path.push_str(&format!(" L {x:.4} {:.4}", 1.0 - part.value * 0.94));
    }
    path.push_str(" L 1 1 Z");
    path
}

/// `h:mm:ss`, or `m:ss`; with the tenth where there is one and it is asked
/// for.
fn clock(seconds: f64, tenths: bool) -> String {
    let all = (seconds.max(0.0) * 10.0).round() as u64;
    let (whole, tenth) = if tenths {
        (all / 10, all % 10)
    } else {
        (seconds.max(0.0) as u64, 0)
    };
    let (hours, minutes, seconds) = (whole / 3600, whole / 60 % 60, whole % 60);
    let mut text = if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    };
    if tenth > 0 {
        text.push_str(&format!(".{tenth}"));
    }
    text
}

/// The moment `text` names: `83`, `1:23`, `1:02:03.5`.
fn seconds_in(text: &str) -> Option<f64> {
    let mut whole = 0.0;
    let parts: Vec<&str> = text.trim().split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    for part in parts {
        let part: f64 = part.trim().replace(',', ".").parse().ok()?;
        if !(0.0..1e6).contains(&part) {
            return None;
        }
        whole = whole * 60.0 + part;
    }
    Some(whole)
}

/// Whose a video is, and how many have seen it.
fn about(video: &Video) -> String {
    let views = match video.views {
        0 => String::new(),
        views if views < 1000 => views.to_string(),
        views if views < 1_000_000 => format!("{:.1}K", views as f64 / 1e3),
        views if views < 1_000_000_000 => format!("{:.1}M", views as f64 / 1e6),
        views => format!("{:.1}B", views as f64 / 1e9),
    };
    let views = if views.is_empty() {
        views
    } else {
        tf("footage.views", &[&views])
    };
    [video.channel.clone(), views]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

fn visit(page: &str, studio: &mut Studio) {
    if let Err(why) = crate::platform::open_link(page) {
        log::warn!("footage: the browser would not open: {why}");
        studio.warn(&t("footage.noBrowser"));
    }
}

fn project_of(studio: &Studio) -> Option<String> {
    (studio.session.as_ref()).map(|session| session.path().to_owned())
}

/// Runs `work` on a thread of its own and hands its answer to `then` on the
/// window's. What this page does is wait on the network, for minutes at a
/// time: on the long jobs' lane, a single worker on a small machine, a cut
/// would hold up the next search, and an export both.
fn apart<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
    then: impl FnOnce(&mut Studio, T) + Send + 'static,
) {
    let started = std::thread::Builder::new()
        .name("footage".into())
        .spawn(move || {
            let answer = work();
            crate::host::on_ui(move |studio, _, _| then(studio, answer));
        });
    if let Err(error) = started {
        log::error!("footage: no thread to work on: {error}");
    }
}

/// How many cuts and fetches go at once: YouTube is asked for no more, and
/// the processor has room left to edit with.
fn abreast() -> usize {
    let cores = std::thread::available_parallelism().map_or(4, usize::from);
    (cores / 2).clamp(2, 4)
}

/// Runs `work` once fewer than [`abreast`] others are, unless it was
/// stopped before its turn came.
fn in_turn<T>(cancel: &AtomicBool, work: impl FnOnce() -> Result<T, Failed>) -> Result<T, Failed> {
    static RUNNING: Mutex<usize> = Mutex::new(0);
    static ROOM: std::sync::Condvar = std::sync::Condvar::new();
    /// Gives the turn up even when the work panics.
    struct Turn;
    impl Drop for Turn {
        fn drop(&mut self) {
            *RUNNING.lock().unwrap_or_else(|held| held.into_inner()) -= 1;
            ROOM.notify_one();
        }
    }
    let mut running = RUNNING.lock().unwrap_or_else(|held| held.into_inner());
    while *running >= abreast() {
        running = ROOM.wait(running).unwrap_or_else(|held| held.into_inner());
    }
    *running += 1;
    drop(running);
    let _turn = Turn;
    if cancel.load(Ordering::Relaxed) {
        return Err(None);
    }
    work()
}

/// Whose keys `source` opens with, for one that wants a key.
fn service_of(source: Source) -> Option<Service> {
    match source {
        Source::Pexels => Some(Service::Pexels),
        Source::Pixabay => Some(Service::Pixabay),
        _ => None,
    }
}

/// The keys the settings hold for `source`.
fn keys_of(studio: &Studio, source: Source) -> Vec<String> {
    service_of(source).map_or_else(Vec::new, |service| studio.prefs.keys(service))
}

/// A service's keys as the page shows them: the end of each, and whether it
/// was turned away.
fn key_rows(studio: &Studio, service: Service) -> slint::ModelRc<KeyData> {
    let rows: Vec<KeyData> = (studio.prefs.keys(service).iter())
        .map(|key| {
            let from = key.len().saturating_sub(4);
            KeyData {
                tail: format!("•••• {}", key.get(from..).unwrap_or_default()).into(),
                refused: concat_host::keys::refused(key),
            }
        })
        .collect();
    slint::ModelRc::new(slint::VecModel::from(rows))
}

/// A free shelf's trouble in the interface's words; none for a key wanted,
/// which the page asks for.
fn stock_words(source: Source, trouble: &stock::Trouble) -> Failed {
    Some(match trouble {
        stock::Trouble::Key => return None,
        stock::Trouble::Busy => tf("footage.busy", &[&source.name()]),
        stock::Trouble::Offline(why) => tf("footage.offline", &[&source.name(), why]),
        stock::Trouble::Other(why) => tf("footage.failed", &[&source.name(), why]),
    })
}

/// The same for YouTube; none for one that was stopped.
fn video_words(trouble: &footage::Trouble) -> Failed {
    Some(match trouble {
        footage::Trouble::Cancelled => return None,
        footage::Trouble::Verify => t("footage.verify"),
        footage::Trouble::Unavailable => t("footage.unavailable"),
        footage::Trouble::Busy => tf("footage.busy", &[&"YouTube"]),
        footage::Trouble::Offline(why) => tf("footage.offline", &[&"YouTube", why]),
        footage::Trouble::NoCutter => t("footage.noCutter"),
        footage::Trouble::Other(why) => tf("footage.failed", &[&"YouTube", why]),
    })
}

/// The programs, telling the page how far a fetch of them is.
fn the_kit(dirs: &AppDirs, renew: bool, stop: &AtomicBool) -> Result<footage::Kit, Failed> {
    let mut told = false;
    let kit = footage::kit(dirs, renew, stop, &mut |received, total| {
        told = true;
        let done = if total > 0 {
            (received as f32 / total as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        crate::host::on_ui(move |studio, _, _| {
            studio.handle(Msg::Footage(FootageMsg::Setup(Some(done))));
        });
    });
    if told {
        crate::host::on_ui(|studio, _, _| {
            studio.handle(Msg::Footage(FootageMsg::Setup(None)));
        });
    }
    kit.map_err(|trouble| video_words(&trouble))
}

/// Tells the page how far `job` is, a hundredth at a time.
fn teller(job: &str) -> impl FnMut(f32) + use<> {
    let job = job.to_owned();
    let mut told = -1.0_f32;
    move |done| {
        if (done - told).abs() >= 0.01 {
            told = done;
            let job = job.clone();
            crate::host::on_ui(move |studio, _, _| {
                studio.handle(Msg::Footage(FootageMsg::Progress(job, done)));
            });
        }
    }
}

fn get_item(
    dirs: &AppDirs,
    item: &Item,
    lines: u32,
    small: bool,
    cancel: &AtomicBool,
    job: &str,
) -> Result<PathBuf, Failed> {
    let mut tell = teller(job);
    let lines = if small { 480 } else { lines };
    let path = stock::fetch(dirs, item, lines, small, cancel, &mut |received, total| {
        if total > 0 {
            tell((received as f32 / total as f32).clamp(0.0, 1.0));
        }
    })
    .map_err(|halt| match halt {
        Halt::Cancelled => None,
        Halt::Failed(why) => Some(tf("sounds.downloadFailed", &[&item.title, &why])),
    })?;
    if !small {
        note_credit(&path, &item.author, &item.license, &item.page);
    }
    Ok(path)
}

fn get_scene(
    dirs: &AppDirs,
    details: &Details,
    scene: &Scene,
    lines: u32,
    cancel: &AtomicBool,
    job: &str,
) -> Result<PathBuf, Failed> {
    let mut tell = teller(job);
    let span = (scene.start, scene.end);
    let once = |details: &Details, tell: &mut dyn FnMut(f32)| {
        // One chosen here is moved into its shot; one marked by hand is
        // where it was marked.
        if scene.id < 0 {
            footage::cut_within(dirs, details, span, lines, cancel, tell)
        } else {
            footage::cut(dirs, details, span, lines, cancel, tell)
        }
    };
    let first = if details.fresh() {
        once(details, &mut tell)
    } else {
        Err(footage::Trouble::Offline(String::new()))
    };
    // The files' addresses last some hours, and YouTube turns one down now
    // and then: asked for anew, once.
    let path = match first {
        Err(footage::Trouble::Offline(why)) if details.video.still.is_none() => {
            log::info!("footage: asking for the video's addresses again: {why}");
            let kit = the_kit(dirs, false, cancel)?;
            footage::inspect(&kit, &details.video.id, cancel).and_then(|mut fresh| {
                fresh.video.crop = details.video.crop;
                fresh.video.slow = details.video.slow;
                fresh.video.title.clone_from(&details.video.title);
                once(&fresh, &mut tell)
            })
        }
        other => other,
    }
    .map_err(|trouble| video_words(&trouble))?;
    let license = if let Some(still) = &details.video.still {
        &still.license
    } else if details.license.is_empty() {
        "YouTube"
    } else {
        &details.license
    };
    note_credit(
        &path,
        &details.video.channel,
        license,
        &details.page(scene.start),
    );
    Ok(path)
}

/// A scene chosen by the app cut before it is told of, to be looked at:
/// where it is, and whether it was not there before.
fn cut_here(
    asker: &script::Asker,
    details: &Details,
    (start, end): (f64, f64),
) -> Result<(PathBuf, bool), Failed> {
    let (dirs, lines, stop) = (&asker.dirs, asker.lines, &asker.stop);
    let fresh = !footage::path_of(dirs, &details.video, start, end, lines).is_file();
    let scene = Scene {
        id: -1,
        start,
        end,
        peak: 0,
    };
    in_turn(stop, || get_scene(dirs, details, &scene, lines, stop, "")).map(|path| (path, fresh))
}

/// One of those that turned out not to be what it was taken for.
fn forget_cut(path: &Path) {
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(credit_of(path));
}

/// Where who made a kept file is written, beside it.
fn credit_of(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".credit");
    name.into()
}

fn note_credit(path: &Path, author: &str, license: &str, page: &str) {
    let line = |text: &str| text.replace(['\r', '\n'], " ");
    let text = format!("{}\n{}\n{}\n", line(author), line(license), line(page));
    if let Err(error) = std::fs::write(credit_of(path), text) {
        log::warn!(
            "footage: could not note whose {} is: {error}",
            path.display()
        );
    }
}

/// What was fetched before, newest first, and how many there are of it.
fn kept_in(dirs: &AppDirs) -> (Vec<Kept>, usize) {
    let folder = stock::folder(dirs);
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = ["files", "youtube"]
        .iter()
        .filter_map(|name| std::fs::read_dir(folder.join(name)).ok())
        .flat_map(|entries| entries.flatten())
        .map(|entry| entry.path())
        .filter(|path| {
            (path.extension()).is_some_and(|extension| extension != "part" && extension != "credit")
        })
        .filter_map(|path| Some((path.metadata().ok()?.modified().ok()?, path)))
        .collect();
    files.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    let whole = files.len();
    files.truncate(KEPT_SHOWN);
    let shown = (files.into_iter())
        .filter_map(|(_, path)| {
            let summary = concat_host::media::probe(&path.to_string_lossy()).ok()?;
            let video = summary.to_new_media().kind == concat_doc::model::MediaKind::Video;
            Some(Kept {
                name: path.file_stem()?.to_string_lossy().into_owned(),
                duration: summary.duration.unwrap_or(0.0),
                video,
                path,
            })
        })
        .collect();
    (shown, whole)
}

/// Draws what waits in `queue`, on threads of its own: a page of pictures is
/// a page of small waits on the network, and the lanes are for work.
fn draw(queue: &Arc<Mutex<VecDeque<(String, From)>>>, drawing: &Arc<Mutex<usize>>, dirs: &AppDirs) {
    const HANDS: usize = 4;
    let Ok(mut running) = drawing.lock() else {
        return;
    };
    if *running >= HANDS {
        return;
    }
    let (queue, held, dirs) = (Arc::clone(queue), Arc::clone(drawing), dirs.clone());
    let started = std::thread::Builder::new()
        .name("footage-pictures".into())
        .spawn(move || {
            loop {
                // Asked under the count's lock, so none is queued between a
                // hand finding nothing and its leaving.
                let next = {
                    let Ok(mut running) = held.lock() else {
                        return;
                    };
                    let next = queue.lock().ok().and_then(|mut queue| queue.pop_front());
                    if next.is_none() {
                        *running -= 1;
                    }
                    next
                };
                let Some((key, from)) = next else {
                    return;
                };
                let picture = match from {
                    From::Url(url) => stock::picture(&dirs, &url, 240),
                    From::Board(board, at) => footage::picture(&dirs, &board, at),
                    From::File(path, at) => {
                        concat_host::media::card_still(&path.to_string_lossy(), at, 240)
                    }
                };
                if let Err(why) = &picture {
                    log::debug!("footage: no picture for {key}: {why}");
                }
                crate::host::on_ui(move |studio, _, _| {
                    studio.handle(Msg::Footage(FootageMsg::Picture(key, picture.ok())));
                });
            }
        });
    if started.is_ok() {
        *running += 1;
    }
}

/// Copies `path` into the open project and reads it, then `then`.
fn adopt(path: PathBuf, then: Then, studio: &mut Studio) {
    let Some(project) = (studio.session.as_ref()).map(|session| PathBuf::from(session.path()))
    else {
        studio.notify(&t("sounds.openProjectFirst"), true);
        return;
    };
    crate::host::spawn_long_in_project(
        move || copied(&project, &path),
        move |studio, _, _, result| {
            studio.handle(Msg::Footage(FootageMsg::Adopted(then, result)));
        },
    );
}

fn copied(project: &Path, path: &Path) -> Result<Media, String> {
    let name = path
        .file_name()
        .ok_or_else(|| path.display().to_string())?
        .to_owned();
    let shown = name.to_string_lossy().into_owned();
    let folder = project.join("footage");
    let target = folder.join(&name);
    let whole = |at: &Path| std::fs::metadata(at).map(|meta| meta.len()).ok();
    if whole(&target) != whole(path) {
        let _ = std::fs::remove_file(&target);
        std::fs::create_dir_all(&folder)
            // One copy on the disk under two names where the disk is the
            // same; the library's can go and the project's stays.
            .and_then(|()| {
                std::fs::hard_link(path, &target)
                    .or_else(|_| std::fs::copy(path, &target).map(drop))
            })
            .map_err(|error| tf("sounds.couldNotCopy", &[&shown, &error]))?;
    }
    if let Ok(credit) = std::fs::read_to_string(credit_of(path)) {
        let mut lines = credit.lines();
        let mut next = || lines.next().unwrap_or_default();
        let (author, license, page) = (next(), next(), next());
        if let Err(error) = stock::credit(project, &shown, author, license, page) {
            log::warn!("footage: could not write the credits: {error}");
        }
    }
    Ok(concat_host::media::probe(&target.to_string_lossy())?.to_new_media())
}

impl Studio {
    /// The Footage page's thing `card` names, dropped or added.
    pub fn place_footage(&mut self, card: &str, track_id: Option<String>, start: f64) {
        let mut pane = std::mem::take(&mut self.footage);
        pane.want(card, Then::Place(track_id, start), self);
        self.footage = pane;
    }

    /// A file of the page's, in the project's folder now: into the bin,
    /// once, and onto the timeline where `then` says so.
    fn take_footage(&mut self, media: Media, then: Then) {
        let path = media.path.clone();
        let in_bin = |studio: &Studio| {
            crate::doc_view::bin(studio.committed())
                .find(|(_, media)| media.path == path)
                .map(|(id, _)| id)
        };
        let held = in_bin(self);
        let name = media.name.clone();
        let id = held.or_else(|| {
            self.apply(Command::AddMedia { media })
                .and_then(|id| id.typed::<MediaId>())
                .or_else(|| in_bin(self))
        });
        let Some(media) = id else {
            return;
        };
        let Then::Place(track_id, start) = then else {
            self.notify(&tf("footage.inBin", &[&name]), false);
            return;
        };
        self.close_source();
        let start = crate::doc_view::tick(start);
        let lane = track_id.as_deref().and_then(crate::doc_view::parse);
        let created = match lane {
            Some(lane) => self.apply_making(Command::AddClip {
                media,
                lane,
                start,
                ripple: true,
            }),
            None => self.apply_making(Command::AddClipAtFirstFree { media, start }),
        };
        if let Some(id) = created {
            self.selection = vec![id];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_is_read_as_it_is_written() {
        for (text, seconds) in [
            ("83", 83.0),
            ("1:23", 83.0),
            (" 1:02:03,5 ", 3723.5),
            ("0:05.2", 5.2),
        ] {
            assert_eq!(seconds_in(text), Some(seconds), "{text}");
        }
        for text in ["", "a", "1:-2", "1:2:3:4"] {
            assert_eq!(seconds_in(text), None, "{text}");
        }
        assert_eq!(clock(3723.5, true), "1:02:03.5");
        assert_eq!(clock(83.96, true), "1:24");
        assert_eq!(clock(5.9, false), "0:05");
    }

    #[test]
    fn a_graph_is_a_closed_shape_in_its_box() {
        let heat = [
            Heat {
                start: 0.0,
                end: 5.0,
                value: 1.0,
            },
            Heat {
                start: 5.0,
                end: 10.0,
                value: 0.0,
            },
        ];
        assert_eq!(
            graph(&heat, 10.0),
            "M 0 1 L 0.2500 0.0600 L 0.7500 1.0000 L 1 1 Z"
        );
        assert_eq!(graph(&[], 10.0), "");
    }

    #[test]
    fn a_scene_keeps_inside_the_video_and_its_length() {
        let mut pane = FootagePane {
            next_scene: 1,
            ..FootagePane::default()
        };
        pane.details = Some(Arc::new(Details::sample(100.0)));
        pane.add_scene(10.0, 15.0, 0);
        pane.move_scene(1, 98.0);
        assert_eq!((pane.scenes[0].start, pane.scenes[0].end), (95.0, 100.0));
        pane.move_scene(1, -4.0);
        assert_eq!((pane.scenes[0].start, pane.scenes[0].end), (0.0, 5.0));
        let (name, long, video) = pane.summary("scene-1").expect("a scene");
        assert_eq!((name.as_str(), long, video), ("Sample", 5.0, true));
    }
}
