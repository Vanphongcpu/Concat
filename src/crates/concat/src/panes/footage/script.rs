// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The Footage page's "By script" shelf: a narration pasted in, cut into
//! passages, pictures offered for each, and the ones picked laid along the
//! timeline in the narration's order.
//!
//! It offers and the person picks: a search goes by words, not by what a
//! picture shows, and a wrong picture under a piece of news is worse than
//! none. See `concat_host::script` for the passages and their words, and
//! `concat_host::gemini` for who cuts and words them best.

use concat_doc::model::{LaneId, Media};
use concat_host::footage::Tongue;
use concat_host::gemini;
use concat_host::script::{self, Passage as Written};

use super::*;
use crate::doc_view;
use crate::ui::PassageData;

use super::auto::{self, Settled};

/// Everything that can happen to the shelf.
#[derive(Clone, Debug)]
pub enum ScriptMsg {
    TextEdited(String),
    /// The text cut into passages, whatever was picked before gone: by
    /// Gemini where there is a key, else here.
    Split,
    /// Gemini is not waited for any longer.
    SplitStop,
    /// Gemini's answer, and the asking it is to.
    Cut(u64, gemini::Split),
    KeyEdited(String),
    KeySaved,
    KeyForgotten,
    KeyPage,
    /// What YouTube is searched in: a place in [`TONGUES`].
    TonguePicked(i32),
    ChannelAdded(String),
    ChannelRemoved(i32),
    /// Back to the text, to change it.
    Rewrite,
    YouTube(bool),
    Photos(bool),
    /// A passage's words, in one language or the other.
    Words(i32, Tongue, String),
    Look(i32),
    LookAll,
    /// All of it at once: cut into passages if it is not yet, a video found
    /// and chosen for each, and the place in it.
    Auto,
    /// Another project is open, or none.
    Home,
    /// When each passage is said, as the narration was heard, and the run it
    /// is of.
    Timed(u64, After, Result<Vec<f64>, Failed>),
    /// Whether what [`ScriptMsg::Auto`] chose is laid without being asked.
    AutoLay(bool),
    /// What was chosen for a passage, and the run it is of.
    Settled(u64, i32, Settled),
    /// The run is over; with why, where it could not go on.
    AutoEnded(u64, Failed),
    Stop,
    /// The run it is of, the passage, and what was found.
    Looked(u64, i32, Result<Vec<Find>, Failed>),
    Ended(u64),
    Open(i32),
    /// A card of the open passage: picked, or let go again.
    Pick(String),
    Unpick(i32),
    Moment(i32, String, Result<(Arc<Details>, f64), Failed>),
    Nudge(i32, f32),
    Remove(i32),
    Lay,
}

/// The settings' names for what YouTube is searched in, as the page lists
/// them: the first is what it is until someone picks.
const TONGUES: [&str; 3] = ["vi", "en", "both"];
/// The most favourite channels: each is a search of its own.
const CHANNELS: usize = 20;
/// How many of YouTube's are offered for a passage in one language.
const OFFERED: usize = 6;

/// A picture offered for a passage.
#[derive(Clone, Debug)]
pub enum Find {
    Stock(Item),
    Tube(Video),
}

impl Find {
    fn card(&self) -> String {
        match self {
            Find::Stock(item) => format!("item-{}", item.id),
            Find::Tube(video) => format!("tube-{}", video.id),
        }
    }
}

/// One passage and what was found for it.
struct Passage {
    id: i32,
    text: String,
    /// In English, and in Vietnamese.
    words: String,
    vi: String,
    seconds: f64,
    /// None until it has been looked for.
    finds: Option<Vec<Find>>,
    /// Being looked for, or its video being read.
    busy: bool,
    note: String,
    picked: Option<Find>,
    /// A video of YouTube's picked: what is known of it, and where in it
    /// the scene starts.
    details: Option<Arc<Details>>,
    at: f64,
    /// Chosen by the app without the words being heard in it: to be looked
    /// at.
    unsure: bool,
    /// The scenes after the first, where the passage is long enough for
    /// more: each has as much of it as the first.
    more: Vec<Shot>,
    /// On the timeline already.
    laid: bool,
}

/// A scene of a video.
struct Shot {
    details: Arc<Details>,
    at: f64,
}

/// How many scenes a passage of so many seconds is shown in: one picture
/// held longer than some eight seconds is a still.
fn shots(seconds: f64) -> usize {
    if seconds <= 8.0 {
        1
    } else {
        ((seconds / 5.0).round() as usize).clamp(2, 3)
    }
}

/// What a passage is looked for by.
#[derive(Clone, Debug)]
pub(super) struct Sought {
    pub vi: String,
    pub en: String,
    pub seconds: f64,
}

impl Passage {
    /// How long each of its scenes is.
    fn each(&self) -> f64 {
        self.seconds / (1 + self.more.len()) as f64
    }

    /// The videos picked and how much of each is used.
    fn used(&self) -> Vec<(String, (f64, f64))> {
        let first = match (&self.picked, &self.details) {
            (Some(Find::Tube(_)), Some(details)) => Some((details, self.at)),
            _ => None,
        };
        (first.into_iter())
            .chain(self.more.iter().map(|shot| (&shot.details, shot.at)))
            .map(|(details, at)| (details.video.id.clone(), (at, at + self.each())))
            .collect()
    }

    /// Nothing picked, as at first.
    fn unpick(&mut self) {
        self.picked = None;
        self.details = None;
        self.unsure = false;
        self.laid = false;
        self.more.clear();
        self.note.clear();
    }

    fn sought(&self) -> Sought {
        Sought {
            vi: self.vi.clone(),
            en: self.words.clone(),
            seconds: self.seconds,
        }
    }
}

impl Sought {
    /// The words for YouTube in each language picked; the other language's
    /// where the one picked has none.
    pub(super) fn spoken(&self, tongue: usize) -> Vec<(Tongue, String)> {
        let vi = (Tongue::Vietnamese, self.vi.clone());
        let en = (Tongue::English, self.en.clone());
        let (first, second) = if tongue == 1 { (en, vi) } else { (vi, en) };
        let both = tongue == 2 || first.1.is_empty();
        let mut words = vec![first];
        words.extend(both.then_some(second));
        words.retain(|(_, words)| !words.is_empty());
        words
    }
}

/// Which of [`TONGUES`] the settings hold.
fn tongue_of(studio: &Studio) -> usize {
    let held = studio.prefs.footage_tongue.as_deref();
    (TONGUES.iter())
        .position(|name| Some(*name) == held)
        .unwrap_or(0)
}

/// The shelf's state.
#[derive(Default)]
pub struct Script {
    pub text: String,
    passages: Vec<Passage>,
    next: i32,
    open: i32,
    /// The user does not want YouTube's; photographs are wanted too.
    without_tube: bool,
    photos: bool,
    run: u64,
    running: Option<Arc<AtomicBool>>,
    /// Gemini being asked: which asking, and its stop.
    cut: u64,
    cutting: Option<Arc<AtomicBool>>,
    /// Who cut the passages, and why not Gemini.
    note: String,
    /// The passages are being chosen for: how many are done, of how many.
    auto: Option<(usize, usize)>,
    /// Go on to that once the passages are cut.
    auto_next: bool,
    /// The user wants to see what was chosen before it is laid.
    look_first: bool,
    /// From when passages were laid, where some were.
    laid_from: Option<f64>,
    /// The narration being listened to, for when each passage is said.
    hearing: bool,
    /// When they are, and of which recording and passages that is so.
    voice: Option<(String, Vec<f64>)>,
    /// How many times scenes were laid: which time one coming is of.
    lays: u64,
    /// Scenes on their way to the timeline.
    laying: Option<Laying>,
    /// The project all this is of.
    home: Option<String>,
    /// A key being typed.
    key: String,
}

/// Scenes being fetched to be laid together, one step to undo.
struct Laying {
    run: u64,
    total: usize,
    left: usize,
    scenes: Vec<Laid>,
}

/// A scene here, and when it is shown.
pub(super) struct Laid {
    pub media: Media,
    pub start: f64,
    pub seconds: f64,
}

/// What goes on once the narration has been listened to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    Choose,
    Lay,
}

/// Where a project's narration is kept: with the footage it brought in.
fn kept_at(project: &str) -> PathBuf {
    PathBuf::from(project).join("footage").join("script.json")
}

/// Where builds before this one kept the only one there was.
fn kept_before(dirs: &AppDirs) -> PathBuf {
    stock::folder(dirs).join("script.json")
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Saved {
    text: String,
    passages: Vec<SavedPassage>,
    laid_from: Option<f64>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct SavedPassage {
    #[serde(flatten)]
    written: Written,
    /// The scenes picked of YouTube's, the first one first.
    #[serde(default)]
    scenes: Vec<SavedScene>,
    #[serde(default)]
    unsure: bool,
    #[serde(default)]
    laid: bool,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct SavedScene {
    video: Video,
    at: f64,
}

impl FootagePane {
    /// The shelf brought to the project that is open: another's narration
    /// and what was picked for it stay with that one.
    pub(super) fn come_home(&mut self, studio: &Studio) {
        let project = project_of(studio);
        if project == self.script.home {
            return;
        }
        self.stop_cutting();
        self.stop_looking();
        self.script = Script {
            home: project,
            // Numbers go on: an answer to the project before is to no one.
            next: self.script.next,
            run: self.script.run,
            cut: self.script.cut,
            lays: self.script.lays,
            key: std::mem::take(&mut self.script.key),
            without_tube: self.script.without_tube,
            photos: self.script.photos,
            look_first: self.script.look_first,
            ..Script::default()
        };
        let Some(project) = &self.script.home else {
            return;
        };
        let mut bytes = std::fs::read(kept_at(project)).ok();
        if bytes.is_none()
            && let Some(before) = self.dirs.as_ref().map(kept_before)
            && let Ok(held) = std::fs::read(&before)
        {
            // The one kept for every project goes to the first opened.
            bytes = Some(held);
            let _ = std::fs::remove_file(before);
        }
        let saved = bytes.and_then(|bytes| serde_json::from_slice::<Saved>(&bytes).ok());
        let Some(saved) = saved else {
            return;
        };
        self.script.text = saved.text;
        let mut scenes = Vec::new();
        let mut passages = Vec::new();
        for passage in saved.passages {
            scenes.push((passage.scenes, passage.unsure, passage.laid));
            passages.push(passage.written);
        }
        self.take_passages(passages);
        self.script.laid_from = saved.laid_from;
        for (passage, (scenes, unsure, laid)) in self.script.passages.iter_mut().zip(scenes) {
            let mut scenes = scenes.into_iter().map(|scene| Shot {
                details: Arc::new(Details::kept(scene.video)),
                at: scene.at,
            });
            if let Some(first) = scenes.next() {
                passage.picked = Some(Find::Tube(first.details.video.clone()));
                passage.details = Some(first.details);
                passage.at = first.at;
                passage.unsure = unsure;
                passage.laid = laid;
            }
            passage.more = scenes.collect();
        }
        self.save_script();
    }

    fn save_script(&self) {
        let Some(project) = &self.script.home else {
            return;
        };
        let saved = Saved {
            text: self.script.text.clone(),
            laid_from: self.script.laid_from,
            passages: (self.script.passages.iter())
                .map(|passage| {
                    let first = match (&passage.picked, &passage.details) {
                        (Some(Find::Tube(_)), Some(details)) => Some((details, passage.at)),
                        _ => None,
                    };
                    SavedPassage {
                        written: Written {
                            text: passage.text.clone(),
                            words: passage.words.clone(),
                            vi: passage.vi.clone(),
                            seconds: passage.seconds,
                        },
                        scenes: (first.into_iter())
                            .chain(passage.more.iter().map(|shot| (&shot.details, shot.at)))
                            .map(|(details, at)| SavedScene {
                                video: details.video.clone(),
                                at,
                            })
                            .collect(),
                        unsure: passage.unsure,
                        laid: passage.laid,
                    }
                })
                .collect(),
        };
        let path = kept_at(project);
        let written = serde_json::to_vec(&saved).map_err(std::io::Error::other);
        let written = written.and_then(|bytes| {
            // Beside and moved over: half a file is no script.
            let part = path.with_extension("part");
            std::fs::create_dir_all(path.parent().unwrap_or(&path))?;
            std::fs::write(&part, bytes)?;
            std::fs::rename(&part, &path)
        });
        if let Err(error) = written {
            log::warn!("footage: the script was not kept: {error}");
        }
    }

    fn take_passages(&mut self, passages: Vec<Written>) {
        self.stop_looking();
        self.script.passages.clear();
        self.script.laid_from = None;
        self.script.voice = None;
        for written in passages {
            self.script.next += 1;
            self.script.passages.push(Passage {
                id: self.script.next,
                text: written.text,
                words: written.words,
                vi: written.vi,
                seconds: written.seconds,
                finds: None,
                busy: false,
                note: String::new(),
                picked: None,
                details: None,
                at: 0.0,
                unsure: false,
                laid: false,
                more: Vec::new(),
            });
        }
        self.script.open = self.script.passages.first().map_or(0, |passage| passage.id);
    }

    fn stop_looking(&mut self) {
        if let Some(stop) = self.script.running.take() {
            stop.store(true, Ordering::Relaxed);
        }
        self.script.run += 1;
        self.script.auto = None;
        if std::mem::take(&mut self.script.hearing) {
            concat_speech::apart::cancel();
        }
        for passage in &mut self.script.passages {
            if passage.finds.is_none() {
                passage.busy = false;
            }
        }
        self.setup = None;
    }

    fn passage(&mut self, id: i32) -> Option<&mut Passage> {
        self.script
            .passages
            .iter_mut()
            .find(|passage| passage.id == id)
    }

    pub(super) fn update_script(&mut self, msg: ScriptMsg, studio: &mut Studio) {
        match msg {
            ScriptMsg::TextEdited(text) => self.script.text = text,
            ScriptMsg::Split => {
                self.script.auto_next = false;
                self.split(studio);
            }
            ScriptMsg::Auto => {
                if self.script.passages.is_empty() {
                    self.script.auto_next = true;
                    self.split(studio);
                } else {
                    self.auto(studio);
                }
            }
            ScriptMsg::AutoLay(on) => self.script.look_first = !on,
            ScriptMsg::Settled(run, id, settled) => {
                if run != self.script.run {
                    return;
                }
                if let Some((done, _)) = &mut self.script.auto {
                    *done += 1;
                }
                let Some(passage) = self.passage(id) else {
                    return;
                };
                passage.busy = false;
                // One the user picked meanwhile stays.
                if passage.picked.is_some() {
                    return;
                }
                match settled {
                    Settled::Found(chosen, more) => {
                        passage.note.clear();
                        passage.picked = Some(Find::Tube(chosen.details.video.clone()));
                        passage.at = chosen.at;
                        passage.unsure = !chosen.sure;
                        passage.details = Some(chosen.details);
                        passage.laid = false;
                        passage.more = (more.into_iter())
                            .map(|one| Shot {
                                details: one.details,
                                at: one.at,
                            })
                            .collect();
                    }
                    Settled::Nothing => passage.note = t("footage.autoNone"),
                }
                self.save_script();
            }
            // Coming home was done before this was read.
            ScriptMsg::Home => {}
            ScriptMsg::Timed(run, after, heard) => {
                if run != self.script.run {
                    return;
                }
                self.script.hearing = false;
                self.script.running = None;
                let signature = self.signature(studio);
                match heard {
                    Ok(starts) => self.script.voice = Some((signature, starts)),
                    Err(why) => {
                        // Not listened to again for the same: by the guess.
                        self.script.voice = Some((signature, Vec::new()));
                        let why = why.unwrap_or_default();
                        studio.notify(&tf("footage.voiceNot", &[&why]), true);
                    }
                }
                match after {
                    After::Choose => self.auto(studio),
                    After::Lay => self.lay(studio),
                }
            }
            ScriptMsg::AutoEnded(run, why) => {
                if run == self.script.run {
                    self.auto_ended(why, studio);
                }
            }
            ScriptMsg::SplitStop => self.stop_cutting(),
            ScriptMsg::Cut(cut, split) => {
                if cut != self.script.cut {
                    return;
                }
                self.script.cutting = None;
                let note = match (&split.short, split.read) {
                    (None, _) => t("footage.geminiDid"),
                    (Some(why), 0) => tf("footage.geminiDidNot", &[&gemini_words(why)]),
                    (Some(why), read) => tf("footage.geminiDidPart", &[&read, &gemini_words(why)]),
                };
                self.cut_as(split.passages, note, studio);
            }
            ScriptMsg::KeyEdited(key) => self.script.key = key.trim().to_owned(),
            ScriptMsg::KeySaved => {
                let key = std::mem::take(&mut self.script.key);
                // What a header cannot carry is no key.
                if key.is_empty() || !key.chars().all(|c| c.is_ascii_graphic()) {
                    studio.notify(&t("footage.notAKey"), true);
                    return;
                }
                studio.prefs.gemini_key = Some(key);
                studio.prefs.save(&studio.host.dirs);
            }
            ScriptMsg::KeyForgotten => {
                self.stop_cutting();
                studio.prefs.forget_gemini(&studio.host.dirs);
            }
            ScriptMsg::KeyPage => visit(gemini::KEY_PAGE, studio),
            ScriptMsg::TonguePicked(nth) => {
                let name = TONGUES[(nth.max(0) as usize).min(TONGUES.len() - 1)];
                studio.prefs.footage_tongue = Some(name.to_owned());
                studio.prefs.save(&studio.host.dirs);
            }
            ScriptMsg::ChannelAdded(text) => {
                let Some(channel) = footage::channel_in(&text) else {
                    studio.notify(&t("footage.notAChannel"), true);
                    return;
                };
                let held = &mut studio.prefs.footage_channels;
                if held.len() >= CHANNELS {
                    studio.notify(&tf("footage.channelsFull", &[&CHANNELS]), true);
                    return;
                }
                if (held.iter()).all(|held| held.to_lowercase() != channel.to_lowercase()) {
                    held.push(channel);
                    studio.prefs.save(&studio.host.dirs);
                }
            }
            ScriptMsg::ChannelRemoved(nth) => {
                let nth = nth.max(0) as usize;
                if nth < studio.prefs.footage_channels.len() {
                    studio.prefs.footage_channels.remove(nth);
                    studio.prefs.save(&studio.host.dirs);
                }
            }
            ScriptMsg::Rewrite => {
                self.stop_looking();
                self.script.note.clear();
                self.take_passages(Vec::new());
                self.save_script();
            }
            ScriptMsg::YouTube(on) => self.script.without_tube = !on,
            ScriptMsg::Photos(on) => self.script.photos = on,
            ScriptMsg::Words(id, tongue, words) => {
                if let Some(passage) = self.passage(id) {
                    let held = match tongue {
                        Tongue::Vietnamese => &mut passage.vi,
                        Tongue::English => &mut passage.words,
                    };
                    let words = words.trim();
                    // Left as it was: nothing to look for again.
                    if held == words {
                        return;
                    }
                    *held = words.to_owned();
                }
                self.save_script();
                self.look(vec![id], studio);
            }
            ScriptMsg::Look(id) => self.look(vec![id], studio),
            ScriptMsg::LookAll => {
                let wanted: Vec<i32> = (self.script.passages.iter())
                    .filter(|passage| passage.finds.is_none() && passage.picked.is_none())
                    .map(|passage| passage.id)
                    .collect();
                self.look(wanted, studio);
            }
            ScriptMsg::Stop => self.stop_looking(),
            ScriptMsg::Looked(run, id, result) => {
                if run != self.script.run {
                    return;
                }
                if let Some(passage) = self.passage(id) {
                    passage.busy = false;
                    match result {
                        Ok(finds) => {
                            passage.note.clear();
                            passage.finds = Some(finds);
                        }
                        Err(why) => passage.note = why.unwrap_or_default(),
                    }
                }
            }
            ScriptMsg::Ended(run) => {
                if run == self.script.run {
                    self.script.running = None;
                    self.setup = None;
                }
            }
            ScriptMsg::Open(id) => {
                self.script.open = if self.script.open == id { 0 } else { id };
            }
            ScriptMsg::Pick(card) => self.pick(&card, studio),
            ScriptMsg::Unpick(id) => {
                if let Some(passage) = self.passage(id) {
                    passage.unpick();
                }
                self.script.open = id;
                self.save_script();
            }
            ScriptMsg::Moment(id, video, result) => {
                let Some(passage) = self.passage(id) else {
                    return;
                };
                if !matches!(&passage.picked, Some(Find::Tube(held)) if held.id == video) {
                    return;
                }
                passage.busy = false;
                match result {
                    Ok((details, at)) => {
                        passage.details = Some(details);
                        passage.at = at;
                    }
                    Err(why) => {
                        passage.picked = None;
                        passage.note = why.unwrap_or_default();
                    }
                }
                self.save_script();
            }
            ScriptMsg::Nudge(id, by) => {
                if let Some(passage) = self.passage(id)
                    && let Some(details) = &passage.details
                {
                    let last = (details.video.duration - passage.each()).max(0.0);
                    let at = (passage.at + f64::from(by)).clamp(0.0, last);
                    passage.at = (at * 10.0).round() / 10.0;
                    passage.unsure = false;
                    passage.laid = false;
                }
                self.save_script();
            }
            ScriptMsg::Remove(id) => {
                self.script.passages.retain(|passage| passage.id != id);
                self.save_script();
            }
            ScriptMsg::Lay => self.lay(studio),
        }
    }

    /// The text into passages: Gemini's, where there is a key and the text
    /// does not say itself what to look for.
    fn split(&mut self, studio: &mut Studio) {
        self.stop_cutting();
        let text = self.script.text.clone();
        if script::written(&text) {
            self.cut_as(script::passages(&text), String::new(), studio);
            return;
        }
        let key = studio.prefs.gemini_key.clone().unwrap_or_default();
        if key.is_empty() || text.trim().is_empty() {
            let note = tf("footage.geminiDidNot", &[&t("footage.geminiNoKey")]);
            self.cut_as(script::passages(&text), note, studio);
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.script.cutting = Some(Arc::clone(&stop));
        let cut = self.script.cut;
        apart(
            move || gemini::split(&key, &text, &stop),
            move |studio, split| {
                let msg = ScriptMsg::Cut(cut, split);
                studio.handle(Msg::Footage(FootageMsg::Script(msg)));
            },
        );
    }

    /// An answer still to come is to nobody.
    fn stop_cutting(&mut self) {
        if let Some(stop) = self.script.cutting.take() {
            stop.store(true, Ordering::Relaxed);
        }
        self.script.cut += 1;
    }

    fn cut_as(&mut self, mut found: Vec<Written>, note: String, studio: &mut Studio) {
        if found.is_empty() {
            studio.notify(&t("footage.scriptEmpty"), true);
            return;
        }
        if found.len() > script::PASSAGES {
            let left = found.len() - script::PASSAGES;
            studio.notify(&tf("footage.scriptLong", &[&script::PASSAGES, &left]), true);
            found.truncate(script::PASSAGES);
        }
        self.take_passages(found);
        self.script.note = note;
        self.save_script();
        if std::mem::take(&mut self.script.auto_next) {
            self.auto(studio);
        }
    }

    /// A video chosen for every passage that has none, and the place in it.
    fn auto(&mut self, studio: &mut Studio) {
        let Some(dirs) = self.dirs.clone() else {
            return;
        };
        self.stop_looking();
        // How long each is said for, by the narration where there is one:
        // that much of a video is looked for.
        if self.hear(After::Choose, studio) {
            return;
        }
        self.pace(studio);
        self.script.open = 0;
        let mut used: HashMap<String, Vec<(f64, f64)>> = HashMap::new();
        let mut tasks = Vec::new();
        for passage in &mut self.script.passages {
            for (video, span) in passage.used() {
                used.entry(video).or_default().push(span);
            }
            let sought = passage.sought();
            if passage.picked.is_some() || sought.spoken(2).is_empty() {
                continue;
            }
            passage.busy = true;
            passage.note.clear();
            // What was found before is not asked for again.
            let videos: Vec<Video> = (passage.finds.iter().flatten())
                .filter_map(|find| match find {
                    Find::Tube(video) => Some(video.clone()),
                    Find::Stock(_) => None,
                })
                .collect();
            tasks.push(auto::Task {
                id: passage.id,
                text: passage.text.clone(),
                shots: shots(passage.seconds),
                sought,
                videos,
            });
        }
        if tasks.is_empty() {
            self.auto_ended(None, studio);
            return;
        }
        let run = self.script.run;
        let stop = Arc::new(AtomicBool::new(false));
        self.script.running = Some(Arc::clone(&stop));
        self.script.auto = Some((0, tasks.len()));
        let mut asker = self.asker(dirs, stop, studio);
        asker.tube = true;
        let key = studio.prefs.gemini_key.clone();
        apart(
            move || {
                let tell = move |msg: ScriptMsg| {
                    crate::host::on_ui(move |studio, _, _| {
                        studio.handle(Msg::Footage(FootageMsg::Script(msg)));
                    });
                };
                let why = auto::run(&mut asker, key, tasks, used, run, &tell).err();
                (why.flatten(), asker.lost)
            },
            move |studio, (why, lost)| {
                if !lost.is_empty() {
                    studio.notify(&tf("footage.channelsLost", &[&lost.join(", ")]), true);
                }
                let msg = ScriptMsg::AutoEnded(run, why);
                studio.handle(Msg::Footage(FootageMsg::Script(msg)));
            },
        );
    }

    fn auto_ended(&mut self, why: Failed, studio: &mut Studio) {
        self.script.running = None;
        self.script.auto = None;
        self.setup = None;
        for passage in &mut self.script.passages {
            if passage.picked.is_none() {
                passage.busy = false;
            }
        }
        if let Some(why) = why {
            self.script.note.clone_from(&why);
            studio.notify(&why, true);
            return;
        }
        let count = |of: &dyn Fn(&Passage) -> bool| {
            (self.script.passages.iter())
                .filter(|passage| of(passage))
                .count()
        };
        let chosen = count(&|passage| passage.picked.is_some());
        let unsure = count(&|passage| passage.picked.is_some() && passage.unsure);
        let none = count(&|passage| passage.picked.is_none());
        self.script.note = tf("footage.autoDone", &[&chosen, &unsure, &none]);
        let mut often: HashMap<String, usize> = HashMap::new();
        for (video, _) in self.script.passages.iter().flat_map(Passage::used) {
            *often.entry(video).or_default() += 1;
        }
        let most = often.values().max().copied().unwrap_or(0);
        if most > auto::OFTEN {
            self.script.note.push(' ');
            self.script
                .note
                .push_str(&tf("footage.autoOften", &[&most]));
        }
        let waiting = count(&|passage| passage.picked.is_some() && !passage.laid);
        if waiting > 0 && !self.script.look_first {
            self.lay(studio);
        }
    }

    /// A scene that would not come after all.
    pub(super) fn script_failed(&mut self, card: &str, why: &str) {
        let id = (card.strip_prefix("cut-"))
            .and_then(|id| id.split('-').next())
            .and_then(|id| id.parse().ok());
        if let Some(passage) = id.and_then(|id| self.passage(id)) {
            passage.note = why.to_owned();
            passage.laid = false;
        }
    }

    /// One of the scenes being laid is here, or will not come. With the
    /// last, all that came go on the timeline at once.
    pub(super) fn scene_here(&mut self, run: u64, scene: Option<Laid>, studio: &mut Studio) {
        let Some(laying) = self
            .script
            .laying
            .as_mut()
            .filter(|laying| laying.run == run)
        else {
            return;
        };
        laying.left = laying.left.saturating_sub(1);
        laying.scenes.extend(scene);
        if laying.left > 0 {
            return;
        }
        let Some(laying) = self.script.laying.take() else {
            return;
        };
        let missed = laying.total - laying.scenes.len();
        if !laying.scenes.is_empty() {
            studio.lay_scenes(laying.scenes);
        }
        let done = laying.total - missed;
        studio.notify(&tf("footage.laidAll", &[&done, &missed]), missed > 0);
        self.save_script();
    }

    /// Which recording and which passages a timing is of.
    fn signature(&self, studio: &Studio) -> String {
        let texts: Vec<&str> = (self.script.passages.iter())
            .map(|passage| passage.text.as_str())
            .collect();
        format!("{:?}{texts:?}", studio.narration_clips())
    }

    /// Has the narration on the timeline listened to, for when each passage
    /// is said, and goes on to `after` with it. False when there is nothing
    /// to listen to or with, or it has been.
    fn hear(&mut self, after: After, studio: &mut Studio) -> bool {
        let clips = studio.narration_clips();
        if clips.is_empty() {
            return false;
        }
        let signature = self.signature(studio);
        if (self.script.voice.as_ref()).is_some_and(|(held, _)| *held == signature) {
            return false;
        }
        let vietnamese =
            (self.script.passages.iter()).any(|passage| script::vietnamese(&passage.text));
        // The largest there is that knows the language: the fast one does
        // not know Vietnamese.
        let model = (super::super::settings::installed(&studio.settings.transcribers).iter())
            .filter(|model| {
                !vietnamese
                    || !(concat_speech::transcribe::english_only(&model.id)
                        || model.id == concat_speech::parakeet::ID)
            })
            .max_by(|a, b| a.megabytes.total_cmp(&b.megabytes))
            .map(|model| model.id.clone());
        let Some(model) = model else {
            // Said once for this narration, and by the guess then.
            self.script.voice = Some((signature, Vec::new()));
            studio.notify(&t("footage.voiceNoModel"), true);
            return false;
        };
        self.stop_looking();
        let run = self.script.run;
        let stop = Arc::new(AtomicBool::new(false));
        self.script.running = Some(Arc::clone(&stop));
        self.script.hearing = true;
        let texts: Vec<String> = (self.script.passages.iter())
            .map(|passage| passage.text.clone())
            .collect();
        let dirs = studio.host.dirs.clone();
        let language = vietnamese.then(|| "vi".to_owned());
        apart(
            move || {
                let words = listen(&dirs, &clips, &model, language.as_deref(), &stop)?;
                let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
                script::timed(&texts, &words).ok_or_else(|| Some(t("footage.voiceOther")))
            },
            move |studio, heard| {
                let msg = ScriptMsg::Timed(run, after, heard);
                studio.handle(Msg::Footage(FootageMsg::Script(msg)));
            },
        );
        true
    }

    /// Each passage given the time it is said for: by what was heard of the
    /// narration on the timeline, else stretched to its length, since how
    /// fast it is read is only guessed. Where it starts; none without one.
    fn pace(&mut self, studio: &Studio) -> Option<f64> {
        let (start, length) = studio.narration()?;
        let signature = self.signature(studio);
        let count = self.script.passages.len();
        let heard = (self.script.voice.as_ref())
            .filter(|(held, starts)| *held == signature && starts.len() == count);
        if let Some((_, starts)) = heard {
            // The first is up from the narration's first moment, and each
            // stays through the pause after it.
            let mut edges = starts.clone();
            edges[0] = start;
            edges.push(start + length);
            for (passage, edge) in self.script.passages.iter_mut().zip(edges.windows(2)) {
                passage.seconds = (edge[1] - edge[0]).max(0.0);
            }
            return Some(start);
        }
        let said: f64 = (self.script.passages.iter())
            .map(|passage| passage.seconds)
            .sum();
        let pace = length / said.max(0.1);
        for passage in &mut self.script.passages {
            passage.seconds *= pace;
        }
        Some(start)
    }

    fn asker(&self, dirs: AppDirs, stop: Arc<AtomicBool>, studio: &Studio) -> Asker {
        Asker {
            dirs,
            keys: [Source::Pexels, Source::Pixabay].map(|source| (source, key_of(studio, source))),
            tube: !self.script.without_tube,
            tongue: tongue_of(studio),
            channels: studio.prefs.footage_channels.clone(),
            lost: Vec::new(),
            photos: self.script.photos,
            kit: None,
            shut: HashSet::new(),
            seen: HashSet::new(),
            stop,
        }
    }

    /// Looks for pictures for the passages `ids`, one after another.
    fn look(&mut self, ids: Vec<i32>, studio: &mut Studio) {
        let Some(dirs) = self.dirs.clone() else {
            return;
        };
        let mut wanted: Vec<(i32, Sought)> = Vec::new();
        self.stop_looking();
        for id in ids {
            if let Some(passage) = (self.passage(id))
                .filter(|passage| !(passage.words.is_empty() && passage.vi.is_empty()))
            {
                passage.busy = true;
                passage.note.clear();
                passage.finds = None;
                wanted.push((id, passage.sought()));
            }
        }
        if wanted.is_empty() {
            return;
        }
        let run = self.script.run;
        let stop = Arc::new(AtomicBool::new(false));
        self.script.running = Some(Arc::clone(&stop));
        let mut asker = self.asker(dirs, stop, studio);
        apart(
            move || {
                for (id, sought) in wanted {
                    if asker.stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let found = asker.look(&sought);
                    crate::host::on_ui(move |studio, _, _| {
                        let msg = ScriptMsg::Looked(run, id, found);
                        studio.handle(Msg::Footage(FootageMsg::Script(msg)));
                    });
                }
                asker.lost
            },
            move |studio, lost: Vec<String>| {
                if !lost.is_empty() {
                    studio.notify(&tf("footage.channelsLost", &[&lost.join(", ")]), true);
                }
                studio.handle(Msg::Footage(FootageMsg::Script(ScriptMsg::Ended(run))));
            },
        );
    }

    fn pick(&mut self, card: &str, studio: &Studio) {
        let open = self.script.open;
        let Some(passage) = self.passage(open) else {
            return;
        };
        let found = (passage.finds.iter().flatten()).find(|find| find.card() == card);
        let Some(find) = found.cloned() else {
            return;
        };
        passage.unpick();
        passage.picked = Some(find.clone());
        let sought = passage.sought();
        if let Find::Tube(video) = find {
            passage.busy = true;
            let mut words = sought.spoken(tongue_of(studio));
            // A video with nothing in the language picked may have the
            // other's captions: held against that one's own words.
            for other in sought.spoken(2) {
                if !words.contains(&other) {
                    words.push(other);
                }
            }
            self.read_video(open, video.id, words, sought.seconds);
        }
        // On to the next that has none.
        let from = (self.script.passages.iter())
            .position(|passage| passage.id == open)
            .unwrap_or(0);
        self.script.open = (self.script.passages[from..].iter())
            .find(|passage| passage.picked.is_none())
            .map_or(0, |passage| passage.id);
    }

    /// Reads a picked video, and finds where in it the scene is: where the
    /// words are spoken, else what is played again most, else a little in.
    fn read_video(&self, passage: i32, id: String, words: Vec<(Tongue, String)>, seconds: f64) {
        let Some(dirs) = self.dirs.clone() else {
            return;
        };
        let video = id.clone();
        apart(
            move || {
                let stop = AtomicBool::new(false);
                let kit = the_kit(&dirs, false, &stop)?;
                let details =
                    footage::inspect(&kit, &id, &stop).map_err(|trouble| video_words(&trouble))?;
                let length = details.video.duration;
                let at = footage::said(&details, &words)
                    .or_else(|| {
                        let peaks = footage::peaks(&details.heat, length, 1, seconds);
                        peaks.first().map(|(start, _)| *start)
                    })
                    .unwrap_or((length * 0.1).min(20.0));
                let at = at.clamp(0.0, (length - seconds).max(0.0));
                Ok((Arc::new(details), (at * 10.0).round() / 10.0))
            },
            move |studio, result| {
                let msg = ScriptMsg::Moment(passage, video, result);
                studio.handle(Msg::Footage(FootageMsg::Script(msg)));
            },
        );
    }

    /// The scene a picked video is cut to.
    pub(super) fn script_cut(&self, card: &str) -> Option<(Scene, Arc<Details>)> {
        // `cut-7` is passage 7's scene, `cut-7-1` the one after it.
        let mut parts = card.strip_prefix("cut-")?.splitn(2, '-');
        let id: i32 = parts.next()?.parse().ok()?;
        let nth: usize = parts.next().map_or(Some(0), |nth| nth.parse().ok())?;
        let passage = (self.script.passages.iter()).find(|passage| passage.id == id)?;
        let (details, at) = match nth.checked_sub(1) {
            None => (passage.details.as_ref()?, passage.at),
            Some(nth) => {
                let shot = passage.more.get(nth)?;
                (&shot.details, shot.at)
            }
        };
        let long = (passage.each() * 10.0).ceil() / 10.0;
        // The passage may have been found longer since it was chosen for.
        let at = at.min((details.video.duration - long).max(0.0));
        let scene = Scene {
            id: -1,
            start: at,
            end: at + long,
            peak: 0,
        };
        Some((scene, Arc::clone(details)))
    }

    /// An item of a free library offered for a passage.
    pub(super) fn script_item(&self, id: &str) -> Option<&Item> {
        (self.script.passages.iter())
            .flat_map(|passage| passage.finds.iter().flatten().chain(&passage.picked))
            .find_map(|find| match find {
                Find::Stock(item) if item.id == id => Some(item),
                _ => None,
            })
    }

    /// Everything picked, fetched and laid where its passage is said.
    fn lay(&mut self, studio: &mut Studio) {
        if studio.session.is_none() {
            studio.notify(&t("sounds.openProjectFirst"), true);
            return;
        }
        if self
            .script
            .passages
            .iter()
            .all(|passage| passage.picked.is_none())
        {
            studio.notify(&t("footage.nothingPicked"), true);
            return;
        }
        if self
            .script
            .passages
            .iter()
            .any(|passage| passage.busy && passage.picked.is_some())
        {
            studio.notify(&t("footage.stillReading"), true);
            return;
        }
        if self.script.laying.is_some() {
            return;
        }
        if self.hear(After::Lay, studio) {
            return;
        }
        // Those laid before are where they were, and one picked anew goes
        // over the one before it. With nothing new, all of them.
        let none_new =
            (self.script.passages.iter()).all(|passage| passage.picked.is_none() || passage.laid);
        if none_new {
            self.script.laid_from = None;
            for passage in &mut self.script.passages {
                passage.laid = false;
            }
        }
        let voice = self.pace(studio);
        let start = voice
            .or(self.script.laid_from)
            .unwrap_or_else(|| f64::from(studio.playhead.max(0.0)));
        self.script.laid_from = Some(start);
        let mut at = start;
        let mut wanted = Vec::new();
        for passage in &mut self.script.passages {
            let mut cards = Vec::new();
            match &passage.picked {
                Some(Find::Tube(_)) if passage.details.is_some() => {
                    cards.push(format!("cut-{}", passage.id));
                    cards.extend(
                        (1..=passage.more.len()).map(|nth| format!("cut-{}-{nth}", passage.id)),
                    );
                }
                Some(Find::Stock(item)) => cards.push(format!("item-{}", item.id)),
                _ => {}
            }
            // Said too fast to be seen: the one before it stays up.
            if !cards.is_empty() && !passage.laid && passage.each() >= 0.2 {
                passage.laid = true;
                let each = passage.each();
                for (nth, card) in cards.into_iter().enumerate() {
                    wanted.push((card, at + each * nth as f64, each));
                }
            }
            at += passage.seconds;
        }
        if wanted.is_empty() {
            return;
        }
        studio.notify(
            &if voice.is_some() {
                tf("footage.layingOnVoice", &[&wanted.len()])
            } else {
                tf("footage.laying", &[&wanted.len()])
            },
            false,
        );
        self.script.lays += 1;
        let run = self.script.lays;
        self.script.laying = Some(Laying {
            run,
            total: wanted.len(),
            left: wanted.len(),
            scenes: Vec::new(),
        });
        for (card, start, seconds) in wanted {
            let then = Then::Lay {
                run,
                start,
                seconds,
            };
            if !self.want(&card, then, studio) {
                self.scene_here(run, None, studio);
            }
        }
        self.save_script();
    }

    /// What the shelf is at, in words; empty when it is at nothing.
    fn stage(&self) -> String {
        let script = &self.script;
        if script.hearing {
            return t("footage.voiceHearing");
        }
        if let Some((done, total)) = script.auto {
            return tf("footage.autoProgress", &[&done, &total]);
        }
        match &script.laying {
            Some(laying) => {
                let done = laying.total - laying.left;
                tf("footage.layProgress", &[&done, &laying.total])
            }
            None => String::new(),
        }
    }

    // ── what the shelf shows ──

    /// What is offered for the passage that is open.
    pub(super) fn script_cards(&self) -> Vec<FootageCardData> {
        let open = (self.script.passages.iter()).find(|passage| passage.id == self.script.open);
        let Some(passage) = open else {
            return Vec::new();
        };
        let picked = passage.picked.as_ref().map(Find::card);
        (passage.finds.iter().flatten())
            .map(|find| {
                let mut card = match find {
                    Find::Stock(item) => self.item_card(item),
                    Find::Tube(video) => FootageCardData {
                        id: find.card().into(),
                        name: video.title.as_str().into(),
                        detail: format!("YouTube · {}", video.channel).into(),
                        duration: video.duration as f32,
                        video: true,
                        thumb: self.thumb(video),
                        ready: false,
                        kept: false,
                        chosen: false,
                        tube: true,
                        progress: -1.0,
                    },
                };
                card.chosen = picked.as_deref() == Some(card.id.as_str());
                card
            })
            .collect()
    }

    pub(super) fn passage_rows(&self) -> Vec<PassageData> {
        (self.script.passages.iter())
            .enumerate()
            .map(|(nth, passage)| {
                let (card, name, thumb, at) = match &passage.picked {
                    None => Default::default(),
                    Some(Find::Stock(item)) => (
                        format!("item-{}", item.id),
                        item.title.clone(),
                        self.item_card(item).thumb,
                        String::new(),
                    ),
                    Some(Find::Tube(video)) => {
                        let read = passage.details.as_ref();
                        (
                            read.map(|_| format!("cut-{}", passage.id))
                                .unwrap_or_default(),
                            video.title.clone(),
                            read.map_or_else(
                                || self.thumb(video),
                                |details| {
                                    self.picture_of(details, passage.at + passage.each() / 2.0)
                                },
                            ),
                            read.map(|_| clock(passage.at, true)).unwrap_or_default(),
                        )
                    }
                };
                PassageData {
                    id: passage.id,
                    number: nth as i32 + 1,
                    text: passage.text.as_str().into(),
                    words: passage.words.as_str().into(),
                    vi: passage.vi.as_str().into(),
                    seconds: passage.seconds as f32,
                    busy: passage.busy,
                    found: (passage.finds.as_ref()).map_or(-1, |finds| finds.len() as i32),
                    note: passage.note.as_str().into(),
                    picked: passage.picked.is_some(),
                    unsure: passage.unsure,
                    more: passage.more.len() as i32,
                    progress: self.progress(&card),
                    ready: self.file_of(&card).is_some(),
                    card: card.into(),
                    name: name.into(),
                    thumb,
                    at: at.into(),
                }
            })
            .collect()
    }

    pub(super) fn publish_script(&self, page: &crate::ui::Footage<'_>, studio: &Studio) {
        let script = &self.script;
        if page.get_script() != script.text.as_str() {
            page.set_script(script.text.as_str().into());
        }
        page.set_request(script::request(&script.text).into());
        page.set_open_passage(script.open);
        page.set_cutting(script.cutting.is_some());
        page.set_script_note(script.note.as_str().into());
        page.set_gemini_keyed(studio.prefs.gemini_key.is_some());
        page.set_tongue(tongue_of(studio) as i32);
        let channels: Vec<SharedString> = (studio.prefs.footage_channels.iter())
            .map(|channel| {
                let name = channel.trim_start_matches("https://www.youtube.com/");
                SharedString::from(name)
            })
            .collect();
        page.set_channels(slint::ModelRc::new(slint::VecModel::from(channels)));
        page.set_tube_wanted(!script.without_tube);
        page.set_photos_wanted(script.photos);
        page.set_looking(script.running.is_some());
        let picked = script
            .passages
            .iter()
            .filter(|passage| passage.picked.is_some());
        let (laid, fresh): (Vec<&Passage>, Vec<&Passage>) =
            picked.partition(|passage| passage.laid);
        // What the button lays: the new ones, or all of them once more.
        page.set_picked(if fresh.is_empty() {
            laid.len()
        } else {
            fresh.len()
        } as i32);
        page.set_stage(self.stage().into());
        page.set_auto_lays(!script.look_first);
    }
}

/// Why Gemini gave nothing, in the page's words.
fn gemini_words(trouble: &gemini::Trouble) -> String {
    use gemini::Trouble;
    match trouble {
        Trouble::Cancelled => t("footage.stop"),
        Trouble::Key => t("footage.geminiKey"),
        Trouble::Spent => t("footage.geminiSpent"),
        Trouble::Gone => t("footage.geminiGone"),
        Trouble::Busy => t("footage.geminiBusy"),
        Trouble::Offline(why) => tf("footage.geminiOffline", &[why]),
        Trouble::Refused => t("footage.geminiRefused"),
        Trouble::Wrong => t("footage.geminiWrong"),
        Trouble::Other(why) => tf("footage.geminiFailed", &[why]),
    }
}

/// Asks every shelf there is for one passage after another.
#[derive(Clone)]
pub(super) struct Asker {
    pub(super) dirs: AppDirs,
    keys: [(Source, String); 2],
    pub(super) tube: bool,
    /// What YouTube is searched in: a place in [`TONGUES`].
    pub(super) tongue: usize,
    /// The channels searched before the whole of YouTube, and those that
    /// turned out not to be there.
    pub(super) channels: Vec<String>,
    pub(super) lost: Vec<String>,
    photos: bool,
    pub(super) kit: Option<footage::Kit>,
    /// The shelves that turned a search away: left alone for the rest.
    shut: HashSet<&'static str>,
    /// What was offered before: last in line the next time.
    seen: HashSet<String>,
    pub(super) stop: Arc<AtomicBool>,
}

impl Asker {
    /// YouTube's alone, in each language picked.
    pub(super) fn tubes(&mut self, sought: &Sought) -> Result<Vec<Video>, Failed> {
        let mut found: Vec<Video> = Vec::new();
        for (tongue, words) in sought.spoken(self.tongue) {
            for video in self.videos(tongue, &words, sought.seconds)? {
                if found.iter().all(|held| held.id != video.id) {
                    found.push(video);
                }
            }
        }
        Ok(found)
    }

    fn look(&mut self, sought: &Sought) -> Result<Vec<Find>, Failed> {
        let mut why = None;
        let mut found = Vec::new();
        if self.tube {
            for (tongue, words) in sought.spoken(self.tongue) {
                if self.shut.contains("YouTube") {
                    break;
                }
                match self.videos(tongue, &words, sought.seconds) {
                    Ok(videos) => found.extend(videos.into_iter().map(Find::Tube)),
                    Err(trouble) => {
                        self.shut.insert("YouTube");
                        why = trouble;
                    }
                }
            }
        }
        // The free libraries know English and no other.
        let (words, seconds) = (sought.en.as_str(), sought.seconds);
        if !words.is_empty() {
            let mut free = self.free(words, seconds, &mut why);
            // Nothing has all of them: the first two are the thing itself.
            if free.is_empty() && words.split_whitespace().count() > 2 {
                let short: Vec<&str> = words.split_whitespace().take(2).collect();
                free = self.free(&short.join(" "), seconds, &mut why);
            }
            found.extend(free);
        }
        let mut held = HashSet::new();
        found.retain(|find| held.insert(find.card()));
        if found.is_empty() && why.is_some() {
            return Err(why);
        }
        found.sort_by_key(|find| self.seen.contains(&find.card()));
        self.seen.extend(held);
        Ok(found)
    }

    fn free(&mut self, words: &str, seconds: f64, why: &mut Failed) -> Vec<Find> {
        let mut found = Vec::new();
        let keyed: Vec<(Source, String)> = (self.keys.iter())
            .filter(|(_, key)| !key.is_empty())
            .cloned()
            .collect();
        for (source, key) in &keyed {
            found.extend(self.shelf(*source, Kind::Video, key, words, 4, seconds, why));
        }
        let few = if keyed.is_empty() { 4 } else { 2 };
        found.extend(self.shelf(Source::Commons, Kind::Video, "", words, few, seconds, why));
        if self.photos {
            let (source, key) = match keyed.first() {
                Some((source, key)) => (*source, key.as_str()),
                None => (Source::Openverse, ""),
            };
            found.extend(self.shelf(source, Kind::Photo, key, words, 4, seconds, why));
        }
        found
    }

    #[allow(clippy::too_many_arguments)]
    fn shelf(
        &mut self,
        source: Source,
        kind: Kind,
        key: &str,
        words: &str,
        most: usize,
        seconds: f64,
        why: &mut Failed,
    ) -> Vec<Find> {
        if self.shut.contains(source.name()) || self.stop.load(Ordering::Relaxed) {
            return Vec::new();
        }
        let query = Query {
            source,
            kind,
            words: words.to_owned(),
            shape: Shape::Landscape,
            page: 1,
            key: key.to_owned(),
        };
        match stock::search(&query) {
            Ok((mut items, _)) => {
                // One long enough for the passage before one that is not.
                items.sort_by_key(|item| kind == Kind::Video && item.duration < seconds);
                items.into_iter().take(most).map(Find::Stock).collect()
            }
            Err(trouble) => {
                self.shut.insert(source.name());
                *why = stock_words(source, &trouble).or(why.take());
                Vec::new()
            }
        }
    }

    /// YouTube's for `words`: the favourite channels' first, and the whole
    /// of YouTube's where those are too few.
    fn videos(&mut self, tongue: Tongue, words: &str, seconds: f64) -> Result<Vec<Video>, Failed> {
        if self.kit.is_none() {
            self.kit = Some(the_kit(&self.dirs, false, &self.stop)?);
        }
        let Some(kit) = &self.kit else {
            return Ok(Vec::new());
        };
        let search = |channel: &str, words: &str, count: usize| {
            let search = Search {
                words: words.replace([',', ';'], " "),
                channel: channel.to_owned(),
                form: Form::Long,
                age: Age::Any,
                order: Order::Relevance,
                commons: false,
                count,
            };
            footage::search(kit, &search, &self.stop)
        };
        // Everything a passage names in one search is a search for nothing:
        // the first two phrases, and of a channel, which has less, the one.
        let first = words.split(',').next().unwrap_or(words);
        let two = words.split(',').take(2).collect::<Vec<_>>().join(",");
        let mut own: Vec<Video> = Vec::new();
        // A few at a time: each is a program run, and a visit to YouTube.
        for few in self.channels.chunks(4) {
            let answers: Vec<_> = std::thread::scope(|scope| {
                let asked: Vec<_> = (few.iter())
                    .map(|channel| scope.spawn(|| search(channel, first, 5)))
                    .collect();
                asked.into_iter().map(|one| one.join()).collect()
            });
            for (channel, answer) in few.iter().zip(answers) {
                match answer {
                    Ok(Ok(videos)) => own.extend(videos),
                    Ok(Err(
                        trouble @ (footage::Trouble::Cancelled
                        | footage::Trouble::Verify
                        | footage::Trouble::Busy
                        | footage::Trouble::Offline(_)),
                    )) => return Err(video_words(&trouble)),
                    // This channel alone.
                    Ok(Err(_)) | Err(_) => self.lost.push(channel.clone()),
                }
            }
            let named = |video: &&Video| footage::names(&video.title, words, tongue);
            if own.iter().filter(named).count() >= OFFERED {
                break;
            }
        }
        self.channels.retain(|channel| !self.lost.contains(channel));
        own.retain(|video| video.duration > seconds);
        // A channel answers with something whatever it is asked: what does
        // not speak of the words comes after what all of YouTube has.
        let (mut found, astray): (Vec<Video>, Vec<Video>) =
            (own.into_iter()).partition(|video| footage::names(&video.title, words, tongue));
        found.truncate(OFFERED);
        if found.len() < OFFERED {
            let mut all = search("", &two, 8).map_err(|trouble| video_words(&trouble));
            if matches!(&all, Ok(videos) if videos.is_empty()) && two != first {
                all = search("", first, 8).map_err(|trouble| video_words(&trouble));
            }
            match all {
                Ok(videos) => {
                    found.extend(videos.into_iter().filter(|video| video.duration > seconds))
                }
                Err(why) if found.is_empty() => return Err(why),
                Err(_) => {}
            }
            let mut held = HashSet::new();
            found.retain(|video| held.insert(video.id.clone()));
            found.truncate(OFFERED);
            found.extend(
                astray
                    .into_iter()
                    .filter(|video| !held.contains(&video.id))
                    .take(2),
            );
        }
        Ok(found)
    }
}

impl Studio {
    /// The narration on the timeline: the sounds on the selected one's
    /// lane, else on the lane they run longest on, past ten seconds. A
    /// whole lane, from its first to its last: a recording with its pauses
    /// cut out is many clips and one narration. Its start and length.
    fn narration(&self) -> Option<(f64, f64)> {
        let mut lanes: HashMap<LaneId, (f64, f64)> = HashMap::new();
        for (_, item) in doc_view::items(self.doc()) {
            if doc_view::kind(self.doc(), item) == doc_view::Kind::Audio {
                let (start, end) = (doc_view::start_s(item), doc_view::end_s(item));
                let span = lanes.entry(item.lane).or_insert((start, end));
                *span = (span.0.min(start), span.1.max(end));
            }
        }
        let chosen = (self.sole_selection())
            .and_then(|id| self.clip(&id))
            .and_then(|clip| lanes.get(&clip.lane).copied());
        let longest = (lanes.into_values())
            .filter(|(start, end)| end - start > 10.0)
            .max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)));
        chosen.or(longest).map(|(start, end)| (start, end - start))
    }

    /// The narration's clips, by the recording they are of: what of it is
    /// heard, and when.
    fn narration_clips(&self) -> Vec<Recording> {
        let Some((start, length)) = self.narration() else {
            return Vec::new();
        };
        let mut lanes: HashMap<LaneId, (f64, f64)> = HashMap::new();
        let audio: Vec<_> = (doc_view::items(self.doc()).into_iter())
            .filter(|(_, item)| doc_view::kind(self.doc(), item) == doc_view::Kind::Audio)
            .collect();
        for (_, item) in &audio {
            let (from, to) = (doc_view::start_s(item), doc_view::end_s(item));
            let span = lanes.entry(item.lane).or_insert((from, to));
            *span = (span.0.min(from), span.1.max(to));
        }
        let lane = (lanes.iter())
            .find(|(_, span)| {
                **span == (start, start + length)
                    || (span.0 == start && (span.1 - span.0 - length).abs() < 1e-6)
            })
            .map(|(lane, _)| *lane);
        let mut found: Vec<Recording> = Vec::new();
        for (_, item) in audio.iter().filter(|(_, item)| Some(item.lane) == lane) {
            let Some(media) = doc_view::media_of(self.committed(), item) else {
                continue;
            };
            let stream = match &item.content {
                concat_doc::model::Content::Media(cut) => cut.stream,
                _ => None,
            };
            let speed = doc_view::speed(item);
            // Played backwards, it says nothing.
            if speed <= 0.0 {
                continue;
            }
            let from = doc_view::in_point_s(item);
            let piece = Piece {
                from,
                to: from + doc_view::len_s(item) * speed,
                at: doc_view::start_s(item),
                speed,
            };
            match (found.iter_mut()).find(|held| held.path == media.path && held.stream == stream) {
                Some(held) => held.pieces.push(piece),
                None => found.push(Recording {
                    path: media.path.clone(),
                    stream,
                    pieces: vec![piece],
                }),
            }
        }
        found
    }

    /// A script's pictures on a lane of their own, each held to its moment
    /// and silent - the narration is what is heard - and all one step to
    /// undo. Under everything, so titles and captions stay on top, or over
    /// it all where the timeline already has pictures they are to cover.
    fn lay_scenes(&mut self, mut scenes: Vec<Laid>) {
        use concat_doc::commands;
        scenes.sort_by(|a, b| a.start.total_cmp(&b.start));
        self.flush_commit();
        let Some(mut document) = self.session.as_ref().map(|session| session.document()) else {
            return;
        };
        let rate = doc_view::frame_rate(&document);
        let snapped = |seconds: f64| {
            let at = doc_view::tick(seconds);
            rate.snap(at, concat_doc::Snap::Nearest).unwrap_or(at)
        };
        // Made on a copy first, for the ids each step needs of the one
        // before; the same steps on the project give the same.
        let mut edits = Vec::new();
        let mut make = |document: &mut concat_doc::Document<_>, edit: Command| match commands::made(
            document, &edit,
        ) {
            Ok((after, applied)) => {
                *document = after;
                edits.push(edit);
                applied.created
            }
            Err(error) => {
                log::warn!("footage: a scene is not laid: {error}");
                None
            }
        };
        let pictures = doc_view::items(&document).iter().any(|(_, item)| {
            matches!(
                doc_view::kind(&document, item),
                doc_view::Kind::Video | doc_view::Kind::Image
            )
        });
        let before = doc_view::lanes(&document);
        make(&mut document, Command::AddTrack { bottom: !pictures });
        let lane = (doc_view::lanes(&document).into_iter()).find(|lane| !before.contains(lane));
        let Some(lane) = lane else {
            return;
        };
        for scene in scenes {
            let held = doc_view::bin(&document)
                .find(|(_, media)| media.path == scene.media.path)
                .map(|(id, _)| id);
            let media = held.or_else(|| {
                make(&mut document, Command::AddMedia { media: scene.media })
                    .and_then(|id| id.typed())
            });
            // To the frame, so one ends where the next begins.
            let (from, to) = (snapped(scene.start), snapped(scene.start + scene.seconds));
            if let (Some(media), Some(len)) = (media, (to - from).to_len()) {
                let laid = Command::LayClip {
                    media,
                    lane,
                    start: from,
                    len,
                };
                make(&mut document, laid);
            }
        }
        self.apply(Command::Batch { commands: edits });
    }
}

/// A recording of the narration, and the pieces of it on the timeline.
#[derive(Clone, Debug, PartialEq)]
struct Recording {
    path: String,
    stream: Option<u32>,
    pieces: Vec<Piece>,
}

/// From where to where of the recording, and when that is heard.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Piece {
    from: f64,
    to: f64,
    at: f64,
    speed: f64,
}

/// The words of the narration and when each is said on the timeline. Each
/// recording is heard whole, once: one cut at its pauses is hundreds of
/// clips, and heard a clip at a time says little.
fn listen(
    dirs: &AppDirs,
    recordings: &[Recording],
    model: &str,
    language: Option<&str>,
    stop: &AtomicBool,
) -> Result<Vec<(f64, String)>, Failed> {
    let mut words: Vec<(f64, String)> = Vec::new();
    for recording in recordings {
        if stop.load(Ordering::Relaxed) {
            return Err(None);
        }
        let from = (recording.pieces.iter()).fold(f64::MAX, |least, piece| least.min(piece.from));
        let to = (recording.pieces.iter()).fold(0.0_f64, |most, piece| most.max(piece.to));
        let request = concat_speech::transcribe::TranscribeRequest {
            path: recording.path.clone(),
            audio_stream: recording.stream,
            source_start: from,
            window: to - from,
            model_id: model.to_owned(),
            language: language.map(str::to_owned),
        };
        // In a process of its own where one starts, as captions are.
        let apart = (std::env::current_exe().ok())
            .and_then(|program| concat_speech::apart::transcribe(&program, dirs, &request, |_| {}));
        let heard = apart
            .unwrap_or_else(|| {
                concat_speech::transcribe::Transcriber::new().transcribe(dirs, &request, |_| {})
            })
            .map_err(|halt| Some(halt.to_string()))?;
        for word in heard.iter().flat_map(|segment| &segment.words) {
            let at = from + word.start;
            let piece = (recording.pieces.iter()).find(|piece| piece.from <= at && at < piece.to);
            if let Some(piece) = piece {
                words.push((
                    piece.at + (at - piece.from) / piece.speed,
                    word.text.clone(),
                ));
            }
        }
    }
    words.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn youtube_is_asked_in_the_language_picked() {
        let sought = |vi: &str, en: &str| Sought {
            vi: vi.into(),
            en: en.into(),
            seconds: 4.0,
        };
        let vi = |words: &str| (Tongue::Vietnamese, words.to_owned());
        let en = |words: &str| (Tongue::English, words.to_owned());
        let both = sought("tàu sân bay", "aircraft carrier");
        assert_eq!(both.spoken(0), [vi("tàu sân bay")]);
        assert_eq!(both.spoken(1), [en("aircraft carrier")]);
        assert_eq!(both.spoken(2), [vi("tàu sân bay"), en("aircraft carrier")]);
        // None in the one picked: the other rather than nothing.
        assert_eq!(sought("", "ship").spoken(0), [en("ship")]);
        assert_eq!(sought("tàu", "").spoken(1), [vi("tàu")]);
        assert!(sought("", "").spoken(2).is_empty());
    }
}
