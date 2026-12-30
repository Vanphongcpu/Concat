// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! A script's videos found and chosen with nobody asked.
//!
//! With a key to Gemini they are chosen by sight ([`by_sight`]). What a
//! video is called and what is said in it do not tell what it shows: chosen
//! by those alone, half the scenes were a presenter at a desk or a board of
//! text. Nor does a picture tell whose handshake it is: that is told by what
//! is said over it. So it is done as an editor does it. Footage is gathered
//! by what the narration speaks of, a few videos for each event, person or
//! place, read once and shared by all the scenes that are of it. Every
//! scene of such a group is held against the pictures of all of them, with
//! the words said beside each picture. What is the wrong people, a
//! presenter or a page of text is out, however well it does otherwise
//! ([`weigh`]); what is left is dealt out to the scenes together, so
//! that none takes what another needs more ([`dealt`]). Then it is cut, and
//! what was cut is looked at once more, large.
//!
//! What nothing shows is looked for again a step away - the same people on
//! another day, then something of the kind - and said to be so. One still
//! without is left without: no picture is mended in a minute, a wrong one
//! goes out unseen.
//!
//! Without a key they are chosen by name and by what is said
//! ([`by_words`]): the place is where the video says what the passage does.
//!
//! Reading a video is what takes the time, some ten seconds each, so a few
//! are read at once and ahead of being needed: the likeliest of every
//! passage while the first is being chosen for.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use concat_host::drawn::Card;
use concat_host::eye::{self, Eye, Look};
use concat_host::footage::{self, Crop, Details, Edge, Tongue, Transcript, Trouble, Video};
use concat_host::gemini::{self, Near};
use concat_host::look::{self, Sheet};
use concat_host::press;
use concat_host::script::{self, Level, Sort};
use concat_host::stock::Item;

use super::script::{Asker, Find, Papers, ScriptMsg, Sought};
use super::{AppDirs, Failed, Path, PathBuf, t, tf, the_kit, video_words};

/// How many passages go through together: one question to Gemini each.
const BATCH: usize = 20;
/// The most videos read for one passage, two at a time.
const READ: usize = 4;
/// A video used this often leaves the turn to others.
pub(super) const OFTEN: usize = 3;
/// The same of one that tells this very story: others' pictures of it are the
/// same ones over again.
const RETOLD: usize = 4;
/// How many videos that tell the same story are read, how many are held
/// against the narration in one question, and how long one may be.
const TALES: usize = 8;
const TALES_AT_ONCE: usize = 4;
const TALE: f64 = 2700.0;
/// How many passages are planned for in one question, and how many are held
/// against the papers in one.
const PLANNED: usize = 45;
const PAPERED: usize = 9;
/// How long a page of a paper is up at the least and at the most, and how long
/// a few words are.
const PAGES: (f64, f64) = (5.0, 12.0);
/// A passage as long as this at the most has a page for a part of it, and a
/// picture for the rest.
const PAGED: f64 = 24.0;
const CARDS: f64 = 7.0;
/// How much of a narration words may show, and what they may of a short one:
/// they come where all else was looked for in vain.
const WORDS: f64 = 0.1;
const WORDS_LEAST: f64 = CARDS;
/// A page of a paper for so many seconds of a narration, and the most there
/// are: what the news is believed by as it opens, and nothing after that.
const PAGE_FOR: f64 = 90.0;
const PAGES_MOST: usize = 3;
/// How much of a narration moves before photographs come first, and what a
/// video is worth less from there on.
const MOVING: f64 = 0.65;
const MOVED: i32 = 18;
/// How near to a moment that shows the wrong thing another of the same video
/// shows it as well, in seconds, and how often one is wrong for a passage
/// before all of it is.
const BESIDE: f64 = 10.0;
const WRONG: usize = 2;
/// How often the same piece of a paper is shown.
const PIECE: usize = 2;
/// How much of a narration's opening goes with what is told of the whole.
const OPENING: usize = 1200;
/// How many searches of channels are made for them at the most.
const ASKED: usize = 40;
/// How much of a narration the libraries' films may show at the most: they
/// are of a kind of thing, and of nothing that happened.
const SIGNS: f64 = 0.34;
/// A library's film shorter than what is said over it is slowed to its
/// length, down to this pace.
pub(super) const SLOWEST: f64 = 0.55;
/// How far apart two scenes of one video are kept.
const APART: f64 = 4.0;
/// How many passages photographs are looked for at once.
const PICTURED: usize = 8;
/// How many scenes are held against pictures in one question, and the most
/// sheets that go with it; and how many such lots are at work at once.
const SCENES: usize = 14;
const SHEETS: usize = 14;
/// How many of them are left to photographs where there are that many videos.
const FOR_PHOTOS: usize = 6;
/// How long a lot looks for videos, in seconds, before what it has not come
/// to waits until the others were through.
const LATE: u64 = 90;
const LOTS: usize = 2;
/// A video as long as this at the most is watched whole; and how much of
/// them, and how many, go in one question: so many seconds are so much of
/// a minute's allowance.
const WATCHED: f64 = 480.0;
const FILMS: usize = 3;
/// How many of a topic's videos are watched at first: watching is what
/// there is least of. The others are looked at where those do not do.
const FIRST: usize = 3;
/// How long a photograph is up at the most, and how wide it is to be: at
/// all, and to be shown without a word.
const STILL: f64 = 9.0;
const WIDTHS: (u32, u32) = (900, 1600);
/// How many photographs are looked at for a topic.
const PHOTOS: usize = 15;
/// What a scene is worth that nothing else need be looked for.
const PLENTY: i32 = 74;
/// How long one stretch of a video stays up where nothing asks for less,
/// and at the most; and how long one is good for that nobody watched.
const STRETCH: f64 = 12.0;
const LONGEST: f64 = 20.0;
const UNWATCHED: f64 = 8.0;
/// How many scenes are cut and looked at together: no more, so that the
/// first are on the timeline soon.
const CUT: usize = 6;
/// With cuts looked at more slowly than this many seconds nobody waits for
/// another: nine of them held up twenty-five passages for ten minutes.
const SLOWLY: u64 = 45;
/// How many cuts of one video may be turned down before each of them counts
/// as if it had been used.
const REFUSED: usize = 5;
/// How often a scene that does not show what it was taken for is given
/// another.
const TRIES: usize = 3;
/// How well a picture is to fit to be used at all, and to be used without
/// a word.
const FITS: u32 = 45;
const SURELY: u32 = 65;
/// How many passages are between two scenes that look alike, and how many such
/// there are, where all else would be words and nothing but words.
const BETWEEN: i32 = 8;
const ALIKE: usize = 3;
/// How often a video is found to show what is up already before no more of it
/// is cut to see: it is the same room from end to end.
const DOUBLES: usize = 3;
/// Below this a video is not used.
const LINES: u32 = 720;
/// How many others are held for a scene whose video will not be cut.
const SPARES: usize = 5;
/// So many searches failing one after another is YouTube, not the words.
const FAILING: usize = 3;
/// Where in a video a cut was turned down, where all of it was.
const WHOLE: f64 = -1.0;
/// And how many questions in a row Google may be too busy for.
const BUSY: usize = 6;
/// What a film is worth less where one like it is up already.
const AGAIN: i32 = 25;
/// And a photograph that would be the third picture in a row not to move.
const THIRD: i32 = 15;
/// And one of a video that this passage has turned down, for each time.
const AFRESH: i32 = 15;
/// How many scenes a video may have given already for what is left of it to
/// stand in for a passage it was not found for.
const LENT: usize = 1;
/// How many scenes a video may give of which nobody says that they are the
/// very thing.
const LIKE: usize = 2;
/// How many passages are to find the same fault in a video for it to be the
/// video's: one may be wrong about it.
const WITNESSES: usize = 2;

/// A passage to choose for.
#[derive(Clone)]
pub(super) struct Task {
    pub id: i32,
    pub text: String,
    /// What its picture is to show, and whether any of the kind will do.
    pub see: String,
    pub common: bool,
    /// Where it is looked for first.
    pub sort: Sort,
    /// Whose names tell that it is the right one, and the countries it is
    /// of.
    pub who: String,
    pub nation: String,
    /// What else would stand for it, in English, a comma between two.
    pub signs: String,
    /// What is not to be seen in it, how easily one is wrong about it, and
    /// whether it is among the first.
    pub never: String,
    pub level: Level,
    pub early: bool,
    /// Whether it is said within the first seconds.
    pub opens: bool,
    /// Whether it is said while the news is told, where a paper may bear it
    /// out.
    pub front: bool,
    /// What it shows was settled for the whole, and is not in its words.
    pub steered: bool,
    /// It has no picture of its own, and is shown by what says the same: with
    /// `true` struck through.
    pub stands: Option<bool>,
    /// Whom it names on any day at all: nothing shows them on that one.
    pub any_day: bool,
    /// How many scenes it is to be shown in.
    pub shots: usize,
    pub sought: Sought,
    /// What was found before.
    pub videos: Vec<Video>,
}

/// What the picture of a passage was chosen by, where that is no more what the
/// passage was written with: whoever looks at it again is to ask the same.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct AskedBy {
    pub see: String,
    pub who: String,
    pub nation: String,
    pub early: bool,
    pub steered: bool,
    pub stands: Option<bool>,
    pub any_day: bool,
}

impl AskedBy {
    fn of(task: &Task) -> AskedBy {
        AskedBy {
            see: task.see.clone(),
            who: task.who.clone(),
            nation: task.nation.clone(),
            early: task.early,
            steered: task.steered,
            stands: task.stands,
            any_day: task.any_day,
        }
    }
}

/// What a passage came to.
#[derive(Clone, Debug)]
pub enum Settled {
    /// Its scene, and those after it where it is long enough for more; and
    /// what may stand in for one that will not be cut.
    Found(Chosen, Vec<Chosen>, Vec<Chosen>),
    /// A free library's film: seen to fit, or only in place of nothing.
    Free(Item, bool),
    Nothing,
}

/// A video, and the place in it.
#[derive(Clone, Debug)]
pub struct Chosen {
    pub details: Arc<Details>,
    pub at: f64,
    /// Until when it goes on being so; nought where nobody watched it.
    pub until: f64,
    /// The words are said there, or it was seen to be the thing.
    pub sure: bool,
    /// Why it was taken, for the user to read; empty where there is
    /// nothing to say.
    pub why: String,
}

impl Chosen {
    /// A photograph, not a video.
    fn still(&self) -> bool {
        self.details.video.still.is_some()
    }
}

/// A video read.
struct Seen {
    details: Arc<Details>,
    said: Vec<Transcript>,
    /// Its pictures, where it is chosen by sight.
    sheet: Option<Arc<Sheet>>,
}

/// A video to be read, and what is hoped of it: its sheet shows where that
/// is spoken of, if it is.
#[derive(Clone)]
struct Hoped {
    video: Video,
    words: Vec<(Tongue, String)>,
    /// The narration it is hoped to be of, scene by scene, and the names.
    texts: Vec<String>,
    who: String,
}

/// The videos read and to be read, by a few hands at once.
struct Reader<'a> {
    kit: &'a footage::Kit,
    dirs: &'a AppDirs,
    stop: &'a AtomicBool,
    /// Whether sheets are wanted, and whether what never changes at the
    /// edge of a picture is to be left out.
    sheets: bool,
    reframe: bool,
    held: Mutex<Reading>,
    bell: Condvar,
}

#[derive(Default)]
struct Reading {
    /// None for one that would not be read.
    read: HashMap<String, Option<Arc<Seen>>>,
    /// Everything asked for, read or not.
    asked: HashSet<String>,
    waiting: VecDeque<Hoped>,
    /// Why no more will be read: YouTube turns everything away.
    lost: Option<Trouble>,
    /// So many in a row found no network.
    offline: usize,
    over: bool,
}

/// How many videos are read at once: each is a program run that works a
/// processor hard for a moment, and a visit to YouTube.
fn hands() -> usize {
    let cores = std::thread::available_parallelism().map_or(4, usize::from);
    (cores / 3).clamp(2, 5)
}

impl Reader<'_> {
    fn held(&self) -> MutexGuard<'_, Reading> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn rest<'g>(&self, held: MutexGuard<'g, Reading>) -> MutexGuard<'g, Reading> {
        let wait = self.bell.wait_timeout(held, Duration::from_millis(200));
        wait.unwrap_or_else(PoisonError::into_inner).0
    }

    /// These are likely to be wanted.
    fn ahead(&self, hoped: impl Iterator<Item = Hoped>) {
        let mut held = self.held();
        for one in hoped {
            if held.asked.insert(one.video.id.clone()) {
                held.waiting.push_back(one);
            }
        }
        drop(held);
        self.bell.notify_all();
    }

    /// These, waited for: before all that is only likely.
    fn read(&self, videos: &[Hoped]) -> Result<Vec<Option<Arc<Seen>>>, Failed> {
        let mut held = self.held();
        for one in videos.iter().rev() {
            if held.asked.insert(one.video.id.clone()) {
                held.waiting.push_front(one.clone());
            } else if let Some(at) =
                (held.waiting.iter()).position(|held| held.video.id == one.video.id)
                && let Some(one) = held.waiting.remove(at)
            {
                held.waiting.push_front(one);
            }
        }
        self.bell.notify_all();
        loop {
            if self.stop.load(Ordering::Relaxed) {
                return Err(None);
            }
            let here: Vec<_> = (videos.iter())
                .map_while(|one| held.read.get(&one.video.id).cloned())
                .collect();
            if here.len() == videos.len() {
                return Ok(here);
            }
            if let Some(trouble) = &held.lost {
                return Err(video_words(trouble));
            }
            held = self.rest(held);
        }
    }

    /// One pair of hands, until it is over.
    fn work(&self) {
        loop {
            let mut held = self.held();
            let hoped = loop {
                if held.over || held.lost.is_some() || self.stop.load(Ordering::Relaxed) {
                    return;
                }
                match held.waiting.pop_front() {
                    Some(hoped) => break hoped,
                    None => held = self.rest(held),
                }
            };
            drop(held);
            let seen = self.look(&hoped);
            let video = hoped.video;
            let mut held = self.held();
            match seen {
                Ok(seen) => {
                    held.offline = 0;
                    held.read.insert(video.id, Some(Arc::new(seen)));
                }
                Err(trouble @ (Trouble::Cancelled | Trouble::Busy)) => {
                    held.lost.get_or_insert(trouble);
                }
                Err(trouble) => {
                    log::info!("footage: {} is passed over: {trouble:?}", video.id);
                    if matches!(trouble, Trouble::Offline(_)) {
                        held.offline += 1;
                        if held.offline >= FAILING {
                            held.lost.get_or_insert(trouble);
                        }
                    }
                    held.read.insert(video.id, None);
                }
            }
            drop(held);
            self.bell.notify_all();
        }
    }

    fn look(&self, hoped: &Hoped) -> Result<Seen, Trouble> {
        let video = &hoped.video;
        let begun = Instant::now();
        let mut details = footage::inspect(self.kit, &video.id, self.stop);
        if details.as_ref().err() == Some(&Trouble::Busy) {
            // Too many asked too soon: let be for a while, once.
            let since = Instant::now();
            while since.elapsed() < Duration::from_secs(20) {
                if self.stop.load(Ordering::Relaxed) {
                    return Err(Trouble::Cancelled);
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            details = footage::inspect(self.kit, &video.id, self.stop);
        }
        let mut details = details?;
        details.video.commons = video.commons || details.commons();
        details.video.chosen = video.chosen;
        let said = footage::transcripts(&details, &[Tongue::Vietnamese, Tongue::English]);
        let asked = begun.elapsed().as_secs_f64();
        let length = details.video.duration;
        let mut sheet = None;
        if (self.sheets || self.reframe)
            && let Some(board) = &details.board
        {
            let spoken = spoken(&said, hoped, board.step().max(4.0));
            let pictures = look::along(self.dirs, board, length, &spoken);
            if self.reframe {
                let frames: Vec<_> = pictures.iter().map(|(_, frame)| frame).collect();
                // What sits on the very edge, or comes and goes, is not told
                // of: a rim is left out of every one.
                details.video.crop = look::framing(&frames).or(Some(Crop::SLIGHT));
            }
            if self.sheets {
                sheet = look::sheet(&pictures).map(Arc::new);
            }
        }
        log::info!(
            "footage: read {} in {:.1} s, {asked:.1} of them its page; {} s long, {} with what is said",
            video.id,
            begun.elapsed().as_secs_f64(),
            length as u64,
            said.len()
        );
        Ok(Seen {
            said,
            details: Arc::new(details),
            sheet,
        })
    }
}

/// The moments of a video worth looking at for what is hoped of it: where
/// the names are spoken, and where it says what the narration does.
fn spoken(said: &[Transcript], hoped: &Hoped, step: f64) -> Vec<f64> {
    let mut found: Vec<f64> = Vec::new();
    let mut last = f64::MIN;
    for at in said.iter().flat_map(|said| said.times(&hoped.who)) {
        // Each time it comes up, not each time it is said.
        if at - last >= 12.0 && found.len() < 6 {
            found.extend([at, at + step]);
        }
        last = at;
    }
    for (tongue, words) in &hoped.words {
        let Some(said) = said.iter().find(|said| said.tongue == *tongue) else {
            continue;
        };
        for text in &hoped.texts {
            let taken: Vec<(f64, f64)> = found.iter().map(|at| (at - 4.0, at + 6.0)).collect();
            if let Some((at, _)) = said.moment(words, text, 1.0, &taken) {
                found.push(at);
            }
        }
    }
    found
}

/// Chooses for each of `tasks`, telling as it goes. An error is why it could
/// not go on; what was told before stands.
pub(super) fn run(
    asker: &mut Asker,
    about: &str,
    tasks: Vec<Task>,
    used: HashMap<String, Vec<(f64, f64)>>,
    run: u64,
    tell: &(dyn Fn(ScriptMsg) + Sync),
) -> Result<(), Failed> {
    let kit = the_kit(&asker.dirs, false, &asker.stop)?;
    asker.kit = Some(kit.clone());
    let stop = Arc::clone(&asker.stop);
    let dirs = asker.dirs.clone();
    let reader = Reader {
        kit: &kit,
        dirs: &dirs,
        stop: &stop,
        sheets: !asker.gemini.is_empty(),
        reframe: asker.reframe,
        held: Mutex::default(),
        bell: Condvar::new(),
    };
    std::thread::scope(|scope| {
        /// The hands put down however this is left.
        struct Over<'a, 'b>(&'a Reader<'b>);
        impl Drop for Over<'_, '_> {
            fn drop(&mut self) {
                self.0.held().over = true;
                self.0.bell.notify_all();
            }
        }
        let _over = Over(&reader);
        for _ in 0..hands() {
            scope.spawn(|| reader.work());
        }
        let used = Mutex::new(used);
        if !asker.gemini.is_empty() {
            return by_sight(asker, &reader, about, tasks, &used, run, tell);
        }
        let used = used.into_inner().unwrap_or_else(PoisonError::into_inner);
        by_words(asker, &reader, tasks, used, run, tell)
    })
}

/// What a passage is not to let go of, however often it is looked for: whom or
/// what it names, and of which country.
#[derive(Clone, Debug, Default, PartialEq)]
struct Must {
    who: String,
    nation: String,
}

impl Open {
    /// Lets go of what the whole had it show, and asks for its own again.
    fn come_back(&mut self) {
        let (own, task) = (&self.own, &mut self.task);
        if !task.steered || own.see.trim().is_empty() {
            return;
        }
        task.see.clone_from(&own.see);
        task.who.clone_from(&own.who);
        task.nation.clone_from(&own.nation);
        task.signs.clone_from(&own.signs);
        task.sought.vi.clone_from(&own.sought.vi);
        task.sought.en.clone_from(&own.sought.en);
        (task.sort, task.level, task.common) = (own.sort, own.level, own.common);
        task.steered = false;
    }

    /// How near it is said to be: what names somebody is of them however late
    /// it was found, and no mere picture of the kind.
    fn told_near(&self) -> Near {
        if self.near == Near::Kind && !self.must.who.is_empty() {
            Near::Akin
        } else {
            self.near
        }
    }
}

impl Must {
    fn of(task: &Task) -> Must {
        Must {
            // Of a kind of thing other words may say it better.
            who: if (task.who.split(',')).any(own_name) {
                task.who.trim().to_owned()
            } else {
                String::new()
            },
            nation: task.nation.trim().to_owned(),
        }
    }

    fn told(&self) -> String {
        // A country alone is told of already, and is in the kind of thing.
        if self.who.is_empty() {
            return String::new();
        }
        let both = [self.who.as_str(), self.nation.as_str()];
        let both: Vec<&str> = both.into_iter().filter(|one| !one.is_empty()).collect();
        both.join(", ")
    }

    /// Puts it back where other words let go of it.
    fn hold(&self, task: &mut Task) {
        if !self.who.is_empty() {
            task.who.clone_from(&self.who);
        }
        if !self.nation.is_empty() {
            task.nation.clone_from(&self.nation);
        }
    }
}

/// Whether `name` is somebody's or something's own and no kind of thing: it has
/// a capital in it past its first word, or is one word with one, and is not a
/// country alone.
fn own_name(name: &str) -> bool {
    let words: Vec<&str> = name.split_whitespace().collect();
    let capital = |word: &&str| word.chars().next().is_some_and(char::is_uppercase);
    let capitals = words.iter().filter(|word| capital(word)).count();
    let own =
        capitals >= 2 || words.iter().skip(1).any(|word| capital(&word)) || capitals == words.len();
    own && !words.is_empty() && script::nations(name).is_empty()
}

/// How many minutes into it no other lot is begun for a narration of [`SPAN`]
/// seconds, and nothing more is mended. The last two rounds of a real one took
/// 21 of its 43 minutes and showed 9 passages of 22. A longer narration has
/// more, and not by as much as it is longer.
const LAST_LOT: f64 = 23.0;
const MENDED: f64 = 26.0;
const SPAN: f64 = 300.0;
/// How many tokens all of it is to take, by the same measure: a real one took
/// 1.27 million. What is left of them is parted among the passages that are
/// still open, all over the narration; see [`share`].
const TOKENS: f64 = 820_000.0;
/// How much of them is kept for the whole to be looked over at the end.
const KEPT: f64 = 0.1;
/// What a passage takes in a round, in tokens and in seconds, where none was
/// measured yet.
const A_PASSAGE: (f64, f64) = (14_000.0, 30.0);

/// A passage still without a scene.
#[derive(Clone)]
struct Open {
    must: Must,
    task: Task,
    /// What it asked for before anybody changed that: nothing that was thought
    /// of since takes its place for good.
    own: Task,
    /// How far it may be from the very thing, by this time.
    near: Near,
    /// Every search made for it, and the names they brought.
    tried: Vec<String>,
    titles: Vec<String>,
    /// What it could be shown by that nobody filmed.
    plan: gemini::Plan,
    /// Other ways to show it, as good as the first.
    ideas: VecDeque<gemini::Idea>,
    /// The papers were gone through for it: once is enough.
    papered: bool,
    /// Its words were held against what is said.
    trued: bool,
}

/// What some passages are of, looked for once for all of them.
struct Topic {
    vi: String,
    en: String,
    scenes: Vec<Open>,
    videos: Vec<Video>,
    /// Those whose names could show it, by their places.
    liked: Vec<usize>,
}

/// One sheet shown: a video's pictures, or a picture of each of some films.
enum Source {
    Tube(Arc<Seen>),
    Films(Vec<Item>),
    /// Photographs, and how large each is.
    Stills(Vec<(Item, (u32, u32))>),
}

/// A scene that could show a passage.
#[derive(Clone)]
enum Shot {
    Tube(Chosen),
    Film(Item, bool),
}

/// One of those, and how much it is worth.
#[derive(Clone)]
struct Offered {
    shot: Shot,
    worth: i32,
    /// What is seen in it, where that was told.
    what: String,
}

impl Offered {
    fn still(&self) -> bool {
        matches!(&self.shot, Shot::Tube(chosen) if chosen.still())
    }

    /// Whether it is a library's film of what the one called `title` is of.
    fn like_film(&self, title: &str) -> bool {
        matches!(&self.shot, Shot::Film(item, _) if alike(&item.title, title))
    }

    /// How long it may go on for.
    fn reach(&self) -> f64 {
        match &self.shot {
            Shot::Tube(chosen) if chosen.still() => STILL,
            Shot::Tube(chosen) if chosen.until > 0.0 => chosen.until - chosen.at,
            Shot::Tube(_) => UNWATCHED,
            Shot::Film(item, _) => item.duration / SLOWEST,
        }
    }

    /// What it is worth to be up for `each` seconds: where it is shorter
    /// something else comes into it.
    fn worth_for(&self, each: f64) -> i32 {
        self.worth - ((each - 0.7 - self.reach()).max(0.0) * 4.0) as i32
    }

    /// Whose it is, and where in it.
    fn place(&self) -> (&str, f64) {
        match &self.shot {
            Shot::Tube(chosen) => (&chosen.details.video.id, chosen.at),
            Shot::Film(item, _) => (&item.id, 0.0),
        }
    }
}

/// Whether two films of a library are of one thing, by what they are
/// labelled: the same keyboard typed on twice is seen to be.
fn alike(one: &str, other: &str) -> bool {
    let labels = |title: &str| -> HashSet<String> {
        (title.to_lowercase().split(|c: char| !c.is_alphanumeric()))
            .filter(|word| word.chars().count() > 2)
            .map(str::to_owned)
            .collect()
    };
    let (one, other) = (labels(one), labels(other));
    let least = one.len().min(other.len());
    least >= 2 && one.intersection(&other).count() * 2 > least
}

type Held = HashMap<String, Vec<(f64, f64)>>;
type Used = Mutex<Held>;

fn lock(used: &Used) -> MutexGuard<'_, Held> {
    used.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether another piece of video `id` is one more than `most`.
fn often(held: &Held, id: &str, most: usize) -> bool {
    held.get(id).map_or(0, Vec::len) >= most
}

/// Takes back that `at` in video `id` was taken.
fn released(held: &mut Held, id: &str, at: f64) {
    if let Some(taken) = held.get_mut(id)
        && let Some(nth) = taken.iter().position(|(from, _)| (from - at).abs() < 0.01)
    {
        taken.remove(nth);
    }
}

/// Whether nothing of `each` seconds from there was taken before.
fn free(held: &Held, (id, at): (&str, f64), each: f64) -> bool {
    (held.get(id).into_iter().flatten())
        .all(|(from, to)| at >= to + APART || at + each + APART <= *from)
}

impl Topic {
    /// How many videos are read for it: some scenes to a video.
    fn most(&self) -> usize {
        (self.scenes.len() + 2).clamp(3, 5)
    }

    /// The names its scenes go by, the first few.
    fn who(&self) -> String {
        let mut held: Vec<&str> = Vec::new();
        for name in self.scenes.iter().flat_map(|one| one.task.who.split(',')) {
            let name = name.trim();
            if !name.is_empty() && !held.contains(&name) {
                held.push(name);
            }
        }
        held.truncate(5);
        held.join(", ")
    }

    fn sought(&self) -> Sought {
        Sought {
            vi: self.vi.clone(),
            en: self.en.clone(),
            seconds: (self.scenes.iter())
                .map(|one| one.task.sought.seconds)
                .fold(6.0, f64::min),
        }
    }
}

/// `all` in parts of `most`, in their order.
fn parted<T>(all: Vec<T>, most: usize) -> Vec<Vec<T>> {
    let mut parts: Vec<Vec<T>> = Vec::new();
    for one in all {
        match parts.last_mut().filter(|part| part.len() < most) {
            Some(part) => part.push(one),
            None => parts.push(vec![one]),
        }
    }
    parts
}

/// The passages by what they are looked for by, in the order they come.
fn topics(open: Vec<Open>) -> Vec<Topic> {
    let mut found: Vec<Topic> = Vec::new();
    for one in open {
        let (vi, en) = (&one.task.sought.vi, &one.task.sought.en);
        match (found.iter_mut()).find(|topic| topic.vi == *vi && topic.en == *en) {
            Some(topic) => topic.scenes.push(one),
            None => found.push(Topic {
                vi: vi.clone(),
                en: en.clone(),
                scenes: vec![one],
                videos: Vec::new(),
                liked: Vec::new(),
            }),
        }
    }
    found
}

/// Marks `quote` in the piece at `link` as shown, where the same words are
/// not up already and the piece was not shown often enough.
fn marked(paged: &mut Vec<(String, String)>, link: &str, quote: &str) -> bool {
    let often = paged.iter().filter(|(at, _)| at == link).count();
    let new = often < PIECE && !paged.iter().any(|(_, words)| words == quote);
    if new {
        paged.push((link.to_owned(), quote.to_owned()));
    }
    new
}

/// Has those of `tasks` that nobody said a picture for told what they are to
/// show: they were cut while Gemini did not answer. What the user wrote
/// beside them stands.
fn described(asker: &Asker, about: &str, tasks: &mut [Task]) {
    let mut bare: Vec<&mut Task> = (tasks.iter_mut())
        .filter(|task| task.see.trim().is_empty() && !task.steered)
        .collect();
    if bare.is_empty() || concat_host::script::written(about) {
        return;
    }
    let texts: Vec<String> = bare.iter().map(|task| task.text.clone()).collect();
    match gemini::described(&asker.gemini, about, &texts, &asker.stop) {
        Ok(found) => {
            log::info!(
                "footage: {} of {} told what to show",
                found.len(),
                bare.len()
            );
            for (task, said) in bare.iter_mut().zip(found) {
                task.see = said.see;
                task.common = said.common;
                task.sort = said.sort;
                task.who = said.who;
                task.nation = said.nation;
                task.signs = said.signs;
                task.never = said.never;
                task.level = said.level;
                task.sought.vi = said.vi;
                task.sought.en = said.words;
            }
        }
        // They are looked for by their own words, as they would have been.
        Err(why) => log::warn!("footage: not told what to show: {why:?}"),
    }
}

/// The topics in lots that go in one question each.
fn lots(topics: Vec<Topic>) -> VecDeque<Vec<Topic>> {
    let mut lots: VecDeque<Vec<Topic>> = VecDeque::new();
    for topic in topics {
        // The first is small: it is what the user is waiting for.
        let most = if lots.len() == 1 { CUT + 2 } else { SCENES };
        let of = |lot: &[Topic]| {
            let scenes: usize = lot.iter().map(|topic| topic.scenes.len()).sum();
            let sheets: usize = lot.iter().map(Topic::most).sum();
            (scenes, sheets)
        };
        let fits = |lot: &&mut Vec<Topic>| {
            let (scenes, sheets) = of(lot);
            scenes + topic.scenes.len() <= most && sheets + topic.most() <= SHEETS
        };
        match lots.back_mut().filter(fits) {
            Some(lot) => lot.push(topic),
            None => lots.push_back(vec![topic]),
        }
    }
    lots
}

/// Chooses for `tasks` by looking at pictures, a few lots at once. Where
/// Gemini stops answering it ends there and says so: chosen without being
/// looked at, the rest would be wrong ones among right ones, and asked for
/// again they go on from here.
fn by_sight(
    asker: &mut Asker,
    reader: &Reader<'_>,
    about: &str,
    mut tasks: Vec<Task>,
    used: &Used,
    run: u64,
    tell: &(dyn Fn(ScriptMsg) + Sync),
) -> Result<(), Failed> {
    // Nobody is at it for the hour it may take.
    let _awake = concat_host::awake::Awake::hold();
    // For this time if it comes soon, and else for the next.
    {
        let (dirs, stop) = (asker.dirs.clone(), Arc::clone(&asker.stop));
        std::thread::spawn(move || {
            if let Err(concat_core::Halt::Failed(why)) = eye::fetch(&dirs, &stop) {
                log::warn!("footage: what tells pictures apart was not fetched: {why}");
            }
        });
    }
    // However it ends.
    let _told = Told;
    described(asker, about, &mut tasks);
    halted(asker)?;
    let whole: f64 = tasks.iter().map(|task| task.sought.seconds).sum();
    // The same search is made once, whoever asks.
    let searched = Mutex::new(HashMap::new());
    let sieve = Sieve {
        reader,
        about,
        brief: OnceLock::new(),
        searched: &searched,
        used,
        run,
        tell,
        stills: Mutex::new(asker.stills * whole),
        films: Mutex::new(SIGNS * whole),
        words: Mutex::new((WORDS * asker.told).max(WORDS_LEAST) - asker.had.words),
        pages: Mutex::new(pages_for(asker.told).saturating_sub(asker.had.pages)),
        moving: Mutex::new(MOVING * asker.told - asker.had.moving),
        came: Mutex::default(),
        main: OnceLock::new(),
        // A shop passes on no films: nobody to watch any is known from the
        // first, and not after four questions.
        blind: AtomicBool::new(asker.gemini.iter().all(gemini::Key::is_relayed)),
        failed: AtomicUsize::new(0),
        turned: AtomicUsize::new(0),
        busy: AtomicUsize::new(0),
        laid: Mutex::default(),
        drawn: Mutex::new(asker.had.drawn.clone()),
        photos: Mutex::default(),
        written: Mutex::default(),
        spare: Mutex::default(),
        most: AtomicUsize::new(OFTEN),
        paged: Mutex::default(),
        refused: Mutex::default(),
        wrong: Mutex::default(),
        faults: Mutex::default(),
        nearly: Nearly::default(),
        shown: Mutex::default(),
        doubles: Mutex::default(),
        again: AtomicBool::new(false),
        placed: Mutex::default(),
        begun: Instant::now(),
        spent: gemini::spent(),
        known: Mutex::default(),
        counts: Default::default(),
        each: Mutex::new(A_PASSAGE),
        longer: (asker.told / SPAN).max(1.0).sqrt(),
        asked: Mutex::default(),
        redone: Mutex::default(),
    };
    let mut open: Vec<Open> = (tasks.into_iter())
        .map(|task| Open {
            own: task.clone(),
            task: Task {
                shots: (task.sought.seconds / STRETCH).ceil().clamp(1.0, 4.0) as usize,
                ..task
            },
            near: Near::Same,
            tried: Vec::new(),
            titles: Vec::new(),
            plan: gemini::Plan::default(),
            ideas: VecDeque::new(),
            papered: false,
            trued: false,
            must: Must::default(),
        })
        .collect();
    for Open { task, .. } in &open {
        log::info!(
            "footage: passage {}: {:?}, {:?}, by {:?} / {:?} / {:?}, for {:?}",
            task.id,
            task.sort,
            task.see,
            task.sought.vi,
            task.sought.en,
            task.signs,
            task.text.chars().take(60).collect::<String>()
        );
    }
    // A thing is in the libraries under its own name. What happened is shown
    // by those who were there: videos of the very event first, all of them
    // looked through. A place that has a name is in photographs of it.
    // A paper bears out the news as it opens, and that is all there is of
    // papers: after that what moves is first, then photographs, then what
    // says the same, and words where all of that was looked for in vain.
    //
    // Who tells the same story is looked for meanwhile, and what has no name
    // of its own while the events are chosen for: neither waits for the other.
    let begun = Instant::now();
    // And what each stage of it cost, for what is dear to be seen.
    let spent = AtomicU64::new(gemini::spent());
    let done = |what: &str| {
        let seconds = begun.elapsed().as_secs();
        let now = gemini::spent();
        let since = now.saturating_sub(spent.swap(now, Ordering::Relaxed));
        log::info!(
            "footage: {what} by {}:{:02}, {since} tokens since the last",
            seconds / 60,
            seconds % 60
        );
    };
    open = std::thread::scope(|scope| -> Result<Vec<Open>, Failed> {
        let events = open.iter().any(|one| one.task.sort == Sort::Event);
        let mut own = asker.clone();
        let sieve = &sieve;
        let tales = scope.spawn(move || {
            let found = if events {
                sieve.tales(&mut own)
            } else {
                Ok(Tales::default())
            };
            (found, own.lost)
        });
        let first = (|| {
            sieve.planned(asker, &mut open)?;
            done("planned");
            // Whoever thinks longest has read all of it: this stands from now on.
            for one in &mut open {
                // What it was only told to show is not what it is about.
                one.must = Must::of(if one.task.steered {
                    &one.own
                } else {
                    &one.task
                });
                if !one.must.who.is_empty() {
                    log::info!("footage: passage {}: bound to {:?}", one.task.id, one.must);
                }
            }
            (sieve.asked.lock())
                .unwrap_or_else(PoisonError::into_inner)
                .extend(open.iter().map(|one| (one.task.id, one.clone())));
            let open = sieve.papered(asker, std::mem::take(&mut open), false)?;
            done("the papers it opens with");
            Ok(open)
        })();
        let (events, things): (Vec<Open>, Vec<Open>) = match first {
            Ok(open) => (open.into_iter()).partition(|one| one.task.sort == Sort::Event),
            Err(why) => {
                // Nor is the other to go on.
                let _ = tales.join();
                return Err(why);
            }
        };
        let mut own = asker.clone();
        let things = scope.spawn(move || {
            let found = (sieve.symbols(&mut own, things, false))
                .and_then(|open| sieve.pictured(&mut own, open, Sort::Place));
            (found, own.lost)
        });
        let (tales, lost) = tales.join().unwrap_or((Err(None), Vec::new()));
        asker.lose(lost);
        let events = tales.and_then(|tales| {
            done("who tells the same story");
            sieve.most.store(RETOLD, Ordering::Relaxed);
            let open = sieve.retold(asker, events, &tales)?;
            done("the events");
            Ok((open, tales))
        });
        let (things, lost) = things.join().unwrap_or((Err(None), Vec::new()));
        asker.lose(lost);
        done("the things and places");
        let ((mut open, tales), things) = (events?, things?);
        // What is told there of them too. Those who only talk of it are not
        // asked: fifty passages held against them gave three scenes in ten
        // minutes, and the papers and searches that follow do better.
        open.extend(sieve.where_told(asker, things, &tales.news)?);
        sieve.most.store(OFTEN, Ordering::Relaxed);
        open.sort_by_key(|one| one.task.id);
        Ok(open)
    })?;
    done("the same story");
    let mut faces = false;
    // Those there is nothing left for in a round.
    let mut waiting: Vec<Open> = Vec::new();
    for near in [Near::Same, Near::Akin, Near::Kind] {
        if open.is_empty() {
            break;
        }
        if near == Near::Kind {
            // A photograph of it past what they are allowed. Words wait until
            // all else was looked for: before it, they were a third of what
            // was shown.
            open = sieve.pictured(asker, open, Sort::Event)?;
            open = sieve.nearly(open);
            if open.is_empty() {
                break;
            }
            // What is left goes to passages all over it: with one end for all
            // of them whatever is told last had only words.
            let lasts = lasting(&open);
            let few = share(&lasts, sieve.affords(KEPT));
            log::info!(
                "footage: another round for {} of {} passages, {:?}",
                few.len(),
                open.len(),
                few
            );
            (open, waiting) = (open.into_iter()).partition(|one| few.contains(&one.task.id));
        }
        if near != Near::Same {
            sieve.doing(tf("footage.doAgain", &[&open.len()]));
            sieve.reword(asker, &mut open, near)?;
        }
        if near != Near::Same {
            // Should time run out it is not all of the end that goes without.
            let order = share(&lasting(&open), open.len());
            open.sort_by_key(|one| order.iter().position(|id| *id == one.task.id));
        }
        let (count, since, before) = (open.len(), Instant::now(), gemini::spent());
        if count > 0 {
            open = sieve.all(asker, topics(std::mem::take(&mut open)))?;
        }
        sieve.took(
            count,
            gemini::spent().saturating_sub(before),
            since.elapsed(),
        );
        open.append(&mut waiting);
        open.sort_by_key(|one| one.task.id);
        done(&format!("{near:?}, {} left", open.len()));
        // What nobody filmed, by a photograph that says the same.
        if near == Near::Same && !open.is_empty() {
            open = sieve.stood(asker, open)?;
            done(&format!("what says the same, {} left", open.len()));
        }
        // Whom it names, sooner than something of the kind. While too little
        // moves a video of them is looked for once more before a photograph.
        let may = near == Near::Akin || near == Near::Same && sieve.moves_enough();
        if may && !faces && !open.is_empty() {
            faces = true;
            open = sieve.portrayed(asker, open)?;
            done(&format!("whom they name, {} left", open.len()));
        }
        // Of all that was good and not needed, what says the same. Not before
        // it was looked for anew: two in three of these were wrong.
        if near != Near::Same && !open.is_empty() {
            open = sieve.borrow(asker, open, SURELY)?;
        }
    }
    // Sooner than leave a hole: another picture of the same event, a
    // library's film of the thing. Each is to be right all the same.
    if !open.is_empty() {
        open = sieve.borrow(asker, open, FITS + 10)?;
        // And what the last round came upon that was right but for one thing.
        open = sieve.nearly(open);
    }
    if !open.is_empty() {
        open = sieve.symbols(asker, open, true)?;
    }
    // The papers' photographs that nobody gave then may be had by now: by a
    // real narration they were turned away seven times, and words came of it.
    if !open.is_empty() && asker.press_again() {
        log::info!(
            "footage: {} passages ask for the papers' photographs once more",
            open.len()
        );
        open = sieve.portrayed(asker, open)?;
        open = sieve.pictured(asker, open, Sort::Event)?;
    }
    // Nothing is told by words alone as it opens: a paper, though it was
    // passed over then.
    if open.iter().any(|one| one.task.front) {
        open = sieve.papered(asker, open, true)?;
    }
    // What the whole is of, sooner than words.
    if !open.is_empty() {
        open = sieve.of_the_whole(asker, open)?;
    }
    if !open.is_empty() {
        open = sieve.sooner_alike(asker, open)?;
    }
    // What is beside them goes on, where it is right for them too: sooner than
    // words.
    if !open.is_empty() {
        open = sieve.beside(asker, open)?;
    }
    if !open.is_empty() {
        open = sieve.carded(asker, open, Cards::Any)?;
    }
    if !open.is_empty() {
        open = sieve.carded(asker, open, Cards::Last)?;
    }
    sieve.over_all(asker)?;
    done("the whole looked over");
    let left = *sieve.words.lock().unwrap_or_else(PoisonError::into_inner);
    log::info!(
        "footage: words: {left:.0} s of what they may have is left, of {:.0} s told",
        asker.told
    );
    log::info!("footage: shown by {}", sieve.came().told());
    let count = |nth: usize| sieve.counts[nth].load(Ordering::Relaxed);
    log::info!(
        "footage: {} cut, {} of them would do and {} looked like another; {} more were known to before they were cut",
        count(0),
        count(1),
        count(2),
        count(3)
    );
    log::info!(
        "footage: YouTube was searched {} times, and channels of it {} times",
        asker.asked[0].load(Ordering::Relaxed),
        asker.asked[1].load(Ordering::Relaxed)
    );
    halted(asker)?;
    for one in open {
        log::info!("footage: passage {}: nothing will do", one.task.id);
        sieve.settle(&one.task, Settled::Nothing);
    }
    Ok(())
}

/// The right scenes with a small fault, one for a passage, each with the file
/// it was cut to where that was made in this run. What is left when the run is
/// over goes, however it ends.
#[derive(Default)]
struct Nearly(Mutex<HashMap<i32, (Chosen, Option<PathBuf>)>>);

impl Nearly {
    fn held(&self) -> MutexGuard<'_, HashMap<i32, (Chosen, Option<PathBuf>)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Holds `chosen` for passage `id`, where nothing is held for it yet.
    /// Whether it is.
    fn put(&self, id: i32, chosen: &Chosen, path: Option<PathBuf>) -> bool {
        let mut held = self.held();
        let new = !held.contains_key(&id);
        if new {
            held.insert(id, (chosen.clone(), path));
        }
        new
    }

    fn take(&self, id: i32) -> Option<(Chosen, Option<PathBuf>)> {
        self.held().remove(&id)
    }
}

impl Drop for Nearly {
    fn drop(&mut self) {
        for (_, path) in std::mem::take(&mut *self.held()).into_values() {
            if let Some(path) = path {
                super::forget_cut(&path);
            }
        }
    }
}

/// Writes down what was asked of Gemini and what it would cost once it goes.
struct Told;

impl Drop for Told {
    fn drop(&mut self) {
        for line in gemini::tally() {
            log::info!("gemini: {line}");
        }
    }
}

/// How many questions are worked at together: where they are paid for more
/// are answered in a minute than the free ones allow.
fn lanes(asker: &Asker) -> usize {
    let bought = |key: &gemini::Key| key.is_relayed() || key.is_paid();
    LOTS + usize::from(asker.gemini.iter().any(bought))
}

/// `work` done on each of `parts`, a few at once, and what came of each in
/// their order. Where one ends it no other is begun.
fn abreast<T: Send, R: Send>(
    asker: &mut Asker,
    parts: Vec<T>,
    work: impl Fn(&mut Asker, T) -> Result<R, Failed> + Sync,
) -> Result<Vec<R>, Failed> {
    let count = lanes(asker).min(parts.len());
    let waiting: Mutex<VecDeque<(usize, T)>> = Mutex::new(parts.into_iter().enumerate().collect());
    let left = || waiting.lock().unwrap_or_else(PoisonError::into_inner);
    let ends: Vec<_> = std::thread::scope(|scope| {
        let hands: Vec<_> = (0..count)
            .map(|_| {
                let mut own = asker.clone();
                let (left, work) = (&left, &work);
                scope.spawn(move || {
                    let mut found = Vec::new();
                    loop {
                        let next = left().pop_front();
                        let Some((nth, part)) = next else {
                            return (Ok(found), own.lost);
                        };
                        match work(&mut own, part) {
                            Ok(one) => found.push((nth, one)),
                            Err(why) => {
                                left().clear();
                                return (Err(why), own.lost);
                            }
                        }
                    }
                })
            })
            .collect();
        (hands.into_iter())
            .map(|hand| hand.join().unwrap_or((Err(None), Vec::new())))
            .collect()
    });
    let mut all = Vec::new();
    let mut end = Ok(());
    for (found, lost) in ends {
        asker.lose(lost);
        match found {
            Ok(found) => all.extend(found),
            // Why it stopped, sooner than that it did.
            Err(why) if !matches!(end, Err(Some(_))) => end = Err(why),
            Err(_) => {}
        }
    }
    end?;
    all.sort_by_key(|(nth, _)| *nth);
    Ok(all.into_iter().map(|(_, one)| one).collect())
}

/// Whether the very words of a passage name whom it is to show: nothing the
/// whole is of takes their place.
fn names_its_own(task: &Task) -> bool {
    (task.who.split(',').map(str::trim))
        .filter(|name| own_name(name))
        .filter_map(|name| name.split_whitespace().last())
        .any(|last| last.chars().count() > 1 && has_name(&task.text, &[last.to_owned()]))
}

/// Has the passages show what the whole asks of them, where their own words
/// do not say.
fn steer(open: &mut [Open], directed: gemini::Directed) {
    log::info!(
        "footage: it is of {:?}, also {:?}: {}",
        directed.name,
        directed.also,
        directed.looks
    );
    let names: Vec<String> = std::iter::once(directed.name.clone())
        .chain(directed.also)
        .collect();
    for (one, steer) in open.iter_mut().zip(directed.steers) {
        let Some(steer) = steer else { continue };
        log::info!("footage: passage {} is steered: {steer:?}", one.task.id);
        let mut ideas: VecDeque<gemini::Idea> = steer.ideas.into();
        let Some(first) = ideas.pop_front() else {
            // Its picture is right, and not whom it is said to be of.
            if !steer.who.is_empty() {
                one.task.who = steer.who;
            }
            if !steer.nation.is_empty() {
                one.task.nation = steer.nation;
            }
            continue;
        };
        let same = (steer.who.split(',').map(str::trim))
            .filter(|name| !name.is_empty())
            .any(|name| has_name(&one.task.who, &[name.to_owned()]));
        if names_its_own(&one.task) && !same {
            log::info!(
                "footage: passage {} keeps {:?}: its own words name it",
                one.task.id,
                one.task.who
            );
            continue;
        }
        let task = &mut one.task;
        task.steered = true;
        task.common = steer.common;
        (task.sort, task.level) = if steer.common {
            (Sort::Thing, Level::Middle)
        } else {
            (Sort::Event, Level::Hard)
        };
        if steer.common {
            let signs: Vec<&str> = std::iter::once(&first)
                .chain(&ideas)
                .map(|idea| idea.en.as_str())
                .filter(|en| !en.is_empty())
                .collect();
            task.signs = signs.join(", ");
        }
        task.who = steer.who;
        task.nation = steer.nation;
        take_idea(task, first);
        one.ideas = ideas;
        if !steer.paper.is_empty() && one.task.front {
            one.plan.paper = steer.paper;
            one.plan.want = format!("{} là gì: {}", directed.name, directed.looks);
            one.plan.first = true;
            one.plan.introduces = names.clone();
        }
    }
}

fn take_idea(task: &mut Task, idea: gemini::Idea) {
    task.see = idea.see;
    task.sought.vi = idea.vi;
    task.sought.en = idea.en;
}

/// Whether `text` has one of `names` in it, word for word.
fn has_name(text: &str, names: &[String]) -> bool {
    let words = |text: &str| -> Vec<String> {
        (text.to_lowercase().split(|c: char| !c.is_alphanumeric()))
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let text = words(text);
    names.iter().any(|name| {
        let name = words(name);
        !name.is_empty() && text.windows(name.len()).any(|part| part == name)
    })
}

/// What the user is told where Gemini answers no more.
fn silent(asker: &Asker, why: &gemini::Trouble) -> Failed {
    if asker.stop.load(Ordering::Relaxed) || *why == gemini::Trouble::Cancelled {
        return None;
    }
    let why = super::script::gemini_words(why);
    Some(tf("footage.autoPaused", &[&why]))
}

/// Whether it is this one question it has no answer to.
fn passing(why: &gemini::Trouble) -> bool {
    matches!(why, gemini::Trouble::Wrong | gemini::Trouble::Refused)
}

/// Which of the passages that are shown by what looks like it keeps a scene
/// from being laid at `id`. Any does, but for when it may come again: then
/// only one that is near, or that there are enough of them.
fn in_the_way(alike: &[i32], id: i32, again: bool) -> Option<i32> {
    (alike.iter())
        .find(|other| !again || (*other - id).abs() < BETWEEN)
        .or(alike.first().filter(|_| alike.len() >= ALIKE))
        .copied()
}

/// Of what no more is to be cut, as it looks like what is up already: a
/// photograph after once, being the same whoever asks, a video after a few.
/// With each goes whether it is a photograph.
fn all_alike(doubles: &[(i32, String, f64)]) -> HashSet<(String, bool)> {
    let mut times: HashMap<&str, usize> = HashMap::new();
    for (_, of, _) in doubles {
        *times.entry(of).or_default() += 1;
    }
    (times.into_iter())
        .flat_map(|(of, times)| {
            let video = (times >= DOUBLES).then(|| (of.to_owned(), false));
            [Some((of.to_owned(), true)), video]
        })
        .flatten()
        .collect()
}

/// What every lot goes through.
struct Sieve<'a> {
    reader: &'a Reader<'a>,
    about: &'a str,
    /// The same in a few lines, once it was read whole: it goes with every
    /// question, and there are hundreds.
    brief: OnceLock<String>,
    searched: &'a Mutex<HashMap<String, Vec<Video>>>,
    used: &'a Used,
    run: u64,
    tell: &'a (dyn Fn(ScriptMsg) + Sync),
    /// How many seconds of photographs there may be yet.
    stills: Mutex<f64>,
    /// And of the libraries' films.
    films: Mutex<f64>,
    /// And of words drawn here.
    words: Mutex<f64>,
    /// How many pages of papers there may be yet.
    pages: Mutex<usize>,
    /// How many seconds more are to move before photographs come first.
    moving: Mutex<f64>,
    /// What was shown by what, in this run.
    came: Mutex<Came>,
    /// What the whole is of: its names, and how it looks.
    main: OnceLock<(Vec<String>, String)>,
    /// Gemini watches no more videos today: pictures of them will do.
    blind: AtomicBool,
    /// How many searches in a row found nobody at YouTube, in this run.
    failed: AtomicUsize,
    /// How many times in a row it would not.
    turned: AtomicUsize,
    /// And was too busy to say anything.
    busy: AtomicUsize,
    /// What the libraries' films laid by now are of.
    laid: Mutex<Vec<String>>,
    /// The passages shown by something drawn here.
    drawn: Mutex<HashSet<i32>>,
    /// And those shown by nothing but photographs.
    photos: Mutex<HashSet<i32>>,
    /// What is written on them, and the photographs under it: none twice.
    written: Mutex<HashSet<String>>,
    /// What was good and not needed where it was found.
    spare: Mutex<Vec<Spare>>,
    /// How many scenes one video may give by now.
    most: AtomicUsize,
    /// The pieces of papers shown, and the words marked in them.
    paged: Mutex<Vec<(String, String)>>,
    /// The cuts turned down: for which passage, of which video and where.
    refused: Mutex<Vec<(i32, String, f64)>>,
    /// Those of them that showed the wrong thing.
    wrong: Mutex<Vec<(i32, String, f64)>>,
    /// What was found wrong with the whole of a video, and by which passages.
    faults: Mutex<Faults>,
    /// The best of those that were the very thing but for the words over
    /// them, for each passage.
    nearly: Nearly,
    /// What the scenes laid look like: a room filmed by four is one room.
    shown: Mutex<Vec<Shown>>,
    /// The cuts not laid for looking like one that is: for which passage, of
    /// which video and where.
    doubles: Mutex<Vec<(i32, String, f64)>>,
    /// Whether what looks alike may come again, far from the first: there is
    /// no more room for words.
    again: AtomicBool,
    /// What each passage came to, for the whole to be looked over.
    placed: Mutex<BTreeMap<i32, (Task, Settled)>>,
    /// When it began, and how much longer than usual it may take.
    begun: Instant,
    /// What the questions took before it began.
    spent: u64,
    /// What each place that was cut looked like, by its video.
    known: Mutex<HashMap<String, Vec<(f64, Look)>>>,
    /// How many were cut, would do, looked like another, and were known to
    /// before they were cut.
    counts: [AtomicUsize; 4],
    /// What a passage took in the last round, in tokens and in seconds.
    each: Mutex<(f64, f64)>,
    longer: f64,
    /// Each passage as it was once the whole was planned.
    asked: Mutex<HashMap<i32, Open>>,
    /// The passages looked for again at the end, and what is up for each now.
    redone: Mutex<HashMap<i32, String>>,
}

/// A scene that is laid: of which passage, of what video and where, who is to
/// be in it, and what it looks like.
struct Shown {
    id: i32,
    place: (String, f64),
    who: String,
    look: Look,
}

/// How many seconds are shown by what.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Came {
    moving: f64,
    photos: f64,
    pages: f64,
    /// How many of those there are.
    papers: usize,
    words: f64,
    nothing: f64,
}

impl Came {
    fn add(&mut self, seconds: f64, settled: &Settled) {
        let (first, more) = match settled {
            Settled::Found(first, more, _) => (first, more),
            Settled::Free(..) => {
                self.moving += seconds;
                return;
            }
            Settled::Nothing => {
                self.nothing += seconds;
                return;
            }
        };
        let each = seconds / (1 + more.len()) as f64;
        for one in std::iter::once(first).chain(more) {
            match one.details.video.still.as_ref().map(|still| &still.card) {
                None => self.moving += each,
                Some(Some(Card::Page { .. })) => {
                    self.pages += each;
                    self.papers += 1;
                }
                Some(Some(card)) if card.is_words() => self.words += each,
                Some(_) => self.photos += each,
            }
        }
    }

    /// The same for who reads the log.
    fn told(&self) -> String {
        let all = self.moving + self.photos + self.pages + self.words + self.nothing;
        let part = |of: f64| 100.0 * of / all.max(0.1);
        format!(
            "video {:.1} %, photographs {:.1} %, {} pages {:.1} %, words {:.1} %, nothing {:.1} %",
            part(self.moving),
            part(self.photos),
            self.papers,
            part(self.pages),
            part(self.words),
            part(self.nothing)
        )
    }
}

/// How many pages of papers a narration of `told` seconds may have.
fn pages_for(told: f64) -> usize {
    ((told / PAGE_FOR).ceil() as usize).clamp(1, PAGES_MOST)
}

/// In how many parts a passage of so many seconds is told by words, none of
/// them up for longer than a few words are.
fn parts(seconds: f64) -> usize {
    ((seconds / CARDS - 0.01).ceil() as usize).max(1)
}

/// How many photographs are sought for one passage of words.
const UNDER: usize = 2;

/// How many seconds of it are words where a photograph is one of the parts.
fn of_words(seconds: f64) -> f64 {
    let parts = parts(seconds);
    seconds * (parts - 1).max(1) as f64 / parts as f64
}

/// What a passage is told by, in parts: its `card` first, a photograph next
/// where there is one, and what is said over the others, as it is said. With
/// one part they are one. All words stand on a photograph, one after another
/// of `photos`: words upon nothing were half of a real narration.
fn laid_out(card: Card, said: Option<Card>, photos: &[Video], seconds: f64) -> Vec<Details> {
    let count = parts(seconds);
    if count == 1 {
        return vec![carded(card, photos.first())];
    }
    let mut words = said.unwrap_or_else(|| card.clone()).split(count);
    let own = !matches!(card, Card::Lines { .. });
    if own && let Some(card) = card.fitted(seconds / count as f64) {
        words[0] = card;
    }
    let mut parts: Vec<Details> = (words.into_iter().enumerate())
        .map(|(nth, card)| carded(card, photos.get(nth % photos.len().max(1))))
        .collect();
    if let Some(photo) = photos.last() {
        let photo = Details::kept(photo.clone());
        if parts.len() > 1 {
            parts[1] = photo;
        } else {
            parts.push(photo);
        }
    }
    parts
}

/// The same photograph struck through.
fn struck(chosen: &mut Chosen) {
    let video = &mut Arc::make_mut(&mut chosen.details).video;
    let Some(still) = &mut video.still else {
        return;
    };
    still.card = Some(Card::Struck {});
    let mark = concat_host::media::fnv1a(format!("{} struck", video.id).as_bytes());
    video.id = format!("b{:010x}", mark & 0xff_ffff_ffff);
}

/// Has a passage show what stands for it.
fn stand_in(one: &mut Open) {
    let Some(stand) = one.plan.stand.clone() else {
        return;
    };
    let task = &mut one.task;
    take_idea(task, stand.idea);
    task.who = stand.who;
    task.nation = stand.nation;
    if stand.struck {
        task.never.clear();
    }
    task.sort = Sort::Place;
    task.common = false;
    task.steered = false;
    task.signs.clear();
    task.stands = Some(stand.struck);
    one.near = Near::Same;
}

/// What is up for each of `placed`, in words, and what is odd about it beside
/// what is around it.
fn overview(placed: &[(Task, Settled)]) -> Vec<gemini::Placed> {
    let told = |one: &Chosen| -> String {
        let video = &one.details.video;
        let kind = match &video.still {
            None => "video",
            Some(still) => match &still.card {
                None => "ảnh",
                Some(Card::Page { .. }) => "trang báo",
                Some(Card::Struck {}) => "ảnh gạch chéo",
                Some(_) => "tấm chữ",
            },
        };
        format!("{kind}: {} ({})", video.title, one.why)
    };
    let first = |settled: &Settled| match settled {
        Settled::Found(first, ..) => Some(first.clone()),
        _ => None,
    };
    let still = |nth: usize| -> bool {
        (placed.get(nth)).is_some_and(|(_, settled)| first(settled).is_some_and(|one| one.still()))
    };
    let id = |nth: usize| -> Option<String> {
        Some(first(&placed.get(nth)?.1)?.details.video.id.clone())
    };
    (placed.iter().enumerate())
        .map(|(nth, (task, settled))| {
            let mut odd = Vec::new();
            if nth > 0 && still(nth - 1) && still(nth) && still(nth + 1) {
                odd.push("ba hình đứng yên liền nhau");
            }
            if nth > 0 && id(nth).is_some() && id(nth) == id(nth - 1) {
                odd.push("cùng một nguồn với đoạn ngay trước");
            }
            if first(settled).is_some_and(|one| !one.sure) {
                odd.push("chưa chắc đúng");
            }
            let (shown, spares) = match settled {
                Settled::Found(first, more, spares) => (
                    told(first),
                    // Of those shown by several scenes none is changed.
                    (spares.iter().filter(|_| more.is_empty()))
                        .map(told)
                        .collect(),
                ),
                Settled::Free(item, _) => (format!("video kho: {}", item.title), Vec::new()),
                Settled::Nothing => ("chưa có hình".to_owned(), Vec::new()),
            };
            gemini::Placed {
                text: task.text.clone(),
                seconds: task.sought.seconds,
                shown,
                odd: odd.join("; "),
                spares,
            }
        })
        .collect()
}

/// Why the pictures of a scene that is up are looked at once more, the dearest
/// to be wrong about first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Risk {
    /// It was turned down and is up for want of another.
    Known,
    /// The whole was found to be wrong with it.
    Doubted,
    /// Only a small model saw it.
    Unsure,
    /// It shows something else than its passage asked for.
    Steered,
}

/// What of that there is with a passage; none for words and pages, which are
/// not pictures of anything, and for what was seen to be right.
fn risk_of(task: &Task, first: &Chosen, more: &[Chosen], doubted: bool) -> Option<Risk> {
    let drawn = |one: &Chosen| {
        let still = one.details.video.still.as_ref();
        still.is_some_and(|still| still.card.is_some())
    };
    if drawn(first) || more.iter().any(drawn) {
        return None;
    }
    let known = [t("footage.fitNearly"), t("footage.fitArchive")];
    if !first.sure && known.contains(&first.why) {
        Some(Risk::Known)
    } else if doubted {
        Some(Risk::Doubted)
    } else if !first.sure || more.iter().any(|one| !one.sure) {
        Some(Risk::Unsure)
    } else if task.steered {
        Some(Risk::Steered)
    } else {
        None
    }
}

/// `most` of `all`, as far apart as they are.
fn a_few<T>(all: Vec<T>, most: usize) -> Vec<T> {
    let count = all.len();
    if count <= most {
        return all;
    }
    let taken: Vec<usize> = (0..most)
        .map(|nth| (2 * nth + 1) * count / (2 * most))
        .collect();
    (all.into_iter().enumerate())
        .filter(|(nth, _)| taken.contains(nth))
        .map(|(_, one)| one)
        .collect()
}

/// Those of `open` by their numbers, and for how long each is told.
fn lasting(open: &[Open]) -> Vec<(i32, f64)> {
    let mut lasts: Vec<(i32, f64)> = (open.iter())
        .map(|one| {
            // How it opens is what whoever watches stays for.
            let weight = if one.task.front || one.task.opens {
                2.0
            } else {
                1.0
            };
            (one.task.id, one.task.sought.seconds * weight)
        })
        .collect();
    lasts.sort_by_key(|(id, _)| *id);
    lasts
}

/// For how many passages so many `tokens` and `seconds` will do, `each` taking
/// that much. A few have their turn though the tokens are gone, for no part of
/// it to be words alone; none once there is no time.
fn affordable(tokens: f64, seconds: f64, each: (f64, f64)) -> usize {
    const AT_LEAST: usize = 4;
    let of = |left: f64, one: f64| (left.max(0.0) / one.max(1.0)) as usize;
    of(tokens, each.0).max(AT_LEAST).min(of(seconds, each.1))
}

/// `most` of the passages in `lasts`, by number and length in the order they
/// are told, those first that part the longest row of them: what is left then
/// is nowhere much on end, and the end of it has as much as the beginning.
fn share(lasts: &[(i32, f64)], most: usize) -> Vec<i32> {
    let mut rows: Vec<Vec<(i32, f64)>> = Vec::new();
    for one in lasts {
        match rows.last_mut() {
            Some(row) if row.last().is_some_and(|last| last.0 + 1 == one.0) => row.push(*one),
            _ => rows.push(vec![*one]),
        }
    }
    let mut picked = Vec::new();
    while picked.len() < most {
        let long = |row: &[(i32, f64)]| row.iter().map(|(_, seconds)| seconds).sum::<f64>();
        let Some(at) = (0..rows.len()).max_by(|one, other| {
            // The sooner of two as long.
            (long(&rows[*one]).total_cmp(&long(&rows[*other]))).then(other.cmp(one))
        }) else {
            break;
        };
        let row = rows.remove(at);
        // The one that is told as half of it is over.
        let half = long(&row) / 2.0;
        let mut said = 0.0;
        let middle = (row.iter())
            .position(|(_, seconds)| {
                said += seconds;
                said >= half
            })
            .unwrap_or(0);
        picked.push(row[middle].0);
        let after = row[middle + 1..].to_vec();
        let before = row[..middle].to_vec();
        for part in [after, before] {
            if !part.is_empty() {
                rows.insert(at, part);
            }
        }
    }
    picked
}

/// `why` a scene was chosen, with it that it is of another day.
fn archived(why: &str) -> String {
    let archive = t("footage.fitArchive");
    if why.is_empty() {
        archive
    } else if why.contains(&archive) {
        why.to_owned()
    } else {
        format!("{why} · {archive}")
    }
}

/// The rows of passages told by nothing but words that go on for longer than
/// one card is up, by their places.
fn rows_of_words(placed: &[(Task, Settled)]) -> Vec<std::ops::Range<usize>> {
    let words = |settled: &Settled| {
        let Settled::Found(first, more, _) = settled else {
            return false;
        };
        std::iter::once(first).chain(more).all(|one| {
            let still = one.details.video.still.as_ref();
            (still.and_then(|still| still.card.as_ref())).is_some_and(Card::is_words)
        })
    };
    let mut rows = Vec::new();
    let mut from = 0;
    while from < placed.len() {
        let long = (placed[from..].iter())
            .take_while(|(_, settled)| words(settled))
            .count();
        let seconds: f64 = (placed[from..from + long].iter())
            .map(|(task, _)| task.sought.seconds)
            .sum();
        if seconds > CARDS + 0.5 {
            rows.push(from..from + long);
        }
        from += long.max(1);
    }
    rows
}

/// What of a passage's scenes may go on into the one beside it, which is
/// `seconds` long: what it was not shown by, and what comes next where that was
/// seen to go on being so.
fn goes_on(task: &Task, settled: &Settled, seconds: f64) -> Vec<Chosen> {
    let Settled::Found(first, more, spares) = settled else {
        return Vec::new();
    };
    let each = task.sought.seconds / (1 + more.len()) as f64;
    let next = (std::iter::once(first).chain(more))
        .filter(|one| !one.still())
        .filter_map(|one| {
            let mut next = one.clone();
            next.at += each + APART;
            (next.until - next.at >= seconds - 0.7).then_some(next)
        });
    let left = (spares.iter())
        .filter(|one| !one.still())
        .filter(|one| one.until <= 0.0 || one.until - one.at >= seconds - 0.7)
        .cloned();
    left.chain(next).collect()
}

/// The first of `who` that is a name of its own: each word of it a capital,
/// two of them at the least, and no country.
fn named(who: &str) -> Option<&str> {
    who.split(',').map(str::trim).find(|name| {
        let words: Vec<&str> = name
            .split([' ', '-'])
            .filter(|word| !word.is_empty())
            .collect();
        words.len() >= 2
            && !name.chars().any(|c| c.is_ascii_digit())
            && (words.iter()).all(|word| word.chars().next().is_some_and(char::is_uppercase))
            && script::nations(name).is_empty()
    })
}

/// Has a passage show whom it names, whenever that was.
fn portray(one: &mut Open) {
    let task = &mut one.task;
    let Some(name) = named(&task.who).map(str::to_owned) else {
        return;
    };
    task.see = format!("{name}, nhận ra được rõ, có thể đang phát biểu hay đứng cùng người khác");
    task.sought.vi.clone_from(&name);
    task.sought.en.clone_from(&name);
    task.who = name;
    task.nation.clear();
    task.signs.clear();
    task.sort = Sort::Place;
    task.common = false;
    task.any_day = true;
    one.near = Near::Akin;
}

/// For how long the page of a paper is up in a passage of so many seconds.
fn paged_for(seconds: f64) -> f64 {
    if seconds > PAGES.1 {
        seconds / 2.0
    } else {
        seconds
    }
}

/// How alike two scenes are to be for them to be one to who watches. Two who
/// are named are told apart by more; and where all else was looked for the
/// same place may come again from another side.
fn one_scene((one, other): (&str, &str), near: Near) -> f32 {
    let names = |who: &str| -> HashSet<String> {
        (who.split(','))
            .map(|name| name.trim().to_lowercase())
            .filter(|name| !name.is_empty())
            .collect()
    };
    let (one, other) = (names(one), names(other));
    let others = !one.is_empty() && !other.is_empty() && one.is_disjoint(&other);
    if others || near == Near::Kind {
        eye::ONE_PICTURE
    } else {
        eye::ONE_SCENE
    }
}

/// Has a passage looked for in the papers by the words it is looked for by
/// elsewhere, where nobody said what else.
fn paper_by_words(one: &mut Open) {
    let words = one.task.sought.vi.replace(',', " ");
    if one.plan.paper.trim().is_empty() && !words.trim().is_empty() {
        one.plan.paper = words.trim().to_owned();
        one.plan.want = "chính điều mà lời đọc nói".to_owned();
    }
}

/// Sees to it that the news is borne out by a paper as it opens, whatever was
/// answered: one of the first passages, of those long enough to read it in.
fn paper_to_open(open: &mut [Open]) {
    let begins = |one: &Open| one.task.front;
    let fits = |one: &Open| (PAGES.0..=PAGED).contains(&one.task.sought.seconds);
    let has = |one: &Open| !one.plan.paper.is_empty();
    if (open.iter()).any(|one| begins(one) && fits(one) && has(one) && one.plan.first) {
        return;
    }
    let may = |one: &Open| {
        begins(one) && fits(one) && !one.task.common && !one.task.text.trim().ends_with('?')
    };
    let found =
        (open.iter().position(|one| may(one) && has(one))).or_else(|| open.iter().position(may));
    if let Some(one) = found.and_then(|at| open.get_mut(at)) {
        paper_by_words(one);
        one.plan.first = has(one);
    }
}

/// What is wrong with whole videos, and which passages found it so. What one
/// passage alone finds counts for that passage: it may be mistaken, and the
/// video be the only one there is for the others.
#[derive(Default)]
struct Faults {
    /// Of no use to anything.
    spoilt: HashMap<String, HashSet<i32>>,
    /// Of another time that it happened: of no use to what happened, and good
    /// for a thing or a place all the same.
    elsewhen: HashMap<String, HashSet<i32>>,
    /// Those a scene was let pass of by the video's name alone, and which:
    /// the passage, and where in the video.
    alleged: HashMap<String, (i32, f64)>,
}

impl Faults {
    /// Whether a scene that only the name of `video` speaks for may be laid:
    /// one of a video, or a mistake about it would be all over the place.
    fn alone(&mut self, video: &str, id: i32, at: f64) -> bool {
        let first = (self.alleged.entry(video.to_owned())).or_insert((id, at));
        first.0 == id && (first.1 - at).abs() < 0.1
    }

    fn told(&mut self, id: i32, video: &str, spoilt: bool, elsewhen: bool) {
        for (is, by) in [(spoilt, &mut self.spoilt), (elsewhen, &mut self.elsewhen)] {
            if is && by.entry(video.to_owned()).or_default().insert(id) {
                log::info!(
                    "footage: {video} is {} says passage {id}, {} say so",
                    if spoilt { "spoilt" } else { "of another time" },
                    by[video].len()
                );
            }
        }
    }

    /// Whether nothing of `video` is for a passage of this sort.
    fn bars(&self, video: &str, sort: Sort) -> bool {
        let enough = |by: &HashMap<String, HashSet<i32>>| {
            by.get(video).is_some_and(|by| by.len() >= WITNESSES)
        };
        enough(&self.spoilt) || sort == Sort::Event && enough(&self.elsewhen)
    }
}

/// Which passages are shown by a few words: those nothing true was found for,
/// or all that would else stay empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cards {
    Any,
    Last,
}

/// The videos that tell the same story: of those who were there, and of those
/// who only talk of it.
#[derive(Default)]
struct Tales {
    news: Vec<Arc<Seen>>,
    talks: Vec<Arc<Seen>>,
}

/// A scene left over, and the countries it is of.
#[derive(Clone)]
struct Spare {
    nation: String,
    offered: Offered,
}

impl Sieve<'_> {
    fn shown(&self) -> MutexGuard<'_, Vec<Shown>> {
        self.shown.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Which passage is shown already by what `look` is, but for this very
    /// place in this very passage.
    /// With `again` it may be, some way from here and not for long.
    fn up_already(
        shown: &[Shown],
        one: &Open,
        place: (&str, f64),
        look: &Look,
        (again, doubled): (bool, bool),
    ) -> Option<i32> {
        let alike: Vec<i32> = (shown.iter())
            .filter(|held| {
                held.id != one.task.id || held.place.0 != place.0 || held.place.1 != place.1
            })
            .filter(|held| {
                // Turned down for that time after time, all there is of it is
                // in one hall: another side of it will do, not beside itself.
                let far = doubled && (held.id - one.task.id).abs() > 1;
                let near = if far { Near::Kind } else { one.near };
                look.alike(&held.look) >= one_scene((&one.task.who, &held.who), near)
            })
            .map(|held| held.id)
            .collect();
        in_the_way(&alike, one.task.id, again)
    }

    /// Whether passage `id` was turned down for looking like others so often
    /// that nothing else is to be had of it.
    fn doubled(&self, id: i32) -> bool {
        let doubles = self.doubles.lock().unwrap_or_else(PoisonError::into_inner);
        doubles.iter().filter(|(of, ..)| *of == id).count() >= DOUBLES
    }

    /// Whether that very moment of it was cut for passage `id` before, and
    /// looked like what is up.
    fn was_double(&self, id: i32, (from, at): (&str, f64)) -> bool {
        let doubles = self.doubles.lock().unwrap_or_else(PoisonError::into_inner);
        (doubles.iter())
            .any(|(of, video, then)| *of == id && video == from && (then - at).abs() < 2.0)
    }

    /// Whether more than so many minutes went by, of a narration as long as
    /// most: a longer one has more.
    fn late(&self, minutes: f64) -> bool {
        self.begun.elapsed().as_secs_f64() > minutes * 60.0 * self.longer
    }

    /// Whether the questions took what they are to take in all.
    fn dear(&self) -> bool {
        gemini::spent().saturating_sub(self.spent) as f64 > TOKENS * self.longer
    }

    /// Whether they will have, with what those at work now are still to ask.
    fn dear_with(&self, at_work: usize) -> bool {
        let (each, _) = *self.each.lock().unwrap_or_else(PoisonError::into_inner);
        let spent = gemini::spent().saturating_sub(self.spent) as f64;
        spent + at_work as f64 * each > TOKENS * (1.0 - KEPT) * self.longer
    }

    /// Which passage is shown already by what is at `place`, as far as that was
    /// cut before for any passage: it need not be fetched to be seen again.
    fn known_double(&self, one: &Open, place: (&str, f64)) -> Option<i32> {
        const NEAR: f64 = 0.7;
        let known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        let look = (known.get(place.0)?.iter()).find(|(at, _)| (at - place.1).abs() < NEAR)?;
        let look = look.1.clone();
        drop(known);
        let how = (self.again(), self.doubled(one.task.id));
        Self::up_already(&self.shown(), one, place, &look, how)
    }

    /// Keeps in mind what a round took for each of its `count` passages.
    fn took(&self, count: usize, tokens: u64, time: std::time::Duration) {
        // One or two say little of the others.
        if count >= 3 {
            let of = |whole: f64, least: f64| (whole / count as f64).max(least);
            *self.each.lock().unwrap_or_else(PoisonError::into_inner) =
                (of(tokens as f64, 4_000.0), of(time.as_secs_f64(), 5.0));
        }
    }

    /// For how many passages there are tokens and time left, each taking what
    /// one took in the last round.
    /// With `kept` of them left for later.
    fn affords(&self, kept: f64) -> usize {
        let each = *self.each.lock().unwrap_or_else(PoisonError::into_inner);
        let spent = gemini::spent().saturating_sub(self.spent) as f64;
        affordable(
            TOKENS * (1.0 - kept) * self.longer - spent,
            LAST_LOT * 60.0 * self.longer - self.begun.elapsed().as_secs_f64(),
            each,
        )
    }

    /// Whether what looks alike may come again.
    fn again(&self) -> bool {
        self.again.load(Ordering::Relaxed)
    }

    /// Keeps in mind that `shot` looks like what is up already, whatever it
    /// is of, and gives back the place where it is of a video.
    fn double(&self, id: i32, shot: &Shot, (from, at): (&str, f64)) {
        (self.doubles.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .push((id, from.to_owned(), at));
        if let Shot::Tube(chosen) = shot {
            released(&mut lock(self.used), &chosen.details.video.id, chosen.at);
        }
    }

    /// Those of `open` that words have no room for any more are looked for
    /// once again, and may look like what is up some way from them: a whole
    /// row of words is worse. Those with words of their own keep the room.
    fn sooner_alike(&self, asker: &mut Asker, open: Vec<Open>) -> Result<Vec<Open>, Failed> {
        let mut room = *self.words.lock().unwrap_or_else(PoisonError::into_inner);
        // Where nothing was turned down for that there is nothing to come again.
        let doubled = !(self.doubles.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty();
        let mut open = open;
        open.sort_by_key(|one| (one.plan.card.is_none(), one.task.id));
        let (words, over): (Vec<Open>, Vec<Open>) = open.into_iter().partition(|one| {
            let seconds = of_words(one.task.sought.seconds);
            let fits = room >= seconds;
            if fits {
                room -= seconds;
            }
            fits || !doubled
        });
        let mut open = words;
        if !over.is_empty() {
            log::info!(
                "footage: {} passages may be shown by what looks alike: words have no room",
                over.len()
            );
            self.again.store(true, Ordering::Relaxed);
            let found = self.all(asker, topics(over));
            self.again.store(false, Ordering::Relaxed);
            open.extend(found?);
        }
        open.sort_by_key(|one| one.task.id);
        Ok(open)
    }

    /// Takes `look` for `one`, where nothing like it is up.
    fn show(&self, one: &Open, place: (&str, f64), look: Look) -> Result<(), i32> {
        let mut shown = self.shown();
        if let Some(id) = Self::up_already(
            &shown,
            one,
            place,
            &look,
            (self.again(), self.doubled(one.task.id)),
        ) {
            return Err(id);
        }
        let id = one.task.id;
        shown.retain(|held| held.id != id || held.place.0 != place.0 || held.place.1 != place.1);
        shown.push(Shown {
            id,
            place: (place.0.to_owned(), place.1),
            who: one.task.who.clone(),
            look,
        });
        Ok(())
    }

    /// Whether the rest may go on without this answer. Too busy for one
    /// question is not too busy for the next; time after time it is.
    fn passes(&self, why: &gemini::Trouble) -> bool {
        // A line cut once ends no more than the question it was cut in.
        if matches!(why, gemini::Trouble::Busy | gemini::Trouble::Offline(_)) {
            return self.busy.fetch_add(1, Ordering::Relaxed) + 1 < BUSY;
        }
        passing(why)
    }

    /// What the whole is of, for those who are shown a few scenes of it.
    fn brief(&self) -> &str {
        self.brief.get().map_or(self.about, String::as_str)
    }

    fn doing(&self, what: String) {
        // Whoever does the work in another's place is told of.
        let what = match gemini::stands_in() {
            Some(model) => format!("{what}\n{}", tf("footage.standsIn", &[&model])),
            None => what,
        };
        (self.tell)(ScriptMsg::Doing(self.run, what));
    }

    fn settle(&self, task: &Task, mut settled: Settled) {
        // Of whom it is and not of what is told: that is said, and nobody
        // takes it for the day itself.
        if task.any_day
            && let Settled::Found(first, ..) = &mut settled
        {
            first.why = archived(&first.why);
        }
        let was = (self.redone.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&task.id);
        if let Some(was) = was {
            // It has a scene already, and that stays unless this is another.
            if let Settled::Found(first, ..) = &settled {
                log::info!(
                    "footage: passage {}: {} is up instead of {was}",
                    task.id,
                    first.details.video.id
                );
                (self.placed.lock())
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(task.id, (task.clone(), settled.clone()));
                (self.tell)(ScriptMsg::Reviewed(self.run, task.id, was, settled));
            }
            return;
        }
        let mut now = Came::default();
        now.add(task.sought.seconds, &settled);
        *self.moving.lock().unwrap_or_else(PoisonError::into_inner) -= now.moving;
        self.came().add(task.sought.seconds, &settled);
        (self.placed.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .insert(task.id, (task.clone(), settled.clone()));
        (self.tell)(ScriptMsg::AskedBy(self.run, task.id, AskedBy::of(task)));
        (self.tell)(ScriptMsg::Settled(self.run, task.id, settled));
    }

    /// Looks over the whole once all of it is chosen, before any is laid: what
    /// is wrong beside what is said or around it gives way to another that was
    /// found for it, where that is right as well.
    fn over_all(&self, asker: &mut Asker) -> Result<(), Failed> {
        /// How many are changed at the most.
        const CHANGED: usize = 6;
        let placed: Vec<(Task, Settled)> = (self.placed.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .cloned()
            .collect();
        if placed.len() < 3 {
            return Ok(());
        }
        self.doing(tf("footage.doOverall", &[&placed.len()]));
        self.long_words(&placed);
        let told = overview(&placed);
        let said = gemini::overall(&asker.gemini, self.brief(), &told, &asker.stop);
        halted(asker)?;
        let said = match said {
            Ok(said) => said,
            Err(why) => {
                log::warn!("footage: nobody looked over the whole: {why:?}");
                return Ok(());
            }
        };
        let mut changed = 0;
        let mut doubted: Vec<(i32, String, String)> = Vec::new();
        for ((task, settled), said) in placed.iter().zip(said) {
            let Settled::Found(first, more, spares) = settled else {
                continue;
            };
            let spare = (said.take.filter(|_| more.is_empty() && changed < CHANGED))
                .and_then(|at| Some((at, spares.get(at)?)));
            let new = match spare {
                Some((at, spare)) => {
                    let stands = self.stands_up(asker, task, spare)?;
                    log::info!(
                        "footage: passage {}: over the whole, {} {}: {}",
                        task.id,
                        spare.details.video.id,
                        if stands.is_some() {
                            "is up instead"
                        } else {
                            "is no better"
                        },
                        said.why
                    );
                    stands.map(|new| (at, new))
                }
                None => None,
            };
            let doubt = said.doubt && new.is_none();
            if new.is_none() && !doubt {
                continue;
            }
            let (now, spares) = match new {
                Some((at, new)) => {
                    changed += 1;
                    let mut spares = spares.clone();
                    spares[at] = first.clone();
                    (new, spares)
                }
                None => {
                    log::info!(
                        "footage: passage {}: to be looked at: {}",
                        task.id,
                        said.why
                    );
                    let drawn = first.details.video.still.as_ref();
                    if drawn.is_none_or(|still| still.card.is_none()) {
                        doubted.push((task.id, first.details.video.id.clone(), said.why.clone()));
                    }
                    let mut held = first.clone();
                    held.sure = false;
                    held.why = format!("{} · {}", held.why, said.why);
                    (held, spares.clone())
                }
            };
            let settled = Settled::Found(now, more.clone(), spares);
            (self.placed.lock())
                .unwrap_or_else(PoisonError::into_inner)
                .insert(task.id, (task.clone(), settled.clone()));
            let was = first.details.video.id.clone();
            (self.tell)(ScriptMsg::Reviewed(self.run, task.id, was, settled));
        }
        let mut doubted = self.seen_again(asker, doubted)?;
        // Not the first of them: those that are up longest, all over it.
        let lasts: Vec<(i32, f64)> = (placed.iter())
            .filter(|(task, _)| doubted.iter().any(|(id, ..)| *id == task.id))
            .map(|(task, _)| (task.id, task.sought.seconds))
            .collect();
        let few = share(&lasts, self.affords(0.0).min(CHANGED - changed));
        doubted.retain(|(id, ..)| few.contains(id));
        let more = !doubted.is_empty();
        self.sought_again(asker, doubted)?;
        if changed > 0 || more {
            let mut came = Came::default();
            for (task, settled) in (self.placed.lock())
                .unwrap_or_else(PoisonError::into_inner)
                .values()
            {
                came.add(task.sought.seconds, settled);
            }
            *self.came() = came;
        }
        Ok(())
    }

    /// Has the user look at words that go on for longer than one card may: no
    /// card is up for long, and nine of them in a row were 40 seconds.
    fn long_words(&self, placed: &[(Task, Settled)]) {
        for run in rows_of_words(placed) {
            let seconds: f64 = placed[run.clone()]
                .iter()
                .map(|(task, _)| task.sought.seconds)
                .sum();
            log::info!(
                "footage: words for {seconds:.1} s on end, from passage {}",
                placed[run.start].0.id
            );
            for (task, settled) in &placed[run] {
                let Settled::Found(first, more, spares) = settled else {
                    continue;
                };
                let was = first.details.video.id.clone();
                let mut first = first.clone();
                first.sure = false;
                first.why = format!(
                    "{} · {}",
                    first.why,
                    tf("footage.wordsOnEnd", &[&(seconds.round() as i64)])
                );
                let settled = Settled::Found(first, more.clone(), spares.clone());
                (self.placed.lock())
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(task.id, (task.clone(), settled.clone()));
                (self.tell)(ScriptMsg::Reviewed(self.run, task.id, was, settled));
            }
        }
    }

    /// Has the pictures themselves looked at where there is reason to: a scene
    /// the whole was found to be wrong with, one that only a small model saw,
    /// and one that shows something else than its passage asked for. The rest
    /// were seen when they were cut. Gives back what is to be looked for anew:
    /// what is right all the same is not.
    fn seen_again(
        &self,
        asker: &mut Asker,
        doubted: Vec<(i32, String, String)>,
    ) -> Result<Vec<(i32, String, String)>, Failed> {
        /// How many are looked at, all of them in one or two questions.
        const SEEN: usize = 10;
        if self.late(MENDED) {
            return Ok(doubted);
        }
        let placed: Vec<(Task, Settled)> = (self.placed.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .cloned()
            .collect();
        let mut asked: Vec<(Risk, &(Task, Settled))> = Vec::new();
        let mut wrong = Vec::new();
        for one in &placed {
            let Settled::Found(first, more, _) = &one.1 else {
                continue;
            };
            let doubt = doubted.iter().any(|(id, ..)| *id == one.0.id);
            match risk_of(&one.0, first, more, doubt) {
                // What is the matter with it was seen as it was cut.
                Some(Risk::Known) => {
                    wrong.push((one.0.id, first.details.video.id.clone(), first.why.clone()));
                }
                Some(risk) => asked.push((risk, one)),
                None => {}
            }
        }
        // The dearest to be wrong about first.
        asked.sort_by_key(|(risk, (task, _))| (*risk, task.id));
        asked.truncate(SEEN);
        let mut scenes = Vec::new();
        let mut plain = Vec::new();
        let mut of = Vec::new();
        for (risk, (task, settled)) in asked {
            let Settled::Found(first, more, _) = settled else {
                continue;
            };
            let count = 1 + more.len();
            let mut shown = Vec::new();
            for chosen in std::iter::once(first).chain(more) {
                let length = chosen.details.video.duration;
                let span = super::script::span(chosen.at, task.sought.seconds, count, length);
                // It is on the disk since it was chosen.
                let Ok((path, _)) = super::cut_here(asker, &chosen.details, span) else {
                    continue;
                };
                let all = frames(&path, !chosen.still());
                shown.extend(a_few(all, if risk == Risk::Steered { 1 } else { 3 }));
            }
            halted(asker)?;
            let Some(sheet) = look::strip(&shown) else {
                continue;
            };
            let mut scene = gemini::Needed {
                from: called(&first.details),
                ..needed(task)
            };
            // What it asked for itself will do as well as what it was told to.
            let own = (self.asked.lock().unwrap_or_else(PoisonError::into_inner))
                .get(&task.id)
                .map(|one| one.own.see.clone())
                .unwrap_or_default();
            if task.steered && !own.is_empty() && own != scene.see {
                scene.see = format!("{}; hoặc {own}", scene.see);
            }
            scenes.push((scene, sheet));
            plain.push((
                worded(task),
                shown.into_iter().map(|(_, frame)| frame).collect(),
            ));
            of.push((task.id, first.details.video.id.clone()));
        }
        let mut doubted = doubted;
        if !scenes.is_empty() {
            log::info!("footage: {} scenes are looked at once more", scenes.len());
            let said = match self.judged(asker, &scenes, &plain) {
                Ok(said) => said,
                Err(None) => return Err(None),
                // The whole is there: this was to make it better.
                Err(Some(why)) => {
                    log::warn!("footage: not looked at once more: {why}");
                    return Ok(doubted);
                }
            };
            for ((id, video), said) in of.into_iter().zip(said) {
                log::info!(
                    "footage: passage {id}: {video} once more, {}: {}",
                    if said.ok { "right" } else { "not right" },
                    said.seen
                );
                // Nobody who can tell saw it: as it was.
                if !said.sure {
                    continue;
                }
                doubted.retain(|(of, ..)| *of != id);
                if said.ok {
                    self.vouched(id);
                } else {
                    self.marked_unsure(id, &said.seen);
                    doubted.push((id, video, said.seen));
                }
            }
        }
        for one in wrong {
            if !doubted.iter().any(|(id, ..)| *id == one.0) {
                doubted.push(one);
            }
        }
        Ok(doubted)
    }

    /// Takes the mark off a passage that only a small model saw, now that
    /// another did; what the whole was found to be wrong with keeps it.
    fn vouched(&self, id: i32) {
        self.told_anew(id, |first| {
            if first.sure || first.why.contains(" · ") {
                return false;
            }
            first.sure = true;
            true
        });
    }

    fn marked_unsure(&self, id: i32, why: &str) {
        self.told_anew(id, |first| {
            first.sure = false;
            first.why = format!("{} · {why}", first.why);
            true
        });
    }

    /// Changes what is told of passage `id`, and not what is up; `change` says
    /// whether it did.
    fn told_anew(&self, id: i32, change: impl FnOnce(&mut Chosen) -> bool) {
        let mut placed = self.placed.lock().unwrap_or_else(PoisonError::into_inner);
        let Some((_, settled)) = placed.get_mut(&id) else {
            return;
        };
        let Settled::Found(first, ..) = settled else {
            return;
        };
        if !change(first) {
            return;
        }
        let was = first.details.video.id.clone();
        let settled = settled.clone();
        drop(placed);
        (self.tell)(ScriptMsg::Reviewed(self.run, id, was, settled));
    }

    /// Looks once more for passages whose scene the whole was found to be
    /// wrong with and no other was at hand: ten of a real narration were told
    /// of so, and none was changed. Their own words count, and not what they
    /// came to; what is up stays where nothing better is found.
    fn sought_again(
        &self,
        asker: &mut Asker,
        doubted: Vec<(i32, String, String)>,
    ) -> Result<(), Failed> {
        if doubted.is_empty() || self.late(LAST_LOT) {
            return Ok(());
        }
        let mut open = Vec::new();
        {
            let asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
            let mut redone = self.redone.lock().unwrap_or_else(PoisonError::into_inner);
            for (id, was, why) in doubted {
                let Some(mut one) = asked.get(&id).cloned() else {
                    continue;
                };
                self.refuse_all(id, &was);
                one.come_back();
                one.ideas.clear();
                one.near = Near::Akin;
                // What was wrong with it is said to whoever words it anew.
                one.titles.push(format!("(bị loại: {why})"));
                redone.insert(id, was);
                open.push(one);
            }
        }
        if open.is_empty() {
            return Ok(());
        }
        log::info!("footage: {} passages are looked for once more", open.len());
        self.doing(tf("footage.doAgain", &[&open.len()]));
        let found = (self.reword(asker, &mut open, Near::Akin))
            .and_then(|()| self.all(asker, topics(open)));
        // Later than this a scene is no other's.
        self.redone
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        match found {
            Ok(_) => Ok(()),
            Err(None) => Err(None),
            // The whole is there: this was to make it better.
            Err(Some(why)) => {
                log::warn!("footage: not looked for once more: {why}");
                Ok(())
            }
        }
    }

    /// Shows passages words have no room for by what is beside them: the same
    /// scene as it goes on, or one that was found for it and not needed. Each
    /// is cut and held against what is said here.
    fn beside(&self, asker: &mut Asker, open: Vec<Open>) -> Result<Vec<Open>, Failed> {
        /// How many are tried for a passage.
        const TRIED: usize = 2;
        let back = abreast(asker, parted(open, 1), |asker, few| {
            let mut back = Vec::new();
            for one in few {
                let seconds = one.task.sought.seconds;
                let near: Vec<(Task, Settled)> = {
                    let placed = self.placed.lock().unwrap_or_else(PoisonError::into_inner);
                    ([-1, 1].into_iter())
                        .filter_map(|by| placed.get(&(one.task.id + by)).cloned())
                        .collect()
                };
                let mut shown = None;
                for spare in (near.iter())
                    .flat_map(|(task, settled)| goes_on(task, settled, seconds))
                    .take(TRIED)
                {
                    if self.late(MENDED) || self.dear() {
                        break;
                    }
                    shown = self.stands_up(asker, &one.task, &spare)?;
                    if shown.is_some() {
                        break;
                    }
                }
                match shown {
                    Some(mut chosen) => {
                        log::info!(
                            "footage: passage {}: {} goes on from beside it",
                            one.task.id,
                            chosen.details.video.id
                        );
                        chosen.why = t("footage.fitGoesOn");
                        self.settle(&one.task, Settled::Found(chosen, Vec::new(), Vec::new()));
                    }
                    None => back.push(one),
                }
            }
            Ok(back)
        })?;
        let mut lacking: Vec<Open> = back.into_iter().flatten().collect();
        lacking.sort_by_key(|one| one.task.id);
        Ok(lacking)
    }

    /// `spare` as it would be up for `task`, where it is free and is seen to
    /// be right once cut.
    fn stands_up(
        &self,
        asker: &mut Asker,
        task: &Task,
        spare: &Chosen,
    ) -> Result<Option<Chosen>, Failed> {
        let video = &spare.details.video;
        // Words, and what is struck through, are not looked at so.
        if video
            .still
            .as_ref()
            .is_some_and(|still| still.card.is_some())
        {
            return Ok(None);
        }
        let seconds = task.sought.seconds;
        {
            let used = lock(self.used);
            let place = (video.id.as_str(), spare.at);
            if !free(&used, place, seconds) || often(&used, &video.id, self.most()) {
                return Ok(None);
            }
        }
        let span = super::script::span(spare.at, seconds, 1, video.duration);
        let (path, fresh, by) = match cut_clean(asker, spare, span) {
            Ok(cut) => cut,
            Err(None) => return Err(None),
            Err(Some(_)) => return Ok(None),
        };
        let shown = frames(&path, !spare.still());
        let right = match look::strip(&shown) {
            Some(sheet) => {
                let scene = gemini::Needed {
                    from: called(&spare.details),
                    ..needed(task)
                };
                let plain = shown.into_iter().map(|(_, frame)| frame).collect();
                let said = self.judged(asker, &[(scene, sheet)], &[(worded(task), plain)])?;
                let good = |one: &gemini::Verdict| {
                    one.ok && one.sure && !one.headless && one.band.is_none() && one.logo.is_none()
                };
                said.first().is_some_and(good)
            }
            None => false,
        };
        if !right {
            if fresh {
                super::forget_cut(&path);
            }
            return Ok(None);
        }
        let mut new = spare.clone();
        new.at = span.0 + by;
        (lock(self.used).entry(video.id.clone()).or_default()).push((new.at, new.at + seconds));
        Ok(Some(new))
    }

    fn came(&self) -> MutexGuard<'_, Came> {
        self.came.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether enough of it moves: photographs come first, then.
    fn moves_enough(&self) -> bool {
        *self.moving.lock().unwrap_or_else(PoisonError::into_inner) <= 0.0
    }

    /// Asks what the whole is of and how it opens, and of each passage what it
    /// could be shown by that nobody filmed; all at once.
    fn planned(&self, asker: &mut Asker, open: &mut [Open]) -> Result<(), Failed> {
        self.doing(t("footage.doPlan"));
        let needed: Vec<gemini::Needed> = open.iter().map(|one| needed(&one.task)).collect();
        let parts: Vec<&[gemini::Needed]> = needed.chunks(PLANNED).collect();
        let keys = asker.gemini.clone();
        let stop = Arc::clone(&asker.stop);
        let (directed, plans) = std::thread::scope(|scope| {
            let directed = scope.spawn(|| gemini::directed(&keys, &needed, &stop));
            let plans = abreast(asker, parts, |asker, few| {
                let mut plans = gemini::planned(&asker.gemini, self.about, few, &asker.stop);
                halted(asker)?;
                // Without it there are neither papers nor good words: whoever
                // hung up is there again by now, and is asked for less.
                if matches!(
                    plans,
                    Err(gemini::Trouble::Busy
                        | gemini::Trouble::Offline(_)
                        | gemini::Trouble::Wrong)
                ) {
                    log::info!("footage: what is to be drawn is asked for once more, in halves");
                    plans = (few.chunks(few.len().div_ceil(2).max(1)))
                        .map(|few| gemini::planned(&asker.gemini, self.about, few, &asker.stop))
                        .collect::<Result<Vec<_>, _>>()
                        .map(|halves| halves.concat());
                    halted(asker)?;
                }
                match plans {
                    Ok(plans) => Ok(plans),
                    Err(why) => {
                        log::warn!("footage: nothing is to be drawn: {why:?}");
                        if self.passes(&why) {
                            Ok(vec![gemini::Plan::default(); few.len()])
                        } else {
                            Err(silent(asker, &why))
                        }
                    }
                }
            });
            let directed = directed.join().unwrap_or(Err(gemini::Trouble::Wrong));
            (directed, plans)
        });
        halted(asker)?;
        for (one, plan) in open.iter_mut().zip(plans?.into_iter().flatten()) {
            // Nobody answered: the papers are looked through all the same.
            let none = plan == gemini::Plan::default();
            one.plan = plan;
            if none && !one.task.common {
                paper_by_words(one);
            }
        }
        match directed {
            Ok(directed) => {
                let opening: String = self.about.chars().take(OPENING).collect();
                let _ = self.brief.set(format!(
                    "Cả bài nói về {} ({}). {}\nMở đầu bài: {opening}…",
                    directed.name,
                    directed.also.join(", "),
                    directed.looks
                ));
                let names = std::iter::once(directed.name.clone()).chain(directed.also.clone());
                let _ = self.main.set((names.collect(), directed.looks.clone()));
                steer(open, directed);
            }
            // Each is shown by its own words, then.
            Err(why) => log::warn!("footage: nobody directs: {why:?}"),
        }
        paper_to_open(open);
        for one in open.iter() {
            log::info!("footage: passage {}: {:?}", one.task.id, one.plan);
        }
        Ok(())
    }

    /// Whether another picture that does not move may stand at `id`: not a
    /// third in a row.
    fn room_to_draw(&self, id: i32) -> bool {
        let drawn = self.drawn.lock().unwrap_or_else(PoisonError::into_inner);
        self.room_beside(&drawn, id)
    }

    fn room_beside(&self, drawn: &HashSet<i32>, id: i32) -> bool {
        let photos = self.photos.lock().unwrap_or_else(PoisonError::into_inner);
        let is = |by: i32| drawn.contains(&(id + by)) || photos.contains(&(id + by));
        !(is(-1) && is(-2) || is(-1) && is(1) || is(1) && is(2))
    }

    /// Whether so many seconds of pages and words are still to be had.
    fn has_words(&self, seconds: f64) -> bool {
        *self.words.lock().unwrap_or_else(PoisonError::into_inner) >= seconds
    }

    /// Takes the place of `one` for a page of a paper, where there is room.
    fn take_room(&self, one: &Task) -> bool {
        let mut drawn = self.drawn.lock().unwrap_or_else(PoisonError::into_inner);
        let mut pages = self.pages.lock().unwrap_or_else(PoisonError::into_inner);
        let room = self.room_beside(&drawn, one.id) && *pages > 0;
        if room {
            drawn.insert(one.id);
            *pages -= 1;
        }
        room
    }

    fn drawn(&self, one: &Open, details: Details, why: String, after: Vec<Details>) {
        let mut drawn = self.drawn.lock().unwrap_or_else(PoisonError::into_inner);
        drawn.insert(one.task.id);
        drop(drawn);
        let chosen = |details: Details, why: String| Chosen {
            details: Arc::new(details),
            at: 0.0,
            until: 0.0,
            sure: true,
            why,
        };
        // A page that will not open again leaves the words it was to prove.
        let page = |still: &footage::Still| matches!(still.card, Some(Card::Page { .. }));
        let press = details.video.still.as_ref().is_some_and(page);
        let spares = (one.plan.card.clone().into_iter())
            .filter(|_| press)
            .map(|card| chosen(carded(card, None), t("footage.autoCard")))
            .collect();
        self.settle(
            &one.task,
            Settled::Found(
                chosen(details, why.clone()),
                (after.into_iter())
                    .map(|details| chosen(details, why.clone()))
                    .collect(),
                spares,
            ),
        );
    }

    /// Shows by pieces in the papers what is told as it opens: those that are
    /// best shown so, and where none of them came to one, the others.
    fn papered(
        &self,
        asker: &mut Asker,
        mut open: Vec<Open>,
        late: bool,
    ) -> Result<Vec<Open>, Failed> {
        let why_not = |one: &Open, why: &str| {
            log::info!("footage: passage {}: no paper: {why}", one.task.id);
        };
        if concat_host::drawn::browser().is_none() {
            return Ok(open);
        }
        let may = *self.pages.lock().unwrap_or_else(PoisonError::into_inner);
        for first in [true, false] {
            // Late those are left that nothing else showed: each may have
            // one, as long as there are any.
            let least = if late { 1 } else { may.max(1) };
            if late && first {
                continue;
            }
            if *self.pages.lock().unwrap_or_else(PoisonError::into_inner) < least {
                break;
            }
            if !first {
                for one in open
                    .iter_mut()
                    .filter(|one| one.task.front && !one.task.common)
                {
                    paper_by_words(one);
                }
            }
            let fits = |one: &Open| {
                let seconds = one.task.sought.seconds;
                let asked = one.task.front && !one.papered && !one.plan.paper.is_empty();
                if !asked || first && !one.plan.first {
                    return false;
                }
                if !(PAGES.0..=PAGED).contains(&seconds) {
                    why_not(one, &format!("{seconds:.1} s is no time for it"));
                    return false;
                }
                if !self.room_to_draw(one.task.id) {
                    why_not(one, "two are drawn beside it");
                    return false;
                }
                true
            };
            let (mut scenes, lacking): (Vec<Open>, Vec<Open>) = open.into_iter().partition(fits);
            open = lacking;
            if scenes.is_empty() {
                continue;
            }
            scenes.iter_mut().for_each(|one| one.papered = true);
            self.doing(tf("footage.doPapers", &[&scenes.len()]));
            let back = abreast(asker, parted(scenes, PAPERED), |asker, few| {
                self.papers(asker, few)
            })?;
            open.extend(back.into_iter().flatten());
            open.sort_by_key(|one| one.task.id);
        }
        Ok(open)
    }

    /// Pieces found, read and photographed for `few`; those none bears out
    /// are given back.
    fn papers(&self, asker: &mut Asker, few: Vec<Open>) -> Result<Vec<Open>, Failed> {
        let why_not = |one: &Open, why: &str| {
            log::info!("footage: passage {}: no paper: {why}", one.task.id);
        };
        let told = |one: &Open| match one.plan.introduces.first() {
            Some(name) => format!("(GIỚI THIỆU: {name}) {}", one.task.text),
            None => one.task.text.clone(),
        };
        let stop = Arc::clone(&asker.stop);
        let stop = &*stop;
        let mut lacking = Vec::new();
        {
            // The headlines first, for whoever reads them to say which may
            // have it; then those alone are opened.
            let mut heads: Vec<Vec<press::Head>> = Vec::new();
            for part in few.chunks(3) {
                let found: Vec<_> = std::thread::scope(|scope| {
                    let hands: Vec<_> = (part.iter())
                        .map(|one| scope.spawn(|| press::heads(&one.plan.paper, stop)))
                        .collect();
                    hands.into_iter().map(|hand| hand.join()).collect()
                });
                halted(asker)?;
                for (one, found) in part.iter().zip(found) {
                    heads.push(match found {
                        Ok(Ok(heads)) => heads,
                        Ok(Err(why)) => {
                            log::info!("footage: no papers for {:?}: {why:?}", one.plan.paper);
                            Vec::new()
                        }
                        Err(_) => Vec::new(),
                    });
                }
            }
            let titles: Vec<(String, String, Vec<String>)> = (few.iter().zip(&heads))
                .map(|(one, heads)| {
                    let titles = (heads.iter())
                        .map(|head| format!("{} {}", head.title, head.day))
                        .collect();
                    (told(one), one.plan.want.clone(), titles)
                })
                .collect();
            let likely = if heads.iter().all(Vec::is_empty) {
                vec![Vec::new(); few.len()]
            } else {
                match gemini::headed(&asker.gemini, self.brief(), &titles, stop) {
                    Ok(likely) => likely,
                    Err(why) => {
                        halted(asker)?;
                        log::warn!("footage: the headlines were not read: {why:?}");
                        // The nearest by their words, then.
                        (heads.iter())
                            .map(|heads| (0..heads.len().min(3)).collect())
                            .collect()
                    }
                }
            };
            let mut asked: Vec<gemini::Borne> = Vec::new();
            for ((one, heads), likely) in few.iter().zip(&heads).zip(&likely) {
                let likely: Vec<press::Head> = (likely.iter())
                    .filter_map(|at| heads.get(*at).cloned())
                    .collect();
                log::info!(
                    "footage: passage {}: {:?}: {} headlines, {} opened",
                    one.task.id,
                    one.plan.paper,
                    heads.len(),
                    likely.len()
                );
                asked.push(gemini::Borne {
                    text: told(one),
                    want: one.plan.want.clone(),
                    pieces: press::read_all(&likely, stop),
                });
                halted(asker)?;
            }
            let quotes = if asked.iter().all(|one| one.pieces.is_empty()) {
                vec![None; few.len()]
            } else {
                match gemini::quoted(&asker.gemini, self.brief(), &asked, stop) {
                    Ok(quotes) => quotes,
                    Err(why) => {
                        halted(asker)?;
                        log::warn!("footage: the papers were not read: {why:?}");
                        if !self.passes(&why) {
                            return Err(silent(asker, &why));
                        }
                        vec![None; few.len()]
                    }
                }
            };
            halted(asker)?;
            // A page takes a while to be photographed: a few at once, and they
            // are kept for being asked after below.
            let pages: Vec<(&str, &str)> = (quotes.iter().zip(&asked))
                .filter_map(|(quote, asked)| {
                    let (at, words) = quote.as_ref()?;
                    Some((asked.pieces.get(*at)?.link.as_str(), words.as_str()))
                })
                .collect();
            for part in pages.chunks(2) {
                std::thread::scope(|scope| {
                    for (link, words) in part {
                        let dirs = self.reader.dirs;
                        scope.spawn(move || {
                            concat_host::drawn::can_be_shown(dirs, link, words, stop)
                        });
                    }
                });
                halted(asker)?;
            }
            for ((one, asked), quote) in few.into_iter().zip(asked).zip(quotes) {
                let shown = (|| {
                    let Some((at, quote)) = quote else {
                        why_not(
                            &one,
                            if asked.pieces.is_empty() {
                                "none was found"
                            } else {
                                "none that was read bears it out"
                            },
                        );
                        return None;
                    };
                    let piece = asked.pieces.get(at)?;
                    let names = &one.plan.introduces;
                    if !names.is_empty() && !has_name(&quote, names) {
                        why_not(&one, "the words marked do not name it");
                        return None;
                    }
                    let card = Card::Page {
                        link: piece.link.clone(),
                        quote: quote.clone(),
                    }
                    .fitted(paged_for(one.task.sought.seconds));
                    let Some(card) = card else {
                        why_not(&one, "more words than there is time to read");
                        return None;
                    };
                    let mut paged = self.paged.lock().unwrap_or_else(PoisonError::into_inner);
                    let new = marked(&mut paged, &piece.link, &quote);
                    drop(paged);
                    if !new {
                        why_not(
                            &one,
                            "the same words are up already, or enough of the piece",
                        );
                        return None;
                    }
                    let dirs = self.reader.dirs;
                    if !concat_host::drawn::can_be_shown(dirs, &piece.link, &quote, stop) {
                        why_not(&one, "its page would not be photographed");
                        return None;
                    }
                    if !self.take_room(&one.task) {
                        why_not(&one, "two are drawn beside it, or there are pages enough");
                        return None;
                    }
                    Some((card, piece.clone(), quote))
                })();
                halted(asker)?;
                let Some((card, piece, quote)) = shown else {
                    lacking.push(one);
                    continue;
                };
                // One page is not up for all of a long one.
                let mut after = Vec::new();
                if paged_for(one.task.sought.seconds) < one.task.sought.seconds {
                    match self.beside_a_page(asker, &one)? {
                        Some(photo) => after.push(Details::kept(photo)),
                        None => {
                            why_not(&one, "it is long, and there is no photograph to go with it");
                            *self.pages.lock().unwrap_or_else(PoisonError::into_inner) += 1;
                            (self.drawn.lock())
                                .unwrap_or_else(PoisonError::into_inner)
                                .remove(&one.task.id);
                            lacking.push(one);
                            continue;
                        }
                    }
                }
                log::info!(
                    "footage: passage {}: a paper, {} {:?}: {quote:?}",
                    one.task.id,
                    piece.link,
                    piece.title
                );
                let why = tf("footage.autoPaper", &[&piece.paper, &quote]);
                let title = format!("{} · {}", piece.paper, piece.title);
                self.drawn(
                    &one,
                    drawn_here(card, title, &piece.paper, &piece.link),
                    why,
                    after,
                );
            }
        }
        lacking.sort_by_key(|one| one.task.id);
        Ok(lacking)
    }

    /// A photograph for the part of a long passage that its page is not up
    /// for: of what it tells, or else of what the whole is of.
    fn beside_a_page(&self, asker: &mut Asker, one: &Open) -> Result<Option<Video>, Failed> {
        let own = self.under(asker, &[one])?.into_iter().flatten().next();
        if own.is_some() {
            return Ok(own);
        }
        let mut whole = one.clone();
        if !self.as_the_whole(&mut whole) {
            return Ok(None);
        }
        Ok(self.under(asker, &[&whole])?.into_iter().flatten().next())
    }

    /// Takes the words from those of `open` that say something else than what
    /// is told: what is said itself is written, then.
    fn trued(&self, asker: &mut Asker, open: &mut [Open]) -> Result<(), Failed> {
        let mut asked: Vec<&mut Open> = (open.iter_mut())
            .filter(|one| !one.trued && one.plan.card.is_some())
            .collect();
        if asked.is_empty() {
            return Ok(());
        }
        let cards: Vec<(String, String)> = (asked.iter())
            .filter_map(|one| Some((one.task.text.clone(), one.plan.card.as_ref()?.told())))
            .collect();
        let said = gemini::true_to(&asker.gemini, self.brief(), &cards, &asker.stop);
        halted(asker)?;
        let said = said.unwrap_or_else(|why| {
            log::warn!("footage: the words were not held against what is said: {why:?}");
            vec![false; cards.len()]
        });
        for ((one, (_, card)), right) in asked.iter_mut().zip(cards).zip(said) {
            one.trued = true;
            if !right {
                log::info!("footage: passage {}: not written: {card:?}", one.task.id);
                one.plan.card = None;
            }
        }
        Ok(())
    }

    /// Shows passages by a few large words over a photograph of what they are
    /// of, or on what is dark where there is none.
    fn carded(
        &self,
        asker: &mut Asker,
        open: Vec<Open>,
        which: Cards,
    ) -> Result<Vec<Open>, Failed> {
        let mut lacking = Vec::new();
        // With what is said itself, and whether there is no room for words
        // beside it, or none any more: a photograph alone, then.
        let mut cards: Vec<(Open, Card, Option<Card>, bool)> = Vec::new();
        let last = which == Cards::Last;
        let mut open = open;
        self.trued(asker, &mut open)?;
        // Those best shown so have the room first.
        open.sort_by_key(|one| (!last && !one.plan.strong, one.task.id));
        // One after another: each is to know of those before it.
        for one in open {
            let seconds = one.task.sought.seconds;
            let room = self.room_to_draw(one.task.id) && self.has_words(of_words(seconds));
            // None as it opens: nobody believes news that is only written.
            let may = last || !one.task.front && !one.task.opens && room;
            let own = one.plan.card.clone().filter(|_| may);
            // Sooner than nothing at all, what is said itself.
            let spoken =
                || Card::lined(one.plan.say.clone()).or_else(|| Card::spoken(&one.task.text));
            let mut written = self.written.lock().unwrap_or_else(PoisonError::into_inner);
            let mut new = |card: &Card| written.insert(card.told().to_lowercase());
            let card = (own.filter(&mut new))
                .or_else(|| spoken().filter(|_| last).filter(&mut new))
                // The same words again sooner than a hole.
                .or_else(|| spoken().filter(|_| last));
            drop(written);
            match card {
                Some(card) => {
                    if one.task.front {
                        log::warn!(
                            "footage: passage {}: words as it opens: there was nothing else at all",
                            one.task.id
                        );
                    }
                    // Known at once, for there to be room beside it or not.
                    let mut drawn = self.drawn.lock().unwrap_or_else(PoisonError::into_inner);
                    drawn.insert(one.task.id);
                    drop(drawn);
                    *self.words() -= of_words(seconds);
                    let said = spoken();
                    cards.push((one, card, said, !room));
                }
                None => lacking.push(one),
            }
        }
        let back = abreast(asker, parted(cards, PICTURED), |asker, few| {
            let scenes: Vec<&Open> = few.iter().map(|(one, ..)| one).collect();
            let mut photos = self.under(asker, &scenes)?;
            // Of what the whole is of, sooner than none.
            let bare: Vec<usize> = (0..few.len())
                .filter(|nth| photos[*nth].is_empty())
                .collect();
            let whole: Vec<(usize, Open)> = (bare.into_iter())
                .filter_map(|nth| {
                    let mut one = few[nth].0.clone();
                    self.as_the_whole(&mut one).then_some((nth, one))
                })
                .collect();
            if !whole.is_empty() {
                let found =
                    self.under(asker, &whole.iter().map(|(_, one)| one).collect::<Vec<_>>())?;
                for ((nth, _), found) in whole.iter().zip(found) {
                    photos[*nth] = found;
                }
            }
            let mut back = Vec::new();
            for ((one, card, said, crowded), photos) in few.into_iter().zip(photos) {
                let photo = photos.first().cloned();
                let seconds = one.task.sought.seconds;
                // Without a photograph all of its parts are words.
                let more = seconds - of_words(seconds);
                match photo {
                    Some(photo) if crowded => {
                        log::info!(
                            "footage: passage {}: a photograph alone, {:?}",
                            one.task.id,
                            photo.title
                        );
                        *self.words() += of_words(seconds);
                        self.drawn(
                            &one,
                            Details::kept(photo),
                            t("footage.autoPhoto"),
                            Vec::new(),
                        );
                        continue;
                    }
                    None if !last && more > 0.1 && !self.has_words(more) => {
                        *self.words() += of_words(seconds);
                        let mut drawn = self.drawn.lock().unwrap_or_else(PoisonError::into_inner);
                        drawn.remove(&one.task.id);
                        drop(drawn);
                        back.push(one);
                        continue;
                    }
                    None => *self.words() -= more,
                    Some(_) => {}
                }
                log::info!(
                    "footage: passage {}: drawn here, {card:?}, over {:?}, in {} parts",
                    one.task.id,
                    photo.as_ref().map(|photo| &photo.title),
                    parts(seconds)
                );
                // Nor on nothing at all where a photograph was right near it:
                // words are read, and what they stand on is seen for a moment.
                let near = photo
                    .is_none()
                    .then(|| self.photo_near(one.task.id))
                    .flatten();
                let mut laid = match near {
                    Some(near) => {
                        let words = said.unwrap_or_else(|| card.clone()).split(parts(seconds));
                        let mut cards = words;
                        if parts(seconds) == 1 {
                            cards = vec![card];
                        }
                        (cards.into_iter())
                            .map(|card| carded(card, Some(&near)))
                            .collect::<Vec<_>>()
                    }
                    None => laid_out(card, said, &photos, seconds),
                }
                .into_iter();
                if let Some(first) = laid.next() {
                    self.drawn(&one, first, t("footage.autoCard"), laid.collect());
                }
            }
            Ok(back)
        })?;
        lacking.extend(back.into_iter().flatten());
        lacking.sort_by_key(|one| one.task.id);
        Ok(lacking)
    }

    fn words(&self) -> MutexGuard<'_, f64> {
        self.words.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The photograph that is up nearest to passage `id`: it was seen to be
    /// right for what is told there.
    fn photo_near(&self, id: i32) -> Option<Video> {
        let placed = self.placed.lock().unwrap_or_else(PoisonError::into_inner);
        let plain = |one: &&Chosen| {
            let still = one.details.video.still.as_ref();
            still.is_some_and(|still| still.card.is_none())
        };
        (placed.iter())
            .filter_map(|(at, (_, settled))| {
                let Settled::Found(first, more, _) = settled else {
                    return None;
                };
                let photo = std::iter::once(first).chain(more).find(plain)?;
                Some(((at - id).abs(), photo.details.video.clone()))
            })
            .min_by_key(|(far, _)| *far)
            .map(|(_, photo)| photo)
    }

    /// A few photographs for each of `few` to stand under words, of what they
    /// are of; none where none is right. That Gemini does not answer is no trouble
    /// here.
    fn under(&self, asker: &mut Asker, few: &[&Open]) -> Result<Vec<Vec<Video>>, Failed> {
        let mut found: Vec<Vec<Video>> = vec![Vec::new(); few.len()];
        // They take nothing of what photographs by themselves may have, and
        // are there whatever is left of it. That is told and not put in its
        // place for a while: several are at this together.
        let (shown, sources) = self.sheets(asker, few, false, true, true)?;
        if shown.is_empty() {
            return Ok(found);
        }
        self.doing(tf("footage.doLook", &[&few.len(), &shown.len()]));
        let scenes: Vec<gemini::Needed> = few.iter().map(|one| needed(&one.task)).collect();
        let fits = gemini::seen(&asker.gemini, self.brief(), &scenes, &shown, &asker.stop);
        halted(asker)?;
        let fits = match fits {
            Ok(fits) => fits,
            Err(why) => {
                log::warn!("footage: no photographs for the words: {why:?}");
                return Ok(found);
            }
        };
        let mut held = Vec::new();
        for (nth, (one, fits)) in few.iter().zip(fits).enumerate() {
            let mut offered: Vec<Offered> = (fits.iter())
                .filter(|fit| fit.fit >= FITS + 15)
                .filter_map(|fit| weigh(one, fit, sources.get(fit.sheet)?, None))
                .collect();
            offered.sort_by_key(|one| -one.worth);
            // One for a card, two for a row of them.
            let most = parts(one.task.sought.seconds).min(UNDER);
            let photos = offered.into_iter().filter_map(|one| match one.shot {
                Shot::Tube(chosen) => {
                    let video = &chosen.details.video;
                    let url = video.still.as_ref()?.url.clone();
                    let mut written = self.written.lock().unwrap_or_else(PoisonError::into_inner);
                    written.insert(url.clone()).then(|| (url, video.clone()))
                }
                Shot::Film(..) => None,
            });
            for (url, video) in photos.take(most).collect::<Vec<_>>() {
                if let Ok(frame) = concat_host::stock::picture(self.reader.dirs, &url, 960)
                    && let Some(sheet) = look::strip(&[(0.0, frame)])
                {
                    let scene = gemini::Needed {
                        from: video.title.clone(),
                        ..needed(&one.task)
                    };
                    held.push((nth, video, (scene, sheet)));
                }
            }
        }
        halted(asker)?;
        if held.is_empty() {
            return Ok(found);
        }
        // Seen large before it stands under words: of another country, or
        // with writing of its own, it is worse than paper.
        let scenes: Vec<_> = held.iter().map(|(_, _, scene)| scene.clone()).collect();
        let said = gemini::checked(&asker.gemini, self.brief(), &scenes, &asker.stop);
        halted(asker)?;
        match said {
            Ok(said) => {
                for ((nth, video, _), said) in held.into_iter().zip(said) {
                    let right = said.as_ref().is_some_and(|said| {
                        said.ok && said.band.is_none() && said.reads.chars().count() < 12
                    });
                    if right {
                        found[nth].push(video);
                    } else {
                        log::info!(
                            "footage: passage {}: not under words: {:?}",
                            few[nth].task.id,
                            said.map(|said| said.seen)
                        );
                    }
                }
            }
            Err(why) => log::warn!("footage: the photographs were not looked at: {why:?}"),
        }
        Ok(found)
    }

    /// Something else to look for, a step further away.
    fn reword(&self, asker: &mut Asker, open: &mut [Open], near: Near) -> Result<(), Failed> {
        // Those with another way thought of from the first take that.
        let mut open: Vec<&mut Open> = (open.iter_mut())
            .filter_map(|one| match one.ideas.pop_front() {
                Some(idea) => {
                    take_idea(&mut one.task, idea);
                    None
                }
                None => {
                    // Nothing shows what the whole had it show: its own again.
                    one.come_back();
                    Some(one)
                }
            })
            .collect();
        for few in open.chunks_mut(20) {
            let lacking: Vec<gemini::Lacking> = (few.iter())
                .map(|one| gemini::Lacking {
                    text: one.task.text.clone(),
                    see: one.task.see.clone(),
                    tried: one.tried.join(" / "),
                    titles: one.titles.iter().take(6).cloned().collect(),
                    must: one.must.told(),
                })
                .collect();
            let words = gemini::reworded(&asker.gemini, self.brief(), &lacking, near, &asker.stop);
            let words = match words {
                Ok(words) => words,
                Err(why) => {
                    log::warn!("footage: no other words: {why:?}");
                    if self.passes(&why) {
                        continue;
                    }
                    return Err(silent(asker, &why));
                }
            };
            for (one, words) in few.iter_mut().zip(words) {
                one.near = near;
                one.task.common |= near == Near::Kind && one.task.sort == Sort::Thing;
                if words.vi.is_empty() && words.en.is_empty() {
                    continue;
                }
                one.task.sought.vi = words.vi;
                if !words.en.is_empty() {
                    one.task.sought.en = words.en;
                }
                if !words.see.is_empty() {
                    one.task.see = words.see;
                }
                one.task.who = words.who;
                one.must.hold(&mut one.task);
                if !words.signs.is_empty() {
                    one.task.signs = words.signs;
                }
            }
        }
        halted(asker)
    }

    /// Every topic once through: those nothing showed.
    fn all(&self, asker: &mut Asker, topics: Vec<Topic>) -> Result<Vec<Open>, Failed> {
        // And whether it was put off before: once is enough.
        let waiting: VecDeque<_> = lots(topics).into_iter().map(|lot| (lot, false)).collect();
        let waiting = Mutex::new(waiting);
        let at_work = AtomicUsize::new(0);
        let lacking = Mutex::new(Vec::new());
        let ends: Vec<(Result<(), Failed>, Vec<String>)> = std::thread::scope(|scope| {
            let hands: Vec<_> = (0..lanes(asker))
                .map(|_| {
                    let mut asker = asker.clone();
                    let (waiting, lacking, at_work) = (&waiting, &lacking, &at_work);
                    scope.spawn(move || {
                        let left = || waiting.lock().unwrap_or_else(PoisonError::into_inner);
                        loop {
                            // What time there is goes to what is left to do
                            // with what was found; not in the first round.
                            let first = |lot: &Vec<Topic>| {
                                (lot.iter().flat_map(|topic| &topic.scenes))
                                    .any(|one| one.near == Near::Same)
                            };
                            // Of the second round there is as much as there
                            // are tokens for, those at work counted; the
                            // third was given what it may have.
                            let akin = (left().front()).is_some_and(|(lot, _)| {
                                (lot.iter().flat_map(|topic| &topic.scenes))
                                    .any(|one| one.near == Near::Akin)
                            });
                            let dear = akin && self.dear_with(at_work.load(Ordering::Relaxed));
                            if (dear || self.late(LAST_LOT))
                                && !left().front().is_some_and(|(lot, _)| first(lot))
                            {
                                let over: Vec<Open> = (left().drain(..))
                                    .flat_map(|(lot, _)| lot)
                                    .flat_map(|topic| topic.scenes)
                                    .collect();
                                if !over.is_empty() {
                                    log::info!("footage: {} passages wait no longer", over.len());
                                }
                                (lacking.lock())
                                    .unwrap_or_else(PoisonError::into_inner)
                                    .extend(over);
                            }
                            let next = left().pop_front();
                            let Some((lot, again)) = next else {
                                return (Ok(()), asker.lost);
                            };
                            let count = lot.iter().map(|topic| topic.scenes.len()).sum();
                            at_work.fetch_add(count, Ordering::Relaxed);
                            let found = self.lot(&mut asker, lot, again);
                            at_work.fetch_sub(count, Ordering::Relaxed);
                            match found {
                                Ok((back, later)) => {
                                    if !later.is_empty() {
                                        left().push_back((later, true));
                                    }
                                    (lacking.lock())
                                        .unwrap_or_else(PoisonError::into_inner)
                                        .extend(back);
                                }
                                Err(why) => {
                                    // Nor is the other to begin another.
                                    left().clear();
                                    return (Err(why), asker.lost);
                                }
                            }
                        }
                    })
                })
                .collect();
            (hands.into_iter())
                .map(|hand| hand.join().unwrap_or((Err(None), Vec::new())))
                .collect()
        });
        for (end, lost) in ends {
            asker.lose(lost);
            end?;
        }
        let mut lacking = (lacking.into_inner()).unwrap_or_else(PoisonError::into_inner);
        lacking.sort_by_key(|one| one.task.id);
        Ok(lacking)
    }

    /// One lot: searched, sifted by name, read, looked at, dealt out, cut
    /// and looked at again. Those left with nothing are given back, and the
    /// topics it did not come to in time, but where it is their second time.
    /// Photographs are looked for from the first: that is not YouTube, and
    /// takes as long.
    fn lot(
        &self,
        asker: &mut Asker,
        lot: Vec<Topic>,
        again: bool,
    ) -> Result<(Vec<Open>, Vec<Topic>), Failed> {
        /// Those at it in the background told to end, however this does.
        struct Over<'a>(&'a AtomicBool);
        impl Drop for Over<'_> {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Relaxed);
            }
        }
        // Nobody waits for the world's papers where there is enough else.
        asker.papers = Papers::IfFew;
        let mut scenes: Vec<&Open> = lot.iter().flat_map(|topic| &topic.scenes).collect();
        scenes.sort_by_key(|one| one.task.id);
        let words = pictured_by(&scenes);
        let over = AtomicBool::new(*self.left() < 3.0);
        std::thread::scope(|scope| {
            let _over = Over(&over);
            let own = asker.clone();
            let (words, over) = (&words, &over);
            scope.spawn(move || self.ahead(own, words, over));
            self.looked_through(asker, lot, again, over)
        })
    }

    /// The photographs `words` ask for, brought here before anybody needs
    /// them: the quick ones for all, and then the world's papers', who are
    /// asked one thing at a time. Ends early once it is `over`.
    fn ahead(&self, asker: Asker, words: &[(String, String, String)], over: &AtomicBool) {
        let begun = Instant::now();
        self.gather(&asker, words, Papers::Had, over);
        let mut asked = 0;
        for (english, ..) in words {
            if over.load(Ordering::Relaxed) || asker.stop.load(Ordering::Relaxed) {
                break;
            }
            let _ = asker.world(english, true);
            asked += 1;
        }
        log::info!(
            "footage: photographs for {} words ahead of time, {asked} of the world's papers, in {:.0} s",
            words.len(),
            begun.elapsed().as_secs_f64()
        );
    }

    /// Asks for what `words` stand for, some at once, and has the small
    /// pictures on the disk: what is asked again is there.
    fn gather(
        &self,
        asker: &Asker,
        words: &[(String, String, String)],
        papers: Papers,
        over: &AtomicBool,
    ) {
        /// How many words at a time: each is a question to five.
        const HANDS: usize = 2;
        let next = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..HANDS.min(words.len()) {
                let mut own = asker.clone();
                own.papers = papers;
                let next = &next;
                scope.spawn(move || {
                    while !over.load(Ordering::Relaxed) && !own.stop.load(Ordering::Relaxed) {
                        let nth = next.fetch_add(1, Ordering::Relaxed);
                        let Some((english, vi, nation)) = words.get(nth) else {
                            return;
                        };
                        let found = own.photographs(english, vi, nation);
                        let dirs = self.reader.dirs;
                        std::thread::scope(|scope| {
                            for item in found.iter().take(PHOTOS) {
                                scope.spawn(move || {
                                    let _ = concat_host::stock::picture(dirs, &item.thumb, 480);
                                });
                            }
                        });
                    }
                });
            }
        });
    }

    fn looked_through(
        &self,
        asker: &mut Asker,
        mut lot: Vec<Topic>,
        again: bool,
        over: &AtomicBool,
    ) -> Result<(Vec<Open>, Vec<Topic>), Failed> {
        let begun = Instant::now();
        let mut later = Vec::new();
        // The channels are asked in one way alone: two go together.
        let wide = 2;
        let mut at = 0;
        while at < lot.len() {
            if !again && at > 0 && begun.elapsed().as_secs() >= LATE {
                later = lot.split_off(at);
                log::info!(
                    "footage: {} topics wait until the others were through",
                    later.len()
                );
                break;
            }
            let end = (at + wide).min(lot.len());
            let few = &mut lot[at..end];
            at = end;
            let first = few[0].vi.split(',').next().unwrap_or_default().trim();
            let first = if first.is_empty() { &few[0].en } else { first };
            self.doing(tf("footage.doSearch", &[&first]));
            let ends: Vec<_> = std::thread::scope(|scope| {
                let hands: Vec<_> = (few.iter_mut())
                    .map(|topic| {
                        let mut own = asker.clone();
                        scope.spawn(move || (self.search(&mut own, topic), own.lost))
                    })
                    .collect();
                hands.into_iter().map(|hand| hand.join()).collect()
            });
            for end in ends {
                let (end, lost) = end.unwrap_or((Err(None), Vec::new()));
                asker.lose(lost);
                end?;
            }
        }
        let searched = begun.elapsed();
        self.sift(asker, &mut lot)?;
        let sifted = begun.elapsed();
        let hoped: Vec<Hoped> = lot.iter().flat_map(Topic::hoped).collect();
        self.doing(tf("footage.doRead", &[&hoped.len()]));
        self.reader.ahead(hoped.iter().cloned());

        let seen = self.videos(asker, &hoped)?;
        // Those likeliest to do are watched; the others wait.
        let mut first: HashSet<String> = HashSet::new();
        for topic in &lot {
            first.extend(topic.likely(&seen));
        }
        let (seen, rest): (Vec<_>, Vec<_>) =
            (seen.into_iter()).partition(|one| first.contains(&one.details.video.id));
        let mut scenes: Vec<Open> = lot.into_iter().flat_map(|one| one.scenes).collect();
        scenes.sort_by_key(|one| one.task.id);
        let read = begun.elapsed();
        // What is not here by now is asked for by those who need it.
        over.store(true, Ordering::Relaxed);
        let count = scenes.len();
        let back = self.choose(asker, scenes, seen, rest, true)?;
        log::info!(
            "footage: a lot of {count}: {:.0} s for searches, {:.0} for names, {:.0} for pages, {:.0} to choose and cut",
            searched.as_secs_f64(),
            (sifted - searched).as_secs_f64(),
            (read - sifted).as_secs_f64(),
            (begun.elapsed() - read).as_secs_f64()
        );
        Ok((back, later))
    }

    /// Chooses for `scenes` among what is in `seen`, which is watched, and
    /// `later`, which is looked at where that does not do; and with `wide`
    /// among the libraries' and the papers' too. Those left with nothing are
    /// given back.
    fn choose(
        &self,
        asker: &mut Asker,
        mut scenes: Vec<Open>,
        seen: Vec<Arc<Seen>>,
        later: Vec<Arc<Seen>>,
        wide: bool,
    ) -> Result<Vec<Open>, Failed> {
        let mut offered: Vec<Vec<Offered>> = vec![Vec::new(); scenes.len()];
        let unwatched = self.watch(asker, &scenes, seen, &mut offered)?;
        // More is looked for only for what is not well shown yet.
        let poor: Vec<usize> = (0..scenes.len())
            .filter(|nth| {
                let each = scenes[*nth].task.each();
                self.moves_enough()
                    || !(offered[*nth].iter()).any(|one| one.worth_for(each) >= PLENTY)
            })
            .collect();
        let (photos, stills) = if poor.is_empty() || !wide {
            (Vec::new(), Vec::new())
        } else {
            let poor: Vec<&Open> = poor.iter().map(|nth| &scenes[*nth]).collect();
            self.sheets(asker, &poor, false, true, false)?
        };
        // The videos that were read before the photographs, who keep a few
        // places: they were put first, and pushed out what was read.
        let room = SHEETS - photos.len().min(FOR_PHOTOS);
        let mut shown: Vec<gemini::Shown> = Vec::new();
        let mut sources: Vec<Source> = Vec::new();
        if !poor.is_empty() {
            for seen in unwatched.into_iter().chain(later) {
                if shown.len() >= room {
                    break;
                }
                if let Some(one) = as_shown(&seen) {
                    shown.push(one);
                    sources.push(Source::Tube(seen));
                }
            }
        }
        let room = SHEETS - shown.len();
        shown.extend(photos.into_iter().take(room));
        sources.extend(stills.into_iter().take(room));
        if !shown.is_empty() {
            self.doing(tf("footage.doLook", &[&poor.len(), &shown.len()]));
        }
        for few in poor.chunks(SCENES) {
            if shown.is_empty() {
                break;
            }
            let needed: Vec<gemini::Needed> =
                (few.iter()).map(|nth| needed(&scenes[*nth].task)).collect();
            let found = gemini::seen(&asker.gemini, self.brief(), &needed, &shown, &asker.stop);
            halted(asker)?;
            let found = match found {
                Ok(found) => {
                    self.busy.store(0, Ordering::Relaxed);
                    found
                }
                Err(why) => {
                    log::warn!("footage: the pictures were not looked at: {why:?}");
                    if self.passes(&why) {
                        break;
                    }
                    return Err(silent(asker, &why));
                }
            };
            for (nth, fits) in few.iter().zip(found) {
                let one = &scenes[*nth];
                let kept: Vec<Offered> = (fits.iter())
                    .filter_map(|fit| weigh(one, fit, sources.get(fit.sheet)?, None))
                    .collect();
                log::info!(
                    "footage: passage {}: {} pictures named, {} let through",
                    one.task.id,
                    fits.len(),
                    kept.len()
                );
                offered[*nth].extend(kept);
            }
        }
        for (one, offered) in scenes.iter_mut().zip(&offered) {
            one.task.shots = pieces(&one.task, offered);
        }
        let dealt = self.deal(&scenes, &offered);
        self.cut(asker, scenes, offered, dealt)
    }

    fn deal(&self, scenes: &[Open], offered: &[Vec<Offered>]) -> Vec<Vec<usize>> {
        let most = self.most();
        // Something that moves, where two that do not are beside it.
        let mut offered = offered.to_vec();
        for (one, offered) in scenes.iter().zip(&mut offered) {
            if one.near != Near::Kind && self.moves_enough() {
                for film in offered.iter_mut().filter(|one| !one.still()) {
                    film.worth -= MOVED;
                }
            }
            if one.task.opens && one.near != Near::Kind && one.task.stands.is_none() {
                for still in offered.iter_mut().filter(|one| one.still()) {
                    still.worth -= 100;
                    if let Shot::Tube(chosen) = &mut still.shot {
                        chosen.until = chosen.at + 0.01;
                    }
                }
            }
            if !self.room_to_draw(one.task.id) {
                for still in offered.iter_mut().filter(|one| one.still()) {
                    still.worth -= THIRD;
                }
            }
            // Turned down for this passage before; another may have it.
            let mut refused = (self.refused.lock())
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            let mut spent = HashSet::new();
            let mine = one.task.id;
            let was_double = |id: &str, at: f64| self.was_double(mine, (id, at));
            if !self.again() {
                let doubles = self.doubles.lock().unwrap_or_else(PoisonError::into_inner);
                spent = all_alike(&doubles);
                refused.extend(doubles.iter().cloned());
            }
            let wrong = self.wrong.lock().unwrap_or_else(PoisonError::into_inner);
            let faults = self.faults.lock().unwrap_or_else(PoisonError::into_inner);
            for one_of in offered.iter_mut() {
                let still = one_of.still();
                let (id, at) = one_of.place();
                let times = (refused.iter())
                    .filter(|(task, of, _)| *task == one.task.id && of == id)
                    .count();
                let was = faults.bars(id, one.task.sort)
                    || !still && is_wrong(&wrong, one.task.id, (id, at))
                    || spent.contains(&(id.to_owned(), still))
                    || !self.again() && was_double(id, at)
                    || self.known_double(one, (id, at)).is_some()
                    || (refused.iter()).any(|(task, of, from)| {
                        *task == one.task.id && of == id && (*from == at || *from == WHOLE)
                    });
                if was && let Shot::Tube(chosen) = &mut one_of.shot {
                    chosen.until = chosen.at + 0.01;
                }
                // Others before another moment of the same.
                one_of.worth -= AFRESH * times as i32;
            }
        }
        dealt(
            scenes,
            &offered,
            &mut lock(self.used),
            &mut self.left(),
            most,
        )
    }

    fn most(&self) -> usize {
        self.most.load(Ordering::Relaxed)
    }

    /// Nothing of `video` is to be had for passage `id` any more.
    fn refuse_all(&self, id: i32, video: &str) {
        (self.refused.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .push((id, video.to_owned(), WHOLE));
    }

    /// Gives back the place of a cut that passage `id_of` will not have:
    /// counted as used it would shut out a video nothing was shown of.
    fn refuse(&self, id_of: i32, chosen: &Chosen) {
        if chosen.still() {
            // Wrong here it may be right elsewhere.
            let id = &chosen.details.video.id;
            (self.refused.lock())
                .unwrap_or_else(PoisonError::into_inner)
                .push((id_of, id.clone(), WHOLE));
            released(&mut lock(self.used), id, chosen.at);
            return;
        }
        let video = &chosen.details.video.id;
        let mut refused = self.refused.lock().unwrap_or_else(PoisonError::into_inner);
        refused.push((id_of, video.clone(), chosen.at));
        let often = refused.iter().filter(|(_, of, _)| of == video).count();
        drop(refused);
        if often <= REFUSED {
            released(&mut lock(self.used), video, chosen.at);
        }
    }

    /// The very thing with words over it, sooner than words alone: said to be
    /// looked at.
    fn nearly(&self, open: Vec<Open>) -> Vec<Open> {
        let mut lacking = Vec::new();
        for one in open {
            let (chosen, path) = self.nearly.take(one.task.id).unzip();
            let seconds = one.task.sought.seconds;
            // Nor is it to be what is up already.
            let look = (path.as_ref().and_then(Option::as_ref))
                .zip(eye::open(self.reader.dirs))
                .map(|(path, eye)| {
                    let pictures = frames(path, true);
                    eye.look(&pictures.iter().map(|(_, frame)| frame).collect::<Vec<_>>())
                });
            let new = chosen.as_ref().zip(look).is_none_or(|(chosen, look)| {
                let place = (chosen.details.video.id.as_str(), chosen.at);
                self.show(&one, place, look).is_ok()
            });
            let mut used = lock(self.used);
            let chosen = chosen.filter(|_| new).filter(|chosen| {
                let id = chosen.details.video.id.as_str();
                (chosen.until <= 0.0 || chosen.until - chosen.at >= seconds - 0.7)
                    && free(&used, (id, chosen.at), seconds)
                    && !often(&used, id, self.most())
            });
            let Some(mut chosen) = chosen else {
                if let Some(path) = path.flatten() {
                    super::forget_cut(&path);
                }
                lacking.push(one);
                continue;
            };
            (used.entry(chosen.details.video.id.clone()).or_default())
                .push((chosen.at, chosen.at + seconds));
            drop(used);
            log::info!(
                "footage: passage {}: {} at {:.1} s, not certain, nearly",
                one.task.id,
                chosen.details.video.id,
                chosen.at
            );
            chosen.sure = false;
            if chosen.why != t("footage.fitArchive") {
                chosen.why = t("footage.fitNearly");
            }
            self.settle(&one.task, Settled::Found(chosen, Vec::new(), Vec::new()));
        }
        lacking
    }

    fn left(&self) -> MutexGuard<'_, f64> {
        self.stills.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Has the videos in `seen` watched for `scenes`, a few at a time, and
    /// adds what is good to what each is `offered`. Those that were not,
    /// being long or turned away, are given back.
    fn watch(
        &self,
        asker: &Asker,
        scenes: &[Open],
        seen: Vec<Arc<Seen>>,
        offered: &mut [Vec<Offered>],
    ) -> Result<Vec<Arc<Seen>>, Failed> {
        let (short, mut unwatched): (Vec<_>, Vec<_>) = (seen.into_iter())
            .partition(|one| one.details.video.duration <= WATCHED && !self.blind());
        let short = self.recall(asker, scenes, short, offered)?;
        if short.is_empty() || served(scenes, offered) {
            unwatched.extend(short);
            return Ok(unwatched);
        }
        let mut lots: Vec<Vec<Arc<Seen>>> = Vec::new();
        for one in short {
            let length = |lot: &[Arc<Seen>]| -> f64 {
                lot.iter().map(|one| one.details.video.duration).sum()
            };
            let long = one.details.video.duration;
            match lots.last_mut() {
                Some(lot) if lot.len() < FILMS && length(lot) + long <= WATCHED => lot.push(one),
                _ => lots.push(vec![one]),
            }
        }
        let films: usize = lots.iter().map(Vec::len).sum();
        self.doing(tf("footage.doWatch", &[&films, &scenes.len()]));
        let needed: Vec<gemini::Needed> = scenes.iter().map(|one| needed(&one.task)).collect();
        for few in lots.chunks(2) {
            // No more than is needed: it is what there is least of.
            if served(scenes, offered) {
                unwatched.extend(few.iter().flatten().cloned());
                continue;
            }
            let answers: Vec<_> = std::thread::scope(|scope| {
                let asked: Vec<_> = (few.iter())
                    .map(|lot| {
                        let films: Vec<gemini::Film> = (lot.iter())
                            .map(|one| gemini::Film {
                                id: one.details.video.id.clone(),
                                name: called(&one.details),
                            })
                            .collect();
                        let needed = &needed;
                        scope.spawn(move || {
                            let begun = Instant::now();
                            let (keys, stop) = (&asker.gemini, &asker.stop);
                            let found = gemini::watched(keys, self.brief(), needed, &films, stop);
                            log::info!(
                                "footage: {} videos watched in {:.0} s, {}",
                                films.len(),
                                begun.elapsed().as_secs_f64(),
                                if found.is_ok() {
                                    "told of"
                                } else {
                                    "not told of"
                                }
                            );
                            found
                        })
                    })
                    .collect();
                (asked.into_iter())
                    .map(|one| one.join().unwrap_or(Err(gemini::Trouble::Wrong)))
                    .collect()
            });
            halted(asker)?;
            for (lot, answer) in few.iter().zip(answers) {
                match answer {
                    Ok(found) => {
                        self.turned.store(0, Ordering::Relaxed);
                        self.busy.store(0, Ordering::Relaxed);
                        for (nth, one) in lot.iter().enumerate() {
                            let all = found.iter().flatten().filter(|one| one.film == nth);
                            remember(self.reader.dirs, &one.details.video.id, all);
                        }
                        for ((one, stretches), offered) in
                            scenes.iter().zip(found).zip(&mut *offered)
                        {
                            let named = stretches.len();
                            let kept: Vec<Offered> = (stretches.iter())
                                .flat_map(|stretch| {
                                    (lot.get(stretch.film))
                                        .map(|seen| windows(one, stretch, seen, asker.slowly))
                                        .unwrap_or_default()
                                })
                                .collect();
                            if named > 0 {
                                log::info!(
                                    "footage: passage {}: {named} stretches named, {} pieces let through",
                                    one.task.id,
                                    kept.len()
                                );
                            }
                            offered.extend(kept);
                        }
                    }
                    Err(why) => {
                        log::warn!("footage: videos were not watched: {why:?}");
                        // Turned away for one of them, or for today.
                        let turned = self.turned.fetch_add(1, Ordering::Relaxed) + 1;
                        if !self.passes(&why) || turned >= 4 {
                            self.blind.store(true, Ordering::Relaxed);
                        }
                        unwatched.extend(lot.iter().cloned());
                    }
                }
            }
        }
        Ok(unwatched)
    }

    /// Takes what is known of the videos in `seen` from another time they
    /// were watched. Those that gave nothing so are given back, to be
    /// watched.
    fn recall(
        &self,
        asker: &Asker,
        scenes: &[Open],
        seen: Vec<Arc<Seen>>,
        offered: &mut [Vec<Offered>],
    ) -> Result<Vec<Arc<Seen>>, Failed> {
        let mut known: Vec<(usize, gemini::Known)> = Vec::new();
        for (nth, one) in seen.iter().enumerate() {
            let held = remembered(self.reader.dirs, &one.details.video.id);
            known.extend(held.into_iter().map(|one| (nth, one)));
        }
        if known.is_empty() {
            return Ok(seen);
        }
        let told: Vec<(String, gemini::Known)> = (known.iter())
            .map(|(nth, one)| (called(&seen[*nth].details), one.clone()))
            .collect();
        let needed: Vec<gemini::Needed> = scenes.iter().map(|one| needed(&one.task)).collect();
        let found = gemini::recalled(&asker.gemini, self.brief(), &needed, &told, &asker.stop);
        halted(asker)?;
        let found = match found {
            Ok(found) => found,
            Err(why) => {
                log::warn!("footage: what was watched before was not asked for: {why:?}");
                return Ok(seen);
            }
        };
        let mut done: HashSet<usize> = HashSet::new();
        for ((one, fits), offered) in scenes.iter().zip(found).zip(offered) {
            for fit in fits {
                let (film, held) = &known[fit.sheet];
                let stretch = gemini::Stretch {
                    film: *film,
                    from: held.from,
                    to: held.to,
                    calm: held.calm,
                    what: held.what.clone(),
                    fit,
                };
                let kept = windows(one, &stretch, &seen[*film], asker.slowly);
                if !kept.is_empty() {
                    done.insert(*film);
                }
                offered.extend(kept);
            }
        }
        log::info!(
            "footage: {} of {} videos known from before",
            done.len(),
            seen.len()
        );
        Ok((seen.into_iter().enumerate())
            .filter(|(nth, _)| !done.contains(nth))
            .map(|(_, one)| one)
            .collect())
    }

    fn blind(&self) -> bool {
        self.blind.load(Ordering::Relaxed)
    }

    /// For passages nothing was found for: of all that was good elsewhere and
    /// not needed, what says the same as they do. By what is seen in it, and
    /// not by where it was found: beside a passage is as often as not another
    /// thing. `least` is how well it is to fit.
    fn borrow(&self, asker: &mut Asker, open: Vec<Open>, least: u32) -> Result<Vec<Open>, Failed> {
        const HELD: usize = 90;
        let mut spare: Vec<Spare> = {
            let mut spare = self.spare.lock().unwrap_or_else(PoisonError::into_inner);
            spare.sort_by_key(|one| std::cmp::Reverse(one.offered.worth));
            let mut held: Vec<(String, f64)> = Vec::new();
            spare.retain(|one| {
                let (id, at) = one.offered.place();
                let new = (held.iter()).all(|(of, from)| of != id || (from - at).abs() >= 3.0);
                if new {
                    held.push((id.to_owned(), at));
                }
                new && !one.offered.what.is_empty()
            });
            spare.clone()
        };
        {
            let used = lock(self.used);
            spare.retain(|one| free(&used, one.offered.place(), 4.0));
        }
        spare.truncate(HELD);
        if spare.is_empty() {
            return Ok(open);
        }
        let known: Vec<(String, gemini::Known)> = (spare.iter())
            .map(|one| {
                let name = match &one.offered.shot {
                    Shot::Tube(chosen) => called(&chosen.details),
                    Shot::Film(item, _) => item.title.clone(),
                };
                let at = one.offered.place().1;
                let known = gemini::Known {
                    from: at,
                    to: at + one.offered.reach(),
                    nation: one.nation.clone(),
                    calm: false,
                    what: one.offered.what.clone(),
                };
                (name, known)
            })
            .collect();
        let needed: Vec<gemini::Needed> = open.iter().map(|one| needed(&one.task)).collect();
        let found = gemini::recalled(&asker.gemini, self.brief(), &needed, &known, &asker.stop);
        halted(asker)?;
        let found = match found {
            Ok(found) => found,
            Err(why) if self.passes(&why) => return Ok(open),
            Err(why) => return Err(silent(asker, &why)),
        };
        let mut lacking = Vec::new();
        let (mut scenes, mut offered) = (Vec::new(), Vec::new());
        for (mut one, fits) in open.into_iter().zip(found) {
            let found: Vec<Offered> = (fits.iter())
                .filter(|fit| fit.right && fit.fit >= least)
                // Turned down for this very passage, it is not brought back.
                .filter(|fit| {
                    let refused = self.refused.lock().unwrap_or_else(PoisonError::into_inner);
                    let id = spare[fit.sheet].offered.place().0;
                    !(refused.iter()).any(|(task, of, _)| *task == one.task.id && of == id)
                })
                .filter(|fit| script::of_nation(&one.task.nation, &fit.nation, &one.task.text))
                .map(|fit| {
                    let mut offered = spare[fit.sheet].offered.clone();
                    offered.worth = fit.fit as i32;
                    let fit_is_sure = fit.fit >= SURELY;
                    if let Shot::Tube(chosen) = &mut offered.shot {
                        let fit = tf("footage.fit", &[&fit.fit]);
                        chosen.why = format!("{fit} · {}", t("footage.fitBeside"));
                        chosen.sure = one.near == Near::Same && fit_is_sure;
                    }
                    offered
                })
                .collect();
            if found.is_empty() {
                lacking.push(one);
                continue;
            }
            one.task.shots = pieces(&one.task, &found);
            scenes.push(one);
            offered.push(found);
        }
        log::info!(
            "footage: {} passages may do with what was left of {} scenes, {} may not",
            scenes.len(),
            spare.len(),
            lacking.len()
        );
        if !scenes.is_empty() {
            // It is not what was looked for: once, and not all over the place.
            self.most.store(LENT + 1, Ordering::Relaxed);
            let dealt = self.deal(&scenes, &offered);
            let cut = self.cut(asker, scenes, offered, dealt);
            self.most.store(OFTEN, Ordering::Relaxed);
            lacking.extend(cut?);
        }
        lacking.sort_by_key(|one| one.task.id);
        Ok(lacking)
    }

    /// Chooses among the pictures of those who tell the same story: channels
    /// of a kind write each other's anew, in other words and with much the
    /// same pictures. Their videos are found by what the whole is about, what
    /// is said in them is held against each passage for its meaning, and
    /// where they say the same their pictures are looked at first. Then all
    /// they show is, for passages of the event: many say nothing that is
    /// written down. What none of them shows is given back.
    fn tales(&self, asker: &mut Asker) -> Result<Tales, Failed> {
        self.doing(t("footage.doRetold"));
        let words = match gemini::headlines(&asker.gemini, self.about, &asker.stop) {
            Ok(words) => words,
            Err(why) => {
                halted(asker)?;
                log::warn!("footage: nothing to look for the same story by: {why:?}");
                return if self.passes(&why) {
                    Ok(Tales::default())
                } else {
                    Err(silent(asker, &why))
                };
            }
        };
        let (found, new) = asker.telling(&words, ASKED)?;
        halted(asker)?;
        let found: Vec<Video> = (found.into_iter())
            .filter(|video| (20.0..=TALE).contains(&video.duration))
            .take(160)
            .collect();
        if found.is_empty() {
            return Ok(Tales::default());
        }
        let titles: Vec<String> = (found.iter())
            .map(|video| {
                let minutes = (video.duration / 60.0).ceil();
                let new = if new.contains(&video.id) {
                    ", mới đăng trong tháng này"
                } else {
                    ""
                };
                format!("{} ({}, {minutes} phút{new})", video.title, video.channel)
            })
            .collect();
        let (keys, stop) = (asker.gemini.clone(), Arc::clone(&asker.stop));
        let liked = match gemini::retelling(&keys, self.about, &titles, TALES, &stop) {
            Ok(liked) => liked,
            Err(why) => {
                halted(asker)?;
                log::warn!("footage: who tells the same story is not told: {why:?}");
                return if self.passes(&why) {
                    Ok(Tales::default())
                } else {
                    Err(silent(asker, &why))
                };
            }
        };
        log::info!(
            "footage: {} videos of {} for {words:?} tell the same story",
            liked.len(),
            found.len()
        );
        for one in &liked {
            let kind = if one.news { "reports" } else { "talks of" };
            log::info!(
                "footage: {} {kind} it: {}",
                found[one.at].id,
                titles[one.at]
            );
        }
        if liked.is_empty() {
            return Ok(Tales::default());
        }
        self.doing(tf("footage.doRead", &[&liked.len()]));
        let hoped: Vec<Hoped> = (liked.iter())
            .map(|one| Hoped {
                video: found[one.at].clone(),
                words: Vec::new(),
                texts: Vec::new(),
                who: String::new(),
            })
            .collect();
        let reports: HashSet<&str> = (liked.iter())
            .filter(|one| one.news)
            .map(|one| found[one.at].id.as_str())
            .collect();
        let (news, talks): (Vec<Arc<Seen>>, Vec<Arc<Seen>>) = (self.videos(asker, &hoped)?)
            .into_iter()
            .filter(|one| one.details.board.is_some())
            .partition(|one| reports.contains(one.details.video.id.as_str()));
        Ok(Tales { news, talks })
    }

    /// Chooses for `open` among what `tales` show.
    fn retold(
        &self,
        asker: &mut Asker,
        open: Vec<Open>,
        tales: &Tales,
    ) -> Result<Vec<Open>, Failed> {
        let Tales { news, talks } = tales;
        // Those who were there first: where they speak of it, and then
        // whatever else is seen in them, for it is the event.
        let open = self.where_told(asker, open, news)?;
        let (mut events, mut lacking): (Vec<Open>, Vec<Open>) =
            (open.into_iter()).partition(|one| one.task.sort == Sort::Event);
        log::info!(
            "footage: {} videos of the event looked through for {} passages",
            news.len(),
            events.len()
        );
        while !events.is_empty() && !news.is_empty() && !self.moves_enough() {
            let few: Vec<Open> = events.drain(..events.len().min(SCENES)).collect();
            lacking.extend(self.choose(asker, few, news.clone(), Vec::new(), false)?);
        }
        lacking.extend(events);
        lacking.sort_by_key(|one| one.task.id);
        // Of those who only talk of it, nothing but what is shown as they
        // say the same: the rest of their pictures are from anywhere.
        self.where_told(asker, lacking, talks)
    }

    /// Shows what of `open` is told in `seen` by what they show there. Those
    /// left with nothing are given back.
    fn where_told(
        &self,
        asker: &mut Asker,
        open: Vec<Open>,
        seen: &[Arc<Seen>],
    ) -> Result<Vec<Open>, Failed> {
        let told: Vec<Arc<Seen>> = (seen.iter())
            .filter(|one| !one.said.is_empty())
            .cloned()
            .collect();
        if told.is_empty() || open.is_empty() || self.moves_enough() {
            return Ok(open);
        }
        self.doing(tf("footage.doMatch", &[&told.len(), &open.len()]));
        let places = self.places(asker, &open, &told)?;
        self.shown_there(asker, open, &told, &places)
    }

    /// Where each passage is told in each of `seen`: by the place of the
    /// video, from when, to when and how nearly.
    fn places(
        &self,
        asker: &Asker,
        open: &[Open],
        seen: &[Arc<Seen>],
    ) -> Result<Vec<Vec<gemini::Place>>, Failed> {
        let needed: Vec<gemini::Needed> = open.iter().map(|one| needed(&one.task)).collect();
        let mut places: Vec<Vec<gemini::Place>> = vec![Vec::new(); open.len()];
        let answers: Vec<_> = std::thread::scope(|scope| {
            let asked: Vec<_> = (seen.chunks(TALES_AT_ONCE))
                .map(|few| {
                    let tales: Vec<gemini::Tale> = (few.iter())
                        .map(|one| gemini::Tale {
                            name: called(&one.details),
                            said: one.said[0].told(8.0),
                        })
                        .collect();
                    let needed = &needed;
                    scope.spawn(move || gemini::matched(&asker.gemini, needed, &tales, &asker.stop))
                })
                .collect();
            (asked.into_iter())
                .map(|one| one.join().unwrap_or(Err(gemini::Trouble::Wrong)))
                .collect()
        });
        halted(asker)?;
        for (nth, answer) in answers.into_iter().enumerate() {
            match answer {
                Ok(found) => {
                    for (held, found) in places.iter_mut().zip(found) {
                        held.extend(found.into_iter().map(|place| gemini::Place {
                            tale: place.tale + nth * TALES_AT_ONCE,
                            ..place
                        }));
                    }
                }
                Err(why) => {
                    log::warn!("footage: what they say was not held against ours: {why:?}");
                    if !self.passes(&why) {
                        return Err(silent(asker, &why));
                    }
                }
            }
        }
        for held in &mut places {
            held.sort_by_key(|one| std::cmp::Reverse(one.near));
            held.truncate(6);
        }
        let told = places.iter().filter(|held| !held.is_empty()).count();
        log::info!(
            "footage: {told} of {} passages are told in {} videos too",
            open.len(),
            seen.len()
        );
        Ok(places)
    }

    /// Looks at what `seen` show at `places`, and chooses among it.
    fn shown_there(
        &self,
        asker: &mut Asker,
        open: Vec<Open>,
        seen: &[Arc<Seen>],
        places: &[Vec<gemini::Place>],
    ) -> Result<Vec<Open>, Failed> {
        /// How many passages are chosen for in one question, and how many
        /// pictures of a place are looked at.
        const FEW: usize = 8;
        const LOOKS: usize = 5;
        let mut lacking = Vec::new();
        let (mut scenes, mut told) = (Vec::new(), Vec::new());
        for (one, places) in open.into_iter().zip(places) {
            if places.is_empty() {
                lacking.push(one);
            } else {
                scenes.push(one);
                told.push(places.as_slice());
            }
        }
        self.doing(tf("footage.doLook", &[&scenes.len(), &seen.len()]));
        let parts: Vec<(&[Open], &[&[gemini::Place]])> =
            scenes.chunks(FEW).zip(told.chunks(FEW)).collect();
        let mut offered: Vec<Vec<Offered>> = Vec::new();
        for few in parts.chunks(LOTS) {
            let answers: Vec<_> = std::thread::scope(|scope| {
                let asked: Vec<_> = (few.iter())
                    .map(|(scenes, told)| {
                        let asker = &*asker;
                        scope.spawn(move || self.at_places(asker, scenes, seen, told, LOOKS))
                    })
                    .collect();
                (asked.into_iter())
                    .map(|one| one.join().unwrap_or(Err(None)))
                    .collect()
            });
            halted(asker)?;
            for answer in answers {
                offered.extend(answer?);
            }
        }
        for (one, offered) in scenes.iter_mut().zip(&offered) {
            one.task.shots = pieces(&one.task, offered);
        }
        let dealt = self.deal(&scenes, &offered);
        lacking.extend(self.cut(asker, scenes, offered, dealt)?);
        lacking.sort_by_key(|one| one.task.id);
        log::info!("footage: {} passages are left to look for", lacking.len());
        Ok(lacking)
    }

    /// What each of a few `scenes` could be shown by, of the pictures at the
    /// places where it is told.
    fn at_places(
        &self,
        asker: &Asker,
        scenes: &[Open],
        seen: &[Arc<Seen>],
        told: &[&[gemini::Place]],
        looks: usize,
    ) -> Result<Vec<Vec<Offered>>, Failed> {
        let mut shown: Vec<gemini::Shown> = Vec::new();
        let mut sources: Vec<Source> = Vec::new();
        for (nth, one) in seen.iter().enumerate() {
            let Some(board) = &one.details.board else {
                continue;
            };
            let step = board.step().max(2.0);
            let mut moments: Vec<f64> = Vec::new();
            let here = told.iter().flat_map(|places| places.iter());
            for place in here.filter(|place| place.tale == nth) {
                // Pictures come a little before the words, or after them.
                let (from, to) = ((place.from - 2.0).max(0.0), place.to + 4.0);
                let each = ((to - from) / looks as f64).max(step);
                moments.extend(
                    (0..looks)
                        .map(|nth| from + each * nth as f64)
                        .filter(|at| *at <= to),
                );
            }
            moments.sort_by(f64::total_cmp);
            moments.dedup_by(|a, b| (*a - *b).abs() < step * 0.9);
            for few in moments.chunks(25) {
                if shown.len() >= SHEETS {
                    break;
                }
                let pictures = look::pictures(self.reader.dirs, board, few);
                let Some(sheet) = look::sheet(&pictures) else {
                    continue;
                };
                let there = Arc::new(Seen {
                    details: Arc::clone(&one.details),
                    said: one.said.clone(),
                    sheet: Some(Arc::new(sheet)),
                });
                if let Some(one) = as_shown(&there) {
                    shown.push(one);
                    sources.push(Source::Tube(there));
                }
            }
        }
        if shown.is_empty() {
            return Ok(vec![Vec::new(); scenes.len()]);
        }
        let needed: Vec<gemini::Needed> = scenes.iter().map(|one| needed(&one.task)).collect();
        let found = gemini::seen(&asker.gemini, self.brief(), &needed, &shown, &asker.stop);
        halted(asker)?;
        let found = match found {
            Ok(found) => found,
            Err(why) if self.passes(&why) => {
                log::warn!("footage: the pictures of the same story were not looked at: {why:?}");
                return Ok(vec![Vec::new(); scenes.len()]);
            }
            Err(why) => return Err(silent(asker, &why)),
        };
        let offered = (scenes.iter().zip(found).zip(told)).map(|((one, fits), places)| {
            let kept: Vec<Offered> = (fits.iter())
                .filter_map(|fit| {
                    let mut offered = weigh(one, fit, sources.get(fit.sheet)?, None)?;
                    let Shot::Tube(chosen) = &mut offered.shot else {
                        return None;
                    };
                    let id = &chosen.details.video.id;
                    let same = places.iter().any(|place| {
                        seen.get(place.tale)
                            .is_some_and(|seen| seen.details.video.id == *id)
                            && (place.from - 6.0..=place.to + 8.0).contains(&chosen.at)
                    });
                    if same {
                        offered.worth += 10;
                        let by = &chosen.details.video.channel;
                        chosen.why = format!("{} · {}", chosen.why, tf("footage.fitRetold", &[by]));
                    }
                    Some(offered)
                })
                .collect();
            log::info!(
                "footage: passage {}: told in {} places, {} pictures named, {} let through",
                one.task.id,
                places.len(),
                fits.len(),
                kept.len()
            );
            kept
        });
        Ok(offered.collect())
    }

    /// Photographs for passages of a `sort`: what has a name of its own is
    /// found by it. Events come to it last, and have whatever room it takes.
    fn pictured(
        &self,
        asker: &mut Asker,
        open: Vec<Open>,
        sort: Sort,
    ) -> Result<Vec<Open>, Failed> {
        let (scenes, mut lacking): (Vec<Open>, Vec<Open>) = open
            .into_iter()
            .partition(|one| one.task.sort == sort || sort == Sort::Event && !one.task.common);
        lacking.extend(if sort == Sort::Event {
            // By the words the papers have for it: theirs are the photographs.
            self.posed(asker, scenes, |one| {
                let paper = one.plan.paper.split(',').next().unwrap_or_default().trim();
                if !paper.is_empty() {
                    one.task.sought.vi = paper.to_owned();
                }
            })?
        } else {
            abreast(asker, parted(scenes, PICTURED), |asker, few| {
                self.held_against(asker, few, true, FITS + 15)
            })?
            .into_iter()
            .flatten()
            .collect()
        });
        lacking.sort_by_key(|one| one.task.id);
        Ok(lacking)
    }

    /// Photographs for `open`, looked for as `pose` has each of them, and
    /// with whatever room it takes. Those left with nothing are given back as
    /// they were.
    fn posed(
        &self,
        asker: &mut Asker,
        mut open: Vec<Open>,
        pose: impl Fn(&mut Open),
    ) -> Result<Vec<Open>, Failed> {
        let before: HashMap<i32, (Task, Near)> = (open.iter())
            .map(|one| (one.task.id, (one.task.clone(), one.near)))
            .collect();
        open.iter_mut().for_each(pose);
        let mut back: Vec<Open> = abreast(asker, parted(open, PICTURED), |asker, few| {
            let seconds: f64 = few.iter().map(|one| one.task.sought.seconds).sum();
            {
                let mut left = self.left();
                *left = left.max(seconds);
            }
            self.held_against(asker, few, true, FITS + 15)
        })?
        .into_iter()
        .flatten()
        .collect();
        for one in &mut back {
            if let Some((task, near)) = before.get(&one.task.id) {
                one.task = task.clone();
                one.near = *near;
            }
        }
        Ok(back)
    }

    /// Shows what nobody could film by a photograph that says the same, struck
    /// through where what it shows is over.
    fn stood(&self, asker: &mut Asker, open: Vec<Open>) -> Result<Vec<Open>, Failed> {
        let (scenes, mut lacking): (Vec<Open>, Vec<Open>) =
            open.into_iter().partition(|one| one.plan.stand.is_some());
        if !scenes.is_empty() {
            self.photographs_again(&scenes);
            log::info!(
                "footage: {} passages are looked for by what says the same",
                scenes.len()
            );
            lacking.extend(self.posed(asker, scenes, stand_in)?);
        }
        lacking.sort_by_key(|one| one.task.id);
        Ok(lacking)
    }

    /// Turned down for what `scenes` said themselves, a photograph may say what
    /// is looked for now.
    fn photographs_again(&self, scenes: &[Open]) {
        let ids: HashSet<i32> = scenes.iter().map(|one| one.task.id).collect();
        (self.refused.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|(id, of, _)| !(ids.contains(id) && of.starts_with('a') && of.len() == 11));
    }

    /// Shows those that name somebody by a photograph of them, on whatever day
    /// it was taken. One of the very two a passage named was turned down for
    /// being of another day, and three cards of words were up in its place.
    fn portrayed(&self, asker: &mut Asker, open: Vec<Open>) -> Result<Vec<Open>, Failed> {
        let (scenes, mut lacking): (Vec<Open>, Vec<Open>) =
            (open.into_iter()).partition(|one| named(&one.task.who).is_some());
        if !scenes.is_empty() {
            self.photographs_again(&scenes);
            log::info!(
                "footage: {} passages are looked for by whom they name",
                scenes.len()
            );
            lacking.extend(self.posed(asker, scenes, portray)?);
        }
        lacking.sort_by_key(|one| one.task.id);
        Ok(lacking)
    }

    /// Has `one` show what the whole is of; not where nobody said what that is.
    fn as_the_whole(&self, one: &mut Open) -> bool {
        let Some((names, looks)) = self.main.get() else {
            return false;
        };
        let Some(name) = names.first().filter(|name| !name.trim().is_empty()) else {
            return false;
        };
        let task = &mut one.task;
        task.see = format!("{name}: {looks}");
        task.sought.vi.clone_from(name);
        task.sought.en.clone_from(name);
        task.who.clone_from(name);
        task.nation.clear();
        task.signs.clear();
        task.sort = Sort::Place;
        task.common = false;
        task.steered = true;
        one.near = Near::Akin;
        true
    }

    /// Shows what is left by photographs of what the whole is of, but for what
    /// is said of somebody else once it has opened.
    fn of_the_whole(&self, asker: &mut Asker, open: Vec<Open>) -> Result<Vec<Open>, Failed> {
        let Some((names, _)) = self.main.get() else {
            return Ok(open);
        };
        if names.first().is_none_or(|name| name.trim().is_empty()) {
            return Ok(open);
        }
        let (scenes, mut lacking): (Vec<Open>, Vec<Open>) = open.into_iter().partition(|one| {
            let who = one.task.who.trim();
            who.is_empty() || one.task.steered || one.task.front || has_name(who, names)
        });
        lacking.extend(self.posed(asker, scenes, |one| {
            self.as_the_whole(one);
        })?);
        lacking.sort_by_key(|one| one.task.id);
        Ok(lacking)
    }

    /// The libraries' films for passages that are of nobody in particular,
    /// each by the things that would stand for it. With `last` for all of
    /// those still open, past what is allowed, and photographs too.
    fn symbols(&self, asker: &mut Asker, open: Vec<Open>, last: bool) -> Result<Vec<Open>, Failed> {
        let mut lacking = Vec::new();
        let mut scenes = Vec::new();
        {
            let mut room = self.films.lock().unwrap_or_else(PoisonError::into_inner);
            for one in open {
                let seconds = one.task.sought.seconds;
                let of_kind = one.task.common && one.task.sort != Sort::Event;
                if of_kind && !one.task.signs.is_empty() && (last || *room >= seconds * 0.5) {
                    *room -= seconds;
                    scenes.push(one);
                } else {
                    lacking.push(one);
                }
            }
        }
        let back = abreast(asker, parted(scenes, SCENES), |asker, few| {
            if last {
                let seconds: f64 = few.iter().map(|one| one.task.sought.seconds).sum();
                let mut left = self.left();
                *left = left.max(seconds);
            }
            let least = if last { FITS + 15 } else { PLENTY as u32 };
            let back = self.held_against(asker, few, last, least)?;
            // What was not shown by one leaves its room to another.
            let seconds: f64 = back.iter().map(|one| one.task.sought.seconds).sum();
            *self.films.lock().unwrap_or_else(PoisonError::into_inner) += seconds;
            Ok(back)
        })?;
        lacking.extend(back.into_iter().flatten());
        lacking.sort_by_key(|one| one.task.id);
        Ok(lacking)
    }

    /// The libraries' films for `few`, and with `photographs` those, looked
    /// at and chosen from: what fits `least` well and is right.
    fn held_against(
        &self,
        asker: &mut Asker,
        mut few: Vec<Open>,
        photographs: bool,
        least: u32,
    ) -> Result<Vec<Open>, Failed> {
        let poor: Vec<&Open> = few.iter().collect();
        let (shown, sources) = self.sheets(asker, &poor, true, photographs, false)?;
        if shown.is_empty() {
            return Ok(few);
        }
        let mut offered: Vec<Vec<Offered>> = vec![Vec::new(); few.len()];
        self.doing(tf("footage.doLook", &[&few.len(), &shown.len()]));
        let needed: Vec<gemini::Needed> = few.iter().map(|one| needed(&one.task)).collect();
        let found = gemini::seen(&asker.gemini, self.brief(), &needed, &shown, &asker.stop);
        halted(asker)?;
        match found {
            Ok(found) => {
                self.busy.store(0, Ordering::Relaxed);
                for ((one, fits), offered) in few.iter().zip(found).zip(&mut offered) {
                    offered.extend(
                        (fits.iter())
                            .filter(|fit| fit.fit >= least)
                            .filter_map(|fit| weigh(one, fit, sources.get(fit.sheet)?, None)),
                    );
                    let laid = self.laid.lock().unwrap_or_else(PoisonError::into_inner);
                    for film in offered.iter_mut() {
                        if laid.iter().any(|other| film.like_film(other)) {
                            film.worth -= AGAIN;
                        }
                    }
                    drop(laid);
                    log::info!(
                        "footage: passage {}: {} of the libraries' and papers' named, {} let through",
                        one.task.id,
                        fits.len(),
                        offered.len()
                    );
                }
            }
            Err(why) if self.passes(&why) => {
                log::warn!("footage: the libraries' were not looked at: {why:?}");
            }
            Err(why) => return Err(silent(asker, &why)),
        }
        for (one, offered) in few.iter_mut().zip(&offered) {
            one.task.shots = pieces(&one.task, offered);
        }
        let dealt = self.deal(&few, &offered);
        self.cut(asker, few, offered, dealt)
    }

    /// What Gemini says of `scenes`, cut and ready to be laid. Nothing is laid
    /// that nobody looked at: where it does not answer it is asked again, and
    /// for what it says nothing of what is on this machine tells what it can.
    fn judged(
        &self,
        asker: &Asker,
        scenes: &[(gemini::Needed, Sheet)],
        plain: &[(String, Vec<concat_core::Frame>)],
    ) -> Result<Vec<gemini::Verdict>, Failed> {
        let mut said: Vec<Option<gemini::Verdict>> = vec![None; scenes.len()];
        // Every model there is was asked before it is told that they are busy:
        // once more is enough.
        for wait in [0, 20] {
            let open: Vec<usize> = (0..said.len()).filter(|nth| said[*nth].is_none()).collect();
            if open.is_empty() {
                break;
            }
            let since = Instant::now();
            while since.elapsed() < Duration::from_secs(wait) {
                halted(asker)?;
                std::thread::sleep(Duration::from_millis(200));
            }
            let few: Vec<_> = open.iter().map(|nth| scenes[*nth].clone()).collect();
            let answer = gemini::checked(&asker.gemini, self.brief(), &few, &asker.stop);
            halted(asker)?;
            match answer {
                Ok(found) => {
                    self.busy.store(0, Ordering::Relaxed);
                    let all = found.iter().all(Option::is_some);
                    for (nth, found) in open.iter().zip(found) {
                        said[*nth] = found;
                    }
                    if all {
                        break;
                    }
                }
                Err(why) => {
                    log::warn!("footage: the cuts were not looked at: {why:?}");
                    // For today, or for good: no use in waiting for it.
                    if !self.passes(&why) && !matches!(why, gemini::Trouble::Busy) {
                        return Err(silent(asker, &why));
                    }
                }
            }
        }
        let eye = eye::open(self.reader.dirs);
        Ok((said.into_iter().zip(plain))
            .map(|(said, (words, frames))| {
                said.unwrap_or_else(|| {
                    let frames: Vec<&concat_core::Frame> = frames.iter().collect();
                    let like = (eye.as_ref()).and_then(|eye| eye.likeness(&frames, words));
                    log::info!("footage: nobody said of {words:?}: {like:?} by this machine");
                    gemini::Verdict {
                        ok: like.is_some_and(|like| like >= eye::LIKE),
                        fit: 0,
                        logo: None,
                        band: None,
                        cuts: false,
                        doubt: true,
                        weak: true,
                        seen: format!("{like:?} by this machine"),
                        reads: String::new(),
                        sure: false,
                        nearly: false,
                        archive: false,
                        elsewhen: false,
                        headless: false,
                        spoilt: false,
                        aged: false,
                        belied: false,
                    }
                })
            })
            .collect())
    }

    /// Cuts what was dealt out, a few lots at once: one is cut while another
    /// is looked at. Those left with nothing are given back.
    fn cut(
        &self,
        asker: &mut Asker,
        scenes: Vec<Open>,
        offered: Vec<Vec<Offered>>,
        dealt: Vec<Vec<usize>>,
    ) -> Result<Vec<Open>, Failed> {
        let mut lacking = Vec::new();
        let mut parts: Vec<(Vec<Open>, Vec<Vec<Offered>>, Vec<Vec<usize>>)> = Vec::new();
        for ((open, offered), dealt) in scenes.into_iter().zip(offered).zip(dealt) {
            // One with nothing to cut takes no place among those that have.
            if dealt.is_empty() {
                self.keep(&open, &offered, &HashSet::new());
                lacking.push(open);
                continue;
            }
            if parts.last().is_none_or(|(few, ..)| few.len() == CUT) {
                parts.push(Default::default());
            }
            if let Some(last) = parts.last_mut() {
                last.0.push(open);
                last.1.push(offered);
                last.2.push(dealt);
            }
        }
        let back = abreast(asker, parts, |asker, (few, offered, dealt)| {
            self.cut_lot(asker, few, offered, dealt)
        })?;
        lacking.extend(back.into_iter().flatten());
        lacking.sort_by_key(|one| one.task.id);
        Ok(lacking)
    }

    /// Cuts a few scenes and looks at what came: one that is not what it was
    /// taken for gives way to the next. They are told of as soon as they are
    /// done.
    fn cut_lot(
        &self,
        asker: &mut Asker,
        scenes: Vec<Open>,
        offered: Vec<Vec<Offered>>,
        dealt: Vec<Vec<usize>>,
    ) -> Result<Vec<Open>, Failed> {
        /// A passage and what it is to be shown by, by their places in what
        /// was offered; those turned down are not tried again.
        struct Cutting {
            open: Open,
            offered: Vec<Offered>,
            taken: Vec<usize>,
            tried: HashSet<usize>,
            /// Those looked at and right, as they were cut then: from when to
            /// when. They are not looked at again: asked twice of the same
            /// scene a model said 90 and then no, and a passage lost it.
            passed: HashMap<usize, (f64, f64)>,
            /// Those cut again to leave a mark out: once is enough.
            framed: HashSet<usize>,
            /// One of them is to be.
            again: bool,
            /// How it was framed before words along its side were cut away,
            /// and where they are.
            before: HashMap<usize, (Option<Crop>, Edge, f32)>,
            /// A video that was right but for the words over it there:
            /// another moment of it first.
            same: Option<String>,
            /// Looked at and passed, or not to be looked at.
            done: bool,
        }
        let mut lacking = Vec::new();
        let eye = eye::open(self.reader.dirs);
        let mut all: VecDeque<Cutting> = (scenes.into_iter().zip(offered).zip(dealt))
            .map(|((open, offered), mut taken)| {
                // A film stands alone: it is another kind of file.
                let film = |at: &usize| matches!(offered[*at].shot, Shot::Film(..));
                if taken.first().is_some_and(film) {
                    taken.truncate(1);
                } else {
                    taken.retain(|at| !film(at));
                }
                (open, offered, taken)
            })
            .map(|(open, offered, taken)| Cutting {
                open,
                offered,
                tried: taken.iter().copied().collect(),
                taken,
                passed: HashMap::new(),
                framed: HashSet::new(),
                again: false,
                before: HashMap::new(),
                same: None,
                done: false,
            })
            .collect();
        while !all.is_empty() {
            let mut few: Vec<Cutting> = all.drain(..all.len().min(CUT)).collect();
            // Those whose words were seen to, by their places among these.
            let mut bands: HashSet<(i32, usize)> = HashSet::new();
            self.doing(tf("footage.doCut", &[&few.len()]));
            for turn in 0..TRIES {
                // No other turn after this one.
                let mut last = turn + 1 == TRIES;
                // Of a library's film a small one does to look at: it is
                // fetched as it is to be when it is laid.
                let mut work: Vec<(usize, usize, Shot, (f64, f64))> = (few.iter().enumerate())
                    .filter(|(_, one)| !one.done)
                    .flat_map(|(nth, one)| {
                        let count = one.taken.len();
                        let seconds = one.open.task.sought.seconds;
                        (one.taken.iter()).filter_map(move |at| match &one.offered[*at].shot {
                            Shot::Tube(chosen) => {
                                let length = chosen.details.video.duration;
                                let span = super::script::span(chosen.at, seconds, count, length);
                                Some((nth, *at, one.offered[*at].shot.clone(), span))
                            }
                            Shot::Film(..) => {
                                Some((nth, *at, one.offered[*at].shot.clone(), (0.0, seconds)))
                            }
                        })
                    })
                    .filter(|(nth, at, _, span)| {
                        !few[*nth]
                            .passed
                            .get(at)
                            .is_some_and(|held| within(held, span))
                    })
                    .collect();
                let cut: Vec<Result<(PathBuf, bool, f64), Failed>> = std::thread::scope(|scope| {
                    let hands: Vec<_> = (work.iter())
                        .map(|(_, _, shot, span)| {
                            let asker = &*asker;
                            scope.spawn(move || match shot {
                                Shot::Tube(chosen) => cut_clean(asker, chosen, *span),
                                Shot::Film(item, _) => {
                                    glimpsed(asker, item).map(|path| (path, false, 0.0))
                                }
                            })
                        })
                        .collect();
                    (hands.into_iter())
                        .map(|hand| hand.join().unwrap_or(Err(None)))
                        .collect()
                });
                halted(asker)?;
                let mut turned: HashSet<(usize, usize)> = HashSet::new();
                let mut looked = Vec::new();
                let mut looks: HashMap<(usize, usize), Look> = HashMap::new();
                for ((nth, at, _, span), cut) in work.iter_mut().zip(cut) {
                    match cut {
                        Ok((path, fresh, by)) => {
                            if by != 0.0
                                && let Shot::Tube(chosen) = &mut few[*nth].offered[*at].shot
                            {
                                *span = (span.0 + by, span.1 + by);
                                chosen.at = span.0;
                            }
                            let task = &few[*nth].open.task;
                            let pictures = frames(&path, !few[*nth].offered[*at].still());
                            let all: Vec<_> = pictures.iter().map(|(_, frame)| frame).collect();
                            if !few[*nth].offered[*at].still() && look::narrow(&all) {
                                log::info!(
                                    "footage: passage {}: {} is a narrow picture between black",
                                    task.id,
                                    few[*nth].offered[*at].place().0
                                );
                                if let Shot::Tube(chosen) = &few[*nth].offered[*at].shot {
                                    self.refuse(task.id, chosen);
                                }
                                if fresh {
                                    super::forget_cut(&path);
                                }
                                turned.insert((*nth, *at));
                                continue;
                            }
                            // What is up already is not asked about.
                            if let Some(eye) = &eye {
                                let one = &few[*nth];
                                let look = eye.look(&all);
                                let place = one.offered[*at].place();
                                self.counts[0].fetch_add(1, Ordering::Relaxed);
                                (self.known.lock())
                                    .unwrap_or_else(PoisonError::into_inner)
                                    .entry(place.0.to_owned())
                                    .or_default()
                                    .push((place.1, look.clone()));
                                let least = one_scene((&task.who, &task.who), one.open.near);
                                let beside = (looks.iter())
                                    .any(|((of, _), held)| of == nth && look.alike(held) >= least);
                                let up = Self::up_already(
                                    &self.shown(),
                                    &one.open,
                                    place,
                                    &look,
                                    (self.again(), self.doubled(task.id)),
                                )
                                .or(beside.then_some(task.id));
                                if let Some(up) = up {
                                    log::info!(
                                        "footage: passage {}: {} looks like what passage {up} is shown by",
                                        task.id,
                                        place.0
                                    );
                                    self.counts[2].fetch_add(1, Ordering::Relaxed);
                                    self.double(task.id, &one.offered[*at].shot, place);
                                    if fresh {
                                        super::forget_cut(&path);
                                    }
                                    turned.insert((*nth, *at));
                                    continue;
                                }
                                looks.insert((*nth, *at), look);
                            }
                            if let Some(sheet) = look::strip(&pictures) {
                                let plain = pictures.into_iter().map(|(_, frame)| frame).collect();
                                let from = match &few[*nth].offered[*at].shot {
                                    Shot::Tube(chosen) => called(&chosen.details),
                                    Shot::Film(..) => String::new(),
                                };
                                let scene = gemini::Needed {
                                    from,
                                    ..needed(task)
                                };
                                let scene = (scene, sheet);
                                looked.push(((*nth, *at), path, fresh, scene, plain));
                            } else {
                                log::info!("footage: passage {}: no picture to look at", task.id);
                                turned.insert((*nth, *at));
                            }
                        }
                        Err(Some(why)) => {
                            log::info!(
                                "footage: passage {}: {} would not be cut: {why}",
                                few[*nth].open.task.id,
                                few[*nth].offered[*at].place().0
                            );
                            turned.insert((*nth, *at));
                        }
                        Err(None) => {
                            turned.insert((*nth, *at));
                        }
                    }
                }
                if !looked.is_empty() {
                    let (mut scenes, mut plain) = (Vec::new(), Vec::new());
                    let mut places = Vec::new();
                    for (place, path, fresh, scene, frames) in looked {
                        plain.push((worded(&few[place.0].open.task), frames));
                        scenes.push(scene);
                        places.push((place, path, fresh));
                    }
                    let since = Instant::now();
                    let said = self.judged(asker, &scenes, &plain)?;
                    last |= since.elapsed().as_secs() >= SLOWLY;
                    // Videos of another time that it happened.
                    // And whether one of it
                    // that was right goes as well.
                    let mut others: HashSet<(usize, String, bool)> = HashSet::new();
                    for ((place, path, fresh), mut said) in places.iter().zip(said) {
                        let one = &mut few[place.0];
                        let was = framed(&one.offered[place.1].shot);
                        // Only a small model saw it: laid, and to be looked at.
                        if !said.sure {
                            match &mut one.offered[place.1].shot {
                                Shot::Tube(chosen) => chosen.sure = false,
                                Shot::Film(_, sure) => *sure = false,
                            }
                        }
                        // A head went with what was cut away: it is back, and
                        // the words are out of focus instead.
                        if said.headless
                            && said.ok
                            && let Some((crop, edge, size)) = one.before.remove(&place.1)
                            && let Shot::Tube(chosen) = &mut one.offered[place.1].shot
                        {
                            let video = &mut Arc::make_mut(&mut chosen.details).video;
                            video.crop = crop;
                            video.soft = (size > 0.0).then_some((edge, size));
                            if *fresh {
                                super::forget_cut(path);
                            }
                            one.again = true;
                            said.logo = None;
                            said.seen.push_str(", framed as it was: a head was cut off");
                        } else if said.headless {
                            // So it was filmed: another moment of it. Wrong in
                            // other ways as well it is not nearly right.
                            said.nearly |= said.ok;
                            said.ok = false;
                            said.seen.push_str(", a head is cut off");
                        }
                        if said.ok
                            && said.belied
                            && let Shot::Tube(chosen) = &one.offered[place.1].shot
                            && !chosen.still()
                            && !(self.faults.lock())
                                .unwrap_or_else(PoisonError::into_inner)
                                .alone(&chosen.details.video.id, one.open.task.id, chosen.at)
                        {
                            said.ok = false;
                            said.nearly = true;
                            said.seen
                                .push_str(", one by the name of this video alone is laid already");
                        }
                        // Words somebody put along its side are cut away. Where
                        // a head would go with them another moment of the video
                        // may be free of them; else they are put out of focus.
                        if let Some((edge, size)) = said.band
                            && said.ok
                            && asker.reframe
                            && bands.insert((one.open.task.id, place.1))
                        {
                            let id = one.offered[place.1].place().0.to_owned();
                            let other = !last
                                && (one.offered.iter().enumerate()).any(|(at, other)| {
                                    !one.tried.contains(&at) && other.place().0 == id
                                });
                            let done = match &mut one.offered[place.1].shot {
                                Shot::Tube(chosen) => {
                                    let held = chosen.details.video.crop;
                                    let less =
                                        Crop::less(held, edge, size + 0.02, Crop::LEAST_WORDS);
                                    let video = &mut Arc::make_mut(&mut chosen.details).video;
                                    // Nobody looks at it again: heads are at
                                    // the top.
                                    let blind = last && edge == Edge::Top;
                                    match less.filter(|_| !said.cuts && !blind) {
                                        Some(crop) => {
                                            one.before.insert(place.1, (held, edge, size + 0.02));
                                            video.crop = Some(crop);
                                            Some("its words are cut away")
                                        }
                                        None if other => None,
                                        None => {
                                            video.soft = Some((edge, size + 0.02));
                                            Some("its words are out of focus")
                                        }
                                    }
                                }
                                Shot::Film(..) => None,
                            };
                            match done {
                                Some(done) => {
                                    said.seen.push_str(", ");
                                    said.seen.push_str(done);
                                    if *fresh {
                                        super::forget_cut(path);
                                    }
                                    one.again = true;
                                }
                                None => {
                                    said.ok = false;
                                    said.nearly = true;
                                    one.same = Some(id);
                                    said.seen.push_str(", its words cannot be cut away");
                                }
                            }
                        }
                        if said.ok {
                            self.counts[1].fetch_add(1, Ordering::Relaxed);
                        }
                        let shows = said.ok || said.nearly;
                        // Another lot may have laid the like of it meanwhile.
                        if said.ok
                            && let Some(look) = looks.remove(place)
                            && let Err(up) =
                                self.show(&one.open, one.offered[place.1].place(), look)
                        {
                            said.ok = false;
                            said.nearly = false;
                            said.seen
                                .push_str(&format!(", passage {up} is shown by the like of it"));
                        }
                        log::info!(
                            "footage: passage {}: {} {}: {}",
                            one.open.task.id,
                            one.offered[place.1].place().0,
                            if said.ok { "will do" } else { "will not do" },
                            said.seen
                        );
                        // Where there is a turn left to look at it.
                        if let Some(edge) = said.logo
                            && said.ok
                            && *fresh
                            && asker.reframe
                            && !last
                            && one.framed.insert(place.1)
                            && let Shot::Tube(chosen) = &mut one.offered[place.1].shot
                            && let Some(crop) = Crop::without(chosen.details.video.crop, edge)
                        {
                            let video = &mut Arc::make_mut(&mut chosen.details).video;
                            one.before.insert(place.1, (video.crop, edge, 0.0));
                            video.crop = Some(crop);
                            super::forget_cut(path);
                            one.again = true;
                        }
                        // It is laid struck through, and cut anew for that.
                        if said.ok && *fresh && one.open.task.stands == Some(true) {
                            super::forget_cut(path);
                        }
                        // As it was seen it is as it will be laid.
                        if said.ok && was == framed(&one.offered[place.1].shot) {
                            let span = (work.iter())
                                .find(|(nth, at, ..)| (*nth, *at) == *place)
                                .map(|(.., span)| *span);
                            one.passed.extend(span.map(|span| (place.1, span)));
                        }
                        if !said.ok {
                            let mut held = false;
                            turned.insert(*place);
                            if let Shot::Tube(chosen) = &one.offered[place.1].shot {
                                self.refuse(one.open.task.id, chosen);
                                (self.faults.lock())
                                    .unwrap_or_else(PoisonError::into_inner)
                                    .told(
                                        one.open.task.id,
                                        &chosen.details.video.id,
                                        said.spoilt,
                                        said.elsewhen,
                                    );
                                // Three cuts each of two marked films were
                                // tried for one passage of a real narration.
                                let all = said.elsewhen || said.spoilt || said.aged;
                                if all && !chosen.still() {
                                    let id = chosen.details.video.id.clone();
                                    others.insert((place.0, id, said.elsewhen));
                                }
                                // The wrong thing: so is what is beside it.
                                if !shows && !chosen.still() {
                                    let id = chosen.details.video.id.clone();
                                    let mut wrong =
                                        self.wrong.lock().unwrap_or_else(PoisonError::into_inner);
                                    let of = one.open.task.id;
                                    wrong.push((of, id.clone(), chosen.at));
                                    let times = (wrong.iter())
                                        .filter(|(task, video, _)| *task == of && *video == id)
                                        .count();
                                    if times >= WRONG {
                                        others.insert((place.0, id, false));
                                    } else {
                                        one.tried.extend((0..one.offered.len()).filter(|at| {
                                            let other = &one.offered[*at];
                                            !other.still() && is_wrong(&wrong, of, other.place())
                                        }));
                                    }
                                }
                                // It may be wanted after all: kept until then,
                                // or it would be fetched and cut once more.
                                // And whom it names on another day: nothing
                                // may show them on the day itself.
                                if (said.nearly || said.archive) && !chosen.still() {
                                    let path = fresh.then(|| path.clone());
                                    let mut chosen = chosen.clone();
                                    if said.archive {
                                        chosen.why = t("footage.fitArchive");
                                    }
                                    held = self.nearly.put(one.open.task.id, &chosen, path);
                                }
                            }
                            // One the user had before is theirs.
                            if *fresh && !held {
                                super::forget_cut(path);
                            }
                        }
                    }
                    // One moment told of it, and no other of it is any better.
                    for (nth, video, passed) in &others {
                        let one = &mut few[*nth];
                        self.refuse_all(one.open.task.id, video);
                        let of: Vec<usize> = (0..one.offered.len())
                            .filter(|at| one.offered[*at].place().0 == video)
                            .filter(|at| *passed || !one.passed.contains_key(at))
                            .collect();
                        one.passed.retain(|at, _| !of.contains(at));
                        turned.extend(
                            (of.iter().filter(|at| one.taken.contains(at))).map(|at| (*nth, *at)),
                        );
                        one.tried.extend(of);
                    }
                }
                log::info!(
                    "footage: {} scenes cut, {} of them turned down, turn {}",
                    work.len(),
                    turned.len(),
                    turn + 1
                );
                for (nth, one) in few.iter_mut().enumerate() {
                    if one.done {
                        continue;
                    }
                    let whole = one.taken.len();
                    let each = one.open.task.sought.seconds / whole.max(1) as f64;
                    // One that is not to be leaves room for another.
                    let gone = (one.taken.iter())
                        .filter(|at| turned.contains(&(nth, **at)) && one.offered[**at].still());
                    *self.left() += each * gone.count() as f64;
                    one.taken.retain(|at| !turned.contains(&(nth, *at)));
                    if one.taken.len() == whole {
                        one.done = !std::mem::take(&mut one.again) || last;
                        continue;
                    }
                    one.again = false;
                    let each = one.open.task.sought.seconds / one.taken.len().max(1) as f64;
                    let long = |at: &usize| one.offered[*at].reach() >= each - 0.7;
                    if !one.taken.is_empty() && one.taken.iter().all(long) {
                        // Fewer scenes, each longer: enough, and cut anew.
                        one.done = last;
                    } else if !last {
                        let each = one.open.task.sought.seconds / (one.taken.len() + 1) as f64;
                        let mut used = lock(self.used);
                        let next = (0..one.offered.len())
                            .filter(|at| !one.tried.contains(at))
                            .filter(|at| {
                                let place = one.offered[*at].place();
                                let double = !self.again()
                                    && self.was_double(one.open.task.id, place)
                                    || self.known_double(&one.open, place).is_some();
                                if double {
                                    self.counts[3].fetch_add(1, Ordering::Relaxed);
                                }
                                !double
                            })
                            .filter(|at| {
                                let film = matches!(one.offered[*at].shot, Shot::Film(..));
                                one.taken.is_empty() || !film
                            })
                            .filter(|at| !one.offered[*at].still() || *self.left() > 0.5)
                            .filter(|at| {
                                let place = one.offered[*at].place();
                                free(&used, place, each) && !often(&used, place.0, self.most())
                            })
                            .max_by_key(|at| {
                                let offered = &one.offered[*at];
                                let same = one.same.as_deref() == Some(offered.place().0);
                                (same, offered.worth_for(each))
                            });
                        one.same = None;
                        match next {
                            Some(next) => {
                                let (id, at) = one.offered[next].place();
                                used.entry(id.to_owned()).or_default().push((at, at + each));
                                if one.offered[next].still() {
                                    *self.left() -= each;
                                }
                                one.taken.push(next);
                                one.tried.insert(next);
                            }
                            // What is left is up for longer, cut anew.
                            None => one.done = one.taken.is_empty(),
                        }
                    } else {
                        one.done = true;
                        // Nobody saw what the end of them shows.
                        for at in &one.taken {
                            if let Shot::Tube(chosen) = &mut one.offered[*at].shot {
                                chosen.sure = false;
                            }
                        }
                    }
                }
                // Those that are done wait for nobody.
                let (over, rest): (Vec<Cutting>, Vec<Cutting>) =
                    few.into_iter().partition(|one| one.done);
                few = rest;
                for mut one in over {
                    // Right for a part of the time, and turned down for all of
                    // it: that is better than words, and to be looked at.
                    if one.taken.is_empty()
                        && let Some(at) = (one.passed.keys().copied())
                            .max_by_key(|at| (one.offered[*at].worth, std::cmp::Reverse(*at)))
                    {
                        if let Shot::Tube(chosen) = &mut one.offered[at].shot {
                            chosen.sure = false;
                        }
                        log::info!(
                            "footage: passage {}: what was right for a part of it stays",
                            one.open.task.id
                        );
                        one.taken.push(at);
                    }
                    self.shown().retain(|held| {
                        held.id != one.open.task.id
                            || (one.taken.iter()).any(|at| {
                                let (id, from) = one.offered[*at].place();
                                held.place.0 == id && held.place.1 == from
                            })
                    });
                    self.keep(&one.open, &one.offered, &one.tried);
                    if one.taken.is_empty() {
                        lacking.push(one.open);
                        continue;
                    }
                    let mut tubes = Vec::new();
                    let mut film = None;
                    for at in &one.taken {
                        match one.offered[*at].shot.clone() {
                            Shot::Tube(chosen) => tubes.push(chosen),
                            Shot::Film(item, sure) => film = Some((item, sure)),
                        }
                    }
                    let settled = if tubes.is_empty() {
                        match film {
                            Some((item, sure)) => {
                                log::info!(
                                    "footage: passage {}: a library's film, {}",
                                    one.open.task.id,
                                    item.title
                                );
                                let mut laid =
                                    self.laid.lock().unwrap_or_else(PoisonError::into_inner);
                                laid.push(item.title.clone());
                                drop(laid);
                                Settled::Free(item, sure)
                            }
                            None => Settled::Nothing,
                        }
                    } else {
                        if tubes.iter().all(Chosen::still) {
                            (self.photos.lock())
                                .unwrap_or_else(PoisonError::into_inner)
                                .insert(one.open.task.id);
                        }
                        let stands = one.open.task.stands;
                        let see = one.open.task.see.clone();
                        let stand = |chosen: &mut Chosen| {
                            if let Some(over) = stands {
                                let why = if over {
                                    tf("footage.fitStruck", &[&see])
                                } else {
                                    tf("footage.fitStands", &[&see])
                                };
                                chosen.why = format!("{why} · {}", chosen.why);
                                if over {
                                    struck(chosen);
                                }
                            }
                        };
                        tubes.iter_mut().for_each(stand);
                        let first = tubes.remove(0);
                        let spares: Vec<Chosen> = (one.offered.iter().enumerate())
                            .filter(|(at, _)| !one.tried.contains(at))
                            .filter_map(|(_, offered)| match &offered.shot {
                                Shot::Tube(chosen) => Some(chosen.clone()),
                                Shot::Film(..) => None,
                            })
                            .take(SPARES)
                            .map(|mut chosen| {
                                stand(&mut chosen);
                                chosen
                            })
                            .collect();
                        log::info!(
                            "footage: passage {}: {} at {:.1} s, {}certain, {:?}",
                            one.open.task.id,
                            first.details.video.id,
                            first.at,
                            if first.sure { "" } else { "not " },
                            one.open.near
                        );
                        Settled::Found(first, tubes, spares)
                    };
                    self.settle(&one.open.task, settled);
                }
                if few.is_empty() {
                    break;
                }
            }
        }
        Ok(lacking)
    }

    /// Keeps what was good and not taken: a passage beside it may lack.
    fn keep(&self, open: &Open, offered: &[Offered], tried: &HashSet<usize>) {
        let good = (offered.iter().enumerate()).filter(|(at, one)| {
            !tried.contains(at) && matches!(one.shot, Shot::Tube(_)) && one.worth >= SURELY as i32
        });
        let mut spare = self.spare.lock().unwrap_or_else(PoisonError::into_inner);
        spare.extend(good.map(|(_, one)| Spare {
            nation: open.task.nation.clone(),
            offered: one.clone(),
        }));
    }

    /// Which of what each topic's searches found could show it, by name.
    fn sift(&self, asker: &mut Asker, lot: &mut [Topic]) -> Result<(), Failed> {
        let offers: Vec<gemini::Offer> = (lot.iter())
            .map(|topic| gemini::Offer {
                words: if topic.vi.is_empty() {
                    topic.en.clone()
                } else {
                    topic.vi.clone()
                },
                who: topic.who(),
                sees: (topic.scenes.iter())
                    .map(|one| one.task.see.clone())
                    .collect(),
                titles: (topic.videos.iter())
                    .map(|video| {
                        let minutes = (video.duration / 60.0).ceil();
                        format!("{} ({}, {minutes} phút)", video.title, video.channel)
                    })
                    .collect(),
                most: topic.most(),
            })
            .collect();
        if offers.iter().all(|offer| offer.titles.is_empty()) {
            return Ok(());
        }
        match gemini::fitting(&asker.gemini, self.brief(), &offers, &asker.stop) {
            Ok(liked) => {
                for (topic, liked) in lot.iter_mut().zip(liked) {
                    topic.liked = liked;
                }
            }
            Err(why) => {
                halted(asker)?;
                log::warn!("footage: the names were not sifted: {why:?}");
                if !self.passes(&why) {
                    return Err(silent(asker, &why));
                }
                for topic in lot.iter_mut() {
                    topic.liked = (0..topic.videos.len().min(topic.most())).collect();
                }
            }
        }
        Ok(())
    }

    /// Searches for a topic both ways it is worded, the same words once.
    fn search(&self, asker: &mut Asker, topic: &mut Topic) -> Result<(), Failed> {
        let sought = topic.sought();
        // Nobody at home may have filmed it: abroad as well, the next time.
        let abroad =
            if topic.scenes.iter().any(|one| one.near != Near::Same) && !sought.en.is_empty() {
                vec![(Tongue::English, sought.en.clone())]
            } else {
                Vec::new()
            };
        let mut queries = vec![asker.first(&sought), asker.second(&sought)];
        if !queries.contains(&abroad) {
            queries.push(abroad);
        }
        let queries: Vec<Vec<(Tongue, String)>> = (queries.into_iter())
            .filter(|query| !query.is_empty())
            .collect();
        let named = |query: &[(Tongue, String)]| {
            let words: Vec<String> = query
                .iter()
                .map(|(_, words)| words.to_lowercase())
                .collect();
            words.join("|")
        };
        let searched = || self.searched.lock().unwrap_or_else(PoisonError::into_inner);
        let mut why = None;
        let mut failed = 0;
        let ask = |query: &Vec<(Tongue, String)>, mut own: Asker, first: bool| {
            let name = named(query);
            if let Some(held) = searched().get(&name) {
                return (Ok(held.clone()), Vec::new());
            }
            let found = or_none(own.tubes_for(query, sought.seconds, first));
            // Asked again once YouTube is: this is not what there is.
            if let Ok(videos) = &found
                && !footage::youtube_is_shut()
            {
                searched().insert(name, videos.clone());
            }
            (found, own.lost)
        };
        let answers: Vec<_> = std::thread::scope(|scope| {
            let asked: Vec<_> = (queries.iter().enumerate())
                .map(|(nth, query)| {
                    let own = asker.clone();
                    let ask = &ask;
                    scope.spawn(move || ask(query, own, nth == 0))
                })
                .collect();
            asked.into_iter().map(|one| one.join()).collect()
        });
        let mut each: Vec<VecDeque<Video>> = Vec::new();
        for answer in answers {
            let (found, lost) = answer.unwrap_or((Err(None), Vec::new()));
            asker.lose(lost);
            halted(asker)?;
            match found {
                Ok(videos) => each.push(videos.into()),
                Err(trouble) => {
                    failed += 1;
                    why = trouble;
                }
            }
        }
        // One search failing is its words; all of them, for topic after
        // topic, is YouTube.
        if failed == queries.len() && failed > 0 {
            if self.failed.fetch_add(1, Ordering::Relaxed) + 1 >= FAILING {
                return Err(why);
            }
        } else {
            self.failed.store(0, Ordering::Relaxed);
        }
        // The first of each search before the second of any.
        let known: HashSet<&String> = topic.scenes.iter().flat_map(|one| &one.titles).collect();
        let mut videos: Vec<Video> = Vec::new();
        while each.iter().any(|found| !found.is_empty()) {
            for found in &mut each {
                if let Some(video) = found.pop_front()
                    && !known.contains(&video.title)
                    && videos.iter().all(|held| held.id != video.id)
                {
                    videos.push(video);
                }
            }
        }
        videos.truncate(16);
        let finds: Vec<Find> = videos.iter().cloned().map(Find::Tube).collect();
        for one in &mut topic.scenes {
            (one.tried).extend(queries.iter().flatten().map(|(_, words)| words.clone()));
            (one.titles).extend(videos.iter().map(|video| video.title.clone()));
            if !finds.is_empty() {
                let found = ScriptMsg::Looked(self.run, one.task.id, Ok(finds.clone()));
                (self.tell)(found);
            }
        }
        topic.videos = videos;
        Ok(())
    }

    /// A lot's videos, read.
    fn videos(&self, asker: &Asker, hoped: &[Hoped]) -> Result<Vec<Arc<Seen>>, Failed> {
        let mut held: HashSet<String> = HashSet::new();
        let mut wanted: Vec<Hoped> = (hoped.iter())
            .filter(|one| held.insert(one.video.id.clone()))
            .cloned()
            .collect();
        wanted.truncate(SHEETS);
        Ok((self.reader.read(&wanted)?.into_iter().flatten())
            .filter(|seen| asker.takes(&seen.details) && seen.details.lines() >= LINES)
            .collect())
    }

    /// Photographs of a topic, for all of its scenes: a sheet of them.
    fn photographs(
        &self,
        asker: &mut Asker,
        words: &str,
        (vi, nation): (&str, &str),
        held: &mut HashSet<String>,
    ) -> Option<(gemini::Shown, Source)> {
        let named = if vi.is_empty() { words } else { vi };
        self.doing(tf("footage.doPhotos", &[&named]));
        let mut found = asker.photographs(words, vi, nation);
        let eye = eye::open(self.reader.dirs);
        found.retain(|item| held.insert(item.id.clone()));
        // Some papers are slow to answer, or do not.
        let dirs = self.reader.dirs;
        let mut had = Vec::new();
        for few in found.chunks(8) {
            if had.len() >= PHOTOS || asker.stop.load(Ordering::Relaxed) {
                break;
            }
            let pictures: Vec<_> = std::thread::scope(|scope| {
                let hands: Vec<_> = (few.iter())
                    .map(|item| {
                        let eye = eye.as_ref();
                        scope.spawn(move || {
                            let small = concat_host::stock::picture(dirs, &item.thumb, 480).ok()?;
                            let size = if item.width > 0 {
                                (item.width, item.height)
                            } else {
                                concat_host::stock::size_at(dirs, &item.thumb).ok()?
                            };
                            (size.0 >= WIDTHS.0 && !unlike(eye, &small, words))
                                .then(|| (item.clone(), size, small))
                        })
                    })
                    .collect();
                (hands.into_iter())
                    .filter_map(|hand| hand.join().ok().flatten())
                    .collect()
            });
            had.extend(pictures);
        }
        had.truncate(PHOTOS);
        log::info!("footage: {} photographs for {named}", had.len());
        let pictures: Vec<_> = (had.iter().enumerate())
            .map(|(nth, (_, _, small))| (nth as f64, small.clone()))
            .collect();
        let shown = gemini::Shown {
            name: format!("kho ảnh, mỗi khung một ảnh chụp khác nhau ({named})"),
            sheet: Arc::new(look::sheet(&pictures)?),
            said: (had.iter())
                .map(|(item, ..)| format!("{} ({})", item.title, item.author))
                .collect(),
        };
        let items = had.into_iter().map(|(item, size, _)| (item, size));
        Some((shown, Source::Stills(items.collect())))
    }

    /// What is held against scenes no video shows well: the free libraries'
    /// films of what would stand for them where any of the kind will do, and
    /// photographs, each if they are wanted.
    fn sheets(
        &self,
        asker: &mut Asker,
        poor: &[&Open],
        films: bool,
        photographs: bool,
        beneath: bool,
    ) -> Result<(Vec<gemini::Shown>, Vec<Source>), Failed> {
        /// How many things are looked for at once, and in one go.
        const HANDS: usize = 4;
        const THINGS: usize = 28;
        let mut shown: Vec<gemini::Shown> = Vec::new();
        let mut sources: Vec<Source> = Vec::new();
        let mut held: HashSet<String> = HashSet::new();
        // The first thing for each before the second for any.
        let mut things: Vec<(String, f64)> = Vec::new();
        for nth in 0..4 {
            for one in poor
                .iter()
                .filter(|one| films && one.task.common && one.task.sort != Sort::Event)
            {
                let sign = one
                    .task
                    .signs
                    .split(',')
                    .nth(nth)
                    .unwrap_or_default()
                    .trim();
                let own = nth == 0 && one.task.signs.is_empty();
                let sign = if own { one.task.sought.en.trim() } else { sign };
                let seconds = one.task.sought.seconds;
                match things.iter_mut().find(|(held, _)| held == sign) {
                    Some((_, most)) => *most = most.max(seconds),
                    None if !sign.is_empty() => things.push((sign.to_owned(), seconds)),
                    None => {}
                }
            }
        }
        things.truncate(THINGS);
        if !things.is_empty() {
            self.doing(tf("footage.doSigns", &[&things.len()]));
        }
        let eye = eye::open(self.reader.dirs);
        let mut films: Vec<(Item, _)> = Vec::new();
        for few in things.chunks(HANDS) {
            let found: Vec<Vec<(Item, _)>> = std::thread::scope(|scope| {
                let asked: Vec<_> = (few.iter())
                    .map(|(sign, seconds)| {
                        let mut asker = asker.clone();
                        let eye = eye.as_ref();
                        scope.spawn(move || {
                            let dirs = asker.dirs.clone();
                            (asker.films(sign, seconds * SLOWEST).into_iter().take(7))
                                .filter_map(|item| {
                                    let frame =
                                        concat_host::stock::picture(&dirs, &item.thumb, 480);
                                    let frame = frame.ok()?;
                                    if unlike(eye, &frame, sign) {
                                        log::info!(
                                            "footage: {} is nothing like {sign:?} to this machine",
                                            item.title
                                        );
                                        return None;
                                    }
                                    Some((item, frame))
                                })
                                .collect()
                        })
                    })
                    .collect();
                (asked.into_iter())
                    .map(|one| one.join().unwrap_or_default())
                    .collect()
            });
            halted(asker)?;
            for one in found.into_iter().flatten() {
                if held.insert(one.0.id.clone()) {
                    films.push(one);
                }
            }
        }
        for few in films.chunks(25).take(SHEETS / 2) {
            let pictures: Vec<_> = (few.iter().enumerate())
                .map(|(nth, (_, frame))| (nth as f64, frame.clone()))
                .collect();
            if let Some(sheet) = look::sheet(&pictures) {
                shown.push(gemini::Shown {
                    name: "kho phim miễn phí, mỗi khung một phim khác nhau".to_owned(),
                    sheet: Arc::new(sheet),
                    said: (few.iter())
                        .map(|(item, _)| item.title.chars().take(90).collect())
                        .collect(),
                });
                sources.push(Source::Films(
                    few.iter().map(|(item, _)| item.clone()).collect(),
                ));
            }
        }
        if !photographs {
            return Ok((shown, sources));
        }
        let words = pictured_by(poor);
        if words.is_empty() || !beneath && *self.left() < 3.0 {
            return Ok((shown, sources));
        }
        let begun = Instant::now();
        self.gather(asker, &words, asker.papers, &AtomicBool::new(false));
        halted(asker)?;
        log::info!(
            "footage: photographs for {} words, waited for {:.0} s",
            words.len(),
            begun.elapsed().as_secs_f64()
        );
        // They are all here: nobody is asked in the turns below.
        let mut asker = asker.clone();
        asker.papers = Papers::Had;
        let asker = &mut asker;
        for (word, vi, nation) in words {
            if !beneath && *self.left() < 3.0 || sources.len() >= SHEETS {
                break;
            }
            if let Some((sheet, source)) = self.photographs(asker, &word, (&vi, &nation), &mut held)
            {
                shown.push(sheet);
                sources.push(source);
            }
            halted(asker)?;
        }
        Ok((shown, sources))
    }
}

/// What photographs are looked for by for `scenes`, in English and in
/// Vietnamese, and the country; the first few. An event by what it is looked
/// for by, anything else by the first thing that would stand for it.
fn pictured_by(scenes: &[&Open]) -> Vec<(String, String, String)> {
    let mut words: Vec<(String, String, String)> = Vec::new();
    for one in scenes {
        let task = &one.task;
        // The papers are Vietnam's: what a thing is called there is no
        // news to them.
        let vi = if task.common {
            ""
        } else {
            task.sought.vi.trim()
        };
        let word = (worded(task), vi.to_owned(), task.nation.clone());
        if !(word.0.is_empty() && word.1.is_empty()) && !words.contains(&word) {
            words.push(word);
        }
    }
    words.truncate(PICTURED);
    words
}

/// A photograph as a video is, to be cut and laid like one.
fn photograph(item: &Item) -> Option<Details> {
    let press = item.source == concat_host::stock::Source::Press;
    let mark = concat_host::media::fnv1a(item.id.as_bytes()) & 0xff_ffff_ffff;
    let name = if press {
        format!("{} · {}", t("footage.press"), item.author)
    } else {
        t("footage.photograph")
    };
    Some(Details::kept(Video {
        // As long as YouTube's are, and never one of them.
        id: format!("a{mark:010x}"),
        title: format!("{name} · {}", item.title),
        channel: item.author.clone(),
        still: Some(footage::Still {
            card: None,
            url: item.large()?,
            thumb: item.thumb.clone(),
            page: item.page.clone(),
            license: item.license.clone(),
            press,
        }),
        ..Video::default()
    }))
}

/// A few large words over `photo`, as something to pick.
fn carded(card: Card, photo: Option<&Video>) -> Details {
    let title = format!("{} · {}", t("footage.card"), card.told());
    let mut made = drawn_here(card, title, "HBHStudio", "");
    if let Some((photo, still)) = photo.and_then(|photo| Some((photo, photo.still.as_ref()?))) {
        let video = &mut made.video;
        let mark = concat_host::media::fnv1a(format!("{}{}", video.id, still.url).as_bytes());
        video.id = format!("b{:010x}", mark & 0xff_ffff_ffff);
        // Whose the photograph is goes with it.
        video.channel = photo.channel.clone();
        video.still = Some(footage::Still {
            card: video.still.take().and_then(|own| own.card),
            ..still.clone()
        });
    }
    made
}

/// A scene drawn here, as something to pick.
fn drawn_here(card: Card, title: String, whose: &str, page: &str) -> Details {
    let mark = concat_host::media::fnv1a(format!("{card:?}").as_bytes()) & 0xff_ffff_ffff;
    let press = matches!(card, Card::Page { .. });
    Details::kept(Video {
        id: format!("b{mark:010x}"),
        title: title.chars().take(200).collect(),
        channel: whose.to_owned(),
        still: Some(footage::Still {
            page: page.to_owned(),
            license: if press {
                "Trang báo, có bản quyền".into()
            } else {
                String::new()
            },
            press,
            card: Some(card),
            ..footage::Still::default()
        }),
        ..Video::default()
    })
}

/// Whether each scene has all it is to be shown by, and one more to fall
/// back on.
fn served(scenes: &[Open], offered: &[Vec<Offered>]) -> bool {
    scenes.iter().zip(offered).all(|(one, offered)| {
        let each = one.task.each();
        let good = offered.iter().filter(|one| one.worth_for(each) >= PLENTY);
        good.count() > one.task.shots
    })
}

/// Where what was seen in a video is kept for another time.
fn memory(dirs: &AppDirs, id: &str) -> PathBuf {
    let folder = concat_host::stock::folder(dirs).join("watched");
    folder.join(format!("{id}.json"))
}

fn remembered(dirs: &AppDirs, id: &str) -> Vec<gemini::Known> {
    (std::fs::read(memory(dirs, id)).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Adds what was seen in a video to what is known of it.
fn remember<'a>(dirs: &AppDirs, id: &str, seen: impl Iterator<Item = &'a gemini::Stretch>) {
    let mut held = remembered(dirs, id);
    let before = held.len();
    for one in seen.filter(|one| !one.what.is_empty()) {
        // The same stretch, told of for another scene.
        let same = |known: &gemini::Known| {
            (known.from - one.from).abs() < 2.0 && (known.to - one.to).abs() < 2.0
        };
        if held.len() < 24 && !held.iter().any(same) {
            held.push(gemini::Known {
                from: one.from,
                to: one.to,
                nation: one.fit.nation.clone(),
                calm: one.calm,
                what: one.what.clone(),
            });
        }
    }
    if held.len() == before {
        return;
    }
    let path = memory(dirs, id);
    let written = serde_json::to_vec(&held)
        .map_err(std::io::Error::other)
        .and_then(|bytes| {
            std::fs::create_dir_all(path.parent().unwrap_or(&path))?;
            std::fs::write(&path, bytes)
        });
    if let Err(error) = written {
        log::warn!("footage: what was seen was not kept: {error}");
    }
}

/// What a video is called, by whom, and when: for one who is to tell what
/// it is of.
pub(super) fn called(details: &Details) -> String {
    let video = &details.video;
    let mut name = format!("{} (kênh {}", video.title, video.channel);
    if !details.day.is_empty() {
        name.push_str(&format!(", đăng {}", details.day));
    }
    name.push(')');
    name
}

/// A video by its pictures; none where there are none.
fn as_shown(seen: &Seen) -> Option<gemini::Shown> {
    let sheet = seen.sheet.as_ref()?;
    let said = seen.said.first().map_or_else(Vec::new, |said| {
        sheet.moments.iter().map(|at| said.around(*at)).collect()
    });
    Some(gemini::Shown {
        name: called(&seen.details),
        sheet: Arc::clone(sheet),
        said,
    })
}

/// The pieces of a stretch that a passage may be shown by, each as long as
/// one of its scenes: a long one is good for several.
fn windows(open: &Open, stretch: &gemini::Stretch, seen: &Arc<Seen>, slowly: bool) -> Vec<Offered> {
    let length = seen.details.video.duration;
    let to = if length > 0.0 {
        stretch.to.min(length)
    } else {
        stretch.to
    };
    // A second is as near as it is told: what was before may still be up.
    let mut at = if stretch.from > 0.5 {
        stretch.from + 0.8
    } else {
        stretch.from
    };
    let each = open.task.each();
    let source = Source::Tube(Arc::clone(seen));
    let mut found = Vec::new();
    while found.len() < 4 && to - at >= 3.0 && (found.is_empty() || to - at >= each * 0.7) {
        let spot = Spot {
            at,
            until: to,
            slow: slowly && stretch.calm,
        };
        match weigh(open, &stretch.fit, &source, Some(spot)) {
            Some(one) => found.push(one),
            None => break,
        }
        at += each + APART + 0.5;
    }
    found
}

/// How many pieces a passage is shown in, by what there is for it: as many
/// as leave each some ten seconds, one where one will do for all of it, or
/// more where they are short.
fn pieces(task: &Task, offered: &[Offered]) -> usize {
    let seconds = task.sought.seconds;
    let usual = (seconds / STRETCH).ceil().clamp(1.0, 4.0) as usize;
    let least = (seconds / LONGEST).ceil().clamp(1.0, 4.0) as usize;
    let enough = |count: &usize| {
        let each = seconds / *count as f64;
        let long = (offered.iter()).filter(|one| {
            one.reach() >= each - 0.7 && (*count == 1 || matches!(one.shot, Shot::Tube(_)))
        });
        long.count() >= *count
    };
    std::iter::once(usual)
        .chain((least..usual).rev())
        .chain(usual + 1..=4)
        .find(enough)
        .unwrap_or(usual)
}

impl Topic {
    /// The videos likeliest to do, of those read: the names looked for are
    /// spoken in them, or are what they are called, and they were liked
    /// before others.
    fn likely(&self, seen: &[Arc<Seen>]) -> Vec<String> {
        let who = self.who();
        let nations =
            (self.scenes.first()).map_or(Vec::new(), |one| script::nations(&one.task.nation));
        let mut found: Vec<(i32, &str)> = (self.liked.iter().enumerate())
            .filter_map(|(nth, at)| Some((nth, self.videos.get(*at)?)))
            .filter_map(|(nth, video)| {
                let one = seen.iter().find(|one| one.details.video.id == video.id)?;
                let spoken = one.said.iter().any(|said| !said.times(&who).is_empty());
                let told = format!("{} {}", video.title, one.details.about);
                let named = footage::speaks_of(&who, &told).is_some();
                let of = script::nations(&told);
                let there = nations.iter().any(|nation| of.contains(nation));
                let mut worth = -(nth as i32);
                worth += 3 * i32::from(spoken) + 2 * i32::from(named) + 2 * i32::from(there);
                // Half as long is watched for half as much.
                worth -= (one.details.video.duration / 240.0) as i32;
                Some((worth, video.id.as_str()))
            })
            .collect();
        found.sort_by_key(|(worth, _)| std::cmp::Reverse(*worth));
        (found.iter().take(FIRST))
            .map(|(_, id)| (*id).to_owned())
            .collect()
    }

    /// Those liked, to be read.
    fn hoped(&self) -> Vec<Hoped> {
        let mut words = Vec::new();
        if !self.vi.is_empty() {
            words.push((Tongue::Vietnamese, self.vi.clone()));
        }
        if !self.en.is_empty() {
            words.push((Tongue::English, self.en.clone()));
        }
        (self.liked.iter())
            .filter_map(|at| self.videos.get(*at))
            .map(|video| Hoped {
                video: video.clone(),
                words: words.clone(),
                texts: (self.scenes.iter())
                    .map(|one| one.task.text.clone())
                    .collect(),
                who: self.who(),
            })
            .collect()
    }
}

impl Task {
    /// How long each of its scenes is.
    fn each(&self) -> f64 {
        self.sought.seconds / self.shots.max(1) as f64
    }
}

fn needed(task: &Task) -> gemini::Needed {
    gemini::Needed {
        text: task.text.clone(),
        see: task.see.clone(),
        who: task.who.clone(),
        nation: task.nation.clone(),
        seconds: task.sought.seconds,
        from: String::new(),
        event: task.sort == Sort::Event,
        never: task.never.clone(),
        level: task.level,
        early: task.early,
        steered: task.steered,
        front: task.front,
        stands: task.stands,
        any_day: task.any_day,
    }
}

/// When a scene `length` long that changes at `cuts` is looked at: each few
/// seconds, and once in each of its shots, for none to go by unseen.
fn looked_at(length: f64, cuts: &[f64]) -> Vec<f64> {
    const MOST: usize = 9;
    let count = (length / 2.2).ceil().clamp(3.0, MOST as f64) as usize;
    let mut at: Vec<f64> = (0..count)
        .map(|nth| length * (0.04 + 0.92 * nth as f64 / (count - 1) as f64))
        .collect();
    for (from, until) in stretches(length, cuts) {
        if until - from >= 0.5 && !at.iter().any(|at| (from..until).contains(at)) {
            at.push((from + until) / 2.0);
        }
    }
    at.sort_by(f64::total_cmp);
    at.truncate(MOST + 3);
    at
}

/// The shots a scene is made of. Two changes on each other's heels are one
/// flash of a camera, and none.
fn stretches(length: f64, cuts: &[f64]) -> Vec<(f64, f64)> {
    let mut held: Vec<f64> = Vec::new();
    for cut in cuts
        .iter()
        .copied()
        .filter(|cut| (0.05..length - 0.05).contains(cut))
    {
        if held.last().is_some_and(|last| cut - last < 0.3) {
            held.pop();
        } else {
            held.push(cut);
        }
    }
    let ends = held.iter().copied().chain([length]);
    let begins = std::iter::once(0.0).chain(held.iter().copied());
    begins.zip(ends).collect()
}

/// How long the longest shot of a scene is, and by how much the scene is to be
/// moved to begin or to end with it.
fn cleanest(length: f64, cuts: &[f64]) -> (f64, f64) {
    let (from, until) = (stretches(length, cuts).into_iter())
        .max_by(|(a, b), (c, d)| (b - a).total_cmp(&(d - c)))
        .unwrap_or((0.0, length));
    let by = if from > 0.0 {
        from + 0.12
    } else if until < length {
        until - 0.12 - length
    } else {
        0.0
    };
    (until - from, by)
}

/// Some pictures of a scene that is here, one each few seconds.
/// One that does not move has no other shot to look for.
pub(super) fn frames(path: &Path, moves: bool) -> Vec<(f64, concat_core::Frame)> {
    let path = path.to_string_lossy();
    let Some(length) = (concat_host::media::probe(&path).ok()).and_then(|told| told.duration)
    else {
        return Vec::new();
    };
    let cuts = if moves {
        footage::shots_in(Path::new(path.as_ref()), &AtomicBool::new(false))
    } else {
        Vec::new()
    };
    looked_at(length, &cuts)
        .into_iter()
        .filter_map(|at| {
            let frame = concat_host::media::still_at(&path, at, 640).ok()?;
            Some((at, frame))
        })
        .collect()
}

/// A scene cut where it was to be, or a moment beside that where it began or
/// ended in the midst of what one shot goes over into the next by; and by how
/// much it was moved. A channel's own sign was up at the edge of two scenes of
/// a real narration.
fn cut_clean(
    asker: &Asker,
    chosen: &Chosen,
    span: (f64, f64),
) -> Result<(PathBuf, bool, f64), Failed> {
    let (path, fresh) = super::cut_here(asker, &chosen.details, span)?;
    let as_it_is = |path| Ok((path, fresh, 0.0));
    if chosen.still() {
        return as_it_is(path);
    }
    let long = span.1 - span.0;
    let clean = |path: &Path| cleanest(long, &footage::shots_in(path, &asker.stop));
    let (held, by) = clean(&path);
    let edge = (by == 0.0)
        .then(|| black_ends(&path).or_else(|| ragged(&path)))
        .flatten();
    let Some(by) = edge.or((by != 0.0).then_some(by)) else {
        return as_it_is(path);
    };
    let moved = (span.0 + by, span.1 + by);
    let last = if chosen.until > 0.0 {
        chosen.until.max(span.1) + 0.5
    } else {
        chosen.details.video.duration
    };
    if moved.0 < 0.0 || moved.1 > last {
        return as_it_is(path);
    }
    match super::cut_here(asker, &chosen.details, moved) {
        Ok((other, new))
            if edge.is_some() && ragged(&other).is_none() && black_ends(&other).is_none()
                || edge.is_none() && clean(&other).0 > held + 0.4 =>
        {
            log::info!(
                "footage: {} at {:.1} s is cut {by:+.1} s from there: more of it is one shot",
                chosen.details.video.id,
                span.0
            );
            if fresh {
                super::forget_cut(&path);
            }
            Ok((other, new, by))
        }
        Ok((other, new)) => {
            if new {
                super::forget_cut(&other);
            }
            as_it_is(path)
        }
        Err(None) => Err(None),
        Err(Some(_)) => as_it_is(path),
    }
}

/// How far a scene that begins or ends black is to be moved to be free of it:
/// one of 95 was turned down for its last moment.
fn black_ends(path: &Path) -> Option<f64> {
    /// How often it is looked at, in seconds.
    const EACH: f64 = 0.4;
    let path = path.to_string_lossy();
    let length = concat_host::media::probe(&path).ok()?.duration?;
    if length < 3.0 {
        return None;
    }
    let dark = |at: f64| {
        let at = at.min(length - 0.1);
        (concat_host::media::still_at(&path, at, 64).ok()).map(|frame| is_black(&frame))
    };
    // From both ends inwards, no further than it is black.
    let run = |from: &dyn Fn(f64) -> f64| -> Option<usize> {
        let most = (length / 2.0 / EACH) as usize;
        for nth in 0..most {
            if !dark(from(nth as f64 * EACH))? {
                return Some(nth);
            }
        }
        Some(most)
    };
    past_black(
        length,
        EACH,
        run(&|in_from| in_from)?,
        run(&|in_from| length - 0.1 - in_from)?,
    )
}

/// How far to move what is `length` long where so many looks, `each` seconds
/// apart, from its beginning and from its end are black. Not where both are, or
/// most of it: that is no scene.
fn past_black(length: f64, each: f64, head: usize, tail: usize) -> Option<f64> {
    let by = |looks: usize| looks as f64 * each + 0.2;
    match (head, tail) {
        (0, 0) => None,
        (head, 0) if by(head) < length / 2.0 => Some(by(head)),
        (0, tail) if by(tail) < length / 2.0 => Some(-by(tail)),
        _ => None,
    }
}

/// Whether there is nothing in `frame`: a night has lights in it.
fn is_black(frame: &concat_core::Frame) -> bool {
    /// How bright the brightest hundredth of it may be.
    const LIT: u8 = 36;
    let mut bright: Vec<u8> = (frame.pixels().chunks_exact(4))
        .map(|one| one[..3].iter().copied().max().unwrap_or_default())
        .collect();
    if bright.is_empty() {
        return false;
    }
    let at = bright.len() - 1 - bright.len() / 100;
    *bright.select_nth_unstable(at).1 < LIT
}

/// How far a scene is to be moved for its first or its last moment to be of
/// the shot that the rest of it is; none where they are.
fn ragged(path: &Path) -> Option<f64> {
    /// What of a scene is looked at from either end, in seconds, and how far
    /// it is moved.
    const EDGE: [f64; 3] = [0.04, 0.8, 1.2];
    const BY: f64 = 0.9;
    let path = path.to_string_lossy();
    let length = concat_host::media::probe(&path).ok()?.duration?;
    if length < 3.0 {
        return None;
    }
    let seen = |from: &dyn Fn(f64) -> f64| -> Option<bool> {
        let mut frames = Vec::new();
        for at in EDGE {
            frames.push(concat_host::media::still_at(&path, from(at), 64).ok()?);
        }
        Some(another_shot(&frames[0], &frames[1], &frames[2]))
    };
    if seen(&|at| at)? {
        return Some(BY);
    }
    // The very last picture may not be there to be had.
    seen(&|at| length - 0.1 - at)?.then_some(-BY)
}

/// Whether `edge` is of another shot than the two further in, which are of
/// one: what moves fast is as unlike itself all through.
fn another_shot(
    edge: &concat_core::Frame,
    near: &concat_core::Frame,
    far: &concat_core::Frame,
) -> bool {
    const OTHER: f64 = 42.0;
    const SAME: f64 = 14.0;
    let apart = |one: &concat_core::Frame, other: &concat_core::Frame| -> f64 {
        let whole: u64 = (one.pixels().iter().zip(other.pixels()).enumerate())
            .filter(|(at, _)| at % 4 != 3)
            .map(|(_, (a, b))| u64::from(a.abs_diff(*b)))
            .sum();
        whole as f64 / (one.pixels().len().max(1) as f64 * 0.75)
    };
    apart(edge, near) > OTHER && apart(near, far) < SAME
}

/// A library's film, as small as it is had, to be looked at.
fn glimpsed(asker: &Asker, item: &Item) -> Result<PathBuf, Failed> {
    const SMALL: u32 = 480;
    let (dirs, stop) = (&asker.dirs, &asker.stop);
    match concat_host::stock::fetch(dirs, item, SMALL, true, stop, &mut |_, _| {}) {
        Ok(path) => Ok(path),
        Err(concat_core::Halt::Cancelled) => Err(None),
        Err(concat_core::Halt::Failed(why)) => Err(Some(why)),
    }
}

/// Whether what was seen of `held` is all there is of `span`.
fn within(held: &(f64, f64), span: &(f64, f64)) -> bool {
    span.0 >= held.0 - 0.05 && span.1 <= held.1 + 0.05
}

/// How a shot is framed, and what of it is out of focus.
fn framed(shot: &Shot) -> (Option<Crop>, Option<(Edge, f32)>) {
    match shot {
        Shot::Tube(chosen) => (chosen.details.video.crop, chosen.details.video.soft),
        Shot::Film(..) => (None, None),
    }
}

/// What a passage is to show, in English.
fn worded(task: &Task) -> String {
    let sign = task.signs.split(',').next().unwrap_or_default().trim();
    if task.common && !sign.is_empty() {
        sign.to_owned()
    } else {
        task.sought.en.clone()
    }
}

/// Whether a picture is not even near to `words`, where this machine can
/// tell: it is not worth a place among those looked at.
fn unlike(eye: Option<&Arc<Eye>>, picture: &concat_core::Frame, words: &str) -> bool {
    eye.and_then(|eye| eye.likeness(&[picture], words))
        .is_some_and(|like| like < eye::UNLIKE)
}

/// Where a stretch that was watched begins and ends, and whether it is to
/// be slowed.
#[derive(Clone, Copy)]
struct Spot {
    at: f64,
    until: f64,
    slow: bool,
}

/// Whether the wrong thing was seen for passage `id` near to that moment.
fn is_wrong(wrong: &[(i32, String, f64)], id: i32, (video, at): (&str, f64)) -> bool {
    (wrong.iter()).any(|(task, of, from)| *task == id && of == video && (from - at).abs() < BESIDE)
}

/// Whether a picture may show a passage, and what it is worth: some gates,
/// and only what is through them is weighed. It is to be of the right
/// country, by what is seen and not by what is asked for; the people and
/// the event are to be the right ones, by what is said there or what the
/// video is called; it is to be filmed, and nobody presenting; and it
/// is to be sharp, which was seen to when it was read.
fn weigh(open: &Open, fit: &gemini::Fit, source: &Source, spot: Option<Spot>) -> Option<Offered> {
    let task = &open.task;
    if !fit.clean || fit.fit < FITS || !fit.right {
        return None;
    }
    // Another time of the same thing is another thing.
    let other = |told: &str| {
        let said = format!("{} {}", task.text, task.who);
        let other = (task.sort == Sort::Event)
            .then(|| gemini::other_time(&said, told))
            .flatten();
        if let Some(why) = &other {
            log::info!("footage: passage {}: {told:?} is of {why}", task.id);
        }
        other.is_some()
    };
    let nations = |told: &str| {
        script::of_nation(&task.nation, &fit.nation, told)
            || task.common && script::nations(&fit.nation).is_empty()
    };
    let mut why = tf("footage.fit", &[&fit.fit]);
    let mut worth = fit.fit as i32;
    let mut known = true;
    let shot = match source {
        Source::Films(items) => {
            let item = items.get(fit.frame)?;
            // Nobody in a library's film has a name, and nothing in it is what
            // happened.
            if task.sort == Sort::Event
                || !task.who.trim().is_empty() && !task.common
                || !nations(&item.title)
            {
                return None;
            }
            // Free for anyone to use: first where only the kind matters.
            worth += if open.near == Near::Kind { 8 } else { 0 };
            Shot::Film(
                item.clone(),
                fit.right && fit.fit >= SURELY && open.near == Near::Same,
            )
        }
        Source::Stills(items) => {
            let (item, size) = items.get(fit.frame)?;
            if !fit.right || size.0 < WIDTHS.0 || !nations(&item.title) || other(&item.title) {
                return None;
            }
            let press = item.source == concat_host::stock::Source::Press;
            why = if press {
                format!("{why} · {}", tf("footage.fitPress", &[&item.author]))
            } else {
                format!("{why} · {}", tf("footage.fitStill", &[&item.source.name()]))
            };
            // What moves is better, where it is as right; a place is as well
            // seen in a photograph.
            worth -= if task.sort == Sort::Place { 0 } else { 4 };
            match footage::speaks_of(&task.who, &item.title) {
                Some(name) => {
                    worth += 8;
                    why = format!("{why} · {}", tf("footage.fitCaption", &[&name]));
                }
                None if !task.who.trim().is_empty() && !task.common => {
                    worth -= 12;
                    known = false;
                    why = format!("{why} · {}", tf("footage.fitUnnamed", &[&task.who]));
                }
                None => {}
            }
            if size.0 < WIDTHS.1 {
                worth -= 8;
                why = format!("{why} · {}", tf("footage.fitSmall", &[&size.0, &size.1]));
            }
            match open.told_near() {
                Near::Same => {}
                Near::Akin => why = format!("{why} · {}", t("footage.fitAkin")),
                Near::Kind => why = format!("{why} · {}", t("footage.fitKind")),
            }
            Shot::Tube(Chosen {
                details: Arc::new(photograph(item)?),
                at: 0.0,
                until: 0.0,
                sure: fit.fit >= SURELY && known && open.near == Near::Same,
                why,
            })
        }
        Source::Tube(seen) => {
            let (at, until) = match spot {
                Some(spot) => (spot.at, spot.until),
                None => (*seen.sheet.as_ref()?.moments.get(fit.frame)?, 0.0),
            };
            let video = &seen.details.video;
            let around: Vec<String> = seen.said.iter().map(|said| said.around(at)).collect();
            let told = format!(
                "{} {} {}",
                video.title,
                seen.details.about,
                around.join(" ")
            );
            if !nations(&told) || other(&called(&seen.details)) {
                return None;
            }
            let heard = (seen.said.iter()).find_map(|said| said.speaks(&task.who, at, 30.0));
            let named = || {
                footage::speaks_of(&task.who, &video.title)
                    .or_else(|| footage::speaks_of(&task.who, &seen.details.about))
            };
            if let Some(name) = heard {
                worth += 8;
                why = format!("{why} · {}", tf("footage.fitSaid", &[&name]));
            } else if let Some(name) = named() {
                worth += 4;
                why = format!("{why} · {}", tf("footage.fitNamed", &[&name]));
            } else if !task.who.trim().is_empty() {
                worth -= 12;
                known = task.common;
                if !known {
                    why = format!("{why} · {}", tf("footage.fitUnnamed", &[&task.who]));
                }
            }
            // The less is to be left out of it, the sharper it is.
            worth -= video.crop.map_or(0.0, |crop| (0.926 - crop.part) * 45.0) as i32;
            // And of two as right the one filmed sharper.
            worth -= if seen.details.lines() < 1080 { 3 } else { 0 };
            if until > 0.0 {
                worth += 6;
            }
            match open.told_near() {
                Near::Same => {}
                Near::Akin => why = format!("{why} · {}", t("footage.fitAkin")),
                Near::Kind => why = format!("{why} · {}", t("footage.fitKind")),
            }
            let last = (video.duration - task.each()).max(0.0);
            let mut details = Arc::clone(&seen.details);
            if spot.is_some_and(|spot| spot.slow) {
                Arc::make_mut(&mut details).video.slow = true;
            }
            Shot::Tube(Chosen {
                details,
                at: (at.min(last) * 10.0).round() / 10.0,
                until,
                sure: fit.right && fit.fit >= SURELY && known && open.near == Near::Same,
                why,
            })
        }
    };
    Some(Offered {
        shot,
        worth,
        what: fit.what.clone(),
    })
}

/// What each scene is given, by its places in what it was `offered`: dealt
/// out for all of them together. The one that stands to lose most by
/// waiting chooses first, a video used before is worth less each time, and
/// less still beside the scene it was used in. What is given is noted in
/// `used`.
///
/// Photographs are for `left` seconds in all, the last of them for a little
/// more where that is what it takes: one is not left up for two. And rather
/// one than two in a row.
fn dealt(
    scenes: &[Open],
    offered: &[Vec<Offered>],
    used: &mut Held,
    left: &mut f64,
    often_at: usize,
) -> Vec<Vec<usize>> {
    let mut given: Vec<Vec<usize>> = vec![Vec::new(); scenes.len()];
    let most = scenes.iter().map(|one| one.task.shots.max(1)).max();
    for turn in 0..most.unwrap_or(0) {
        let mut waiting: Vec<usize> = (0..scenes.len())
            .filter(|nth| turn < scenes[*nth].task.shots.max(1))
            // Another scene only for one that has its first.
            .filter(|nth| given[*nth].len() == turn)
            .collect();
        while !waiting.is_empty() {
            let room = *left;
            // What is only like it is not all over the place.
            let most_of = |nth: usize| match scenes[nth].near {
                Near::Same => often_at,
                Near::Akin | Near::Kind => often_at.min(LIKE),
            };
            let ranked = |nth: usize| -> Vec<(i32, usize)> {
                let each = scenes[nth].task.each();
                let beside = |id: &str| {
                    [nth.checked_sub(1), Some(nth + 1)]
                        .into_iter()
                        .flatten()
                        .filter_map(|other| Some((other, given.get(other)?)))
                        .any(|(other, held)| {
                            held.iter().any(|at| offered[other][*at].place().0 == id)
                        })
                };
                let mut found: Vec<(i32, usize)> = (offered[nth].iter().enumerate())
                    .filter(|(at, one)| {
                        !given[nth].contains(at)
                            && free(used, one.place(), each)
                            && !often(used, one.place().0, most_of(nth))
                            && one.reach() >= each * 0.5
                            && (!one.still() || room > 0.5)
                    })
                    .map(|(at, one)| {
                        let id = one.place().0;
                        let before = used.get(id).map_or(0, Vec::len) as i32;
                        let mut worth = one.worth_for(each) - before * 4;
                        if beside(id) {
                            worth -= 4;
                        }
                        let again = (given.iter().zip(offered)).any(|(held, offered)| {
                            held.iter().any(|at| match &offered[*at].shot {
                                Shot::Film(item, _) => one.like_film(&item.title),
                                Shot::Tube(_) => false,
                            })
                        });
                        if again {
                            worth -= AGAIN;
                        }
                        let stills = given[nth].iter().filter(|at| offered[nth][**at].still());
                        if one.still() {
                            worth -= 9 * stills.count() as i32;
                            // Nor a third in a row over passages.
                            let is = |by: isize| {
                                (nth.checked_add_signed(by))
                                    .filter(|other| {
                                        (scenes.get(*other)).is_some_and(|other| {
                                            other.task.id == scenes[nth].task.id + by as i32
                                        })
                                    })
                                    .is_some_and(|other| {
                                        !given[other].is_empty()
                                            && (given[other].iter())
                                                .all(|at| offered[other][*at].still())
                                    })
                            };
                            if is(-1) && is(-2) || is(-1) && is(1) || is(1) && is(2) {
                                worth -= THIRD;
                            }
                        }
                        // One story from one video hangs together.
                        if given[nth]
                            .iter()
                            .any(|at| offered[nth][*at].place().0 == id)
                        {
                            worth += 8;
                        }
                        (worth, at)
                    })
                    .collect();
                found.sort_by_key(|(worth, at)| (std::cmp::Reverse(*worth), *at));
                found
            };
            let next = (waiting.iter().enumerate())
                .map(|(place, nth)| {
                    let found = ranked(*nth);
                    let first = found.first().copied();
                    let lose = match (first, found.get(1)) {
                        (Some(first), Some(second)) => first.0 - second.0,
                        (Some(_), None) => 1000,
                        (None, _) => 2000,
                    };
                    (lose, std::cmp::Reverse(place), first)
                })
                .max_by_key(|(lose, place, _)| (*lose, *place));
            let Some((_, std::cmp::Reverse(place), first)) = next else {
                break;
            };
            let nth = waiting.remove(place);
            if let Some((_, at)) = first {
                let (id, from) = offered[nth][at].place();
                let each = scenes[nth].task.each();
                (used.entry(id.to_owned()).or_default()).push((from, from + each));
                if offered[nth][at].still() {
                    *left -= each;
                }
                given[nth].push(at);
            }
        }
    }
    given
}

/// Chooses for `tasks` by what videos are called and what is said in them.
fn by_words(
    asker: &mut Asker,
    reader: &Reader<'_>,
    mut tasks: Vec<Task>,
    mut used: HashMap<String, Vec<(f64, f64)>>,
    run: u64,
    tell: &(dyn Fn(ScriptMsg) + Sync),
) -> Result<(), Failed> {
    let mut failing = 0;
    for batch in tasks.chunks_mut(BATCH) {
        // Fewer at a time where each search is one of every channel too.
        let mut at = 0;
        while at < batch.len() {
            let wide = match asker.channels.len() {
                0 => hands(),
                1 => 2,
                _ => 1,
            };
            let end = (at + wide).min(batch.len());
            let few = &mut batch[at..end];
            at = end;
            let answers: Vec<_> = std::thread::scope(|scope| {
                let asked: Vec<_> = (few.iter())
                    .map(|task| {
                        let mut own = asker.clone();
                        scope.spawn(move || {
                            if !task.videos.is_empty() {
                                return (Ok(task.videos.clone()), Vec::new());
                            }
                            (or_none(own.tubes(&task.sought)), own.lost)
                        })
                    })
                    .collect();
                asked.into_iter().map(|one| one.join()).collect()
            });
            for (task, answer) in few.iter_mut().zip(answers) {
                let (found, lost) = answer.unwrap_or((Err(None), Vec::new()));
                asker.lose(lost);
                halted(asker)?;
                match found {
                    Ok(videos) => {
                        failing = 0;
                        let finds = videos.iter().cloned().map(Find::Tube).collect();
                        tell(ScriptMsg::Looked(run, task.id, Ok(finds)));
                        task.videos = videos;
                    }
                    Err(why) => {
                        failing += 1;
                        if failing >= FAILING {
                            return Err(why);
                        }
                    }
                }
            }
        }

        for task in batch.iter() {
            let likely = 1 + task.shots.clamp(1, 2);
            let order = ranked(task, &used);
            reader.ahead((order.into_iter().take(likely)).map(|at| hoped(task, at)));
        }
        for task in batch.iter() {
            let each = task.sought.seconds / task.shots.max(1) as f64;
            let mut scenes: Vec<Chosen> = Vec::new();
            let mut others: Vec<Chosen> = Vec::new();
            for _ in 0..task.shots.max(1) {
                let mut order = ranked(task, &used);
                // Another video before another part of the same one.
                let shown = |at: &usize| {
                    (scenes.iter()).any(|one| one.details.video.id == task.videos[*at].id)
                };
                order.sort_by_key(shown);
                let mut found = choose(asker, reader, task, each, &order, &used)?.into_iter();
                let Some(one) = found.next() else {
                    break;
                };
                others.extend(found);
                // One more that may not fit is worse than the first held.
                if !scenes.is_empty() && !one.sure {
                    break;
                }
                (used.entry(one.details.video.id.clone()).or_default())
                    .push((one.at, one.at + each));
                scenes.push(one);
            }
            let mut ids: HashSet<String> = (scenes.iter())
                .map(|one| one.details.video.id.clone())
                .collect();
            others.sort_by_key(|one| !one.sure);
            others.retain(|one| ids.insert(one.details.video.id.clone()));
            others.truncate(SPARES);
            let settled = if scenes.is_empty() {
                asker
                    .film(&task.sought)
                    .map_or(Settled::Nothing, |item| Settled::Free(item, false))
            } else {
                Settled::Found(scenes.remove(0), scenes, others)
            };
            halted(asker)?;
            tell(ScriptMsg::Settled(run, task.id, settled));
        }
    }
    Ok(())
}

/// YouTube turning everyone away is no end of it: nothing was found there,
/// and the papers, the photographs and the words are left.
fn or_none(found: Result<Vec<Video>, Failed>) -> Result<Vec<Video>, Failed> {
    match found {
        Err(Some(why)) if why == t("footage.verify") => Ok(Vec::new()),
        found => found,
    }
}

fn halted(asker: &Asker) -> Result<(), Failed> {
    if asker.stop.load(Ordering::Relaxed) {
        return Err(None);
    }
    Ok(())
}

/// The places of a passage's videos in the order they are worth reading.
fn ranked(task: &Task, used: &HashMap<String, Vec<(f64, f64)>>) -> Vec<usize> {
    let words = task.sought.spoken(2);
    let mut order: Vec<usize> = (0..task.videos.len())
        .filter(|at| task.videos[*at].duration > task.sought.seconds)
        .collect();
    order.sort_by_key(|at| {
        let video = &task.videos[*at];
        let named = (words.iter())
            .map(|(tongue, words)| footage::named(&video.title, words, *tongue))
            .max()
            .unwrap_or(0);
        (
            used.get(&video.id).map_or(0, Vec::len) >= OFTEN,
            // What YouTube put first breaks a tie: the order it came in.
            1000 - named.min(1000),
        )
    });
    order
}

fn hoped(task: &Task, at: usize) -> Hoped {
    Hoped {
        video: task.videos[at].clone(),
        words: task.sought.spoken(2),
        texts: vec![task.text.clone()],
        who: task.who.clone(),
    }
}

/// Reads the videos of a passage in `order` until one says its words, and
/// says where: the best first, then what could stand in for it. An error is
/// YouTube turning everything away.
fn choose(
    asker: &Asker,
    reader: &Reader<'_>,
    task: &Task,
    seconds: f64,
    order: &[usize],
    used: &HashMap<String, Vec<(f64, f64)>>,
) -> Result<Vec<Chosen>, Failed> {
    let words = task.sought.spoken(2);
    let mut said: Vec<(usize, Chosen)> = Vec::new();
    let mut spare: Vec<Chosen> = Vec::new();
    for (turn, pair) in order[..order.len().min(READ)].chunks(2).enumerate() {
        halted(asker)?;
        let videos: Vec<Hoped> = pair.iter().map(|at| hoped(task, *at)).collect();
        for (nth, seen) in reader.read(&videos)?.into_iter().enumerate() {
            // What a video's own page says of it, which a list may not.
            let usable =
                |seen: &Arc<Seen>| asker.takes(&seen.details) && seen.details.lines() >= LINES;
            let Some(seen) = seen.filter(usable) else {
                continue;
            };
            let taken: Vec<(f64, f64)> = (used.get(&seen.details.video.id).into_iter().flatten())
                .map(|(from, to)| (from - APART, to + APART))
                .collect();
            let chosen = |at: f64, sure: bool| Chosen {
                details: Arc::clone(&seen.details),
                at,
                until: 0.0,
                sure,
                why: String::new(),
            };
            match place(&seen, &words, &task.text, seconds, &taken) {
                (Some((at, score)), _) => {
                    // One lower in the order has to say more to be taken.
                    let score = score.saturating_sub((turn * 2 + nth) * 60).max(1);
                    said.push((score, chosen(at, true)));
                }
                // Its name at least is to speak of it: one that does not
                // was found by a word or two, and shows something else.
                (None, Some(at))
                    if words.iter().any(|(tongue, words)| {
                        footage::names(&seen.details.video.title, words, *tongue)
                    }) =>
                {
                    spare.push(chosen(at, false));
                }
                _ => {}
            }
        }
        if said.iter().any(|(score, _)| *score >= 900) {
            break;
        }
    }
    // The first of two alike stays first.
    said.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    Ok((said.into_iter().map(|(_, chosen)| chosen))
        .chain(spare)
        .collect())
}

/// Where in a video the words are said, and how well; and where to cut it
/// if they are not: what is played again most, else a little way in.
fn place(
    seen: &Seen,
    words: &[(Tongue, String)],
    text: &str,
    seconds: f64,
    taken: &[(f64, f64)],
) -> (Option<(f64, usize)>, Option<f64>) {
    let length = seen.details.video.duration;
    let last = (length - seconds).max(0.0);
    let round = |at: f64| (at.clamp(0.0, last) * 10.0).round() / 10.0;
    let free = |at: &f64| (taken.iter()).all(|(from, to)| *at >= *to || at + seconds <= *from);
    let said = (words.iter())
        .filter_map(|(tongue, words)| {
            let said = seen.said.iter().find(|said| said.tongue == *tongue)?;
            said.moment(words, text, seconds, taken)
        })
        .map(|(at, score)| (round(at), score))
        .filter(|(at, _)| free(at))
        .max_by_key(|(_, score)| *score);
    let peaks = footage::peaks(&seen.details.heat, length, 8, seconds);
    let other = (peaks.iter().map(|(start, _)| *start))
        .chain([0.1, 0.3, 0.5, 0.7].map(|part| length * part))
        .map(round)
        .find(free);
    (said, other)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(id: &str, title: &str) -> Video {
        Video {
            id: id.into(),
            title: title.into(),
            duration: 100.0,
            ..Video::default()
        }
    }

    #[test]
    fn only_a_name_of_its_own_is_looked_for_by_itself() {
        assert_eq!(named("Marco Rubio, Hoa Kỳ"), Some("Marco Rubio"));
        assert_eq!(
            named("ngoại trưởng, Miguel Díaz-Canel"),
            Some("Miguel Díaz-Canel")
        );
        for who in ["", "Hoa Kỳ", "ngoại trưởng Mỹ", "Rubio", "Đại hội 13"] {
            assert_eq!(named(who), None, "{who}");
        }
        let mut one = open(1, "ngoại trưởng phát biểu", "Marco Rubio, Hoa Kỳ");
        portray(&mut one);
        assert!(one.task.any_day && one.task.sought.vi == "Marco Rubio");
        assert_eq!(one.task.who, "Marco Rubio");
    }

    #[test]
    fn what_is_bound_is_not_let_go_of() {
        let mut one = open(1, "Trump gặp Rubio", "Marco Rubio, Mar-a-Lago");
        one.task.nation = "Hoa Kỳ".into();
        one.must = Must::of(&one.task);
        // Other words for it named nobody.
        one.task.who = String::new();
        one.must.hold(&mut one.task);
        assert_eq!(one.task.who, "Marco Rubio, Mar-a-Lago");
        assert!(one.must.told().contains("Hoa Kỳ"));
        // What is said is no name, nor is a country: other words may do.
        for (name, own) in [
            ("chấm dứt", false),
            ("Việt Nam Nhật Bản", false),
            ("Tàu ngầm", false),
            ("Kursk", true),
            ("tàu Kursk", true),
            ("Marco Rubio", true),
        ] {
            assert_eq!(own_name(name), own, "{name}");
        }
        // What names nobody may be shown by whatever says it.
        one.must = Must::default();
        one.task.who = "chợ Bến Thành".into();
        one.must.hold(&mut one.task);
        assert_eq!(one.task.who, "chợ Bến Thành");
    }

    #[test]
    fn every_shot_of_a_scene_is_looked_at() {
        // An advertisement of a second between two that are looked at.
        let at = looked_at(12.0, &[6.0, 7.0]);
        assert!(at.iter().any(|at| (6.0..7.0).contains(at)), "{at:?}");
        assert_eq!(looked_at(6.0, &[]).len(), 3);
        // A camera's flash is no other shot.
        assert_eq!(stretches(10.0, &[4.0, 4.1]), [(0.0, 10.0)]);
        assert_eq!(cleanest(10.0, &[]), (10.0, 0.0));
        let (long, by) = cleanest(10.0, &[3.0]);
        assert!((long - 7.0).abs() < 1e-6 && (by - 3.12).abs() < 1e-6);
        assert!(cleanest(10.0, &[8.0]).1 < 0.0);
    }

    #[test]
    fn a_page_is_up_for_part_of_a_long_passage() {
        assert_eq!(paged_for(9.0), 9.0);
        assert!(paged_for(PAGED) <= PAGES.1);
    }

    #[test]
    fn an_edge_of_another_shot_is_known_and_what_moves_is_not() {
        let all =
            |value: u8| concat_core::Frame::from_rgba(4, 4, vec![value; 64]).expect("a picture");
        assert!(another_shot(&all(250), &all(90), &all(94)));
        assert!(!another_shot(&all(100), &all(90), &all(94)));
        assert!(!another_shot(&all(250), &all(90), &all(160)), "it moves");
    }

    #[test]
    fn youtube_turning_everyone_away_is_no_end() {
        let shut = or_none(Err(Some(t("footage.verify"))));
        assert!(shut.is_ok_and(|videos| videos.is_empty()));
        assert!(or_none(Err(Some("another".into()))).is_err());
        assert!(or_none(Err(None)).is_err(), "stopped is stopped");
        assert_eq!(
            or_none(Ok(vec![video("a", "b")])).map(|all| all.len()),
            Ok(1)
        );
    }

    #[test]
    fn the_likeliest_are_read_first_and_one_used_often_last() {
        let task = Task {
            id: 1,
            text: String::new(),
            see: String::new(),
            common: false,
            sort: Sort::Event,
            who: String::new(),
            nation: String::new(),
            signs: String::new(),
            never: String::new(),
            level: Level::Middle,
            early: false,
            opens: false,
            front: false,
            steered: false,
            stands: None,
            any_day: false,
            shots: 1,
            sought: Sought {
                vi: "tàu sân bay Mỹ, Biển Đỏ".into(),
                en: String::new(),
                seconds: 5.0,
            },
            videos: vec![
                video("a", "Nhạc trẻ hay nhất"),
                video("b", "Tàu sân bay Mỹ rời cảng"),
                video("c", "Tàu sân bay Mỹ vào Biển Đỏ"),
                Video {
                    duration: 3.0,
                    ..video("d", "Tàu sân bay Mỹ vào Biển Đỏ")
                },
            ],
        };
        let mut used = HashMap::new();
        assert_eq!(
            ranked(&task, &used),
            [2, 1, 0],
            "by name; the short one is out"
        );
        used.insert("c".to_owned(), vec![(0.0, 5.0); OFTEN]);
        assert_eq!(ranked(&task, &used), [1, 0, 2]);
    }

    fn task_of(id: i32, vi: &str, who: &str) -> Task {
        Task {
            id,
            text: String::new(),
            see: String::new(),
            common: false,
            sort: Sort::Event,
            who: who.into(),
            nation: String::new(),
            signs: String::new(),
            never: String::new(),
            level: Level::Middle,
            early: false,
            opens: false,
            front: false,
            steered: false,
            stands: None,
            any_day: false,
            shots: 1,
            sought: Sought {
                vi: vi.into(),
                en: String::new(),
                seconds: 5.0,
            },
            videos: Vec::new(),
        }
    }

    fn open(id: i32, vi: &str, who: &str) -> Open {
        Open {
            task: task_of(id, vi, who),
            near: Near::Same,
            tried: Vec::new(),
            titles: Vec::new(),
            plan: gemini::Plan::default(),
            ideas: VecDeque::new(),
            papered: false,
            trued: false,
            must: Must::default(),
            own: Task {
                see: String::new(),
                ..task_of(id, vi, who)
            },
        }
    }

    #[test]
    fn what_was_seen_and_right_is_not_seen_again() {
        // The same, or less of it; not what goes on for longer.
        assert!(within(&(10.0, 15.7), &(10.0, 15.7)));
        assert!(within(&(10.0, 15.7), &(10.0, 13.8)));
        assert!(!within(&(10.0, 15.7), &(10.0, 21.4)));
        assert!(!within(&(10.0, 15.7), &(8.0, 13.7)));
    }

    #[test]
    fn a_fault_of_a_whole_video_takes_two_to_say_so() {
        let mut faults = Faults::default();
        faults.told(1, "a", true, false);
        faults.told(1, "a", true, false);
        assert!(!faults.bars("a", Sort::Event), "one passage, however often");
        faults.told(4, "a", true, false);
        assert!(faults.bars("a", Sort::Event) && faults.bars("a", Sort::Thing));
        // Of another time: a place in it is still that place.
        faults.told(2, "b", false, true);
        faults.told(3, "b", false, true);
        assert!(faults.bars("b", Sort::Event) && !faults.bars("b", Sort::Place));
        assert!(!faults.bars("c", Sort::Event));
        // By its name alone: one scene, which may be looked at once more.
        assert!(faults.alone("d", 1, 12.0) && faults.alone("d", 1, 12.0));
        assert!(!faults.alone("d", 2, 40.0) && !faults.alone("d", 1, 40.0));
    }

    #[test]
    fn a_passage_with_no_picture_of_its_own_shows_what_the_whole_is_of() {
        let idea = |vi: &str| gemini::Idea {
            see: format!("thấy {vi}"),
            vi: vi.into(),
            en: "blue whale".into(),
        };
        let mut all = vec![open(1, "cộng đồng mạng", "ai đó"), open(2, "biển", "")];
        all[0].task.front = true;
        steer(
            &mut all,
            gemini::Directed {
                name: "Cá voi xanh".into(),
                looks: "thú biển rất lớn".into(),
                steers: vec![
                    Some(gemini::Steer {
                        ideas: vec![idea("cá voi nổi lên"), idea("cá voi lặn")],
                        paper: "cá voi xanh".into(),
                        ..gemini::Steer::default()
                    }),
                    None,
                ],
                ..gemini::Directed::default()
            },
        );
        assert_eq!(all[0].task.sought.vi, "cá voi nổi lên");
        assert!(all[0].task.steered && all[0].task.who.is_empty());
        assert_eq!(all[0].ideas.len(), 1);
        assert!(all[0].plan.first && all[0].plan.introduces == ["Cá voi xanh"]);
        assert_eq!(all[1].task.sought.vi, "biển");
        assert!(!all[1].task.steered);
        let names = &all[0].plan.introduces;
        assert!(has_name("Lần đầu thấy cá voi xanh ở gần bờ", names));
        assert!(!has_name("Cá voi xám nổi lên", names));
    }

    fn details(id: &str, title: &str) -> Arc<Details> {
        let mut details = Details::sample(100.0);
        details.video = video(id, title);
        Arc::new(details)
    }

    fn offered(id: &str, at: f64, worth: i32) -> Offered {
        Offered {
            shot: Shot::Tube(Chosen {
                details: details(id, ""),
                at,
                until: 0.0,
                sure: true,
                why: String::new(),
            }),
            worth,
            what: String::new(),
        }
    }

    #[test]
    fn scenes_of_one_thing_are_looked_for_once() {
        let mut open: Vec<Open> = (0..30).map(|id| open(id, "cảng, tàu hàng", "")).collect();
        open.extend((30..34).map(|id| self::open(id, "Tô Lâm thăm Nhật Bản", "")));
        open.push(self::open(34, "cảng, tàu hàng", ""));
        let topics = topics(open);
        assert_eq!(topics.len(), 2);
        assert_eq!((topics[0].scenes.len(), topics[0].most()), (31, 5));
        assert_eq!(topics[1].most(), 5);
        // Small ones share a question, and the first lot is a small one.
        let many: Vec<Open> = (0..40)
            .map(|id| self::open(id, &format!("chủ đề {}", id / 3), ""))
            .collect();
        let lots = lots(self::topics(many));
        let sizes: Vec<usize> = (lots.iter())
            .map(|lot| lot.iter().map(|topic| topic.scenes.len()).sum())
            .collect();
        assert_eq!(sizes.iter().sum::<usize>(), 40);
        assert!(sizes[0] <= CUT + 2, "{sizes:?}");
        assert!(sizes.iter().all(|size| *size <= SCENES), "{sizes:?}");
        assert!(sizes.len() <= 7, "{sizes:?}");
    }

    #[test]
    fn films_of_one_thing_are_told_by_their_labels() {
        assert!(alike(
            "typing, keyboard, laptop",
            "keyboard, typing, hands, office"
        ));
        assert!(!alike("cargo ship, sea", "sea, sunset, beach"));
        assert!(!alike("ship", "ship"), "one label says too little");
    }

    #[test]
    fn a_picture_is_dealt_to_the_scene_that_needs_it_more() {
        let scenes = [open(1, "", ""), open(2, "", ""), open(3, "", "")];
        let all = [
            // Likes the first best, and has as good a one.
            vec![offered("a", 10.0, 90), offered("b", 10.0, 88)],
            // Has no other.
            vec![offered("a", 11.0, 80)],
            Vec::new(),
        ];
        let mut used = HashMap::new();
        assert_eq!(
            dealt(&scenes, &all, &mut used, &mut 1e9, OFTEN),
            [vec![1], vec![0], vec![]]
        );
        assert_eq!(used["a"], [(11.0, 16.0)]);
        // The next is of another video where it can be.
        let all = [
            vec![offered("c", 10.0, 90)],
            vec![offered("c", 40.0, 85), offered("d", 10.0, 75)],
            vec![offered("a", 12.0, 99), offered("c", 70.0, 60)],
        ];
        assert_eq!(
            dealt(&scenes, &all, &mut used, &mut 1e9, OFTEN),
            [vec![0], vec![1], vec![1]],
            "and none twice"
        );
    }

    #[test]
    fn a_long_passage_is_dealt_two_scenes_that_are_not_one() {
        let mut long = open(1, "", "");
        long.task.shots = 2;
        long.task.sought.seconds = 12.0;
        let all = [vec![
            offered("a", 10.0, 90),
            offered("a", 12.0, 89),
            offered("b", 30.0, 60),
        ]];
        let given = dealt(&[long], &all, &mut HashMap::new(), &mut 1e9, OFTEN);
        assert_eq!(given, [vec![0, 2]]);
    }

    #[test]
    fn the_wrong_people_and_a_presenter_are_out_however_well_they_fit() {
        let source = |title: &str| {
            Source::Tube(Arc::new(Seen {
                details: details("v", title),
                said: Vec::new(),
                sheet: Some(Arc::new(Sheet {
                    jpeg: Vec::new(),
                    moments: vec![5.0, 98.0],
                })),
            }))
        };
        let fit = |fit: u32, right: bool, clean: bool| gemini::Fit {
            sheet: 0,
            frame: 1,
            fit,
            right,
            clean,
            nation: String::new(),
            what: String::new(),
        };
        let one = open(1, "", "Phan Văn Giang");
        let of = source("Đại tướng Phan Văn Giang hội đàm tại Tokyo");
        let sure = |found: Option<Offered>| match found.expect("through").shot {
            Shot::Tube(chosen) => (chosen.sure, chosen.at),
            Shot::Film(..) => panic!("a film"),
        };
        assert!(weigh(&one, &fit(99, false, true), &of, None).is_none());
        assert!(weigh(&one, &fit(99, true, false), &of, None).is_none());
        assert!(weigh(&one, &fit(30, true, true), &of, None).is_none());
        assert_eq!(
            sure(weigh(&one, &fit(80, true, true), &of, None)),
            (true, 95.0)
        );
        assert!(
            !sure(weigh(&one, &fit(50, true, true), &of, None)).0,
            "so so"
        );
        // Nothing says who it is: used, and said to be looked at.
        let other = source("Tin thời sự tối nay");
        let found = weigh(&one, &fit(80, true, true), &other, None);
        assert!(found.as_ref().expect("through").worth < 80);
        assert!(!sure(found).0);
        // From another day, it is never certain.
        let mut akin = open(1, "", "");
        akin.near = Near::Akin;
        assert!(!sure(weigh(&akin, &fit(95, true, true), &of, None)).0);
    }

    fn seen(id: &str, title: &str) -> Arc<Seen> {
        Arc::new(Seen {
            details: details(id, title),
            said: Vec::new(),
            sheet: None,
        })
    }

    fn stretch(from: f64, to: f64, nation: &str) -> gemini::Stretch {
        gemini::Stretch {
            film: 0,
            from,
            to,
            fit: gemini::Fit {
                sheet: 0,
                frame: 0,
                fit: 85,
                right: true,
                clean: true,
                nation: nation.into(),
                what: String::new(),
            },
            calm: true,
            what: String::new(),
        }
    }

    #[test]
    fn another_country_is_out_however_right_it_is_said_to_be() {
        let mut one = open(1, "", "");
        one.task.nation = "Nhật Bản".into();
        let tin = seen("v", "Tin quốc tế");
        let count = |nation: &str| windows(&one, &stretch(10.0, 20.0, nation), &tin, true).len();
        assert_eq!(count("Nhật Bản, Việt Nam"), 1);
        assert_eq!(count("Trung Quốc"), 0);
        assert_eq!(count("Mỹ, Việt Nam"), 0);
    }

    #[test]
    fn a_long_stretch_is_one_piece_or_several() {
        let mut one = open(1, "", "");
        one.task.sought.seconds = 18.0;
        one.task.shots = 2;
        let tin = seen("v", "Tin");
        let found = windows(&one, &stretch(10.0, 32.0, ""), &tin, true);
        // Nine seconds each, and the first of them is good for all.
        assert_eq!(found.len(), 2);
        assert_eq!(pieces(&one.task, &found), 1);
        let Shot::Tube(chosen) = &found[0].shot else {
            panic!("a film");
        };
        assert_eq!((chosen.at, chosen.until), (10.8, 32.0));
        assert!(chosen.details.video.slow, "scenery");
        let found = windows(&one, &stretch(10.0, 60.0, ""), &tin, false);
        assert_eq!(found.len(), 4);
        // Short ones are more of them.
        let short = [0.0, 20.0, 40.0].map(|at| offered("a", at, 80));
        one.task.sought.seconds = 21.0;
        assert_eq!(pieces(&one.task, &short), 3);
        assert_eq!(pieces(&one.task, &[]), 2);
    }

    fn still(id: &str, title: &str) -> Item {
        Item {
            id: id.into(),
            source: concat_host::stock::Source::Press,
            kind: concat_host::stock::Kind::Photo,
            title: title.into(),
            author: "bao.vn".into(),
            license: String::new(),
            page: "https://bao.vn/a".into(),
            duration: 0.0,
            width: 0,
            height: 0,
            thumb: "https://bao.vn/a.jpg".into(),
            files: vec![concat_host::stock::File {
                lines: 0,
                url: "https://bao.vn/a.jpg".into(),
            }],
            listing: String::new(),
        }
    }

    #[test]
    fn a_photograph_does_where_it_is_right_and_there_is_room() {
        let one = open(1, "", "Phan Văn Giang");
        let fit = |right: bool| gemini::Fit {
            sheet: 0,
            frame: 0,
            fit: 90,
            right,
            clean: true,
            nation: String::new(),
            what: String::new(),
        };
        let of = |title: &str, width: u32| {
            Source::Stills(vec![(still("p", title), (width, width * 2 / 3))])
        };
        let named = of("Đại tướng Phan Văn Giang tại Tokyo", 2400);
        assert!(weigh(&one, &fit(false), &named, None).is_none());
        let good = weigh(&one, &fit(true), &named, None).expect("through");
        assert!(good.still() && good.reach() == STILL);
        let small = weigh(&one, &fit(true), &of("Phan Văn Giang", 1200), None).expect("through");
        assert!(small.worth < good.worth);
        assert!(weigh(&one, &fit(true), &of("Phan Văn Giang", 600), None).is_none());
        // Five seconds, where there is room for none, and for some.
        let all = [vec![good]];
        let scenes = [one];
        let mut left = 0.0;
        let none = dealt(&scenes, &all, &mut HashMap::new(), &mut left, OFTEN);
        assert_eq!(none, [Vec::<usize>::new()]);
        left = 6.0;
        assert_eq!(
            dealt(&scenes, &all, &mut HashMap::new(), &mut left, OFTEN),
            [vec![0]]
        );
        assert_eq!(left, 1.0);
    }

    #[test]
    fn what_was_seen_is_kept_for_another_time() {
        let root = std::env::temp_dir().join(format!("concat-watched-{}", std::process::id()));
        let dirs = AppDirs::under(&root);
        let told = |from: f64, what: &str| gemini::Stretch {
            what: what.into(),
            ..stretch(from, from + 20.0, "Nhật Bản")
        };
        let all = [
            told(5.0, "bắt tay"),
            told(6.0, "bắt tay nữa"),
            told(50.0, ""),
        ];
        remember(&dirs, "v", all.iter());
        remember(&dirs, "v", [told(40.0, "ký kết")].iter());
        let held: Vec<String> = (remembered(&dirs, "v").into_iter())
            .map(|one| one.what)
            .collect();
        assert_eq!(held, ["bắt tay", "ký kết"]);
        assert!(remembered(&dirs, "other").is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn no_video_is_used_more_than_three_times() {
        let scenes: Vec<Open> = (1..=5).map(|id| open(id, "", "")).collect();
        let all: Vec<Vec<Offered>> = (0..5)
            .map(|nth| vec![offered("a", nth as f64 * 15.0, 90)])
            .collect();
        let dealt = dealt(&scenes, &all, &mut HashMap::new(), &mut 1e9, OFTEN);
        assert_eq!(
            dealt.iter().filter(|given| !given.is_empty()).count(),
            OFTEN
        );
    }

    #[test]
    fn a_cut_turned_down_is_not_counted_as_used() {
        let mut held = Held::new();
        held.insert("a".into(), vec![(10.0, 15.0), (40.0, 45.0), (70.0, 75.0)]);
        assert!(often(&held, "a", 3) && !free(&held, ("a", 40.0), 5.0));
        released(&mut held, "a", 40.0);
        assert!(!often(&held, "a", 3) && free(&held, ("a", 40.0), 5.0));
        released(&mut held, "a", 41.0);
        released(&mut held, "b", 1.0);
        assert_eq!(held["a"], [(10.0, 15.0), (70.0, 75.0)]);
    }

    #[test]
    fn two_who_are_named_are_told_apart_by_more() {
        let near = Near::Same;
        assert_eq!(one_scene(("Trump", ""), near), eye::ONE_SCENE);
        assert_eq!(one_scene(("Trump, Rubio", "rubio"), near), eye::ONE_SCENE);
        assert_eq!(one_scene(("Putin", "Lavrov"), near), eye::ONE_PICTURE);
        assert_eq!(one_scene(("", ""), Near::Kind), eye::ONE_PICTURE);
    }

    #[test]
    fn what_looks_alike_comes_again_only_far_off_and_not_for_long() {
        assert_eq!(in_the_way(&[], 20, false), None);
        assert_eq!(in_the_way(&[3], 20, false), Some(3));
        assert_eq!(in_the_way(&[3], 20, true), None);
        assert_eq!(in_the_way(&[3, 14], 20, true), Some(14));
        assert_eq!(in_the_way(&[1, 9, 40], 20, true), Some(1));
    }

    #[test]
    fn a_video_of_one_room_is_not_cut_again_and_again() {
        let one = |id: i32, of: &str, at: f64| (id, of.to_owned(), at);
        let mut doubles = vec![
            one(1, "room", 3.0),
            one(2, "room", 9.0),
            one(2, "photo", 0.0),
        ];
        let spent = all_alike(&doubles);
        assert!(spent.contains(&("photo".to_owned(), true)));
        assert!(!spent.contains(&("room".to_owned(), false)));
        doubles.push(one(5, "room", 30.0));
        assert!(all_alike(&doubles).contains(&("room".to_owned(), false)));
    }

    #[test]
    fn a_paper_opens_it_whatever_was_answered() {
        let begun = |id: i32, seconds: f64| {
            let mut one = open(id, "cảng La Habana, tàu Mỹ", "");
            one.task.front = true;
            one.task.sought.seconds = seconds;
            one
        };
        // Nobody said a word of papers: the first there is time for has one.
        let mut all = vec![begun(1, 3.0), begun(2, 6.0), begun(3, 7.0)];
        paper_to_open(&mut all);
        let first = |all: &[Open]| all.iter().map(|one| one.plan.first).collect::<Vec<_>>();
        assert_eq!(first(&all), [false, true, false]);
        assert_eq!(all[1].plan.paper, "cảng La Habana  tàu Mỹ");
        // Where one was thought of that one is it, and it is not two.
        let mut all = vec![begun(1, 6.0), begun(2, 6.0)];
        all[1].plan.paper = "La Habana".to_owned();
        paper_to_open(&mut all);
        assert_eq!(first(&all), [false, true]);
        paper_to_open(&mut all);
        assert_eq!(first(&all), [false, true]);
        // After the opening there is none, whatever was thought of.
        let mut all = vec![open(20, "cảng", "")];
        all[0].task.sought.seconds = 6.0;
        paper_to_open(&mut all);
        assert_eq!(first(&all), [false]);
    }

    #[test]
    fn a_piece_is_shown_twice_and_no_words_twice() {
        let mut paged = Vec::new();
        assert!(marked(&mut paged, "a", "one"));
        assert!(!marked(&mut paged, "a", "one"));
        assert!(marked(&mut paged, "a", "two"));
        assert!(!marked(&mut paged, "a", "three"), "enough of it");
        assert!(marked(&mut paged, "b", "three"), "it was never up");
    }

    #[test]
    fn pages_of_papers_are_three_at_the_most() {
        assert_eq!([20.0, 95.0, 300.0, 1200.0].map(pages_for), [1, 2, 3, 3]);
    }

    fn photo() -> Video {
        let of = photograph(&still("p", "bến cảng")).expect("a photograph");
        of.video
    }

    #[test]
    fn no_words_are_up_for_longer_than_seven_seconds() {
        let said = || {
            Card::spoken(
                "Ông nói hôm qua tại đây, mọi người đã dọn dẹp, dựng lại chợ, mở lại trường",
            )
        };
        for seconds in [4.0, 7.0, 7.1, 13.9, 14.2, 20.0, 29.0] {
            for photo in [None, Some(photo())] {
                let photos: Vec<Video> = photo.clone().into_iter().collect();
                let laid = laid_out(said().expect("words"), said(), &photos, seconds);
                // Words stand on a photograph wherever there is one.
                assert!(
                    (laid.iter()).all(|one| {
                        let still = one.video.still.as_ref().expect("a still");
                        still.url.is_empty() == photos.is_empty()
                    }),
                    "{seconds} s"
                );
                let each = seconds / laid.len() as f64;
                assert!(each <= CARDS + 0.1, "{seconds} s in {} parts", laid.len());
                // What is counted is what is shown.
                let words = (laid.iter())
                    .filter_map(|one| one.video.still.as_ref()?.card.as_ref())
                    .count() as f64;
                let counted = if photo.is_some() {
                    of_words(seconds)
                } else {
                    seconds
                };
                assert!((words * each - counted).abs() < 0.1, "{seconds} s");
            }
        }
        // Its own card first, then the photograph, then what is said by then.
        let own = Card::Dates {
            points: vec![("2020".into(), "mở".into()), ("2024".into(), "đóng".into())],
        };
        let laid = laid_out(own.clone(), said(), &[photo()], 20.0);
        let cards: Vec<_> = (laid.iter())
            .map(|one| {
                one.video
                    .still
                    .as_ref()
                    .and_then(|still| still.card.clone())
            })
            .collect();
        assert_eq!(cards.len(), 3);
        assert!(cards[1].is_none() && matches!(cards[2], Some(Card::Lines { .. })));
    }

    #[test]
    fn what_a_passage_says_itself_is_not_steered_away() {
        let steer = |see: &str, who: &str| {
            Some(gemini::Steer {
                ideas: vec![gemini::Idea {
                    see: see.into(),
                    vi: see.into(),
                    en: String::new(),
                }],
                who: who.into(),
                ..gemini::Steer::default()
            })
        };
        let mut open = vec![open(1, "a", "Lê Văn An"), open(2, "b", "")];
        open[0].task.text = "Ông An nói sẽ còn họp.".into();
        open[1].task.text = "Giới quan sát thì nghi ngờ.".into();
        open[1].task.see = "các nhà quan sát tranh luận".into();
        for one in &mut open {
            one.own = one.task.clone();
        }
        let directed = gemini::Directed {
            name: "Cảng Xanh".into(),
            steers: vec![steer("cảng", "Cảng Xanh"), steer("cảng", "Cảng Xanh")],
            ..gemini::Directed::default()
        };
        super::steer(&mut open, directed);
        assert_eq!(open[0].task.who, "Lê Văn An", "its own words name him");
        assert!(!open[0].task.steered);
        assert!(open[1].task.steered && open[1].task.see == "cảng");
        // Where that is not to be had it asks for its own again.
        open[1].come_back();
        assert_eq!(open[1].task.see, "các nhà quan sát tranh luận");
        assert!(open[1].task.who.is_empty() && !open[1].task.steered);
    }

    #[test]
    fn only_a_scene_there_is_reason_to_is_looked_at_once_more() {
        let chosen = |details: Details, sure: bool, why: &str| Chosen {
            details: Arc::new(details),
            at: 0.0,
            until: 0.0,
            sure,
            why: why.into(),
        };
        let film = || (*details("v", "")).clone();
        let words = || carded(Card::spoken("một hai ba bốn").expect("words"), None);
        let mut task = task_of(1, "", "");
        let good = chosen(film(), true, "đúng");
        assert_eq!(risk_of(&task, &good, &[], false), None);
        assert_eq!(risk_of(&task, &good, &[], true), Some(Risk::Doubted));
        let small = chosen(film(), false, "đúng");
        assert_eq!(risk_of(&task, &small, &[], false), Some(Risk::Unsure));
        let nearly = chosen(film(), false, &t("footage.fitNearly"));
        assert_eq!(risk_of(&task, &nearly, &[], false), Some(Risk::Known));
        assert_eq!(risk_of(&task, &chosen(words(), false, ""), &[], true), None);
        task.steered = true;
        assert_eq!(risk_of(&task, &good, &[], false), Some(Risk::Steered));
        assert_eq!(a_few((0..9).collect(), 3), [1, 4, 7]);
        assert_eq!(a_few((0..9).collect(), 1), [4]);
        assert_eq!(a_few(vec![1, 2], 3), [1, 2]);
    }

    #[test]
    fn what_is_left_is_parted_all_over_it() {
        // Twenty in a row, and room for five: none of it is without.
        let row: Vec<(i32, f64)> = (1..=20).map(|id| (id, 6.0)).collect();
        let mut few = share(&row, 5);
        few.sort_unstable();
        assert_eq!(few.len(), 5);
        assert!(few[0] <= 5 && few[4] >= 15, "{few:?}");
        let mut ends = vec![0];
        ends.extend(&few);
        ends.push(21);
        assert!(ends.windows(2).all(|two| two[1] - two[0] <= 6), "{few:?}");
        // A row is parted before one that stands alone has its turn.
        let some = [(1, 5.0), (7, 5.0), (8, 5.0), (9, 5.0), (12, 5.0)];
        assert_eq!(share(&some, 1), [8]);
        let mut all = share(&some, 99);
        all.sort_unstable();
        assert_eq!(all, [1, 7, 8, 9, 12], "each once");
        assert!(share(&[], 3).is_empty() && share(&some, 0).is_empty());
    }

    #[test]
    fn there_is_for_as_many_as_what_is_left_will_do() {
        let each = (10_000.0, 30.0);
        assert_eq!(affordable(100_000.0, 3_000.0, each), 10);
        assert_eq!(affordable(100_000.0, 200.0, each), 6, "by the time");
        assert_eq!(
            affordable(-50_000.0, 3_000.0, each),
            4,
            "a few all the same"
        );
        assert_eq!(affordable(100_000.0, -1.0, each), 0);
    }

    #[test]
    fn a_black_end_is_moved_out_of_once() {
        assert_eq!(past_black(8.0, 0.4, 0, 0), None);
        assert_eq!(past_black(8.0, 0.4, 0, 4), Some(-1.8));
        assert_eq!(past_black(8.0, 0.4, 2, 0), Some(1.0));
        assert_eq!(past_black(8.0, 0.4, 1, 1), None, "it only gets shorter");
        assert_eq!(past_black(8.0, 0.4, 10, 0), None, "nothing is in it");
    }

    #[test]
    fn whom_it_is_of_on_another_day_is_said_once() {
        let archive = t("footage.fitArchive");
        assert_eq!(archived(""), archive);
        assert_eq!(archived("đúng người"), format!("đúng người · {archive}"));
        assert_eq!(archived(&archived("đúng người")), archived("đúng người"));
    }

    #[test]
    fn words_on_end_are_told_of_however_short_each_is() {
        let one = |id: i32, seconds: f64, details: Details| {
            let mut task = task_of(id, "", "");
            task.sought.seconds = seconds;
            let chosen = Chosen {
                details: Arc::new(details),
                at: 3.0,
                until: 40.0,
                sure: true,
                why: String::new(),
            };
            (task, Settled::Found(chosen, Vec::new(), Vec::new()))
        };
        let words = || carded(Card::spoken("một hai ba bốn").expect("words"), None);
        let film = || (*details("v", "")).clone();
        let placed = vec![
            one(1, 5.0, words()),
            one(2, 6.0, film()),
            one(3, 5.0, words()),
            one(4, 6.0, words()),
            one(5, 4.0, film()),
        ];
        assert_eq!(rows_of_words(&placed), [2..4]);
        // What is beside goes on after what is up of it, as far as it was seen.
        let next = goes_on(&placed[1].0, &placed[1].1, 5.0);
        assert_eq!(next.len(), 1);
        assert!(next[0].at >= 9.0 + APART);
        assert!(goes_on(&placed[1].0, &placed[1].1, 29.0).is_empty());
        assert!(goes_on(&placed[0].0, &placed[0].1, 5.0).is_empty());
    }

    #[test]
    fn what_stands_for_a_passage_is_looked_for_in_its_place() {
        let mut one = open(1, "cắt quan hệ", "ai đó");
        one.task.never = "bắt tay".into();
        one.task.common = true;
        one.near = Near::Kind;
        stand_in(&mut one);
        assert_eq!(one.task.sought.vi, "cắt quan hệ", "nothing stands for it");
        one.plan.stand = Some(gemini::Stand {
            idea: gemini::Idea {
                see: "hai lãnh đạo bắt tay".into(),
                vi: "A gặp B".into(),
                en: "A meets B".into(),
            },
            who: "A".into(),
            nation: "Nhật Bản".into(),
            struck: true,
        });
        stand_in(&mut one);
        assert_eq!(
            (one.task.sought.vi.as_str(), one.task.who.as_str()),
            ("A gặp B", "A")
        );
        assert!(one.task.never.is_empty() && !one.task.common && one.near == Near::Same);
        assert_eq!(needed(&one.task).stands, Some(true));
        // Struck through it is another picture, and neither words nor a page.
        let mut chosen = Chosen {
            details: Arc::new(Details::kept(photo())),
            at: 0.0,
            until: 0.0,
            sure: true,
            why: String::new(),
        };
        let before = chosen.details.video.id.clone();
        struck(&mut chosen);
        assert_ne!(chosen.details.video.id, before);
        let mut came = Came::default();
        came.add(6.0, &Settled::Found(chosen, Vec::new(), Vec::new()));
        assert_eq!((came.photos, came.words), (6.0, 0.0));
    }

    #[test]
    fn what_is_shown_by_what_is_counted() {
        let one = |details: Details| Chosen {
            details: Arc::new(details),
            at: 0.0,
            until: 0.0,
            sure: true,
            why: String::new(),
        };
        let words = || carded(Card::spoken("một hai ba bốn").expect("words"), None);
        let page = Card::Page {
            link: "https://bao.vn/a".into(),
            quote: "một câu".into(),
        };
        let page = drawn_here(page, "Báo".into(), "Báo", "https://bao.vn/a");
        let film = (*details("v", "")).clone();
        let mut came = Came::default();
        came.add(10.0, &Settled::Found(one(film), Vec::new(), Vec::new()));
        came.add(8.0, &Settled::Found(one(page), Vec::new(), Vec::new()));
        let more = vec![one(Details::kept(photo()))];
        came.add(12.0, &Settled::Found(one(words()), more, Vec::new()));
        came.add(2.0, &Settled::Nothing);
        let is = Came {
            moving: 10.0,
            photos: 6.0,
            pages: 8.0,
            papers: 1,
            words: 6.0,
            nothing: 2.0,
        };
        assert_eq!(came, is);
    }

    #[test]
    fn what_is_beside_the_wrong_thing_is_wrong_for_that_passage() {
        let wrong = [(1, "a".to_owned(), 30.0)];
        assert!(is_wrong(&wrong, 1, ("a", 24.0)) && !is_wrong(&wrong, 1, ("a", 41.0)));
        assert!(!is_wrong(&wrong, 2, ("a", 30.0)) && !is_wrong(&wrong, 1, ("b", 30.0)));
    }

    #[test]
    fn a_video_is_looked_at_where_it_speaks_of_the_names() {
        let said = serde_json::json!({"events": [
            {"tStartMs": 40_000, "segs": [{"utf8": "Phan Văn Giang"}]},
            {"tStartMs": 43_000, "segs": [{"utf8": "ông Phan Văn Giang nói"}]},
            {"tStartMs": 80_000, "segs": [{"utf8": "tới dự có Phan Văn Giang"}]},
        ]});
        let said = Transcript::sample(&said, Tongue::Vietnamese).expect("read");
        let hoped = Hoped {
            video: video("a", ""),
            words: Vec::new(),
            texts: Vec::new(),
            who: "Phan Văn Giang".into(),
        };
        assert_eq!(spoken(&[said], &hoped, 5.0), [40.0, 45.0, 80.0, 85.0]);
    }
}
