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

use concat_doc::model::LaneId;
use concat_host::footage::Tongue;
use concat_host::gemini;
use concat_host::script::{self, Passage as Written};

use super::*;
use crate::doc_view;
use crate::ui::PassageData;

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
}

/// What a passage is looked for by.
#[derive(Clone, Debug)]
struct Sought {
    vi: String,
    en: String,
    seconds: f64,
}

impl Passage {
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
    fn spoken(&self, tongue: usize) -> Vec<(Tongue, String)> {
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
    /// A key being typed.
    key: String,
    read: bool,
}

/// Where the narration is kept between two openings of Concat.
fn kept_at(dirs: &AppDirs) -> PathBuf {
    stock::folder(dirs).join("script.json")
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Saved {
    text: String,
    passages: Vec<Written>,
}

impl FootagePane {
    pub(super) fn read_script(&mut self) {
        if std::mem::replace(&mut self.script.read, true) {
            return;
        }
        let saved: Option<Saved> = (self.dirs.as_ref())
            .and_then(|dirs| std::fs::read(kept_at(dirs)).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        if let Some(saved) = saved {
            self.script.text = saved.text;
            self.take_passages(saved.passages);
        }
    }

    fn save_script(&self) {
        let Some(dirs) = self.dirs.as_ref() else {
            return;
        };
        let saved = Saved {
            text: self.script.text.clone(),
            passages: (self.script.passages.iter())
                .map(|passage| Written {
                    text: passage.text.clone(),
                    words: passage.words.clone(),
                    vi: passage.vi.clone(),
                    seconds: passage.seconds,
                })
                .collect(),
        };
        let written = serde_json::to_vec(&saved).map_err(std::io::Error::other);
        let written = written.and_then(|bytes| {
            std::fs::create_dir_all(stock::folder(dirs))?;
            std::fs::write(kept_at(dirs), bytes)
        });
        if let Err(error) = written {
            log::warn!("footage: the script was not kept: {error}");
        }
    }

    fn take_passages(&mut self, passages: Vec<Written>) {
        self.stop_looking();
        self.script.passages.clear();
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
            });
        }
        self.script.open = self.script.passages.first().map_or(0, |passage| passage.id);
    }

    fn stop_looking(&mut self) {
        if let Some(stop) = self.script.running.take() {
            stop.store(true, Ordering::Relaxed);
        }
        self.script.run += 1;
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
            ScriptMsg::Split => self.split(studio),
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
                    passage.picked = None;
                    passage.details = None;
                    passage.note.clear();
                }
                self.script.open = id;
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
            }
            ScriptMsg::Nudge(id, by) => {
                if let Some(passage) = self.passage(id)
                    && let Some(details) = &passage.details
                {
                    let last = (details.video.duration - passage.seconds).max(0.0);
                    let at = (passage.at + f64::from(by)).clamp(0.0, last);
                    passage.at = (at * 10.0).round() / 10.0;
                }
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
        let mut asker = Asker {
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
        };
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
        passage.details = None;
        passage.note.clear();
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
        let id: i32 = card.strip_prefix("cut-")?.parse().ok()?;
        let passage = self
            .script
            .passages
            .iter()
            .find(|passage| passage.id == id)?;
        let details = Arc::clone(passage.details.as_ref()?);
        let long = (passage.seconds * 10.0).ceil() / 10.0;
        let scene = Scene {
            id: -1,
            start: passage.at,
            end: passage.at + long,
            peak: 0,
        };
        Some((scene, details))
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
        // Along the narration where there is one: the passages stretched
        // to its length, since how fast it is read is only guessed.
        let voice = studio.narration();
        let start = match voice {
            Some((start, length)) => {
                let said: f64 = self
                    .script
                    .passages
                    .iter()
                    .map(|passage| passage.seconds)
                    .sum();
                let pace = length / said.max(0.1);
                for passage in &mut self.script.passages {
                    passage.seconds *= pace;
                }
                start
            }
            None => f64::from(studio.playhead.max(0.0)),
        };
        let Some(lane) = studio.lane_for_footage() else {
            return;
        };
        let mut at = start;
        let mut wanted = Vec::new();
        for passage in &self.script.passages {
            let card = match &passage.picked {
                Some(Find::Tube(_)) if passage.details.is_some() => format!("cut-{}", passage.id),
                Some(Find::Stock(item)) => format!("item-{}", item.id),
                _ => String::new(),
            };
            if !card.is_empty() {
                wanted.push((card, at, passage.seconds));
            }
            at += passage.seconds;
        }
        studio.notify(
            &if voice.is_some() {
                tf("footage.layingOnVoice", &[&wanted.len()])
            } else {
                tf("footage.laying", &[&wanted.len()])
            },
            false,
        );
        for (card, start, seconds) in wanted {
            let then = Then::Lay {
                lane: lane.clone(),
                start,
                seconds,
            };
            self.want(&card, then, studio);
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
                                    self.picture_of(details, passage.at + passage.seconds / 2.0)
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
        page.set_picked(picked.count() as i32);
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
struct Asker {
    dirs: AppDirs,
    keys: [(Source, String); 2],
    tube: bool,
    /// What YouTube is searched in: a place in [`TONGUES`].
    tongue: usize,
    /// The channels searched before the whole of YouTube, and those that
    /// turned out not to be there.
    channels: Vec<String>,
    lost: Vec<String>,
    photos: bool,
    kit: Option<footage::Kit>,
    /// The shelves that turned a search away: left alone for the rest.
    shut: HashSet<&'static str>,
    /// What was offered before: last in line the next time.
    seen: HashSet<String>,
    stop: Arc<AtomicBool>,
}

impl Asker {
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

    /// A lane of its own for a script's pictures: under everything, so
    /// titles and captions stay on top, or over it all where the timeline
    /// already has pictures they are to cover.
    fn lane_for_footage(&mut self) -> Option<String> {
        let pictures = doc_view::items(self.doc()).iter().any(|(_, item)| {
            matches!(
                doc_view::kind(self.doc(), item),
                doc_view::Kind::Video | doc_view::Kind::Image
            )
        });
        let before = doc_view::lanes(self.doc());
        self.apply(Command::AddTrack { bottom: !pictures });
        (doc_view::lanes(self.doc()).into_iter())
            .find(|lane| !before.contains(lane))
            .map(|lane| lane.to_string())
    }

    /// One of a script's pictures on its lane, held to its passage and
    /// silent: the narration is what is heard.
    pub(super) fn lay_footage(&mut self, media: MediaId, lane: &str, start: f64, seconds: f64) {
        let lanes = doc_view::lanes(self.doc());
        let Some(lane) = doc_view::parse::<LaneId>(lane).filter(|lane| lanes.contains(lane)) else {
            return;
        };
        // To the frame, so one ends where the next begins.
        let rate = doc_view::frame_rate(self.doc());
        let snapped = |seconds: f64| {
            let at = doc_view::tick(seconds);
            rate.snap(at, concat_doc::Snap::Nearest).unwrap_or(at)
        };
        let (from, to) = (snapped(start), snapped(start + seconds));
        if let Some(len) = (to - from).to_len() {
            self.apply(Command::LayClip {
                media,
                lane,
                start: from,
                len,
            });
        }
    }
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
