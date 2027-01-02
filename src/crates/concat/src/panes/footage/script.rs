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

use std::sync::{OnceLock, PoisonError};
use std::time::{Duration, Instant};

use concat_doc::Tick;
use concat_doc::model::{Item as Clip, ItemId, LaneId, Media, Model};
use concat_host::clock;
use concat_host::footage::Tongue;
use concat_host::gemini;
use concat_host::script::{self, Passage as Written};
use concat_host::session::LASTING;

use super::*;
use crate::doc_view;
use crate::ui::PassageData;

use super::auto::{self, Settled};

pub(crate) mod mend;
pub(crate) mod review;

use mend::ReviewMsg;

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
    /// What each sentence needs written down in a page to read, or that
    /// stopped: nothing is looked for yet.
    Needs,
    /// That it is known, asked with that stop.
    NeedsTold(
        Arc<AtomicBool>,
        Result<gemini::needs::Table, gemini::Trouble>,
    ),
    /// What YouTube is searched in: a place in [`TONGUES`].
    TonguePicked(i32),
    ChannelAdded(String),
    ChannelRemoved(i32),
    /// The same of the channels nothing is taken from.
    AvoidAdded(String),
    AvoidRemoved(i32),
    /// All of one of the two lists away, the avoided ones with `true`; and
    /// what was cleared back.
    ChannelsCleared(bool),
    ChannelsBack(bool),
    /// Only what its maker lets others use.
    Commons(bool),
    /// Marks at a picture's edge left out of it.
    Reframe(bool),
    /// Whether calm scenes go a little slower.
    Slow(bool),
    /// Whether a script is cut by what is to be seen; and whether what is
    /// looked over is kept.
    Story(bool),
    KeepLooks(bool),
    /// How much photographs may show: a place in [`STILLS`].
    Stills(i32),
    /// Another picture for a passage, of those held for it.
    Swap(i32),
    /// Of YouTube's the favourite channels' alone.
    OnlyChannels(bool),
    /// All of it from the beginning: the scenes off the timeline and the
    /// passages forgotten, the text and the narration kept.
    Anew,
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
    /// What the run is at.
    Doing(u64, String),
    /// What was chosen for a passage, and the run it is of.
    Settled(u64, i32, Settled),
    /// What a passage is to be shown by once the whole was looked over, in the
    /// place of the video that is named.
    Reviewed(u64, i32, String, Settled),
    /// What the scene that comes next for a passage was chosen by.
    AskedBy(u64, i32, auto::AskedBy),
    /// How far the run is with those still without a scene; what the whole is
    /// of; and a cut that would not do: of which passage, which video and
    /// where, and whether it showed the wrong thing.
    Begun(u64, Vec<(i32, Box<auto::Begun>)>),
    Whole(u64, auto::Whole),
    TurnedDown(u64, i32, String, f64, bool),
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
    /// Those scenes that lie over several lanes, on one.
    OneLane,
    /// Of the whole being looked over once it is done.
    Review(ReviewMsg),
}

/// The settings' names for what YouTube is searched in, as the page lists
/// them: the first is what it is until someone picks.
const TONGUES: [&str; 3] = ["vi", "en", "both"];
/// How many of the favourite channels are asked in one search, where the whole
/// of YouTube is asked as well: each is a visit to YouTube. There may be any
/// number of them, and the next search asks the next ones.
const CHANNELS: usize = 12;
/// How many places of those are for channels that had nothing lately.
const COLDER: usize = 3;
/// How much of a narration photographs may show, as the page lists it, and
/// which it is until someone picks.
const STILLS: [f64; 4] = [0.0, 0.2, 0.34, 0.5];
const STILLS_AT_FIRST: usize = 2;
/// How many passages the whole is judged by: whoever does not stay past them
/// sees nothing else.
const EARLY: usize = 10;
/// How many seconds at the beginning are to move. What is told there is shown
/// by films and the pages of papers alone, or by nothing: no photograph and no
/// words drawn here, in any narration. By when a passage begins, and not by
/// how many there are before it.
const MOVES: f64 = 60.0;
/// And within how many the news is told that a paper may bear out.
const FRONT: f64 = 45.0;
/// How many of YouTube's are offered for a passage in one language.
const OFFERED: usize = 10;

/// A picture offered for a passage.
#[derive(Clone, Debug)]
pub enum Find {
    Stock(Item),
    Tube(Video),
}

impl Passage {
    /// The channels its scenes are from that are none of `channels`, the
    /// favourites; none where there are no favourites, or no such scenes.
    fn outside(&self, channels: &[String]) -> Option<String> {
        let first = match &self.picked {
            Some(Find::Tube(video)) => Some(video),
            _ => None,
        };
        let more = self.more.iter().map(|shot| &shot.details.video);
        let mut names: Vec<&str> = Vec::new();
        for video in first.into_iter().chain(more) {
            let own = video.still.is_some() || video.chosen || video.is_by(channels);
            if !own && !names.contains(&video.channel.as_str()) {
                names.push(&video.channel);
            }
        }
        (!channels.is_empty() && !names.is_empty()).then(|| names.join(", "))
    }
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
    /// What its picture is to show, and whether any of the kind will do.
    see: String,
    common: bool,
    /// Where it is looked for first.
    sort: script::Sort,
    /// Whose names tell that it is the right one, and of what countries.
    who: String,
    nation: String,
    /// What else would stand for it, in English, a comma between two.
    signs: String,
    /// What is not to be seen in it, and how easily one is wrong about it.
    never: String,
    level: script::Level,
    seconds: f64,
    /// How near its picture is to be, where it was cut by what is to be seen.
    block: Option<script::Block>,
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
    /// How many of its scenes are being fetched to be laid, and whether one
    /// of them would not come.
    coming: usize,
    short: bool,
    /// Laid before the whole was looked over: it may still be another, as long
    /// as nobody touched it.
    early: bool,
    /// What it is on the timeline as, and as it was laid; and that of a scene
    /// that another is to be in the place of.
    items: Vec<(ItemId, Clip)>,
    old: Vec<(ItemId, Clip)>,
    /// Another was chosen for it while the first was on its way.
    anew: bool,
    /// What may stand in for a scene that will not be cut.
    spares: Vec<Shot>,
    /// What its scene was chosen by, where the app chose it.
    asked: Option<auto::AskedBy>,
    /// How far a run came with it that left it without a scene.
    begun: Option<Box<auto::Begun>>,
    /// The user changed it on the timeline since it was laid, or took it away:
    /// nothing goes in its place unasked.
    theirs: bool,
}

/// A scene of a video.
#[derive(Clone)]
struct Shot {
    details: Arc<Details>,
    at: f64,
    /// The words are said there.
    sure: bool,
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

/// The part of a video, `duration` long, that is one of `count` scenes a
/// passage of `seconds` is shown in, from `at`: whoever cuts it is to cut
/// the same, or it is cut twice.
pub(super) fn span(at: f64, seconds: f64, count: usize, duration: f64) -> (f64, f64) {
    let each = seconds / count.max(1) as f64;
    let long = (each * 10.0 - 1e-6).ceil() / 10.0;
    // The passage may have been found longer since it was chosen for.
    let at = at.min((duration - long).max(0.0));
    (at, at + long)
}

/// Which of `names` is the cut of the video `id` that begins at `at`, or
/// nearest to it: a scene is moved back where the video ends too soon.
fn cut_from<'a>(names: &'a [String], id: &str, at: f64) -> Option<&'a str> {
    let begins = |name: &str| {
        let (_, rest) = name.split_once(&format!("[{id} "))?;
        let (minutes, seconds) = rest.split_once('-')?.0.split_once('m')?;
        Some(minutes.parse::<f64>().ok()? * 60.0 + seconds.parse::<f64>().ok()?)
    };
    (names.iter())
        .filter_map(|name| Some((name.as_str(), (begins(name)? - at).abs())))
        .filter(|(_, off)| *off < 3.0)
        .min_by(|one, other| one.1.total_cmp(&other.1))
        .map(|(name, _)| name)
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

    /// Adds what it is shown by to what there `had` been before a run.
    fn count(&self, had: &mut Had) {
        use concat_host::drawn::Card;
        let first = match (&self.picked, &self.details) {
            (None, _) => return,
            (Some(Find::Stock(item)), _) => {
                if item.kind != concat_host::stock::Kind::Photo {
                    had.moving += self.seconds;
                }
                return;
            }
            (_, details) => details,
        };
        for details in first
            .iter()
            .chain(self.more.iter().map(|shot| &shot.details))
        {
            match details.video.still.as_ref().map(|still| &still.card) {
                None => had.moving += self.each(),
                Some(Some(Card::Page { .. })) => {
                    had.pages += 1;
                    had.drawn.insert(self.id);
                }
                Some(Some(card)) if card.is_words() => {
                    had.words += self.each();
                    had.drawn.insert(self.id);
                }
                Some(_) => {}
            }
        }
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
        self.settled();
        self.begun = None;
        self.picked = None;
        self.details = None;
        self.unsure = false;
        self.laid = false;
        self.more.clear();
        self.spares.clear();
        self.note.clear();
    }

    /// The cards of its scenes, where they are known.
    fn cards(&self) -> Vec<String> {
        match &self.picked {
            Some(Find::Tube(_)) if self.details.is_some() => std::iter::once(String::new())
                .chain((1..=self.more.len()).map(|nth| format!("-{nth}")))
                .map(|nth| format!("cut-{}{nth}", self.id))
                .collect(),
            Some(Find::Stock(item)) => vec![format!("item-{}", item.id)],
            _ => Vec::new(),
        }
    }

    /// The user's own from now on: whatever is thought of the whole, it stays.
    fn settled(&mut self) {
        self.early = false;
        self.anew = false;
        self.theirs = false;
        self.items.clear();
        self.old.clear();
    }

    /// Picked, and neither on the timeline nor on its way there.
    fn waits(&self) -> bool {
        self.picked.is_some() && !self.laid && self.coming == 0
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

/// Which of [`STILLS`] the settings hold.
fn stills_of(studio: &Studio) -> usize {
    let held = studio.prefs.footage_stills.map(usize::from);
    held.filter(|nth| *nth < STILLS.len())
        .unwrap_or(STILLS_AT_FIRST)
}

/// The channels in `text`, a mark between two. A field of one line has a list
/// that was copied with spaces for its lines: addresses are told apart by them,
/// and a name may have some in it.
fn names_in(text: &str) -> Vec<String> {
    (text.split([',', ';', '\n', '\r', '\t']))
        .flat_map(|part| {
            let address = |word: &str| word.contains("youtube.com/") || word.starts_with('@');
            if part.split_whitespace().any(address) {
                part.split_whitespace().map(str::to_owned).collect()
            } else {
                vec![part.trim().to_owned()]
            }
        })
        .filter(|name: &String| name.chars().any(char::is_alphanumeric))
        .collect()
}

/// Which of `channels` one search asks: those that had something lately, and
/// some of those that had not, each as often as the others over the searches
/// of a narration. None is left out for good: what has nothing of one passage
/// may have the very thing for another.
fn in_turn(channels: &[String], cold: &HashMap<String, usize>, turn: usize) -> Vec<String> {
    /// How many times in a row it may have nothing and be asked first.
    const COLD: usize = 2;
    if channels.len() <= CHANNELS {
        return channels.to_vec();
    }
    let (colder, warm): (Vec<&String>, Vec<&String>) = (channels.iter())
        .partition(|channel| cold.get(*channel).is_some_and(|times| *times >= COLD));
    let least = COLDER.min(colder.len());
    let of_warm = warm.len().min(CHANNELS - least);
    let round = |list: &[&String], many: usize| -> Vec<String> {
        let begin = (turn * many).checked_rem(list.len()).unwrap_or(0);
        (list.iter().cycle().skip(begin).take(many))
            .map(|channel| (*channel).clone())
            .collect()
    };
    let of_colder = colder.len().min(CHANNELS - of_warm);
    let mut asked = round(&warm, of_warm);
    asked.extend(round(&colder, of_colder));
    asked
}

/// Which of passages so many seconds long begin in the first minute, by their
/// place: those before it are as long as they are.
fn in_the_first_minute(seconds: impl Iterator<Item = f64>) -> usize {
    let mut begins = 0.0;
    seconds
        .take_while(|seconds| {
            let first = begins < MOVES;
            begins += seconds;
            first
        })
        .count()
}

impl Script {
    /// Whether passage `id` begins in the first minute, where nothing is up
    /// that does not move but a page.
    fn moves(&self, id: i32) -> bool {
        let first = in_the_first_minute(self.passages.iter().map(|passage| passage.seconds));
        (self.passages.iter().take(first)).any(|passage| passage.id == id)
    }
}

/// `channel` onto a list the settings hold, once.
fn add_channel(
    channel: String,
    studio: &mut Studio,
    list: impl Fn(&mut crate::prefs::Preferences) -> &mut Vec<String>,
) {
    let held = list(&mut studio.prefs);
    if (held.iter()).any(|held| held.to_lowercase() == channel.to_lowercase()) {
        return;
    }
    held.push(channel);
    studio.prefs.save(&studio.host.dirs);
}

/// The favourite channels, or those nothing is taken from.
fn list_of(prefs: &mut crate::prefs::Preferences, avoided: bool) -> &mut Vec<String> {
    if avoided {
        &mut prefs.footage_avoided
    } else {
        &mut prefs.footage_channels
    }
}

/// Puts what was cleared before what was added since, each once.
fn given_back(held: &mut Vec<String>, back: Vec<String>) {
    let since = std::mem::replace(held, back);
    for channel in since {
        if (held.iter()).all(|one| one.to_lowercase() != channel.to_lowercase()) {
            held.push(channel);
        }
    }
}

fn remove_channel(
    nth: i32,
    studio: &mut Studio,
    list: impl Fn(&mut crate::prefs::Preferences) -> &mut Vec<String>,
) {
    let (nth, held) = (nth.max(0) as usize, list(&mut studio.prefs));
    if nth < held.len() {
        held.remove(nth);
        studio.prefs.save(&studio.host.dirs);
    }
}

/// The shelf's state.
#[derive(Default)]
pub struct Script {
    pub text: String,
    /// The favourite channels and the avoided ones as they were before all of
    /// them were cleared, to be had back.
    cleared: [Vec<String>; 2],
    passages: Vec<Passage>,
    next: i32,
    open: i32,
    /// The user does not want YouTube's; photographs are wanted too.
    without_tube: bool,
    photos: bool,
    run: u64,
    pub(super) running: Option<Arc<AtomicBool>>,
    /// Gemini being asked: which asking, and its stop.
    cut: u64,
    cutting: Option<Arc<AtomicBool>>,
    /// What each sentence needs being asked, and its stop.
    needing: Option<Arc<AtomicBool>>,
    /// Who cut the passages, and why not Gemini.
    note: String,
    /// The passages are being chosen for: how many are done, of how many.
    auto: Option<(usize, usize)>,
    /// Go on to that once the passages are cut.
    auto_next: bool,
    /// Since when they are being cut for that.
    cut_since: Option<Instant>,
    /// The user wants to see what was chosen before it is laid.
    look_first: bool,
    /// What choosing for them is at.
    doing: String,
    /// From when passages were laid, where some were.
    laid_from: Option<f64>,
    /// The narration being listened to, for when each passage is said.
    hearing: bool,
    /// When they are, and of which recording and passages that is so.
    voice: Option<(String, Vec<f64>)>,
    /// What all of it is of, as it was told once.
    whole: Option<auto::Whole>,
    /// How many had a scene when the run now on began, where it goes on from
    /// one before.
    before: Option<usize>,
    /// How many times scenes were laid: which time one coming is of.
    /// The lane the scenes were laid on last.
    laid_on: Option<LaneId>,
    lays: u64,
    /// Scenes on their way to the timeline.
    laying: Option<Laying>,
    /// The user took back what was laid while the rest was being chosen: no
    /// more goes there before the end.
    later: bool,
    /// The project all this is of.
    home: Option<String>,
    /// What was said of the scenes, and what came of that.
    review: mend::Review,
    /// Since when it is at work on them, and how many seconds it was before:
    /// of all the times it was gone on with.
    timed: Option<Instant>,
    spent: f64,
    /// All were chosen: once the last is laid it is done.
    chosen: bool,
    /// When that was and how long it took, as it is told.
    done: String,
}

/// That it was done `at` that time, after `seconds` of work.
fn done_at(at: &str, seconds: f64) -> String {
    let whole = seconds.round() as u64;
    let (hours, minutes) = (whole / 3600, whole % 3600 / 60);
    if hours > 0 {
        tf("footage.doneHours", &[&at, &hours, &minutes])
    } else {
        tf("footage.doneMinutes", &[&at, &minutes, &(whole % 60)])
    }
}

/// Scenes being fetched and laid as each comes, one step to undo for all
/// of them.
struct Laying {
    run: u64,
    total: usize,
    left: usize,
    missed: usize,
    /// The lane they are laid on, once the first has found or made it.
    lane: Option<LaneId>,
    /// Those laid by now.
    laid: Vec<ItemId>,
}

/// A scene here, and when it is shown.
#[derive(Clone)]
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

/// Which way of cutting a narration the passages kept with a project are
/// of: 2 cuts them as long as a picture stays up, 3 by the story they tell.
const CUT_BY: u32 = 4;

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
    /// See [`CUT_BY`]; nought before it was kept.
    by: u32,
    /// When each passage is said, and of which recording and passages that is
    /// so: it is not listened to again for the same.
    voice: Option<(String, Vec<f64>)>,
    /// What all of it is of. As it stands, for one that cannot be read to
    /// cost no more than itself.
    whole: serde_json::Value,
    /// The lane they were laid on.
    laid_on: Option<LaneId>,
    /// What came of its being looked over.
    review: serde_json::Value,
    /// See [`Script::spent`] and [`Script::done`].
    spent: f64,
    done: String,
}

/// Of what was laid for a passage, by `marks`, what is still there as it was;
/// and whether the user changed any of it. What is not there was taken away by
/// them where all of it had been laid, and never kept where it had not.
fn found_again(
    marks: Vec<(ItemId, String)>,
    laid: bool,
    there: impl Fn(ItemId) -> Option<Clip>,
) -> (Vec<(ItemId, Clip)>, bool) {
    let mut items = Vec::new();
    for (id, mark) in marks {
        match there(id) {
            Some(clip) if mark_of(&clip) == mark => items.push((id, clip)),
            None if !laid => {}
            _ => return (Vec::new(), true),
        }
    }
    (items, false)
}

/// What `clip` is, for it to be known again in another session as it was laid.
fn mark_of(clip: &Clip) -> String {
    // FNV-1a: the same in every build, which the standard one is not.
    let hash = (format!("{clip:?}").bytes()).fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

#[derive(serde::Serialize, serde::Deserialize)]
struct SavedPassage {
    #[serde(flatten)]
    written: Written,
    /// The scenes picked of YouTube's, the first one first.
    #[serde(default)]
    scenes: Vec<SavedScene>,
    /// What may stand in for them.
    #[serde(default)]
    spares: Vec<SavedScene>,
    /// A free library's film picked instead.
    #[serde(default)]
    item: Option<Item>,
    #[serde(default)]
    unsure: bool,
    #[serde(default)]
    laid: bool,
    /// Why it was chosen.
    #[serde(default)]
    note: String,
    #[serde(default)]
    asked: Option<auto::AskedBy>,
    /// What it is on the timeline as, and the [`mark_of`] each as it was laid;
    /// and whether the user changed it since.
    #[serde(default)]
    items: Vec<(ItemId, String)>,
    #[serde(default)]
    theirs: bool,
    #[serde(default)]
    begun: serde_json::Value,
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
            self.follow_changes(studio);
            return;
        }
        self.stop_cutting();
        self.stop_needing();
        self.stop_review();
        self.stop_looking();
        self.stop_laying();
        self.script = Script {
            home: project,
            // Numbers go on: an answer to the project before is to no one.
            next: self.script.next,
            run: self.script.run,
            cut: self.script.cut,
            lays: self.script.lays,
            without_tube: self.script.without_tube,
            photos: self.script.photos,
            look_first: self.script.look_first,
            cleared: std::mem::take(&mut self.script.cleared),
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
        // Cut the old way, some for half a minute, and nothing done with
        // them yet: to be cut anew.
        if saved.by < CUT_BY && saved.passages.iter().all(|passage| !passage.laid) {
            self.save_script();
            return;
        }
        let mut scenes = Vec::new();
        let mut passages = Vec::new();
        for passage in saved.passages {
            let on = (passage.items, passage.theirs);
            let kept = (passage.unsure, passage.laid, passage.note, passage.asked);
            let kept = (kept, on, passage.begun);
            scenes.push((passage.scenes, passage.spares, passage.item, kept));
            passages.push(passage.written);
        }
        self.take_passages(passages);
        self.script.laid_from = saved.laid_from;
        self.script.voice = saved.voice;
        self.script.whole = serde_json::from_value(saved.whole).ok();
        self.script.laid_on = saved.laid_on;
        self.script.spent = saved.spent;
        self.script.note.clone_from(&saved.done);
        self.script.done = saved.done;
        let document = studio.session.as_ref().map(|session| session.document());
        for (passage, (scenes, spares, item, kept)) in self.script.passages.iter_mut().zip(scenes) {
            let ((unsure, laid, note, asked), (items, theirs), begun) = kept;
            passage.begun = serde_json::from_value(begun).ok();
            let (items, changed) = found_again(items, laid, |id| {
                doc_view::item(document.as_ref()?, id).cloned()
            });
            passage.items = items;
            passage.theirs = theirs || changed;
            // Changed with some of its scenes still to come: left so.
            let laid = laid || changed;
            passage.note = note;
            passage.asked = asked;
            let shot = |scene: SavedScene| Shot {
                details: Arc::new(Details::kept(scene.video)),
                at: scene.at,
                sure: true,
            };
            passage.spares = spares.into_iter().map(shot).collect();
            let mut scenes = scenes.into_iter().map(shot);
            if let Some(first) = scenes.next() {
                passage.picked = Some(Find::Tube(first.details.video.clone()));
                passage.details = Some(first.details);
                passage.at = first.at;
                passage.unsure = unsure;
                passage.laid = laid;
            } else if let Some(item) = item {
                passage.picked = Some(Find::Stock(item));
                passage.unsure = unsure;
                passage.laid = laid;
            }
            passage.more = scenes.collect();
        }
        if let Some(project) = self.script.home.clone() {
            self.open_review(saved.review, &project, studio);
        }
        self.save_script();
    }

    fn save_script(&self) {
        let Some(project) = &self.script.home else {
            return;
        };
        let since = self
            .script
            .timed
            .map_or(0.0, |at| at.elapsed().as_secs_f64());
        let saved = Saved {
            spent: self.script.spent + since,
            done: self.script.done.clone(),
            text: self.script.text.clone(),
            laid_from: self.script.laid_from,
            by: CUT_BY,
            // None heard is by the guess, which costs nothing to make again.
            voice: (self.script.voice.clone()).filter(|(_, starts)| !starts.is_empty()),
            whole: serde_json::to_value(&self.script.whole).unwrap_or_default(),
            laid_on: self.script.laid_on,
            review: self.saved_review(),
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
                            see: passage.see.clone(),
                            common: passage.common,
                            sort: passage.sort,
                            who: passage.who.clone(),
                            nation: passage.nation.clone(),
                            signs: passage.signs.clone(),
                            never: passage.never.clone(),
                            level: passage.level,
                            seconds: passage.seconds,
                            block: passage.block.clone(),
                        },
                        scenes: (first.into_iter())
                            .chain(passage.more.iter().map(|shot| (&shot.details, shot.at)))
                            .map(|(details, at)| SavedScene {
                                video: details.video.clone(),
                                at,
                            })
                            .collect(),
                        spares: (passage.spares.iter())
                            .map(|shot| SavedScene {
                                video: shot.details.video.clone(),
                                at: shot.at,
                            })
                            .collect(),
                        item: match &passage.picked {
                            Some(Find::Stock(item)) => Some(item.clone()),
                            _ => None,
                        },
                        unsure: passage.unsure,
                        laid: passage.laid,
                        note: if passage.picked.is_some() {
                            passage.note.clone()
                        } else {
                            String::new()
                        },
                        asked: passage.asked.clone(),
                        // Those still to be replaced lie there as well.
                        items: (passage.items.iter().chain(&passage.old))
                            .map(|(id, clip)| (*id, mark_of(clip)))
                            .collect(),
                        theirs: passage.theirs,
                        begun: serde_json::to_value(&passage.begun).unwrap_or_default(),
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
        self.stop_laying();
        self.script.passages.clear();
        self.script.spent = 0.0;
        self.script.done.clear();
        self.script.laid_from = None;
        self.script.voice = None;
        self.script.whole = None;
        self.stop_review();
        // Of other passages.
        self.script.review = mend::Review::default();
        for written in passages {
            self.script.next += 1;
            self.script.passages.push(Passage {
                id: self.script.next,
                text: written.text,
                words: written.words,
                vi: written.vi,
                see: written.see,
                common: written.common,
                sort: written.sort,
                who: written.who,
                nation: written.nation,
                signs: written.signs,
                never: written.never,
                level: written.level,
                seconds: written.seconds,
                block: written.block,
                finds: None,
                busy: false,
                note: String::new(),
                picked: None,
                details: None,
                at: 0.0,
                unsure: false,
                laid: false,
                coming: 0,
                short: false,
                early: false,
                items: Vec::new(),
                old: Vec::new(),
                anew: false,
                spares: Vec::new(),
                asked: None,
                begun: None,
                theirs: false,
                more: Vec::new(),
            });
        }
        self.script.open = self.script.passages.first().map_or(0, |passage| passage.id);
    }

    /// Whether scenes are being looked for, or laid.
    pub(crate) fn is_looking(&self) -> bool {
        self.script.running.is_some() || self.script.laying.is_some() || self.script.review_waits()
    }

    /// The clock of the work put down: what it was at is stopped or done.
    fn untimed(&mut self) {
        if let Some(since) = self.script.timed.take() {
            self.script.spent += since.elapsed().as_secs_f64();
        }
        self.script.chosen = false;
    }

    fn stop_looking(&mut self) {
        self.untimed();
        if let Some(stop) = self.script.running.take() {
            stop.store(true, Ordering::Relaxed);
        }
        self.script.run += 1;
        self.stop_mending();
        self.script.auto = None;
        self.script.before = None;
        self.script.doing.clear();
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
                    self.script.cut_since = Some(Instant::now());
                    self.split(studio);
                } else {
                    self.auto(studio);
                }
            }
            ScriptMsg::AutoLay(on) => self.script.look_first = !on,
            ScriptMsg::Doing(run, what) => {
                if run == self.script.run {
                    self.script.doing = what;
                }
            }
            ScriptMsg::Reviewed(run, id, was, settled) => {
                if run != self.script.run {
                    return;
                }
                let settled = if self.script.moves(id) {
                    auto::only_moving(settled)
                } else {
                    settled
                };
                let Settled::Found(chosen, more, spares) = settled else {
                    return;
                };
                let shot = |one: auto::Chosen| Shot {
                    details: one.details,
                    at: one.at,
                    sure: one.sure,
                };
                // One the user changed meanwhile stays, on the shelf or on the
                // timeline.
                if let Some(passage) = self.passage(id)
                    && (!passage.laid || passage.early)
                    && (passage.details.as_ref()).is_some_and(|held| held.video.id == was)
                    && studio.lies_as_laid(&passage.items)
                {
                    let same = chosen.details.video.id == was
                        && (chosen.at - passage.at).abs() < 0.05
                        && more.len() == passage.more.len();
                    passage.note = chosen.why;
                    passage.unsure = !chosen.sure || auto::blurred(&chosen.details.video);
                    passage.spares = spares.into_iter().map(shot).collect();
                    if !same {
                        passage.picked = Some(Find::Tube(chosen.details.video.clone()));
                        passage.at = chosen.at;
                        passage.details = Some(chosen.details);
                        passage.more = more.into_iter().map(shot).collect();
                        passage.laid = false;
                        passage.anew = passage.coming > 0;
                        if !passage.anew {
                            passage.old = std::mem::take(&mut passage.items);
                        }
                    }
                }
                self.save_script();
            }
            ScriptMsg::AskedBy(run, id, by) => {
                if run == self.script.run
                    && let Some(passage) = self.passage(id)
                    && passage.picked.is_none()
                {
                    passage.asked = Some(by);
                }
            }
            ScriptMsg::Begun(run, all) => {
                if run != self.script.run {
                    return;
                }
                for (id, begun) in all {
                    if let Some(passage) = self.passage(id)
                        && passage.picked.is_none()
                    {
                        passage.begun = Some(begun);
                    }
                }
                self.save_script();
            }
            ScriptMsg::Whole(run, whole) => {
                if run == self.script.run {
                    self.script.whole = Some(whole);
                }
            }
            // Written with what comes next: there are a hundred of these.
            ScriptMsg::TurnedDown(run, id, video, at, wrong) => {
                if run == self.script.run
                    && let Some(begun) = self.passage(id).and_then(|one| one.begun.as_mut())
                {
                    begun.turned_down(video, at, wrong);
                }
            }
            ScriptMsg::Settled(run, id, settled) => {
                if run != self.script.run {
                    return;
                }
                // Whoever chose it: none gets round this.
                let moves = self.script.moves(id);
                let settled = if moves {
                    auto::only_moving(settled)
                } else {
                    settled
                };
                if let Some((done, _)) = &mut self.script.auto {
                    *done += 1;
                }
                let Some(passage) = self.passage(id) else {
                    return;
                };
                passage.busy = false;
                // Found, or nowhere to be found: asked for again it is looked
                // for from the first.
                passage.begun = None;
                // One the user picked meanwhile stays.
                if passage.picked.is_some() {
                    return;
                }
                let shot = |one: auto::Chosen| Shot {
                    details: one.details,
                    at: one.at,
                    sure: one.sure,
                };
                // Of what is right and only to be seen nothing waits.
                let right = match &settled {
                    Settled::Found(chosen, ..) => chosen.sure,
                    Settled::Free(_, sure) => *sure,
                    Settled::Nothing => false,
                };
                match settled {
                    Settled::Found(chosen, more, spares) => {
                        passage.note = chosen.why;
                        passage.picked = Some(Find::Tube(chosen.details.video.clone()));
                        passage.at = chosen.at;
                        passage.unsure = !chosen.sure || auto::blurred(&chosen.details.video);
                        passage.details = Some(chosen.details);
                        passage.laid = false;
                        passage.more = more.into_iter().map(shot).collect();
                        passage.spares = spares.into_iter().map(shot).collect();
                    }
                    Settled::Free(item, sure) => {
                        passage.note = if sure {
                            tf("footage.autoFilm", &[&item.source.name()])
                        } else {
                            tf("footage.autoFree", &[&item.source.name()])
                        };
                        passage.picked = Some(Find::Stock(item));
                        passage.unsure = !sure;
                        passage.laid = false;
                    }
                    Settled::Nothing if moves => passage.note = t("footage.openingNone"),
                    Settled::Nothing => passage.note = t("footage.autoNone"),
                }
                // What is surely right is on the timeline at once, to be looked
                // at; the review of the whole may still put another there.
                let drawn = |shot: &Arc<Details>| {
                    (shot.video.still.as_ref()).is_some_and(|still| still.card.is_some())
                };
                let words = passage.details.iter().any(drawn)
                    || passage.more.iter().any(|shot| drawn(&shot.details));
                let sure = right && !words;
                // The rest once the whole was looked over. What there is no other
                // for stays whatever is said then, so it is drawn meanwhile: all
                // that is drawn in a row at the end took five minutes.
                let ahead = if passage.spares.is_empty() {
                    passage.cards()
                } else {
                    Vec::new()
                };
                if !self.script.look_first && studio.session.is_some() {
                    if sure && !self.script.later {
                        self.lay_these(Some(id), studio);
                    }
                    for card in ahead.iter().filter(|card| card.starts_with("cut-")) {
                        self.want(card, Then::Keep, studio);
                    }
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
            ScriptMsg::Needs if self.script.needing.is_some() => self.stop_needing(),
            ScriptMsg::Needs => self.needs(studio),
            ScriptMsg::NeedsTold(stop, told) => {
                // Of a project closed since, or stopped: to nobody.
                if !(self.script.needing.as_ref()).is_some_and(|now| Arc::ptr_eq(now, &stop)) {
                    return;
                }
                self.script.needing = None;
                self.needs_told(told, studio);
            }
            ScriptMsg::Cut(cut, split) => {
                if cut != self.script.cut {
                    return;
                }
                self.script.cutting = None;
                let who = gemini::read_by().unwrap_or("AI");
                let note = match (&split.short, split.read) {
                    (None, _) => tf("footage.geminiDid", &[&who]),
                    (Some(why), 0) => tf("footage.geminiDidNot", &[&gemini_words(why)]),
                    (Some(why), read) => {
                        tf("footage.geminiDidPart", &[&read, &gemini_words(why), &who])
                    }
                };
                self.cut_as(split.passages, note, studio);
            }
            ScriptMsg::TonguePicked(nth) => {
                let name = TONGUES[(nth.max(0) as usize).min(TONGUES.len() - 1)];
                studio.prefs.footage_tongue = Some(name.to_owned());
                studio.prefs.save(&studio.host.dirs);
            }
            ScriptMsg::ChannelAdded(text) => {
                // One, or a list of them as it is copied from somewhere.
                let mut odd = false;
                for text in text.split([',', ';', '\n', '\r', '\t', ' ']) {
                    if text.trim().is_empty() {
                        continue;
                    }
                    match footage::channel_in(text) {
                        Some(channel) => {
                            add_channel(channel, studio, |prefs| &mut prefs.footage_channels)
                        }
                        None => odd = true,
                    }
                }
                if odd {
                    studio.notify(&t("footage.notAChannel"), true);
                }
            }
            ScriptMsg::ChannelRemoved(nth) => {
                remove_channel(nth, studio, |prefs| &mut prefs.footage_channels);
            }
            // By its name as well: that is what a claim is signed with.
            ScriptMsg::AvoidAdded(text) => {
                for name in names_in(&text) {
                    add_channel(name, studio, |prefs| &mut prefs.footage_avoided);
                }
            }
            ScriptMsg::AvoidRemoved(nth) => {
                remove_channel(nth, studio, |prefs| &mut prefs.footage_avoided);
            }
            ScriptMsg::ChannelsCleared(avoided) => {
                let held = list_of(&mut studio.prefs, avoided);
                if !held.is_empty() {
                    self.script.cleared[usize::from(avoided)] = std::mem::take(held);
                    studio.prefs.save(&studio.host.dirs);
                }
            }
            ScriptMsg::ChannelsBack(avoided) => {
                let back = std::mem::take(&mut self.script.cleared[usize::from(avoided)]);
                given_back(list_of(&mut studio.prefs, avoided), back);
                studio.prefs.save(&studio.host.dirs);
            }
            ScriptMsg::Reframe(on) => {
                studio.prefs.footage_whole = !on;
                studio.prefs.save(&studio.host.dirs);
            }
            ScriptMsg::Stills(nth) => {
                studio.prefs.footage_stills = Some(nth.clamp(0, STILLS.len() as i32 - 1) as u8);
                studio.prefs.save(&studio.host.dirs);
            }
            ScriptMsg::Swap(id) => self.swap(id),
            ScriptMsg::Slow(on) => {
                studio.prefs.footage_unslowed = !on;
                studio.prefs.save(&studio.host.dirs);
            }
            ScriptMsg::Story(on) => {
                studio.prefs.footage_by_story = on;
                studio.prefs.save(&studio.host.dirs);
            }
            ScriptMsg::KeepLooks(on) => {
                studio.prefs.footage_looks_kept = on;
                studio.prefs.save(&studio.host.dirs);
            }
            ScriptMsg::Commons(on) => {
                studio.prefs.footage_commons = on;
                studio.prefs.save(&studio.host.dirs);
            }
            ScriptMsg::OnlyChannels(on) => {
                studio.prefs.footage_only_channels = on;
                studio.prefs.save(&studio.host.dirs);
            }
            ScriptMsg::Anew => {
                self.save_script();
                if let Some(project) = &self.script.home {
                    concat_host::copies::keep_now(std::path::Path::new(project));
                }
                self.stop_looking();
                self.stop_laying();
                self.stop_cutting();
                studio.clear_footage();
                self.script.note.clear();
                self.take_passages(Vec::new());
                self.save_script();
                studio.notify(&t("footage.anewDone"), false);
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
                    passage.begun = None;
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
            ScriptMsg::Stop => {
                // While scenes are chosen this ends the choosing, and what was
                // chosen is laid; once more, and that ends as well.
                let chosen = self.script.auto.is_some() && !self.script.look_first;
                self.stop_review();
                self.stop_looking();
                self.stop_laying();
                self.save_script();
                if chosen {
                    self.write_report();
                    self.lay_waiting(studio);
                }
            }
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
                    passage.settled();
                }
                self.save_script();
            }
            ScriptMsg::Remove(id) => {
                self.script.passages.retain(|passage| passage.id != id);
                self.save_script();
            }
            ScriptMsg::Lay => self.lay(studio),
            ScriptMsg::Review(msg) => self.update_review(msg, studio),
            ScriptMsg::OneLane => {
                let say = studio.one_lane();
                studio.notify(&say, false);
            }
        }
    }

    /// The text into passages: Gemini's, where there is a key and the text
    /// does not say itself what to look for.
    fn split(&mut self, studio: &mut Studio) {
        self.stop_cutting();
        gemini::begin();
        let text = self.script.text.clone();
        if script::written(&text) {
            self.cut_as(script::passages(&text), String::new(), studio);
            return;
        }
        let keys = studio.prefs.gemini();
        if keys.is_empty() || text.trim().is_empty() {
            let none = studio.prefs.ai_keys.is_empty();
            let why = if none {
                t("footage.geminiNoKey")
            } else {
                t("footage.keysOff")
            };
            let note = tf("footage.geminiDidNot", &[&why]);
            self.cut_as(script::passages(&text), note, studio);
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.script.cutting = Some(Arc::clone(&stop));
        let cut = self.script.cut;
        let story = studio.prefs.footage_by_story;
        apart(
            move || {
                let _patient = concat_host::gap::patient(&stop);
                gemini::split(&keys, &text, story, &stop)
            },
            move |studio, split| {
                let msg = ScriptMsg::Cut(cut, split);
                studio.handle(Msg::Footage(FootageMsg::Script(msg)));
            },
        );
    }

    /// What each sentence is to be shown by, asked and written down: for the
    /// user to read, while how scenes are chosen stays as it is.
    fn needs(&mut self, studio: &mut Studio) {
        let keys = studio.prefs.gemini();
        let mut text = self.script.text.clone();
        if script::written(&text) {
            // What is said alone: the words to look for stand beside it.
            let said: Vec<String> = (script::passages(&text).into_iter())
                .map(|passage| passage.text)
                .collect();
            text = said.join("\n");
        }
        if text.trim().is_empty() {
            studio.notify(&t("footage.scriptEmpty"), true);
            return;
        }
        if keys.is_empty() {
            let why = if studio.prefs.ai_keys.is_empty() {
                t("footage.geminiNoKey")
            } else {
                t("footage.keysOff")
            };
            studio.notify(&tf("footage.needsNot", &[&why]), true);
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.script.needing = Some(Arc::clone(&stop));
        let held = Arc::clone(&stop);
        apart(
            move || {
                let _patient = concat_host::gap::patient(&held);
                gemini::needs::needs(&keys, &text, &held)
            },
            move |studio, told| {
                let msg = ScriptMsg::NeedsTold(stop, told);
                studio.handle(Msg::Footage(FootageMsg::Script(msg)));
            },
        );
    }

    fn stop_needing(&mut self) {
        if let Some(stop) = self.script.needing.take() {
            stop.store(true, Ordering::Relaxed);
        }
    }

    fn needs_told(
        &mut self,
        told: Result<gemini::needs::Table, gemini::Trouble>,
        studio: &mut Studio,
    ) {
        let table = match told {
            Ok(table) => table,
            Err(why) => {
                studio.notify(&tf("footage.needsNot", &[&gemini_words(&why)]), true);
                return;
            }
        };
        let home = self.script.home.as_ref().map(PathBuf::from);
        let Some(home) = home.or_else(|| self.dirs.as_ref().map(|dirs| dirs.data.clone())) else {
            return;
        };
        let path = home.join("bang-hinh-can-tim.html");
        if let Err(error) = std::fs::write(&path, table.page()) {
            studio.notify(&tf("footage.needsNot", &[&error]), true);
            return;
        }
        let (core, free, _) = table.counted();
        let at = path.display().to_string();
        studio.notify(&tf("footage.needsDone", &[&core, &free, &at]), false);
        if let Err(error) = crate::platform::open_link(&at) {
            log::warn!("footage: {at} did not open: {error}");
        }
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
        let since = self.script.cut_since.take();
        if std::mem::take(&mut self.script.auto_next) {
            // What it took to cut it is of it as well.
            self.script.spent = since.map_or(0.0, |at| at.elapsed().as_secs_f64());
            self.auto(studio);
        }
    }

    /// A video chosen for every passage that has none, and the place in it.
    fn auto(&mut self, studio: &mut Studio) {
        let Some(dirs) = self.dirs.clone() else {
            return;
        };
        self.stop_looking();
        self.script.timed = Some(Instant::now());
        self.make_way();
        // How long each is said for, by the narration where there is one:
        // that much of a video is looked for.
        if self.hear(After::Choose, studio) {
            return;
        }
        self.pace(studio);
        self.script.open = 0;
        self.script.later = false;
        if !self.script.look_first {
            self.lay_waiting(studio);
        }
        let (avoided, channels, commons, only) = (
            studio.prefs.footage_avoided.clone(),
            studio.prefs.footage_channels.clone(),
            studio.prefs.footage_commons,
            studio.prefs.keeps_to_channels(),
        );
        let mut used: HashMap<String, Vec<(f64, f64)>> = HashMap::new();
        let mut tasks = Vec::new();
        let mut said = 0.0;
        for (nth, passage) in self.script.passages.iter_mut().enumerate() {
            let begins = said;
            said += passage.seconds;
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
                .filter(|video| {
                    let own = video.chosen || video.is_by(&channels);
                    !video.is_by(&avoided) && (own || !only && (video.commons || !commons))
                })
                .collect();
            tasks.push(auto::Task {
                videos,
                ..task_of(passage, nth, begins)
            });
        }
        if tasks.is_empty() {
            // Nothing was left to do: done when it was before.
            if !self.script.done.is_empty() {
                self.script.timed = None;
            }
            self.auto_ended(None, studio);
            return;
        }
        let run = self.script.run;
        let stop = Arc::new(AtomicBool::new(false));
        self.script.running = Some(Arc::clone(&stop));
        self.script.auto = Some((0, tasks.len()));
        self.script.before = self.left().map(|_| {
            let held = self.script.passages.iter();
            held.filter(|passage| passage.picked.is_some()).count()
        });
        // Why the run before stopped is no longer so.
        self.script.note.clear();
        self.script.done.clear();
        let mut asker = self.asker(dirs, stop, studio);
        asker.tube = true;
        for passage in &self.script.passages {
            asker.told += passage.seconds;
            passage.count(&mut asker.had);
        }
        let about = self.about();
        self.script.review.fresh = true;
        let tell = |msg: ScriptMsg| {
            crate::host::on_ui(move |studio, _, _| {
                studio.handle(Msg::Footage(FootageMsg::Script(msg)));
            });
        };
        at_work(asker, about, tasks, used, run, tell, move |studio, why| {
            let msg = ScriptMsg::AutoEnded(run, why);
            studio.handle(Msg::Footage(FootageMsg::Script(msg)));
        });
    }

    /// What the whole is about: enough of its opening to say.
    fn about(&self) -> String {
        let whole: Vec<&str> = (self.script.passages.iter())
            .map(|passage| passage.text.as_str())
            .collect();
        whole.join(" ").chars().take(5000).collect()
    }

    /// How many passages are without a scene, or have one that never came to
    /// the timeline, where some were looked for already: what is there to go
    /// on with. None for one not begun, and for one that is done.
    fn left(&self) -> Option<usize> {
        let all = &self.script.passages;
        let begun = |one: &Passage| one.picked.is_some() || one.begun.is_some();
        let lacks = |one: &&Passage| one.picked.is_none() || !self.script.look_first && one.waits();
        let left = all.iter().filter(lacks).count();
        (left > 0 && all.iter().any(begun)).then_some(left)
    }

    fn auto_ended(&mut self, why: Failed, studio: &mut Studio) {
        self.script.running = None;
        self.trial_over(studio);
        self.script.doing.clear();
        // What was cut on the way is on the kept shelf too.
        self.read_kept();
        self.tidy(studio);
        self.script.auto = None;
        self.script.before = None;
        self.setup = None;
        for passage in &mut self.script.passages {
            if passage.picked.is_none() {
                passage.busy = false;
            }
            // It was looked over, or will not be: what is laid stays.
            passage.early = false;
        }
        if let Some(why) = why {
            self.untimed();
            self.script.note.clone_from(&why);
            // What was chosen until then is there to work with.
            if !self.script.look_first {
                self.lay_waiting(studio);
            }
            self.write_report();
            self.laying_over(studio);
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
        let empty: Vec<String> = (self.script.passages.iter().enumerate())
            .filter(|(_, passage)| passage.picked.is_none() && self.script.moves(passage.id))
            .map(|(nth, _)| (nth + 1).to_string())
            .collect();
        if !empty.is_empty() {
            self.script.note.push(' ');
            let told = tf("footage.openingLeft", &[&empty.join(", ")]);
            self.script.note.push_str(&told);
        }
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
        // Why there are more words and photographs than there would be.
        if concat_host::footage::youtube_was_shut() {
            self.script.note.push(' ');
            self.script.note.push_str(&t("footage.verify"));
        }
        if !self.script.done.is_empty() {
            self.script.note.push(' ');
            self.script.note.push_str(&self.script.done);
        }
        self.write_report();
        if !self.script.look_first {
            self.lay_waiting(studio);
        }
        self.script.chosen = true;
        self.laying_over(studio);
    }

    /// Writes beside the project what each passage is shown by, why, and which
    /// are to be looked at: what is wrong is found by that and not by watching
    /// all of it.
    fn write_report(&self) {
        let Some(home) = &self.script.home else {
            return;
        };
        let mut had = Had::default();
        let mut told = 0.0;
        let mut rows = String::new();
        for (nth, passage) in self.script.passages.iter().enumerate() {
            told += passage.seconds;
            passage.count(&mut had);
            let title = match &passage.picked {
                Some(Find::Tube(video)) => video.title.clone(),
                Some(Find::Stock(item)) => item.title.clone(),
                None => "-".to_owned(),
            };
            let state = match (&passage.picked, passage.unsure) {
                (None, _) => t("footage.reportNone"),
                (_, true) => t("footage.reportLook"),
                (_, false) => t("footage.reportGood"),
            };
            rows.push_str(&format!(
                "{}. [{state}] {}\r\n   {title}\r\n   {}\r\n\r\n",
                nth + 1,
                passage.text,
                passage.note
            ));
        }
        let part = |seconds: f64| (seconds / f64::max(told, 1.0) * 100.0).round();
        let head = tf(
            "footage.reportHead",
            &[&part(had.moving), &had.pages, &part(had.words)],
        );
        let path = PathBuf::from(home).join("bao-cao-chon-canh.txt");
        let text = format!("\u{feff}{head}\r\n{}\r\n\r\n{rows}", self.script.note);
        if let Err(error) = std::fs::write(&path, text) {
            log::warn!("footage: the report was not written: {error}");
        }
    }

    /// A scene that would not come: another video's in its place, where one
    /// was found, or why not beside its passage. Whether there is another.
    pub(super) fn stand_in(
        &mut self,
        card: &str,
        why: Option<&str>,
        then: &Then,
        studio: &mut Studio,
    ) -> bool {
        let Then::Lay { run, passage, .. } = then else {
            return false;
        };
        let current = (self.script.laying.as_ref()).is_some_and(|laying| laying.run == *run);
        // Stopped: no other is to come. Where YouTube turns everyone away one
        // of those cut before, or a photograph, may.
        let Some(why) = why.filter(|_| current) else {
            return false;
        };
        let taken: Vec<(String, (f64, f64))> = (self.script.passages.iter())
            .flat_map(Passage::used)
            .collect();
        let moves = self.script.moves(*passage);
        let Some(held) = self.passage(*passage) else {
            return false;
        };
        held.note = why.to_owned();
        if !card.starts_with("cut-") {
            return false;
        }
        let each = held.each();
        let free = |shot: &Shot| {
            (!moves || auto::may_open(&shot.details.video))
                && (taken.iter()).all(|(id, (from, to))| {
                    *id != shot.details.video.id || shot.at >= *to || shot.at + each <= *from
                })
        };
        let Some(at) = held.spares.iter().position(free) else {
            return false;
        };
        let shot = held.spares.remove(at);
        held.unsure = !shot.sure || auto::blurred(&shot.details.video);
        let nth = card.rsplit('-').next().and_then(|nth| nth.parse().ok());
        match nth.filter(|_| card.matches('-').count() == 2) {
            None => {
                held.picked = Some(Find::Tube(shot.details.video.clone()));
                held.details = Some(shot.details);
                held.at = shot.at;
            }
            Some(nth) => {
                let nth: usize = nth;
                match held.more.get_mut(nth.wrapping_sub(1)) {
                    Some(more) => *more = shot,
                    None => return false,
                }
            }
        }
        held.note = t("footage.stoodIn");
        self.save_script();
        self.want(card, then.clone(), studio)
    }

    /// The next of what is held for a passage in the place of its first
    /// scene, which goes to the end of the line.
    fn swap(&mut self, id: i32) {
        let Some(held) = self.passage(id) else {
            return;
        };
        let (Some(Find::Tube(_)), Some(details)) = (&held.picked, held.details.clone()) else {
            return;
        };
        if held.spares.is_empty() {
            return;
        }
        let next = held.spares.remove(0);
        held.spares.push(Shot {
            details,
            at: held.at,
            sure: !held.unsure,
        });
        held.picked = Some(Find::Tube(next.details.video.clone()));
        held.at = next.at;
        held.unsure = !next.sure || auto::blurred(&next.details.video);
        held.details = Some(next.details);
        held.laid = false;
        held.settled();
        held.note = t("footage.swapped");
        self.save_script();
    }

    /// One of the scenes being laid is here, and goes on the timeline; or
    /// will not come.
    pub(super) fn scene_here(
        &mut self,
        run: u64,
        passage: i32,
        scene: Option<Laid>,
        studio: &mut Studio,
    ) {
        let Some(laying) = (self.script.laying.as_mut()).filter(|laying| laying.run == run) else {
            return;
        };
        laying.left = laying.left.saturating_sub(1);
        let came = scene.is_some();
        let choosing = self.script.auto.is_some();
        if let Some(scene) = scene {
            let at = (self.script.passages.iter()).position(|held| held.id == passage);
            let old = at.map(|at| std::mem::take(&mut self.script.passages[at].old));
            let old = old.unwrap_or_default();
            // Moved, cut or taken away by the user meanwhile: theirs stays.
            let theirs = !studio.lies_as_laid(&old);
            if theirs {
                log::info!("footage: passage {passage}: changed by hand, and left so");
                if let Some(at) = at {
                    let held = &mut self.script.passages[at];
                    (held.coming, held.short, held.laid) = (0, false, true);
                    held.settled();
                    held.theirs = true;
                }
            } else {
                let before = laying.laid.len();
                let old: Vec<ItemId> = old.into_iter().map(|(id, _)| id).collect();
                let instead = old.len();
                let name = format!("{LASTING}footage-{run}");
                let on = (&mut laying.lane, &mut laying.laid);
                if !studio.lay_scene(&name, on, old, scene) {
                    // Undone while they were coming. Those still to be chosen
                    // are chosen all the same, and laid at the end.
                    if choosing {
                        self.script.later = true;
                    } else {
                        self.stop_looking();
                    }
                    self.stop_laying();
                    return;
                }
                self.script.laid_on = laying.lane;
                log::info!(
                    "footage: passage {passage}: on the timeline {}, in place of {instead}",
                    if choosing { "ahead" } else { "at the end" }
                );
                let new = studio.as_laid(&laying.laid[before..]);
                // Scene after scene the autosave is put off: with the app gone
                // meanwhile the script would tell of clips nobody kept.
                studio.save(false);
                if let Some(at) = at {
                    self.script.passages[at].items.extend(new);
                }
            }
        } else {
            laying.missed += 1;
        }
        let mut again = false;
        if let Some(held) = self.passage(passage) {
            held.coming = held.coming.saturating_sub(1);
            held.short |= !came;
            if held.coming == 0 {
                held.laid = !held.short && !held.anew;
                // Chosen anew while it was on its way.
                if std::mem::take(&mut held.anew) {
                    held.old = std::mem::take(&mut held.items);
                    again = !choosing;
                }
            }
        }
        if again {
            self.lay_these(Some(passage), studio);
        }
        self.save_script();
        self.laying_over(studio);
    }

    /// Says how it went, once nothing more is coming.
    fn laying_over(&mut self, studio: &mut Studio) {
        let over = self.script.auto.is_none()
            && (self.script.laying.as_ref()).is_some_and(|laying| laying.left == 0);
        if let Some(laying) = self.script.laying.take_if(|_| over) {
            let done = laying.total - laying.missed;
            studio.notify(
                &tf("footage.laidAll", &[&done, &laying.missed]),
                laying.missed > 0,
            );
        }
        if self.script.auto.is_none() && self.script.laying.is_none() {
            if self.script.chosen && self.script.timed.is_some() {
                self.untimed();
                let now = chrono::Local::now().format("%H:%M %d/%m/%Y").to_string();
                self.script.done = done_at(&now, self.script.spent);
                log::info!("footage: all of it done in {:.0} s", self.script.spent);
                self.script.note.push(' ');
                self.script.note.push_str(&self.script.done);
                self.write_report();
                self.save_script();
                studio.notify(&self.script.done, false);
            }
            self.all_laid(studio);
        }
    }

    /// Nothing more is laid; what is on the timeline stays.
    fn stop_laying(&mut self) {
        for job in self.jobs.values() {
            if (job.then.iter()).any(|then| matches!(then, Then::Lay { .. })) {
                job.cancel.store(true, Ordering::Relaxed);
            }
        }
        self.script.laying = None;
        self.script.lays += 1;
        for passage in &mut self.script.passages {
            passage.coming = 0;
            if std::mem::take(&mut passage.anew) {
                passage.old = std::mem::take(&mut passage.items);
            }
        }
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
        // TinyASR's for the language, where there is one; else the largest
        // there is that knows it: the fast one does not know Vietnamese.
        let quick = (vietnamese)
            .then(|| concat_speech::tinyasr::pack_for(&studio.host.dirs, "vi"))
            .flatten();
        let model = (super::super::settings::installed(&studio.settings.transcribers).iter())
            .filter(|model| {
                !vietnamese
                    || !(concat_speech::transcribe::english_only(&model.id)
                        || model.id == concat_speech::parakeet::ID)
            })
            .filter(|model| concat_speech::tinyasr::pack(&model.id).is_none())
            .max_by(|a, b| a.megabytes.total_cmp(&b.megabytes))
            .map(|model| model.id.clone());
        let model = quick.map(|pack| pack.id.to_owned()).or(model);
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
                let hints = match (&language, quick) {
                    (Some(language), Some(_)) => {
                        concat_speech::tinyasr::names(&texts.join("\n"), language)
                    }
                    _ => Vec::new(),
                };
                let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
                let hear = |model: &str, hints: &[String]| {
                    let words = listen(&dirs, &clips, model, language.as_deref(), hints, &stop)?;
                    Ok::<_, Failed>(script::timed(&texts, &words))
                };
                if let Some(times) = hear(&model, &hints)? {
                    return Ok(times);
                }
                // Heard, and not this script: whisper has its say first.
                let other = (quick.zip(language.as_deref())).and_then(|(_, language)| {
                    concat_speech::transcribe::best_whisper_for(&dirs, Some(language))
                });
                if let Some(whisper) = other {
                    log::warn!("footage: {model} did not hear this script; {whisper} listens");
                    if let Some(times) = hear(&whisper, &[])? {
                        return Ok(times);
                    }
                }
                Err(Some(t("footage.voiceOther")))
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
            lines: self.most(),
            keys: [Source::Pexels, Source::Pixabay].map(|source| (source, keys_of(studio, source))),
            gemini: studio.prefs.gemini(),
            avoided: studio.prefs.footage_avoided.clone(),
            commons: studio.prefs.footage_commons,
            only: studio.prefs.keeps_to_channels(),
            press_shut: Arc::default(),
            pictured: Once::default(),
            papers: Papers::AsNow,
            cold: Arc::default(),
            turn: Arc::default(),
            asked: Arc::default(),
            reframe: !studio.prefs.footage_whole,
            slowly: !studio.prefs.footage_unslowed,
            looks: (studio.prefs.footage_looks_kept).then(|| looks_in(&studio.host.dirs)),
            tube: !self.script.without_tube,
            tongue: tongue_of(studio),
            channels: studio.prefs.footage_channels.clone(),
            lost: Vec::new(),
            photos: self.script.photos,
            stills: STILLS[stills_of(studio)],
            told: 0.0,
            whole: self.script.whole.clone(),
            better: false,
            story: (self.script.passages.iter()).any(|passage| passage.block.is_some()),
            times: (self.shops.values())
                .flat_map(|shop| &shop.sold)
                .filter_map(|sold| Some((sold.name.clone(), sold.times?)))
                .collect(),
            had: Had::default(),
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
        passage.asked = None;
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
            let own = video.chosen || video.is_by(&studio.prefs.footage_channels);
            let commons = studio.prefs.footage_commons && !video.commons && !own;
            self.read_video(open, video.id, words, sought.seconds, commons);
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
    /// With `commons`, it is to say itself that others may use it.
    fn read_video(
        &self,
        passage: i32,
        id: String,
        words: Vec<(Tongue, String)>,
        seconds: f64,
        commons: bool,
    ) {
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
                if commons && !details.commons() {
                    return Err(Some(t("footage.notCommons")));
                }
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

    /// The scenes of the project that is open the passages `numbers` are shown
    /// by, as they are counted on the page: what each was to show, and its
    /// file. What was drawn here is no scene. Nothing is fetched and nothing
    /// changed.
    pub(super) fn own_scenes(&self, numbers: &[usize]) -> Vec<(usize, gemini::Needed, PathBuf)> {
        let Some(folder) =
            (self.script.home.as_ref()).map(|home| PathBuf::from(home).join("footage"))
        else {
            return Vec::new();
        };
        let names: Vec<String> = (std::fs::read_dir(&folder).into_iter().flatten().flatten())
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect();
        let mut found = Vec::new();
        for number in numbers {
            let passage = (number.checked_sub(1)).and_then(|nth| self.script.passages.get(nth));
            let Some(passage) = passage else { continue };
            let first = match (&passage.picked, &passage.details) {
                (Some(Find::Tube(_)), Some(details)) => Some((details, passage.at)),
                _ => None,
            };
            let more = passage.more.iter().map(|shot| (&shot.details, shot.at));
            for (details, at) in first.into_iter().chain(more) {
                if (details.video.still.as_ref()).is_some_and(|still| still.card.is_some()) {
                    continue;
                }
                let Some(name) = cut_from(&names, &details.video.id, at) else {
                    continue;
                };
                // By what it was chosen, and not by what was thought of first.
                let by = passage.asked.clone().unwrap_or_else(|| auto::AskedBy {
                    see: passage.see.clone(),
                    who: passage.who.clone(),
                    nation: passage.nation.clone(),
                    block: passage.block.clone(),
                    ..auto::AskedBy::default()
                });
                let needed = gemini::Needed {
                    text: passage.text.clone(),
                    see: by.see,
                    who: by.who,
                    nation: by.nation,
                    early: by.early,
                    steered: by.steered,
                    stands: by.stands,
                    any_day: by.any_day,
                    block: by.block,
                    seconds: passage.seconds,
                    from: auto::called(details),
                    event: passage.sort == script::Sort::Event,
                    never: passage.never.clone(),
                    level: passage.level,
                    ..gemini::Needed::default()
                };
                found.push((*number, needed, folder.join(name)));
            }
        }
        found
    }

    /// Whether the project that is open has any passages with a scene.
    pub(super) fn has_scenes(&self) -> bool {
        (self.script.passages.iter())
            .any(|passage| matches!(passage.picked, Some(Find::Tube(_))) && passage.laid)
    }

    /// What the narration is of, as the models are told it.
    pub(super) fn own_about(&self) -> String {
        let whole: Vec<&str> = (self.script.passages.iter())
            .map(|passage| passage.text.as_str())
            .collect();
        whole.join(" ").chars().take(5000).collect()
    }

    /// The scene a picked video is cut to.
    pub(super) fn script_cut(&self, card: &str) -> Option<(Scene, Arc<Details>)> {
        if let Some(card) = card.strip_prefix("mend-") {
            return self.better_cut(card);
        }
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
        let count = 1 + passage.more.len();
        let (start, end) = span(at, passage.seconds, count, details.video.duration);
        let scene = Scene {
            id: -1,
            start,
            end,
            peak: 0,
        };
        Some((scene, Arc::clone(details)))
    }

    /// An item of a free library offered for a passage.
    pub(super) fn script_item(&self, id: &str) -> Option<&Item> {
        (self.script.passages.iter())
            .flat_map(|passage| passage.finds.iter().flatten().chain(&passage.picked))
            .chain(self.script.review.better())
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
            // They are there: laid again they would be there twice.
            let there = self.script.laid_on.zip(studio.session.as_ref());
            if there.is_some_and(|(lane, session)| {
                doc_view::items(&session.document())
                    .iter()
                    .any(|(_, item)| item.lane == lane)
            }) {
                studio.notify(&t("footage.laidAlready"), false);
                return;
            }
            self.script.laid_from = None;
            for passage in &mut self.script.passages {
                passage.laid = false;
                // None of them is there any more.
                passage.settled();
            }
        }
        self.lay_waiting(studio);
        if let Some(laying) = &self.script.laying {
            studio.notify(&tf("footage.laying", &[&laying.total]), false);
        }
    }

    /// Everything picked and not laid yet, fetched and laid where its
    /// passage is said, each as it comes.
    fn lay_waiting(&mut self, studio: &mut Studio) {
        self.lay_these(None, studio);
    }

    /// The same, of all of them or of passage `only`.
    fn lay_these(&mut self, only: Option<i32>, studio: &mut Studio) {
        if studio.session.is_none() {
            return;
        }
        let voice = self.pace(studio);
        let start = voice
            .or(self.script.laid_from)
            .unwrap_or_else(|| f64::from(studio.playhead.max(0.0)));
        self.script.laid_from = Some(start);
        let mut at = start;
        let early = self.script.auto.is_some();
        let mut wanted = Vec::new();
        for passage in &mut self.script.passages {
            let (cards, each) = (passage.cards(), passage.each());
            // Said too fast to be seen: the one before it stays up.
            let asked = only.is_none_or(|only| only == passage.id);
            if asked && passage.waits() && !cards.is_empty() && each >= 0.2 {
                // Stopped with some of its scenes laid: they go with the first
                // that comes, or they would be there twice.
                passage.old.append(&mut passage.items);
                (passage.coming, passage.short) = (cards.len(), false);
                passage.early = only.is_some() && early;
                for (nth, card) in cards.into_iter().enumerate() {
                    wanted.push((passage.id, card, at + each * nth as f64, each));
                }
            }
            at += passage.seconds;
        }
        if wanted.is_empty() {
            return;
        }
        if self.script.laying.is_none() {
            self.script.lays += 1;
        }
        let run = self.script.lays;
        let laying = self.script.laying.get_or_insert_with(|| Laying {
            run,
            total: 0,
            left: 0,
            missed: 0,
            lane: None,
            laid: Vec::new(),
        });
        laying.total += wanted.len();
        laying.left += wanted.len();
        for (passage, card, start, seconds) in wanted {
            let then = Then::Lay {
                run,
                passage,
                start,
                seconds,
            };
            if !self.want(&card, then, studio) {
                self.scene_here(run, passage, None, studio);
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
        let mut stages: Vec<String> = self.review_stage().into_iter().collect();
        if let Some((done, total)) = script.auto {
            stages.push(match script.before {
                Some(before) => tf(
                    "footage.goingOn",
                    &[&(before + done), &script.passages.len()],
                ),
                None => tf("footage.autoProgress", &[&done, &total]),
            });
            if !script.doing.is_empty() {
                stages.push(script.doing.clone());
            }
            // The timeline is empty all the while: it looks forgotten.
            if !script.look_first && script.laying.is_none() {
                stages.push(t("footage.autoWaits"));
            }
        }
        if let Some(laying) = &script.laying {
            let done = laying.total - laying.left;
            stages.push(tf("footage.layProgress", &[&done, &laying.total]));
        }
        stages.join("\n")
    }

    /// Whose the pictures picked are, to go under the finished video.
    fn credits(&self) -> String {
        let mut held = HashSet::new();
        let mut lines = Vec::new();
        for passage in &self.script.passages {
            let first = match (&passage.picked, &passage.details) {
                (Some(Find::Tube(_)), Some(details)) => Some(details),
                (Some(Find::Stock(item)), _) => {
                    let line = [&item.title, &item.author, &item.license, &item.page]
                        .into_iter()
                        .filter(|part| !part.is_empty())
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(" - ");
                    if held.insert(item.id.clone()) {
                        lines.push(line);
                    }
                    None
                }
                _ => None,
            };
            for details in first
                .into_iter()
                .chain(passage.more.iter().map(|shot| &shot.details))
            {
                let video = &details.video;
                if held.insert(video.id.clone()) {
                    let license = if details.commons() {
                        " (Creative Commons BY)"
                    } else {
                        ""
                    };
                    if let Some(still) = &video.still {
                        lines.push(format!("{} - {}", video.title, still.page));
                        continue;
                    }
                    lines.push(format!(
                        "{} - {} - https://youtu.be/{}{license}",
                        video.title, video.channel, video.id
                    ));
                }
            }
        }
        lines.join("\n")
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

    pub(super) fn passage_rows(&self, channels: &[String]) -> Vec<PassageData> {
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
                            read.filter(|_| video.still.is_none())
                                .map(|_| clock(passage.at, true))
                                .unwrap_or_default(),
                        )
                    }
                };
                let note = match passage.outside(channels) {
                    Some(outside) => {
                        format!(
                            "{} · {}",
                            passage.note,
                            tf("footage.fitOutside", &[&outside])
                        )
                    }
                    None => passage.note.clone(),
                };
                PassageData {
                    id: passage.id,
                    number: nth as i32 + 1,
                    text: passage.text.as_str().into(),
                    see: passage.see.as_str().into(),
                    words: passage.words.as_str().into(),
                    vi: passage.vi.as_str().into(),
                    seconds: passage.seconds as f32,
                    busy: passage.busy,
                    found: (passage.finds.as_ref()).map_or(-1, |finds| finds.len() as i32),
                    note: if passage.early {
                        tf("footage.early", &[&note]).into()
                    } else {
                        note.into()
                    },
                    picked: passage.picked.is_some(),
                    unsure: passage.unsure,
                    more: passage.more.len() as i32,
                    progress: self.progress(&card),
                    ready: self.file_of(&card).is_some(),
                    card: card.into(),
                    name: name.into(),
                    thumb,
                    at: at.into(),
                    spares: passage.spares.len() as i32,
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
        page.set_needing(script.needing.is_some());
        page.set_script_note(script.note.as_str().into());
        page.set_tongue(tongue_of(studio) as i32);
        let channels: Vec<SharedString> = (studio.prefs.footage_channels.iter())
            .map(|channel| {
                let name = channel.trim_start_matches("https://www.youtube.com/");
                SharedString::from(name)
            })
            .collect();
        page.set_channels(slint::ModelRc::new(slint::VecModel::from(channels)));
        let avoided: Vec<SharedString> = (studio.prefs.footage_avoided.iter())
            .map(SharedString::from)
            .collect();
        page.set_avoided(slint::ModelRc::new(slint::VecModel::from(avoided)));
        page.set_channels_cleared(script.cleared[0].len() as i32);
        page.set_avoided_cleared(script.cleared[1].len() as i32);
        page.set_commons_only(studio.prefs.footage_commons);
        page.set_only_channels(studio.prefs.keeps_to_channels());
        page.set_reframes(!studio.prefs.footage_whole);
        page.set_slows(!studio.prefs.footage_unslowed);
        page.set_by_story(studio.prefs.footage_by_story);
        page.set_keeps_looks(studio.prefs.footage_looks_kept);
        page.set_stills(stills_of(studio) as i32);
        page.set_credits(self.credits().into());
        page.set_tube_wanted(!script.without_tube);
        page.set_photos_wanted(script.photos);
        page.set_looking(self.is_looking());
        self.publish_review(page, studio);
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
        page.set_left(self.left().unwrap_or(0) as i32);
        page.set_stage(self.stage().into());
        page.set_auto_lays(!script.look_first);
    }
}

/// A folder of its own for what is looked over in a run begun now.
fn looks_in(dirs: &AppDirs) -> PathBuf {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let now = now.map_or(0, |now| now.as_secs());
    dirs.data.join("soat-hinh").join(now.to_string())
}

/// What there is to choose for `passage`, the `nth` from 0, said when so many
/// seconds of it all were.
fn task_of(passage: &Passage, nth: usize, begins: f64) -> auto::Task {
    auto::Task {
        id: passage.id,
        text: passage.text.clone(),
        see: passage.see.clone(),
        common: passage.common,
        sort: passage.sort,
        who: passage.who.clone(),
        nation: passage.nation.clone(),
        signs: passage.signs.clone(),
        never: passage.never.clone(),
        level: passage.level,
        early: nth < EARLY,
        moves: begins < MOVES,
        front: nth < EARLY && begins < FRONT,
        steered: false,
        stands: None,
        any_day: false,
        shots: shots(passage.seconds),
        sought: passage.sought(),
        videos: Vec::new(),
        block: passage.block.clone(),
        begun: passage.begun.clone(),
        not: Vec::new(),
    }
}

/// Chooses for `tasks` on a thread of its own, says to `tell` what comes of
/// each and how it goes, and to `then` that it is over, with why where it
/// could not go on.
fn at_work(
    mut asker: Asker,
    about: String,
    tasks: Vec<auto::Task>,
    used: HashMap<String, Vec<(f64, f64)>>,
    run: u64,
    tell: impl Fn(ScriptMsg) + Send + Sync + 'static,
    then: impl FnOnce(&mut Studio, Failed) + Send + 'static,
) {
    apart(
        move || {
            // What takes long says for how long it has been at it: a line
            // that stood for a minute and a half was taken for a fault.
            let now: Mutex<Option<(String, Instant)>> = Mutex::new(None);
            let held = || now.lock().unwrap_or_else(PoisonError::into_inner);
            let over = AtomicBool::new(false);
            let told = |msg: ScriptMsg| {
                if let ScriptMsg::Doing(_, what) = &msg {
                    *held() = Some((what.clone(), Instant::now()));
                }
                tell(msg);
            };
            let why = std::thread::scope(|scope| {
                scope.spawn(|| {
                    let mut beat = 0_u64;
                    while !over.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(500));
                        beat += 1;
                        if concat_host::gap::waiting() {
                            if beat % 10 == 0 {
                                tell(ScriptMsg::Doing(run, t("footage.networkWaited")));
                            }
                            continue;
                        }
                        let long = (held().as_ref())
                            .map(|(what, since)| (what.clone(), since.elapsed().as_secs()))
                            .filter(|(_, seconds)| beat % 10 == 0 && *seconds >= 15);
                        if let Some((what, seconds)) = long {
                            let what = tf("footage.doLong", &[&what, &seconds]);
                            tell(ScriptMsg::Doing(run, what));
                        }
                    }
                });
                let end = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    auto::run(&mut asker, &about, tasks, used, run, &told).err()
                }));
                over.store(true, Ordering::Relaxed);
                end.unwrap_or_else(|fell| std::panic::resume_unwind(fell))
            });
            (why.flatten(), asker.lost)
        },
        move |studio, (why, lost)| {
            if !lost.is_empty() {
                studio.notify(&tf("footage.channelsLost", &[&lost.join(", ")]), true);
            }
            then(studio, why);
        },
    );
}

/// The same of one asked by way of a shop, whose fault is mended elsewhere.
pub(super) fn relay_words(trouble: &gemini::Trouble) -> String {
    use gemini::Trouble;
    match trouble {
        Trouble::Key => t("footage.relayKey"),
        Trouble::Gone | Trouble::Wrong => t("footage.relayGone"),
        Trouble::Drained | Trouble::Spent => t("footage.relayDrained"),
        Trouble::Busy => t("footage.relayBusy"),
        Trouble::Offline(why) => tf("footage.relayOffline", &[why]),
        other => gemini_words(other),
    }
}

/// Why Gemini gave nothing, in the page's words.
pub(super) fn gemini_words(trouble: &gemini::Trouble) -> String {
    use gemini::Trouble;
    match trouble {
        Trouble::Cancelled => t("footage.stop"),
        Trouble::Key => t("footage.geminiKey"),
        Trouble::Spent => t("footage.geminiSpent"),
        Trouble::Drained => t("footage.geminiDrained"),
        Trouble::Gone => t("footage.geminiGone"),
        Trouble::Busy => t("footage.geminiBusy"),
        Trouble::Offline(why) => tf("footage.geminiOffline", &[why]),
        Trouble::Refused => t("footage.geminiRefused"),
        Trouble::Wrong => t("footage.geminiWrong"),
        Trouble::Other(why) => tf("footage.geminiFailed", &[why]),
    }
}

/// What a narration is shown by before a run: which passages by pages and
/// words, how many pages those are, and how many seconds are words and move.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Had {
    pub drawn: HashSet<i32>,
    pub pages: usize,
    pub words: f64,
    pub moving: f64,
}

/// Asks every shelf there is for one passage after another.
#[derive(Clone)]
pub(super) struct Asker {
    pub(super) dirs: AppDirs,
    /// How large a scene is cut at the most.
    pub(super) lines: u32,
    keys: [(Source, Vec<String>); 2],
    pub(super) gemini: Vec<gemini::Key>,
    /// The channels nothing is taken from.
    avoided: Vec<String>,
    /// Only what its maker lets others use, but for the favourite channels.
    commons: bool,
    /// Of YouTube's the favourite channels' alone.
    only: bool,
    /// When the world's papers turned a search away.
    press_shut: Arc<Mutex<Option<Instant>>>,
    /// The photographs found in this run, by what was asked for.
    pictured: Once<Item>,
    /// How the world's papers are asked for theirs.
    pub(super) papers: Papers,
    /// How often in a row a favourite channel had nothing of what was asked.
    cold: Arc<Mutex<HashMap<String, usize>>>,
    /// Whose turn it is among them.
    turn: Arc<std::sync::atomic::AtomicUsize>,
    /// How often YouTube's search was asked in this run: all of it, and one
    /// channel.
    pub(super) asked: Arc<[std::sync::atomic::AtomicUsize; 2]>,
    /// Marks and running lines at a picture's edge are left out of it.
    pub(super) reframe: bool,
    /// What only is there to be looked at goes a little slower.
    pub(super) slowly: bool,
    /// Where what is looked over is kept, for who asked for that.
    pub(super) looks: Option<PathBuf>,
    pub(super) tube: bool,
    /// What YouTube is searched in: a place in [`TONGUES`].
    pub(super) tongue: usize,
    /// The channels searched before the whole of YouTube, and those that
    /// turned out not to be there.
    pub(super) channels: Vec<String>,
    pub(super) lost: Vec<String>,
    photos: bool,
    /// How much of the narration may be shown by photographs, `0..=1`.
    pub(super) stills: f64,
    /// How long all that is said is, and what of it is shown already.
    pub(super) told: f64,
    /// What all that is said is of, where that was told before.
    pub(super) whole: Option<auto::Whole>,
    /// There are scenes already, and only what is better than those will do:
    /// nothing that is there for want of anything else.
    pub(super) better: bool,
    /// It was cut by what is to be seen, and is chosen for by those rules; else
    /// by those of version 31, which did best where it was measured.
    pub(super) story: bool,
    /// How many tokens one of each model counts as with its shop.
    pub(super) times: HashMap<String, f64>,
    pub(super) had: Had,
    pub(super) kit: Option<footage::Kit>,
    /// The shelves that turned a search away: left alone for the rest.
    shut: HashSet<&'static str>,
    /// What was offered before: last in line the next time.
    seen: HashSet<String>,
    pub(super) stop: Arc<AtomicBool>,
}

/// How the world's papers are asked for photographs: they answer one question
/// in some seconds, whoever asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Papers {
    /// Where nobody else waits to ask them, or little was found elsewhere.
    AsNow,
    /// Only where little was found elsewhere.
    IfFew,
    /// Not at all: what they gave by now.
    Had,
}

/// How many searches of YouTube are at work at a time, whoever asks for them:
/// half of what could go together when it turned none away. Each is a program
/// that starts anew, and a rush of them is what it shuts out.
static SEARCHES: Gate = Gate::new(12);

/// Lets so many through at a time.
struct Gate {
    free: Mutex<usize>,
    bell: std::sync::Condvar,
}

impl Gate {
    const fn new(most: usize) -> Gate {
        Gate {
            free: Mutex::new(most),
            bell: std::sync::Condvar::new(),
        }
    }

    /// A place, given back when what comes of this is dropped.
    fn take(&self) -> Place<'_> {
        let mut free = self.free.lock().unwrap_or_else(PoisonError::into_inner);
        while *free == 0 {
            free = (self.bell.wait(free)).unwrap_or_else(PoisonError::into_inner);
        }
        *free -= 1;
        Place(self)
    }
}

struct Place<'a>(&'a Gate);

impl Drop for Place<'_> {
    fn drop(&mut self) {
        *(self.0.free.lock()).unwrap_or_else(PoisonError::into_inner) += 1;
        self.0.bell.notify_one();
    }
}

/// What was asked for in this run and what came of it. Whoever asks for the
/// same meanwhile waits for that answer; no answer is not kept.
struct Once<T>(Arc<Mutex<Answers<T>>>);

type Answers<T> = HashMap<String, Arc<OnceLock<Vec<T>>>>;

impl<T> Clone for Once<T> {
    fn clone(&self) -> Self {
        Once(Arc::clone(&self.0))
    }
}

impl<T> Default for Once<T> {
    fn default() -> Self {
        Once(Arc::default())
    }
}

impl<T: Clone> Once<T> {
    fn held(&self) -> std::sync::MutexGuard<'_, Answers<T>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn of(&self, name: &str, ask: impl FnOnce() -> Option<Vec<T>>) -> Vec<T> {
        let name = name.to_lowercase();
        let place = Arc::clone(self.held().entry(name.clone()).or_default());
        let mut silent = false;
        let items = (place.get_or_init(|| {
            let answer = ask();
            silent = answer.is_none();
            answer.unwrap_or_default()
        }))
        .clone();
        if silent {
            self.held().remove(&name);
        }
        items
    }

    /// What is there by now, without waiting.
    fn had(&self, name: &str) -> Option<Vec<T>> {
        self.held().get(&name.to_lowercase())?.get().cloned()
    }
}

impl Asker {
    /// Whether a video read may be used, by what its own page says.
    pub(super) fn takes(&self, details: &Details) -> bool {
        !details.video.is_by(&self.avoided)
            && (self.theirs(&details.video) || !self.only && (details.commons() || !self.commons))
    }

    /// Whether it is a favourite channel's: those are taken from freely.
    fn theirs(&self, video: &Video) -> bool {
        video.chosen || video.is_by(&self.channels)
    }

    /// The words for the first search of a passage, for the second, and for
    /// one more: in the language picked, or both.
    pub(super) fn first(&self, sought: &Sought) -> Vec<(Tongue, String)> {
        let vi = sought.vi.split(',').next().unwrap_or_default().trim();
        self.worded(vi, &sought.en)
    }

    pub(super) fn second(&self, sought: &Sought) -> Vec<(Tongue, String)> {
        match sought.vi.split_once(',') {
            Some((_, vi)) if self.tongue != 1 => {
                let vi = vi.split(',').next().unwrap_or_default().trim();
                vec![(Tongue::Vietnamese, vi.to_owned())]
            }
            // The language not picked, rather than nothing.
            _ if self.tongue == 0 && !sought.en.is_empty() => {
                vec![(Tongue::English, sought.en.clone())]
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn worded(&self, vi: &str, en: &str) -> Vec<(Tongue, String)> {
        let sought = Sought {
            vi: vi.to_owned(),
            en: en.to_owned(),
            seconds: 0.0,
        };
        sought.spoken(self.tongue)
    }

    /// YouTube's for one search, in each language it is worded in. The
    /// favourite channels are asked where it is the `first` way it is put,
    /// and one way: each is a visit to YouTube, for what is much the same.
    pub(super) fn tubes_for(
        &mut self,
        query: &[(Tongue, String)],
        seconds: f64,
        first: bool,
    ) -> Result<Vec<Video>, Failed> {
        let mut found: Vec<Video> = Vec::new();
        for (nth, (tongue, words)) in query.iter().enumerate() {
            for video in self.videos(*tongue, words, seconds, first && nth == 0)? {
                if found.iter().all(|held| held.id != video.id) {
                    found.push(video);
                }
            }
        }
        Ok(found)
    }

    /// Channels that turned out not to be there are asked no more.
    pub(super) fn lose(&mut self, lost: Vec<String>) {
        for channel in lost {
            self.channels.retain(|held| *held != channel);
            if !self.lost.contains(&channel) {
                self.lost.push(channel);
            }
        }
    }

    /// Photographs for `words`, in English, and `vi`, in Vietnamese, of
    /// `nation`: the papers' of the event, and the free libraries' of the
    /// people, ships and places. Everybody is asked at once, and nobody twice
    /// in a run for the same words.
    pub(super) fn photographs(&mut self, words: &str, vi: &str, nation: &str) -> Vec<Item> {
        /// With as many as these at hand nobody queues for more.
        const ENOUGH: usize = 6;
        let mut shelves: Vec<(Source, Vec<String>)> = (self.keys.iter())
            .filter(|(_, keys)| !keys.is_empty())
            .cloned()
            .collect();
        shelves.push((Source::Commons, Vec::new()));
        shelves.push((Source::Openverse, Vec::new()));
        let english = words;
        let words = if words.is_empty() { vi } else { words };
        let this = &*self;
        let (mut press, had) = std::thread::scope(|scope| {
            // One that is silent shuts nobody else out.
            let home = scope.spawn(clock::carried(|| this.home(vi, nation)));
            let hands: Vec<_> = (shelves.iter())
                .map(|(source, keys)| {
                    let mut own = this.clone();
                    scope.spawn(clock::carried(move || {
                        (own.photos_of(*source, keys, words), own.shut)
                    }))
                })
                .collect();
            let had: Vec<_> = (hands.into_iter())
                .filter_map(|hand| hand.join().ok())
                .collect();
            (home.join().unwrap_or_default(), had)
        });
        let mut free = Vec::new();
        for (items, shut) in had {
            free.extend(items);
            self.shut.extend(shut);
        }
        let avoided = |item: &Item| {
            let by = item.author.to_lowercase();
            self.avoided
                .iter()
                .any(|name| by.contains(&name.to_lowercase()))
        };
        press.retain(|item| !avoided(item));
        free.retain(|item| !avoided(item) && item.width >= 1600);
        let few = press.len() + free.len() < ENOUGH;
        let wait = match self.papers {
            Papers::AsNow => few || !stock::press_queues(),
            Papers::IfFew => few,
            Papers::Had => false,
        };
        let world = self.world(english, wait);
        press.extend(world.into_iter().filter(|item| !avoided(item)));
        for item in &mut free {
            // As large as it is told to be is not what it gives.
            if item.source == Source::Pixabay && item.width > 1280 {
                item.height = item.height * 1280 / item.width;
                item.width = 1280;
            }
        }
        // One of each in turn: whichever is short leaves room for the other.
        let (mut press, mut free) = (press.into_iter(), free.into_iter());
        let mut found = Vec::new();
        loop {
            let (one, other) = (press.next(), free.next());
            if one.is_none() && other.is_none() {
                return found;
            }
            found.extend(one.into_iter().chain(other));
        }
    }

    /// Vietnam's own papers' photographs.
    fn home(&self, vi: &str, nation: &str) -> Vec<Item> {
        if self.commons {
            return Vec::new();
        }
        self.pictured.of(
            &format!("home\n{vi}\n{nation}"),
            || match concat_host::press::photographs(vi, nation, &self.stop) {
                Ok(items) => (!self.stop.load(Ordering::Relaxed)).then_some(items),
                Err(trouble) => {
                    log::warn!("footage: Vietnam's papers gave nothing: {trouble:?}");
                    None
                }
            },
        )
    }

    /// One free library's photographs.
    fn photos_of(&mut self, source: Source, keys: &[String], words: &str) -> Vec<Item> {
        let pictured = self.pictured.clone();
        pictured.of(&format!("{}\n{words}", source.name()), || {
            let mut why = None;
            let found = self.shelf(source, Kind::Photo, keys, words, 8, 0.0, &mut why);
            let answered = why.is_none()
                && !self.shut.contains(source.name())
                && !self.stop.load(Ordering::Relaxed);
            answered.then(|| {
                (found.into_iter())
                    .filter_map(|find| match find {
                        Find::Stock(item) => Some(item),
                        Find::Tube(_) => None,
                    })
                    .collect()
            })
        })
    }

    /// The world's papers' photographs for `english`: those had by now, or
    /// asked for where that is waited for. It is one question in some seconds
    /// for all who ask.
    pub(super) fn world(&self, english: &str, wait: bool) -> Vec<Item> {
        if self.commons || english.trim().is_empty() {
            return Vec::new();
        }
        let name = format!("world\n{}", english.trim());
        if let Some(items) = self.pictured.had(&name) {
            return items;
        }
        if !wait || !self.press_waits() {
            return Vec::new();
        }
        self.pictured
            .of(&name, || match stock::press(english, &self.stop) {
                Ok(items) => (!self.stop.load(Ordering::Relaxed)).then_some(items),
                Err(trouble) => {
                    log::warn!("footage: no papers' photographs: {trouble:?}");
                    let mut shut = (self.press_shut.lock()).unwrap_or_else(PoisonError::into_inner);
                    *shut = Some(Instant::now());
                    None
                }
            })
    }

    /// Whether the world's papers turned somebody away, and are asked again by
    /// now.
    pub(super) fn press_again(&self) -> bool {
        let shut = (self.press_shut.lock()).unwrap_or_else(PoisonError::into_inner);
        let turned = shut.is_some();
        drop(shut);
        turned && self.press_waits()
    }

    /// Whether the world's papers are asked: turned away, they are let be for
    /// some minutes.
    fn press_waits(&self) -> bool {
        const REST: Duration = Duration::from_secs(180);
        let shut = self
            .press_shut
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        shut.is_none_or(|at| at.elapsed() > REST)
    }

    /// The free libraries' films for `words`, long enough and sharp enough.
    pub(super) fn films(&mut self, words: &str, seconds: f64) -> Vec<Item> {
        if words.is_empty() {
            return Vec::new();
        }
        let mut shelves: Vec<(Source, Vec<String>)> = (self.keys.iter())
            .filter(|(_, keys)| !keys.is_empty())
            .cloned()
            .collect();
        // Commons has few films and names them badly: for want of others.
        if shelves.is_empty() {
            shelves.push((Source::Commons, Vec::new()));
        }
        let mut found = Vec::new();
        for (source, keys) in shelves {
            let shelf = self.shelf(source, Kind::Video, &keys, words, 10, seconds, &mut None);
            found.push(shelf.into_iter());
        }
        // One of each in turn.
        let longest = found.iter().map(ExactSizeIterator::len).max().unwrap_or(0);
        let found: Vec<Find> = (0..longest)
            .flat_map(|_| {
                found
                    .iter_mut()
                    .filter_map(Iterator::next)
                    .collect::<Vec<_>>()
            })
            .collect();
        (found.into_iter())
            .filter_map(|find| match find {
                Find::Stock(item) => Some(item),
                Find::Tube(_) => None,
            })
            .filter(|item| {
                let sharp = item.width.min(item.height) >= 720
                    || item.files.iter().any(|file| file.lines >= 720);
                item.kind == Kind::Video && item.duration >= seconds && sharp
            })
            .collect()
    }

    /// A free library's film for what YouTube has nothing for.
    pub(super) fn film(&mut self, sought: &Sought) -> Option<Item> {
        self.films(&sought.en, sought.seconds).into_iter().next()
    }

    /// YouTube's alone, in each language picked.
    pub(super) fn tubes(&mut self, sought: &Sought) -> Result<Vec<Video>, Failed> {
        let mut found: Vec<Video> = Vec::new();
        for (tongue, words) in sought.spoken(self.tongue) {
            for video in self.videos(tongue, &words, sought.seconds, true)? {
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
                match self.videos(tongue, &words, sought.seconds, true) {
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
        let keyed: Vec<(Source, Vec<String>)> = (self.keys.iter())
            .filter(|(_, keys)| !keys.is_empty())
            .cloned()
            .collect();
        for (source, key) in &keyed {
            found.extend(self.shelf(*source, Kind::Video, key, words, 4, seconds, why));
        }
        let few = if keyed.is_empty() { 4 } else { 2 };
        found.extend(self.shelf(Source::Commons, Kind::Video, &[], words, few, seconds, why));
        if self.photos {
            let (source, key) = match keyed.first() {
                Some((source, keys)) => (*source, keys.as_slice()),
                None => (Source::Openverse, &[][..]),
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
        keys: &[String],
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
            key: String::new(),
        };
        let mut answer = stock::search_by(&query, keys);
        // Its limit is by the minute: let that pass, once.
        // Photographs are elsewhere too: nobody stands waiting for these.
        let busy = source == Source::Pixabay && matches!(answer, Err(stock::Trouble::Busy));
        if busy && kind == Kind::Photo {
            *why = stock_words(source, &stock::Trouble::Busy).or(why.take());
            return Vec::new();
        }
        if busy {
            let since = std::time::Instant::now();
            while since.elapsed().as_secs() < 61 && !self.stop.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            answer = stock::search_by(&query, keys);
        }
        match answer {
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

    /// Videos that may tell a story called by each of `names`: all of
    /// YouTube's first, unless only the favourite channels are to be taken
    /// from, and then theirs, in no more than `most` searches. And which of
    /// them are of this month.
    pub(super) fn telling(
        &mut self,
        names: &[String],
        most: usize,
    ) -> Result<(Vec<Video>, HashSet<String>), Failed> {
        if self.kit.is_none() {
            self.kit = Some(the_kit(&self.dirs, false, &self.stop)?);
        }
        let Some(kit) = &self.kit else {
            return Ok((Vec::new(), HashSet::new()));
        };
        let stop = &*self.stop;
        // Who reports a thing is seldom among those who talk of it. The new
        // ones by themselves: the most watched are of other years.
        let mut asked: Vec<(&str, &String, Age)> = Vec::new();
        if !self.only || self.channels.is_empty() {
            asked.extend(names.iter().map(|name| ("", name, Age::Month)));
            asked.extend(names.iter().take(3).map(|name| ("", name, Age::Any)));
        }
        // Every channel by the first name before any by the second.
        asked.extend(
            (names.iter())
                .flat_map(|name| {
                    (self.channels.iter()).map(move |channel| (channel.as_str(), name, Age::Any))
                })
                .take(most.max(self.channels.len())),
        );
        let mut found: Vec<Video> = Vec::new();
        let mut new: HashSet<String> = HashSet::new();
        let mut lost: Vec<String> = Vec::new();
        for few in asked.chunks(5) {
            let answers: Vec<_> = std::thread::scope(|scope| {
                let hands: Vec<_> = (few.iter())
                    .map(|(channel, name, age)| {
                        let search = Search {
                            words: (*name).clone(),
                            channel: (*channel).to_owned(),
                            form: Form::Long,
                            age: *age,
                            order: Order::Relevance,
                            commons: self.commons,
                            hd: true,
                            count: if channel.is_empty() { 14 } else { 6 },
                        };
                        scope.spawn(clock::carried(move || footage::search(kit, &search, stop)))
                    })
                    .collect();
                hands.into_iter().map(|hand| hand.join()).collect()
            });
            for ((channel, _, age), answer) in few.iter().zip(answers) {
                match answer {
                    Ok(Ok(videos)) => {
                        if *age == Age::Month {
                            new.extend(videos.iter().map(|video| video.id.clone()));
                        }
                        found.extend(videos);
                    }
                    Ok(Err(
                        trouble @ (footage::Trouble::Cancelled
                        | footage::Trouble::Verify
                        | footage::Trouble::Busy
                        | footage::Trouble::Offline(_)),
                    )) => return Err(video_words(&trouble)),
                    Ok(Err(_)) | Err(_) if !channel.is_empty() => {
                        lost.push((*channel).to_owned());
                    }
                    Ok(Err(_)) | Err(_) => {}
                }
            }
        }
        let mut held = HashSet::new();
        found.retain(|video| held.insert(video.id.clone()) && !video.is_by(&self.avoided));
        self.lose(lost);
        Ok((found, new))
    }

    /// YouTube's for `words`: the favourite channels' first where they are
    /// asked, and the whole of YouTube's. Both are asked at once.
    fn videos(
        &mut self,
        tongue: Tongue,
        words: &str,
        seconds: f64,
        channels: bool,
    ) -> Result<Vec<Video>, Failed> {
        if self.kit.is_none() {
            self.kit = Some(the_kit(&self.dirs, false, &self.stop)?);
        }
        let Some(kit) = &self.kit else {
            return Ok(Vec::new());
        };
        let asked = Arc::clone(&self.asked);
        let search = |channel: &str, words: &str, count: usize| {
            // However many ask, so many go at a time.
            let line = clock::span(clock::Kind::Queue);
            let _turn = SEARCHES.take();
            line.over(true);
            if self.stop.load(Ordering::Relaxed) {
                return Err(footage::Trouble::Cancelled);
            }
            asked[usize::from(!channel.is_empty())].fetch_add(1, Ordering::Relaxed);
            let search = Search {
                words: words.replace([',', ';'], " "),
                channel: channel.to_owned(),
                form: Form::Long,
                age: Age::Any,
                order: Order::Relevance,
                commons: self.commons,
                hd: true,
                count,
            };
            footage::search(kit, &search, &self.stop)
        };
        // Everything a passage names in one search is a search for nothing:
        // the first two phrases, and of a channel, which has less, the one.
        let first = words.split(',').next().unwrap_or(words);
        let two = words.split(',').take(2).collect::<Vec<_>>().join(",");
        let only = self.only && !self.channels.is_empty();
        let cold = Arc::clone(&self.cold);
        let cold = || cold.lock().unwrap_or_else(PoisonError::into_inner);
        let asked_of: Vec<String> = if only {
            // There is nowhere else to take from: every one of them.
            self.channels.clone()
        } else if channels {
            let turn = self.turn.fetch_add(1, Ordering::Relaxed);
            in_turn(&self.channels, &cold(), turn)
        } else {
            Vec::new()
        };
        let named = |video: &&Video| footage::names(&video.title, words, tongue);
        let mut lost: Vec<String> = Vec::new();
        let (own, all) = std::thread::scope(|scope| {
            let all = (!only).then(|| {
                scope.spawn(clock::carried(|| {
                    let all = search("", &two, 14);
                    if matches!(&all, Ok(videos) if videos.is_empty()) && two != first {
                        return search("", first, 14);
                    }
                    all
                }))
            });
            let mut own: Vec<Video> = Vec::new();
            let mut end = None;
            // A few at a time: each is a program run, and a visit to YouTube.
            'asked: for few in asked_of.chunks(4) {
                let answers: Vec<_> = std::thread::scope(|scope| {
                    let asked: Vec<_> = (few.iter())
                        .map(|channel| scope.spawn(clock::carried(|| search(channel, first, 5))))
                        .collect();
                    asked.into_iter().map(|one| one.join()).collect()
                });
                for (channel, answer) in few.iter().zip(answers) {
                    match answer {
                        Ok(Ok(videos)) => {
                            let mut cold = cold();
                            let times = cold.entry(channel.clone()).or_default();
                            *times = if videos.iter().any(|video| named(&video)) {
                                0
                            } else {
                                *times + 1
                            };
                            drop(cold);
                            own.extend(videos);
                        }
                        Ok(Err(
                            trouble @ (footage::Trouble::Cancelled
                            | footage::Trouble::Verify
                            | footage::Trouble::Busy
                            | footage::Trouble::Offline(_)),
                        )) => {
                            end = Some(trouble);
                            break 'asked;
                        }
                        // This channel alone.
                        Ok(Err(_)) | Err(_) => lost.push(channel.clone()),
                    }
                }
                if !only && own.iter().filter(named).count() >= OFFERED {
                    break;
                }
            }
            let own = end.map_or(Ok(own), Err);
            let all = all.map(|all| all.join().unwrap_or_else(|_| Ok(Vec::new())));
            (own, all)
        });
        self.lost.extend(lost);
        let mut own = match own {
            Ok(own) => own,
            Err(trouble) => return Err(video_words(&trouble)),
        };
        self.channels.retain(|channel| !self.lost.contains(channel));
        own.retain(|video| video.duration > seconds && !video.is_by(&self.avoided));
        // A channel answers with something whatever it is asked: what does
        // not speak of the words comes after what all of YouTube has.
        let (mut found, astray): (Vec<Video>, Vec<Video>) =
            (own.into_iter()).partition(|video| footage::names(&video.title, words, tongue));
        found.truncate(OFFERED);
        if only {
            found.extend(astray.into_iter().take(2));
            return Ok(found);
        }
        if found.len() < OFFERED {
            let all = all.unwrap_or_else(|| Ok(Vec::new()));
            match all.map_err(|trouble| video_words(&trouble)) {
                Ok(videos) => found.extend(
                    (videos.into_iter())
                        .filter(|video| video.duration > seconds && !video.is_by(&self.avoided)),
                ),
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

    /// One more of a script's pictures on a lane of their own, held to its
    /// moment and silent - the narration is what is heard. The lane is under
    /// everything, so titles and captions stay on top, or over it all where
    /// the timeline already has pictures they are to cover.
    ///
    /// The project's media that came through this page, by where they are.
    pub(super) fn footage_media(&self) -> Vec<(MediaId, PathBuf)> {
        let Some(folder) = project_of(self).map(|project| PathBuf::from(project).join("footage"))
        else {
            return Vec::new();
        };
        doc_view::bin(self.committed())
            .map(|(id, media)| (id, PathBuf::from(&media.path)))
            .filter(|(_, path)| path.starts_with(&folder))
            .collect()
    }

    /// What those of `media` that came through this page are called on the
    /// disk, which is what the library calls them too.
    pub(crate) fn footage_names(&self, media: &[MediaId]) -> Vec<std::ffi::OsString> {
        (self.footage_media().into_iter())
            .filter(|(id, _)| media.contains(id))
            .filter_map(|(_, path)| path.file_name().map(ToOwned::to_owned))
            .collect()
    }

    /// Those of `names` that nothing left in the project is go from the
    /// library too, unless the user keeps them.
    pub(crate) fn footage_dropped(&mut self, mut names: Vec<std::ffi::OsString>) {
        let left = self.footage_media();
        names.retain(|name| !left.iter().any(|(_, path)| path.file_name() == Some(name)));
        if !names.is_empty() {
            self.handle(Msg::Footage(FootageMsg::Dropped(names)));
        }
    }

    /// Takes `media` out of the project, and every clip cut from them with
    /// them. One step to undo.
    pub(super) fn drop_media(&mut self, media: impl Iterator<Item = MediaId>) {
        let commands: Vec<Command> = media.map(|media| Command::RemoveMedia { media }).collect();
        if !commands.is_empty() {
            self.flush_commit();
            self.apply(Command::Batch { commands });
        }
    }

    /// Takes everything that came through this page out of the project.
    fn clear_footage(&mut self) {
        let media = self.footage_media();
        self.drop_media(media.into_iter().map(|(id, _)| id));
        self.selection.clear();
    }

    /// Everything with a picture on the timeline, from the lowest lane, and
    /// whether it came through this page.
    fn strips(&self, document: &Model) -> Vec<Strip> {
        let ours: HashSet<_> = (self.footage_media().into_iter())
            .map(|(id, _)| id)
            .collect();
        let lanes = doc_view::lanes(document);
        (doc_view::items(document).into_iter())
            .filter(|(_, item)| doc_view::kind(document, item) != doc_view::Kind::Audio)
            .filter_map(|(id, item)| {
                Some(Strip {
                    id,
                    lane: item.lane,
                    level: lanes.iter().position(|lane| *lane == item.lane)?,
                    from: item.start,
                    to: doc_view::end(item),
                    ours: doc_view::media_id(item).is_some_and(|media| ours.contains(&media)),
                })
            })
            .collect()
    }

    /// The scenes of this page that lie over several lanes put on the one
    /// most of them are on, wherever nothing is there and what is seen stays
    /// the same. One step to undo. What came of it, to be said.
    fn one_lane(&mut self) -> String {
        use concat_doc::commands::ClipMove;
        self.flush_commit();
        let Some(document) = self.session.as_ref().map(|session| session.document()) else {
            return t("footage.oneLaneNone");
        };
        let strips = self.strips(&document);
        let Some((lane, moved)) = gathered(&strips) else {
            return t("footage.oneLaneNone");
        };
        let moves = (strips.iter().filter(|one| moved.contains(&one.id)))
            .map(|one| ClipMove {
                item: one.id,
                start: one.from,
                lane: Some(lane),
            })
            .collect();
        let mut commands = vec![Command::MoveClips { moves }];
        // Lanes with nothing left on them go, but none that has anything.
        let left: HashSet<LaneId> = (doc_view::items(&document).iter())
            .filter(|(id, _)| !moved.contains(id))
            .map(|(_, item)| item.lane)
            .collect();
        let gone: HashSet<LaneId> = (strips.iter())
            .filter(|one| moved.contains(&one.id) && !left.contains(&one.lane))
            .map(|one| one.lane)
            .collect();
        commands.extend((gone.into_iter()).map(|lane| Command::RemoveTrack { lane }));
        self.apply(Command::Batch { commands });
        tf("footage.oneLaneDone", &[&moved.len()])
    }

    /// What `items` are on the timeline as.
    fn as_laid(&self, items: &[ItemId]) -> Vec<(ItemId, Clip)> {
        let Some(session) = self.session.as_ref() else {
            return Vec::new();
        };
        let document = session.document();
        (items.iter())
            .filter_map(|id| Some((*id, doc_view::item(&document, *id)?.clone())))
            .collect()
    }

    /// Whether `items` are all there and as they were laid: nobody moved them,
    /// cut them or changed anything of them.
    fn lies_as_laid(&self, items: &[(ItemId, Clip)]) -> bool {
        let Some(session) = self.session.as_ref() else {
            return items.is_empty();
        };
        let document = session.document();
        (items.iter()).all(|(id, was)| doc_view::item(&document, *id) == Some(was))
    }

    /// All that `step` has laid is one step to undo, each added to those
    /// before it, unless something else was edited meanwhile; what comes
    /// after that is a step more. It goes on the lane those of another time
    /// are on, where there is one: a narration done in two goes is one row.
    /// False when the user undid it: nothing of what was laid is there. Those
    /// of `old` go in the same step: it is in their place.
    fn lay_scene(
        &mut self,
        step: &str,
        (on, all): (&mut Option<LaneId>, &mut Vec<ItemId>),
        old: Vec<ItemId>,
        scene: Laid,
    ) -> bool {
        use concat_doc::commands;
        self.flush_commit();
        let Some(session) = self.session.as_ref() else {
            return false;
        };
        let mut document = session.document();
        let undone = !all.is_empty()
            && all
                .iter()
                .all(|one| doc_view::item(&document, *one).is_none());
        let gone = on.is_some_and(|lane| !doc_view::lanes(&document).contains(&lane));
        if undone || gone {
            return false;
        }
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
        if !old.is_empty() {
            let gone = Command::RemoveClips {
                items: old,
                ripple: false,
            };
            make(&mut document, gone);
        }
        let strips = self.strips(&document);
        if on.is_none() {
            *on = own_lane(&strips);
        }
        if on.is_none() {
            let pictures = doc_view::items(&document).iter().any(|(_, item)| {
                matches!(
                    doc_view::kind(&document, item),
                    doc_view::Kind::Video | doc_view::Kind::Image
                )
            });
            let held = doc_view::lanes(&document);
            make(&mut document, Command::AddTrack { bottom: !pictures });
            *on = (doc_view::lanes(&document).into_iter()).find(|lane| !held.contains(lane));
        }
        let Some(lane) = *on else {
            return false;
        };
        let held = doc_view::bin(&document)
            .find(|(_, media)| media.path == scene.media.path)
            .map(|(id, _)| id);
        let media = held.or_else(|| {
            let media = scene.media.clone();
            make(&mut document, Command::AddMedia { media }).and_then(|id| id.typed())
        });
        // To the frame, so one ends where the next begins.
        let (from, to) = (snapped(scene.start), snapped(scene.start + scene.seconds));
        if let (Some(media), Some(len)) = (media, (to - from).to_len()) {
            // Over the one that is there where a scene was picked anew, on a
            // lane of scenes like it if one is free.
            let lane = free_lane(&strips, lane, (from, to));
            let laid = Command::LayClip {
                media,
                lane,
                start: from,
                len,
            };
            let clip = make(&mut document, laid).and_then(|id| id.typed());
            all.extend(clip);
            // Shorter than what is said over it: slower, and as long.
            let had = scene.media.length.map(doc_view::len_secs);
            // A hair faster than that: one a hair longer moves the next along.
            let room = doc_view::len_secs(len).max(0.1);
            let pace = had.map_or(1.0, |had| had / room * 1.0002);
            if pace < 0.995
                && let Some(clip) = clip
                && let Some(speed) =
                    concat_doc::commands::speed_from_decimal(pace.max(auto::SLOWEST * 0.95))
            {
                let slowed = Command::SetClipSpeed {
                    item: clip,
                    speed,
                    ripple: false,
                };
                make(&mut document, slowed);
            }
        }
        // What the user has in hand meanwhile stays so.
        let selected = self.selection.clone();
        self.apply_within(step, Command::Batch { commands: edits });
        let here: HashSet<String> = self.clips().into_iter().map(|(id, _)| id).collect();
        self.selection = selected
            .into_iter()
            .filter(|id| here.contains(id))
            .collect();
        true
    }
}

/// Something with a picture on the timeline: on which lane, how far up that
/// is, from when to when, and whether it came through this page.
#[derive(Clone, Copy, Debug)]
struct Strip {
    id: ItemId,
    lane: LaneId,
    level: usize,
    from: Tick,
    to: Tick,
    ours: bool,
}

impl Strip {
    fn is_over(&self, (from, to): (Tick, Tick)) -> bool {
        self.from < to && from < self.to
    }
}

/// The lane most of this page's scenes are on; none where none is.
fn own_lane(strips: &[Strip]) -> Option<LaneId> {
    let count = |lane| (strips.iter().filter(|one| one.ours && one.lane == lane)).count();
    (strips.iter().filter(|one| one.ours))
        .max_by_key(|one| (count(one.lane), std::cmp::Reverse(one.level)))
        .map(|one| one.lane)
}

/// Where a scene goes that is to be seen for `span`: on `lane` where nothing
/// is there, else on the lowest above it that has only this page's scenes
/// and is free. `lane` again where there is none: one is made then.
fn free_lane(strips: &[Strip], lane: LaneId, span: (Tick, Tick)) -> LaneId {
    let taken = |lane| (strips.iter()).any(|one| one.lane == lane && one.is_over(span));
    if !taken(lane) {
        return lane;
    }
    // It is to be seen: above everything that is there.
    let above = (strips.iter().filter(|one| one.is_over(span) && one.ours))
        .map(|one| one.level)
        .max();
    (strips.iter())
        .filter(|one| above.is_none_or(|above| one.level > above))
        .filter(|one| {
            !strips
                .iter()
                .any(|other| other.lane == one.lane && !other.ours)
        })
        .filter(|one| !taken(one.lane))
        .min_by_key(|one| one.level)
        .map_or(lane, |one| one.lane)
}

/// The lane this page's scenes are to be put together on, and which of the
/// others go there: those that nothing is in the place of, and that nothing
/// between there and where they are would cover or be covered by.
fn gathered(strips: &[Strip]) -> Option<(LaneId, HashSet<ItemId>)> {
    let lane = own_lane(strips)?;
    let level = strips.iter().find(|one| one.lane == lane)?.level;
    let mut now: Vec<Strip> = strips.to_vec();
    let mut moved = HashSet::new();
    // What is lower goes first: what is over it stays over it.
    for nth in 0..now.len() {
        let one = now[nth];
        let (low, high) = (level.min(one.level), level.max(one.level));
        let free = !(now.iter().enumerate()).any(|(other, held)| {
            other != nth && (low..=high).contains(&held.level) && held.is_over((one.from, one.to))
        });
        if one.ours && one.lane != lane && free {
            (now[nth].lane, now[nth].level) = (lane, level);
            moved.insert(one.id);
        }
    }
    (!moved.is_empty()).then_some((lane, moved))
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
    hints: &[String],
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
            hints: hints.to_vec(),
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

    /// A strip `nth` on the lane so far up, for so many seconds.
    fn strip(nth: u32, level: usize, (from, to): (i64, i64), ours: bool) -> Strip {
        Strip {
            id: format!("c{nth}").parse().expect("an item"),
            lane: format!("t{}", level + 1).parse().expect("a lane"),
            level,
            from: Tick::new(from),
            to: Tick::new(to),
            ours,
        }
    }

    /// A clip on the lane, and by what it is known.
    fn clip(nth: u32, start: i64) -> (ItemId, Clip) {
        let content = concat_doc::model::Content::Layer;
        let len = concat_doc::TickLen::new(100).expect("a length");
        let lane = "t1".parse().expect("a lane");
        let id = format!("c{nth}").parse().expect("an item");
        (id, Clip::new(lane, Tick::new(start), len, content))
    }

    #[test]
    fn when_it_was_done_and_how_long_it_took_is_told() {
        let short = done_at("14:35 01/01/2027", 754.4);
        assert!(short.contains("14:35 01/01/2027") && short.contains("12") && short.contains("34"));
        let long = done_at("14:35 01/01/2027", 2.0 * 3600.0 + 5.0 * 60.0 + 7.0);
        assert!(long.contains(" 2 ") && long.contains(" 5 ") && !long.contains(" 7 "));
    }

    #[test]
    fn what_was_laid_is_known_again_and_what_the_user_changed_is_theirs() {
        let (one, two) = (clip(1, 0), clip(2, 100));
        let marks = || vec![(one.0, mark_of(&one.1)), (two.0, mark_of(&two.1))];
        let on = |held: Vec<(ItemId, Clip)>| {
            move |id: ItemId| {
                held.iter()
                    .find(|(is, _)| *is == id)
                    .map(|(_, one)| one.clone())
            }
        };
        let both = vec![one.clone(), two.clone()];
        assert_eq!(found_again(marks(), true, on(both.clone())), (both, false));
        // Moved by them.
        let moved = vec![one.clone(), clip(2, 130)];
        for laid in [true, false] {
            assert_eq!(
                found_again(marks(), laid, on(moved.clone())),
                (vec![], true)
            );
        }
        // Taken away by them, or never kept where all of it was not laid yet.
        let first = vec![one.clone()];
        assert_eq!(
            found_again(marks(), true, on(first.clone())),
            (vec![], true)
        );
        assert_eq!(
            found_again(marks(), false, on(first.clone())),
            (first, false)
        );
    }

    #[test]
    fn a_script_kept_before_opens_and_one_that_cannot_be_read_costs_no_scene() {
        let old = r#"{"text":"a","passages":[{"text":"Một câu.","words":"","vi":"","seconds":4.0,"laid":true}],"by":7}"#;
        let old: Saved = serde_json::from_str(old).expect("an old one");
        assert!(old.voice.is_none() && old.laid_on.is_none());
        assert!(old.passages[0].laid && old.passages[0].items.is_empty());
        let begun = &old.passages[0].begun;
        assert!(
            serde_json::from_value::<Option<Box<auto::Begun>>>(begun.clone())
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn every_favourite_channel_has_its_turn_however_many_there_are() {
        let some: Vec<String> = (0..CHANNELS).map(|nth| format!("@{nth}")).collect();
        assert_eq!(in_turn(&some, &HashMap::new(), 5), some, "few enough: all");
        let many: Vec<String> = (0..57).map(|nth| format!("@{nth}")).collect();
        // Most of them had nothing so far.
        let cold: HashMap<String, usize> =
            (many.iter().skip(10)).map(|one| (one.clone(), 9)).collect();
        for cold in [HashMap::new(), cold] {
            let mut asked: HashMap<String, usize> = HashMap::new();
            for turn in 0..60 {
                let now = in_turn(&many, &cold, turn);
                assert_eq!(now.len(), CHANNELS);
                assert_eq!(now.iter().collect::<HashSet<_>>().len(), CHANNELS);
                // Those that had something are asked every time.
                let warm = (now.iter()).filter(|one| !cold.contains_key(*one));
                assert!(cold.is_empty() || warm.count() >= CHANNELS - COLDER);
                for one in now {
                    *asked.entry(one).or_default() += 1;
                }
            }
            assert_eq!(asked.len(), many.len(), "nobody is left out");
        }
    }

    #[test]
    fn what_was_cleared_comes_back_before_what_was_added_since() {
        let mut held = vec!["@moi".to_owned(), "@AFP".to_owned()];
        given_back(&mut held, vec!["@afp".into(), "@vtv24".into()]);
        assert_eq!(held, ["@afp", "@vtv24", "@moi"]);
        // The two lists are apart.
        let mut prefs = crate::prefs::Preferences::default();
        prefs.footage_channels = vec!["a".into()];
        prefs.footage_avoided = vec!["b".into()];
        list_of(&mut prefs, false).clear();
        assert!(prefs.footage_channels.is_empty() && prefs.footage_avoided == ["b"]);
        list_of(&mut prefs, true).clear();
        assert!(prefs.footage_avoided.is_empty());
    }

    #[test]
    fn the_first_minute_is_told_by_when_a_passage_begins() {
        // The one that is being told as the minute is over is in it as well.
        assert_eq!(
            in_the_first_minute([20.0, 20.0, 15.0, 30.0, 5.0].into_iter()),
            4
        );
        assert_eq!(in_the_first_minute([30.0, 30.0, 5.0].into_iter()), 2);
        // However many there are.
        assert_eq!(in_the_first_minute([3.0; 40].into_iter()), 20);
        assert_eq!(in_the_first_minute(std::iter::empty()), 0);
    }

    #[test]
    fn a_list_of_channels_is_pasted_whole() {
        // As a field of one line has it.
        let pasted = "https://www.youtube.com/@AFP https://www.youtube.com/channel/UCf4 @BBC";
        assert_eq!(
            super::names_in(pasted),
            [
                "https://www.youtube.com/@AFP",
                "https://www.youtube.com/channel/UCf4",
                "@BBC"
            ]
        );
        assert_eq!(
            super::names_in("AFP News Agency, VTV 24;"),
            ["AFP News Agency", "VTV 24"]
        );
    }

    #[test]
    fn a_scene_is_found_again_by_its_video_and_its_moment() {
        let names: Vec<String> = [
            "Hai [ab [c] [xyz 01m04.5-01m10.0 1080].mp4",
            "Hai [xyz 02m00.0-02m06.0 1080x].mp4",
            "Hai [xy 01m04.5-01m10.0 1080].mp4",
            "ghi chú.txt",
        ]
        .map(str::to_owned)
        .to_vec();
        assert_eq!(cut_from(&names, "xyz", 64.5), Some(names[0].as_str()));
        assert_eq!(cut_from(&names, "xyz", 121.0), Some(names[1].as_str()));
        assert_eq!(cut_from(&names, "xyz", 300.0), None);
        assert_eq!(cut_from(&names, "zz", 64.5), None);
    }

    #[test]
    fn no_more_searches_go_at_a_time_than_there_are_places() {
        static GATE: Gate = Gate::new(3);
        let count = std::sync::atomic::AtomicUsize::new(0);
        let most = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..12 {
                scope.spawn(|| {
                    let _place = GATE.take();
                    let here = count.fetch_add(1, Ordering::SeqCst) + 1;
                    most.fetch_max(here, Ordering::SeqCst);
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    count.fetch_sub(1, Ordering::SeqCst);
                });
            }
        });
        assert!((1..=3).contains(&most.load(Ordering::SeqCst)));
        assert_eq!(*GATE.free.lock().expect("held"), 3, "all are given back");
    }

    #[test]
    fn a_second_go_is_laid_on_the_row_of_the_first() {
        // Two scenes with a hole between them, and one picked anew above.
        let strips = [
            strip(1, 0, (0, 10), true),
            strip(2, 0, (20, 30), true),
            strip(3, 1, (0, 10), true),
        ];
        let (low, high) = (strips[0].lane, strips[2].lane);
        assert_eq!(own_lane(&strips), Some(low));
        let at = |from, to| free_lane(&strips, low, (Tick::new(from), Tick::new(to)));
        assert_eq!(at(10, 20), low, "the hole is filled");
        assert_eq!(at(20, 30), high, "over the one that is there");
        assert_eq!(at(0, 10), low, "both are taken: a lane is made for it");
        // Not among what is the user's own.
        let theirs = [strips[0], strip(4, 1, (50, 60), false)];
        assert_eq!(free_lane(&theirs, low, (Tick::new(0), Tick::new(5))), low);
        assert_eq!(own_lane(&theirs[1..]), None);
    }

    #[test]
    fn scenes_over_several_lanes_go_on_one_where_nothing_changes() {
        let strips = [
            strip(1, 0, (0, 10), true),
            strip(2, 0, (20, 30), true),
            strip(3, 0, (40, 50), true),
            strip(4, 1, (12, 18), false),
            strip(5, 2, (10, 20), true),
            strip(6, 2, (30, 40), true),
            strip(7, 2, (45, 48), true),
        ];
        let (lane, moved) = gathered(&strips).expect("one goes");
        assert_eq!(lane, strips[0].lane);
        // The fifth covers a title of the user's, the seventh a scene.
        assert_eq!(moved, HashSet::from([strips[5].id]));
        assert!(gathered(&strips[..3]).is_none());
    }

    #[test]
    fn the_same_photographs_are_asked_for_once() {
        let asked = std::sync::atomic::AtomicUsize::new(0);
        let once: Once<u8> = Once::default();
        let ask = || {
            once.of("Cảng", || {
                asked.fetch_add(1, Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(60));
                Some(vec![7_u8])
            })
        };
        // Asked for by several at the same moment.
        std::thread::scope(|scope| {
            let hands: Vec<_> = (0..4).map(|_| scope.spawn(ask)).collect();
            assert!(
                hands
                    .into_iter()
                    .all(|hand| hand.join().unwrap().len() == 1)
            );
        });
        assert_eq!(asked.load(Ordering::Relaxed), 1);
        assert_eq!(once.had("cảng").map(|items| items.len()), Some(1));
        // One that said nothing is asked again.
        assert!(once.of("tàu", || None).is_empty());
        assert!(once.had("tàu").is_none());
        assert_eq!(once.of("tàu", || Some(vec![7_u8])).len(), 1);
    }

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
