// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The Footage page's "By script" shelf: a narration pasted in, cut into
//! passages, pictures offered for each, and the ones picked laid along the
//! timeline in the narration's order.
//!
//! It offers and the person picks: a search goes by words, not by what a
//! picture shows, and a wrong picture under a piece of news is worse than
//! none. See `concat_host::script` for the passages and their words.

use concat_doc::model::LaneId;
use concat_host::script::{self, Passage as Written};

use super::*;
use crate::doc_view;
use crate::ui::PassageData;

/// Everything that can happen to the shelf.
#[derive(Clone, Debug)]
pub enum ScriptMsg {
    TextEdited(String),
    /// The text cut into passages, whatever was picked before gone.
    Split,
    /// Back to the text, to change it.
    Rewrite,
    YouTube(bool),
    Photos(bool),
    Words(i32, String),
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
    words: String,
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
            ScriptMsg::Split => {
                let found = script::passages(&self.script.text);
                if found.is_empty() {
                    studio.notify(&t("footage.scriptEmpty"), true);
                    return;
                }
                self.take_passages(found);
                self.save_script();
            }
            ScriptMsg::Rewrite => {
                self.take_passages(Vec::new());
                self.save_script();
            }
            ScriptMsg::YouTube(on) => self.script.without_tube = !on,
            ScriptMsg::Photos(on) => self.script.photos = on,
            ScriptMsg::Words(id, words) => {
                if let Some(passage) = self.passage(id) {
                    passage.words = words.trim().to_owned();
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
            ScriptMsg::Pick(card) => self.pick(&card),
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

    /// Looks for pictures for the passages `ids`, one after another.
    fn look(&mut self, ids: Vec<i32>, studio: &mut Studio) {
        let Some(dirs) = self.dirs.clone() else {
            return;
        };
        let mut wanted: Vec<(i32, String, f64)> = Vec::new();
        self.stop_looking();
        for id in ids {
            if let Some(passage) = self.passage(id).filter(|passage| !passage.words.is_empty()) {
                passage.busy = true;
                passage.note.clear();
                passage.finds = None;
                wanted.push((id, passage.words.clone(), passage.seconds));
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
            photos: self.script.photos,
            kit: None,
            shut: HashSet::new(),
            seen: HashSet::new(),
            stop,
        };
        apart(
            move || {
                for (id, words, seconds) in wanted {
                    if asker.stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let found = asker.look(&words, seconds);
                    crate::host::on_ui(move |studio, _, _| {
                        let msg = ScriptMsg::Looked(run, id, found);
                        studio.handle(Msg::Footage(FootageMsg::Script(msg)));
                    });
                }
            },
            move |studio, ()| {
                studio.handle(Msg::Footage(FootageMsg::Script(ScriptMsg::Ended(run))));
            },
        );
    }

    fn pick(&mut self, card: &str) {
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
        let (words, seconds) = (passage.words.clone(), passage.seconds);
        if let Find::Tube(video) = find {
            passage.busy = true;
            self.read_video(open, video.id, words, seconds);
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
    fn read_video(&self, passage: i32, id: String, words: String, seconds: f64) {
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

    pub(super) fn publish_script(&self, page: &crate::ui::Footage<'_>) {
        let script = &self.script;
        if page.get_script() != script.text.as_str() {
            page.set_script(script.text.as_str().into());
        }
        page.set_request(script::request(&script.text).into());
        page.set_open_passage(script.open);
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

/// Asks every shelf there is for one passage after another.
struct Asker {
    dirs: AppDirs,
    keys: [(Source, String); 2],
    tube: bool,
    photos: bool,
    kit: Option<footage::Kit>,
    /// The shelves that turned a search away: left alone for the rest.
    shut: HashSet<&'static str>,
    /// What was offered before: last in line the next time.
    seen: HashSet<String>,
    stop: Arc<AtomicBool>,
}

impl Asker {
    fn look(&mut self, words: &str, seconds: f64) -> Result<Vec<Find>, Failed> {
        let mut why = None;
        let mut found = self.ask(words, seconds, &mut why);
        // Nothing has all of them: the first two are the thing itself.
        let short: Vec<&str> = words.split_whitespace().take(2).collect();
        if found.is_empty() && words.split_whitespace().count() > 2 {
            found = self.ask(&short.join(" "), seconds, &mut why);
        }
        if found.is_empty() && why.is_some() {
            return Err(why);
        }
        found.sort_by_key(|find| self.seen.contains(&find.card()));
        self.seen.extend(found.iter().map(Find::card));
        Ok(found)
    }

    fn ask(&mut self, words: &str, seconds: f64, why: &mut Failed) -> Vec<Find> {
        let mut found = Vec::new();
        let keyed: Vec<(Source, String)> = (self.keys.iter())
            .filter(|(_, key)| !key.is_empty())
            .cloned()
            .collect();
        for (source, key) in &keyed {
            found.extend(self.shelf(*source, Kind::Video, key, words, 4, seconds, why));
        }
        if self.tube && !self.shut.contains("YouTube") {
            match self.videos(words, seconds) {
                Ok(videos) => found.extend(videos.into_iter().take(4).map(Find::Tube)),
                Err(trouble) => {
                    self.shut.insert("YouTube");
                    *why = trouble;
                }
            }
        }
        let few = if keyed.is_empty() { 4 } else { 2 };
        found.extend(self.shelf(Source::Commons, Kind::Video, "", words, few, seconds, why));
        if self.photos {
            match keyed.first() {
                Some((source, key)) => {
                    found.extend(self.shelf(*source, Kind::Photo, key, words, 4, seconds, why));
                }
                None => {
                    found.extend(self.shelf(
                        Source::Openverse,
                        Kind::Photo,
                        "",
                        words,
                        4,
                        seconds,
                        why,
                    ));
                }
            }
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

    fn videos(&mut self, words: &str, seconds: f64) -> Result<Vec<Video>, Failed> {
        if self.kit.is_none() {
            self.kit = Some(the_kit(&self.dirs, false, &self.stop)?);
        }
        let Some(kit) = &self.kit else {
            return Ok(Vec::new());
        };
        let search = Search {
            words: words.to_owned(),
            channel: String::new(),
            form: Form::Long,
            age: Age::Any,
            order: Order::Relevance,
            commons: false,
            count: 6,
        };
        let mut videos =
            footage::search(kit, &search, &self.stop).map_err(|trouble| video_words(&trouble))?;
        videos.retain(|video| video.duration > seconds);
        Ok(videos)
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
