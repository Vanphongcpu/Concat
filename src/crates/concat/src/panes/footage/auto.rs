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

use concat_host::clock;
use concat_host::drawn::Card;
use concat_host::eye::{self, Eye, Look};
use concat_host::footage::{self, Crop, Details, Edge, Tongue, Transcript, Trouble, Video};
use concat_host::gemini::{self, Near};
use concat_host::look::{self, Sheet};
use concat_host::motion::Moving;
use concat_host::press;
use concat_host::script::{self, Block, Kind, Level, Sort};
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
const WORDS: f64 = 0.15;
/// The same where it is chosen as version 31 did.
const WORDS_31: f64 = 0.1;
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
/// The same where the questions are paid for and the machine has the cores:
/// what a lot fetches and searches waits at gates all lots go through, so
/// YouTube is asked for no more at a time.
const MORE_LOTS: usize = 4;
/// How many cores that takes.
const MANY_CORES: usize = 12;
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
/// And past that for a hair, where it is all of a passage.
const STILL_MOST: f64 = 10.0;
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
/// How much more what a favourite channel has is worth: more than the best of
/// the others, for its sake nobody claims the whole. Once so many of them were
/// turned down for a passage the rest count for less, or the turns would be
/// over before anything else was tried.
const FAVOURED: i32 = 70;
const FAVOURED_TRIES: usize = 3;
const FAVOURED_LATER: i32 = 10;
const SURELY: u32 = 65;
/// How many passages are between two scenes that look alike, and how many such
/// there are, where all else would be words and nothing but words.
const BETWEEN: i32 = 8;
const ALIKE: usize = 3;
/// The same where it is told by stories: who it is about is seen again and
/// again, only not in one breath.
const BREATH: i32 = 3;
/// So alike that it is the same moment, put up by another channel. Nobody
/// measured this one: two moments of one speech are below it, a copy above.
const ONE_MOMENT: f32 = 0.93;
/// Goes up when words over a photograph are drawn another way.
const DRAWN: u32 = 44;
/// How many passages one scene stands behind the words of.
const BEHIND: usize = 2;
/// How many parts that are words give way to films once all is chosen.
const FILMED: usize = 10;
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
    /// Whether it is said within the first minute: nothing is up there but
    /// what moves and the pages of papers, whatever else there is.
    pub moves: bool,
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
    /// How near its picture is to be, where it was cut by what is to be seen.
    pub block: Option<Block>,
    /// How far a run before this one had come with it.
    pub begun: Option<Box<Begun>>,
    /// The videos and photographs that were turned down for it by whoever
    /// looked it over: nothing of them.
    pub not: Vec<String>,
    /// The other countries of the event it is of, a comma between two.
    pub beside: String,
    /// It is told by stories, and what is of it is judged by that.
    pub by_story: bool,
}

/// How far a run came with a passage it left without a scene: the next goes on
/// from there, and asks nobody the same again.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Begun {
    /// How many stages it was through: that of the event itself first, and then
    /// one for each [`Near`].
    pub stages: usize,
    see: String,
    who: String,
    nation: String,
    signs: String,
    never: String,
    vi: String,
    en: String,
    common: bool,
    sort: Sort,
    level: Level,
    steered: bool,
    stands: Option<bool>,
    any_day: bool,
    block: Option<Block>,
    tried: Vec<String>,
    titles: Vec<String>,
    plan: gemini::Plan,
    ideas: VecDeque<gemini::Idea>,
    papered: bool,
    trued: bool,
    /// What was turned down for it, and what of that was the wrong thing: of
    /// which video and where.
    refused: Vec<(String, f64)>,
    wrong: Vec<(String, f64)>,
}

/// What a narration is of, as its director told once.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Whole {
    names: Vec<String>,
    looks: String,
    brief: String,
}

/// The stages that look for a passage's very event, before those by how
/// [`Near`] it is to be.
const EVENT: usize = 1;

impl Begun {
    /// As `one` is by now, with what was `refused` and was `wrong` for it.
    fn of(one: &Open, refused: &[(i32, String, f64)], wrong: &[(i32, String, f64)]) -> Begun {
        let task = &one.task;
        let own = |all: &[(i32, String, f64)]| {
            (all.iter())
                .filter(|(id, ..)| *id == task.id)
                .map(|(_, video, at)| (video.clone(), *at))
                .collect()
        };
        Begun {
            stages: one.stages,
            see: task.see.clone(),
            who: task.who.clone(),
            nation: task.nation.clone(),
            signs: task.signs.clone(),
            never: task.never.clone(),
            vi: task.sought.vi.clone(),
            en: task.sought.en.clone(),
            common: task.common,
            sort: task.sort,
            level: task.level,
            steered: task.steered,
            stands: task.stands,
            any_day: task.any_day,
            block: task.block.clone(),
            tried: one.tried.clone(),
            titles: one.titles.clone(),
            plan: one.plan.clone(),
            ideas: one.ideas.clone(),
            papered: one.papered,
            trued: one.trued,
            refused: own(refused),
            wrong: own(wrong),
        }
    }

    /// Another cut that would not do.
    pub(super) fn turned_down(&mut self, video: String, at: f64, wrong: bool) {
        if wrong {
            self.wrong.push((video, at));
        } else {
            self.refused.push((video, at));
        }
    }

    /// `task` taken up where it was left.
    fn again(self, mut task: Task) -> Open {
        task.see = self.see;
        task.who = self.who;
        task.nation = self.nation;
        task.signs = self.signs;
        task.never = self.never;
        task.sought.vi = self.vi;
        task.sought.en = self.en;
        task.common = self.common;
        task.sort = self.sort;
        task.level = self.level;
        task.steered = self.steered;
        task.stands = self.stands;
        task.any_day = self.any_day;
        task.block = self.block;
        Open {
            task,
            near: match self.stages {
                0..=2 => Near::Same,
                3 => Near::Akin,
                _ => Near::Kind,
            },
            tried: self.tried,
            titles: self.titles,
            plan: self.plan,
            ideas: self.ideas,
            papered: self.papered,
            trued: self.trued,
            stages: self.stages,
            planned: true,
        }
    }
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
    pub block: Option<Block>,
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
            block: task.block.clone(),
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
    /// And what whoever asked first was at.
    by: HashMap<String, clock::Held>,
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
                held.by.insert(one.video.id.clone(), clock::held());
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
                held.by.insert(one.video.id.clone(), clock::held());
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
            let by = held.by.remove(&hoped.video.id).unwrap_or_default();
            drop(held);
            let seen = {
                let _at = by.go_on();
                self.look(&hoped)
            };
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
    // A network that is gone for a while does not end it.
    let _patient = concat_host::gap::patient(&asker.stop);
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

/// A passage still without a scene.
#[derive(Clone)]
struct Open {
    task: Task,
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
    /// How many stages it is through, as [`Begun`] has it.
    stages: usize,
    /// What it could be shown by was thought of already.
    planned: bool,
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
        // What much of it is of gives more than one scene to a video, and is
        // worth more of them.
        let main = self.scenes.len() >= 6 && self.scenes.iter().all(|one| one.task.block.is_some());
        (self.scenes.len() + 2).clamp(3, if main { 8 } else { 5 })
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

/// `quote` of the piece at `link` is not up after all: another may have it.
fn unmarked(paged: &mut Vec<(String, String)>, link: &str, quote: &str) {
    paged.retain(|(at, words)| at != link || words != quote);
}

/// Has those of `tasks` that nobody said a picture for told what they are to
/// show: they were cut while Gemini did not answer. What the user wrote
/// beside them stands.
fn described(asker: &Asker, about: &str, tasks: &mut [Task]) {
    let mut bare: Vec<&mut Task> = (tasks.iter_mut())
        .filter(|task| task.see.trim().is_empty() && !task.steered && task.begun.is_none())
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
                task.block = said.block;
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

/// `task` as nothing was done for it yet.
fn begun_with(task: Task) -> Open {
    Open {
        task,
        near: Near::Same,
        tried: Vec::new(),
        titles: Vec::new(),
        plan: gemini::Plan::default(),
        ideas: VecDeque::new(),
        papered: false,
        trued: false,
        stages: 0,
        planned: false,
    }
}

/// Tells each of `tasks` which countries are in it together with its own: those
/// another passage is of both of, or that `about`, all that is said, names in
/// one sentence with it time and again. A ship that came on a visit was turned
/// down for her flag, as a passage told only where she lay.
fn told_together(about: &str, tasks: &mut [Task]) {
    const AGAIN: usize = 2;
    let pairs: Vec<Vec<&str>> = (tasks.iter())
        .map(|task| script::nations(&task.nation))
        .filter(|of| of.len() == 2)
        .collect();
    let said: Vec<Vec<&str>> = (about.split(['.', '!', '?', '\n']))
        .map(script::nations)
        .filter(|of| (2..=3).contains(&of.len()))
        .collect();
    for task in tasks {
        let own = script::nations(&task.nation);
        let with = |all: &[Vec<&'static str>], one: &str| {
            (all.iter())
                .filter(|of| of.contains(&one) && own.iter().any(|own| of.contains(own)))
                .count()
        };
        let mut guests: Vec<&str> = (pairs.iter().chain(&said))
            .flatten()
            .copied()
            .filter(|one| !own.contains(one))
            .filter(|one| with(&pairs, one) > 0 || with(&said, one) >= AGAIN)
            .collect();
        guests.sort_unstable();
        guests.dedup();
        task.beside = guests.join(", ");
        task.by_story = true;
        if !task.beside.is_empty() {
            log::info!(
                "footage: passage {}: of {}, and {} are in it as well",
                task.id,
                task.nation,
                task.beside
            );
        }
    }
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
    // Where the time goes, for what is slow to be seen.
    let _clock = clock::begin();
    // For this time if it comes soon, and else for the next.
    {
        let (dirs, stop) = (asker.dirs.clone(), Arc::clone(&asker.stop));
        std::thread::spawn(move || {
            if let Err(concat_core::Halt::Failed(why)) = eye::fetch(&dirs, &stop) {
                log::warn!("footage: what tells pictures apart was not fetched: {why}");
            }
        });
    }
    if let Some(kit) = asker.kit.clone() {
        let stop = Arc::clone(&asker.stop);
        std::thread::spawn(clock::carried(move || {
            if let Some(seconds) = footage::opens_in(&kit, &stop) {
                clock::opens(seconds);
            }
        }));
    }
    log::info!(
        "footage: chosen for {}",
        if asker.story {
            "by story, in three steps"
        } else {
            "as version 31 did"
        }
    );
    // However it ends.
    let _told = Told(asker.times.clone());
    described(asker, about, &mut tasks);
    halted(asker)?;
    let whole: f64 = tasks.iter().map(|task| task.sought.seconds).sum();
    // The same search is made once, whoever asks.
    let searched = Mutex::new(HashMap::new());
    let channels = asker.channels.clone();
    if asker.story {
        told_together(about, &mut tasks);
    }
    let sieve = Sieve {
        channels: &channels,
        reader,
        about,
        brief: OnceLock::new(),
        searched: &searched,
        used,
        run,
        tell,
        stills: Mutex::new(asker.stills * whole),
        films: Mutex::new(SIGNS * whole),
        words: Mutex::new({
            let part = if asker.story { WORDS } else { WORDS_31 };
            (part * asker.told).max(WORDS_LEAST) - asker.had.words
        }),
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
        known: Mutex::default(),
        kinds: Mutex::default(),
        grounds: Mutex::default(),
        placed: Mutex::default(),
    };
    if let Some(whole) = asker.whole.take() {
        sieve.told_of(whole);
    }
    for task in &tasks {
        for video in &task.not {
            sieve.refuse_all(task.id, video);
        }
    }
    let all: Vec<Open> = (tasks.into_iter())
        .map(|task| Task {
            shots: (task.sought.seconds / STRETCH).ceil().clamp(1.0, 4.0) as usize,
            ..task
        })
        .map(|mut task| match task.begun.take() {
            Some(begun) => {
                sieve.turned_before(task.id, &begun);
                begun.again(task)
            }
            None => begun_with(task),
        })
        .collect();
    let taken_up = all.iter().filter(|one| one.planned).count();
    if taken_up > 0 {
        log::info!(
            "footage: {taken_up} of {} passages are taken up where they were left",
            all.len()
        );
    }
    let opens: Vec<i32> = (all.iter().filter(|one| one.task.moves))
        .map(|one| one.task.id)
        .collect();
    log::info!("footage: in the first minute, by films and pages alone: {opens:?}");
    for Open { task, .. } in &all {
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
    // Those further on wait until the others are as far.
    let (mut waiting, mut open): (Vec<Open>, Vec<Open>) =
        (all.into_iter()).partition(|one| one.stages >= EVENT);
    let mut first = |mut open: Vec<Open>| {
        std::thread::scope(|scope| -> Result<Vec<Open>, Failed> {
            let events = open.iter().any(|one| one.task.sort == Sort::Event);
            let mut own = asker.clone();
            let sieve = &sieve;
            let tales = scope.spawn(clock::carried(move || {
                let _stage = clock::stage("tìm tin cùng chuyện");
                let found = if events {
                    sieve.tales(&mut own)
                } else {
                    Ok(Tales::default())
                };
                (found, own.lost)
            }));
            let first = (|| {
                let _stage = clock::stage("lập kế hoạch");
                sieve.plan(asker, &mut open)?;
                sieve.left_at(&open);
                done("planned");
                let _stage = clock::stage("trang báo mở đầu");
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
            let things = scope.spawn(clock::carried(move || {
                let _stage = clock::stage("vật và nơi chốn");
                let found = (sieve.symbols(&mut own, things, false))
                    .and_then(|open| sieve.pictured(&mut own, open, Sort::Place));
                (found, own.lost)
            }));
            let (tales, lost) = tales.join().unwrap_or((Err(None), Vec::new()));
            asker.lose(lost);
            let _stage = clock::stage("tin cùng chuyện");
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
        })
    };
    if !open.is_empty() {
        open = first(open)?;
        sieve.through(&mut open, EVENT);
        done("the same story");
    }
    for (nth, near) in [Near::Same, Near::Akin, Near::Kind].into_iter().enumerate() {
        let as_far;
        (as_far, waiting) = (waiting.into_iter()).partition(|one| one.stages <= EVENT + nth);
        open.extend(as_far);
        open.sort_by_key(|one| one.task.id);
        if open.is_empty() {
            continue;
        }
        let _stage = clock::stage(match near {
            Near::Same => "Same (đúng điều được nói)",
            Near::Akin => "Akin (gần giống)",
            Near::Kind => "Kind (cùng loại)",
        });
        if near == Near::Kind {
            // A photograph of it past what they are allowed. Words wait until
            // all else was looked for: before it, they were a third of what
            // was shown.
            open = sieve.pictured(asker, open, Sort::Event)?;
            open = sieve.nearly(open);
            if open.is_empty() {
                continue;
            }
        }
        if near != Near::Same {
            sieve.doing(tf("footage.doAgain", &[&open.len()]));
            sieve.reword(asker, &mut open, near)?;
        }
        open = sieve.all(asker, topics(std::mem::take(&mut open)))?;
        done(&format!("{near:?}, {} left", open.len()));
        // What nobody filmed, by a photograph that says the same.
        if near == Near::Same && !open.is_empty() {
            open = sieve.stood(asker, open)?;
            done(&format!("what says the same, {} left", open.len()));
            // Whom it names, sooner than something of the kind.
            if asker.story {
                open = sieve.portrayed(asker, open)?;
                done(&format!("whom they name, {} left", open.len()));
            }
        }
        // Of all that was good and not needed, what says the same. Not before
        // it was looked for anew: two in three of these were wrong.
        if near != Near::Same && !open.is_empty() {
            open = sieve.borrow(asker, open, SURELY)?;
        }
        sieve.through(&mut open, EVENT + nth + 1);
    }
    open.extend(waiting);
    open.sort_by_key(|one| one.task.id);
    // There is one already, and what comes now is only sooner than none.
    if asker.better {
        for one in std::mem::take(&mut open) {
            sieve.settle(&one.task, Settled::Nothing);
        }
    }
    let _stage = clock::stage("lấp chỗ còn trống");
    // Sooner than leave a hole: another picture of the same event, a
    // library's film of the thing. Each is to be right all the same.
    if !open.is_empty() {
        open = sieve.borrow(asker, open, FITS + 10)?;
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
        if asker.story {
            open = sieve.portrayed(asker, open)?;
        }
        open = sieve.pictured(asker, open, Sort::Event)?;
    }
    // Nothing is told by words alone as it opens: a paper, though it was
    // passed over then.
    if open.iter().any(|one| one.task.front || one.task.moves) {
        open = sieve.papered(asker, open, true)?;
    }
    if open.iter().any(|one| one.task.moves) {
        let _stage = clock::stage("phút đầu chỉ có video");
        open = sieve.sooner_moving(asker, open)?;
    }
    // What the whole is of, sooner than words.
    if !open.is_empty() {
        open = sieve.of_the_whole(asker, open)?;
    }
    if !open.is_empty() {
        open = sieve.sooner_alike(asker, open)?;
    }
    if !open.is_empty() {
        open = sieve.carded(asker, open, Cards::Any)?;
    }
    if !open.is_empty() {
        open = sieve.carded(asker, open, Cards::Last)?;
    }
    if asker.story {
        {
            let _stage = clock::stage("video thay tấm chữ");
            sieve.films_for_words(asker)?;
            done("films in place of words");
        }
        let _stage = clock::stage("duyệt cả bài");
        sieve.over_all(asker)?;
        done("the whole looked over");
    }
    let left = *sieve.words.lock().unwrap_or_else(PoisonError::into_inner);
    log::info!(
        "footage: words: {left:.0} s of what they may have is left, of {:.0} s told",
        asker.told
    );
    log::info!("footage: shown by {}", sieve.came().told());
    log::info!("footage: scenes made: {}", super::made_in());
    log::info!(
        "footage: YouTube was searched {} times, and channels of it {} times",
        asker.asked[0].load(Ordering::Relaxed),
        asker.asked[1].load(Ordering::Relaxed)
    );
    halted(asker)?;
    for one in open {
        log::info!(
            "footage: passage {}: nothing will do{}",
            one.task.id,
            if one.task.moves {
                ": no film and no page for it in the first minute, left empty"
            } else {
                ""
            }
        );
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
struct Told(HashMap<String, f64>);

impl Drop for Told {
    fn drop(&mut self) {
        for line in gemini::tally(&self.0) {
            log::info!("gemini: {line}");
        }
    }
}

/// How many questions are worked at together: where they are paid for more
/// are answered in a minute than the free ones allow.
fn lanes(asker: &Asker) -> usize {
    LOTS + usize::from(bought(asker))
}

fn bought(asker: &Asker) -> bool {
    (asker.gemini.iter()).any(|key| key.is_relayed() || key.is_paid())
}

/// How many lots are at work at once, with questions that are paid for or
/// not, on a machine of so many cores.
fn lots_at_once(bought: bool, cores: usize) -> usize {
    if bought && cores >= MANY_CORES {
        MORE_LOTS
    } else {
        LOTS
    }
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
                scope.spawn(clock::carried(move || {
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
                }))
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
            continue;
        };
        // Where it was cut by what is to be seen, that was settled for the whole
        // already: only what opens it, leads on or sums up is told again.
        let settled = (one.task.block.as_ref())
            .is_some_and(|block| !matches!(block.kind, Kind::Remark | Kind::Lead | Kind::End));
        if !steer.paper.is_empty() && one.task.front {
            one.plan.paper = steer.paper;
            one.plan.want = format!("{} là gì: {}", directed.name, directed.looks);
            one.plan.first = true;
            one.plan.introduces = names.clone();
        }
        if settled {
            continue;
        }
        let task = &mut one.task;
        task.block = None;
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
    }
}

/// Has a passage cut by what is to be seen looked for once more by the wider
/// words its event was given, which nobody has to be asked for; from now on what
/// is only around it may do. Not where that was done, or there are none.
fn wider(one: &mut Open, near: Near) -> bool {
    let Some(block) = &mut one.task.block else {
        return false;
    };
    block.late = true;
    if near != Near::Akin || block.wide.is_empty() || !one.ideas.is_empty() {
        return false;
    }
    one.near = near;
    one.task.sought.en = std::mem::take(&mut block.wide);
    true
}

/// What is only of the kind is of none of the three steps any more; what is
/// much the same thing still is.
fn put_otherwise(task: &mut Task, near: Near) {
    if near == Near::Kind {
        task.block = None;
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
/// from being laid at `id`. Any does, but for when it may come again so many
/// passages off: then only one that is nearer, or that there are enough of them.
fn in_the_way(alike: &[i32], id: i32, again: Option<i32>) -> Option<i32> {
    (alike.iter())
        .find(|other| again.is_none_or(|off| (*other - id).abs() < off))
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
    /// The channels the user has as favourites.
    channels: &'a [String],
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
    /// What every scene that was cut looks like, by its video and where in it:
    /// it need not be fetched again to be known for what is up already.
    known: Mutex<HashMap<String, Vec<(f64, Look)>>>,
    /// Which ways words moved, and in which passages.
    kinds: Mutex<Vec<(i32, &'static str)>>,
    /// How many passages each scene stood behind the words of.
    grounds: Mutex<HashMap<String, usize>>,
    /// What each passage came to, for the whole to be looked over.
    placed: Mutex<BTreeMap<i32, (Task, Settled)>>,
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

/// How many seconds of it are words where there is a photograph for the rest.
fn of_words(seconds: f64) -> f64 {
    seconds / parts(seconds) as f64
}

/// Whether `later` has four words one after another that `one` had.
fn says_again(one: &Card, later: &Card) -> bool {
    const RUN: usize = 4;
    let said = |card: &Card| concat_host::footage::heard(&card.told());
    let (one, later) = (said(one), said(later));
    (later.windows(RUN)).any(|run| one.windows(RUN).any(|held| held == run))
}

/// What a passage of `seconds` is told by, in parts: its `card` first, over a
/// photograph, and then the photographs by themselves, none twice; what is
/// left of it is what `text` says there, in whole sentences. `say` is the same
/// in lines. Where there are no photographs the words stand on `ground`.
fn laid_out(
    card: Card,
    (text, say): (&str, &[String]),
    photos: &[Video],
    ground: &[Video],
    seconds: f64,
) -> Vec<Details> {
    /// How much longer than its part somebody may need for a card that says
    /// all of it: that is heard meanwhile as well, and the other way is half
    /// a sentence.
    const LONGER: f64 = 2.0;
    let count = parts(seconds);
    let under = if photos.is_empty() { ground } else { photos };
    if count == 1 {
        return vec![carded(card, under)];
    }
    let each = seconds / count as f64;
    let spoken = matches!(&card, Card::Lines { head, .. } if head.is_empty());
    let mut own = if spoken {
        Vec::new()
    } else if let Some(card) = (card.fitted(each)).or_else(|| card.fitted(each + LONGER)) {
        vec![card]
    } else {
        // A list goes on several, each point of it whole.
        (card.clone().split(count).into_iter())
            .map(|one| one.fitted(each + LONGER))
            .collect::<Option<Vec<_>>>()
            .unwrap_or_default()
    };
    if own.is_empty() && !spoken {
        log::info!("footage: {card:?} takes longer to read than {each:.1} s, and is not shown");
    }
    let mut words = Card::told_on(text, say, count);
    if words.is_empty() {
        words.push(card);
    }
    // What is said goes on where photographs run out; not in the very words
    // that were just read.
    let goes_on = own.len() + photos.len();
    let twice =
        (words.iter().skip(goes_on)).any(|later| own.iter().any(|one| says_again(one, later)));
    if own.is_empty() || twice {
        own = vec![words[0].clone()];
    }
    // The one under the words by itself after the others.
    let mut alone = photos.iter().skip(1).chain(photos.first());
    let turned = |nth: usize| match under.len() {
        0 => under,
        len => &under[nth % len..],
    };
    (0..count)
        .filter_map(|nth| match own.get(nth) {
            Some(card) => Some(carded(card.clone(), turned(nth))),
            None => (alone.next().map(|photo| Details::kept(photo.clone())))
                .or_else(|| Some(carded(words.get(nth)?.clone(), turned(nth)))),
        })
        .collect()
}

/// How many seconds of a passage of `seconds` are words, shown by `laid`.
fn words_in(laid: &[Details], seconds: f64) -> f64 {
    let words = (laid.iter())
        .filter_map(|one| one.video.still.as_ref()?.card.as_ref())
        .filter(|card| card.is_words())
        .count();
    seconds * words as f64 / laid.len().max(1) as f64
}

/// Whether `video` may be up in the first minute: a film, or the page of a
/// paper. No photograph, and no words drawn here.
pub(super) fn may_open(video: &Video) -> bool {
    (video.still.as_ref()).is_none_or(|still| matches!(still.card, Some(Card::Page { .. })))
}

/// `settled` as it may be in the first minute: this is what nothing gets
/// round, whoever chose it. What may not be there is left out, among the
/// others held for it as well, and where that was all there is nothing.
pub(super) fn only_moving(settled: Settled) -> Settled {
    let Settled::Found(first, more, mut spares) = settled else {
        return settled;
    };
    let may = |one: &Chosen| may_open(&one.details.video);
    let mut kept: Vec<Chosen> = std::iter::once(first).chain(more).filter(may).collect();
    spares.retain(may);
    if kept.is_empty() {
        return Settled::Nothing;
    }
    Settled::Found(kept.remove(0), kept, spares)
}

/// `settled` with no photograph up by itself for longer than it may be: a
/// passage with one left of two it was to have was shown by that alone, for
/// fourteen seconds by a real narration. What is said in the latter part goes
/// over it then.
fn not_too_long(task: &Task, settled: Settled) -> Settled {
    let seconds = task.sought.seconds;
    let Settled::Found(first, mut more, spares) = settled else {
        return settled;
    };
    let plain = |one: &Chosen| {
        let still = one.details.video.still.as_ref();
        still.is_some_and(|still| {
            still
                .card
                .as_ref()
                .is_none_or(|card| *card == Card::Struck {})
        })
    };
    let held = 1 + more.len();
    let long = seconds / held as f64 > STILL_MOST;
    let Some(photo) = std::iter::once(&first).chain(&more).rfind(|one| plain(one)) else {
        return Settled::Found(first, more, spares);
    };
    if !long {
        return Settled::Found(first, more, spares);
    }
    let under = [photo.details.video.clone()];
    let count = (seconds / STILL).ceil() as usize;
    let words = Card::told_on(&task.text, &[], count);
    let added: Vec<Chosen> = (words.into_iter().skip(held))
        .map(|card| Chosen {
            details: Arc::new(carded(card, &under)),
            at: 0.0,
            until: 0.0,
            sure: photo.sure,
            why: t("footage.autoCard"),
        })
        .collect();
    log::info!(
        "footage: passage {}: a photograph alone for {:.1} s is too long: words over it in {} parts more",
        task.id,
        seconds / held as f64,
        added.len()
    );
    more.extend(added);
    Settled::Found(first, more, spares)
}

/// How much of a picture's height the mark of a station is put out of focus.
const LOGO: f32 = 0.16;

/// What is done about the mark of a station in a picture.
#[derive(Debug, PartialEq)]
enum Unmarked {
    /// It is cut away with the edge it is at.
    Cut(Crop),
    /// The picture stays as it is, and the mark is out of focus.
    Soft,
    /// Nothing can be done, or need be.
    Left,
}

/// How `video` is rid of a mark at its `edge`. Where somebody is `named` who
/// is to be seen in it, nothing is cut from the top: heads are there, and one
/// was cut off for a mark beside it. This is for how it looks and nothing
/// else: channels nothing is taken from are left out long before.
fn without_logo(video: &Video, edge: Edge, named: bool, still: bool) -> Unmarked {
    let top = matches!(edge, Edge::TopLeft | Edge::Top | Edge::TopRight);
    match Crop::without(video.crop, edge) {
        Some(crop) if !(top && named) || still => Unmarked::Cut(crop),
        // A photograph has nothing to put out of focus.
        _ if still || video.soft.is_some() => Unmarked::Left,
        _ => Unmarked::Soft,
    }
}

/// Whether part of it was put out of focus, which somebody is to see however
/// right it is.
pub(super) fn blurred(video: &Video) -> bool {
    video.soft.is_some() && video.still.is_none()
}

/// Tells of a scene part of which is out of focus. It is as surely right as it
/// was: for that alone it is neither held back nor passed over.
fn softly(chosen: &mut Chosen) {
    if blurred(&chosen.details.video) {
        chosen.why = format!("{} · {}", t("footage.fitSoft"), chosen.why);
    }
}

/// The favourite channels' videos and then the others', sixteen of them, and
/// six of those the others' where there are so many.
fn own_first(mut own: Vec<Video>, others: Vec<Video>) -> Vec<Video> {
    const ALL: usize = 16;
    const OTHERS: usize = 6;
    own.truncate(ALL - others.len().min(OTHERS));
    own.extend(others);
    own.truncate(ALL);
    own
}

/// What a scene of a favourite channel is worth more, where so many scenes
/// were tried for the passage.
fn favour(tried: usize) -> i32 {
    if tried < FAVOURED_TRIES {
        FAVOURED
    } else {
        FAVOURED_LATER
    }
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

/// Whether both tell who is in them, and it is nobody the same: what one man
/// said was written over the face of another.
fn somebody_else(one: &str, other: &str) -> bool {
    let names = |who: &str| -> HashSet<String> {
        (who.split([',', ';']))
            .map(|name| name.trim().to_lowercase())
            .filter(|name| !name.is_empty())
            .collect()
    };
    let (one, other) = (names(one), names(other));
    !one.is_empty() && !other.is_empty() && one.is_disjoint(&other)
}

/// A picture of `one`, up for `each` seconds, to stand behind words: as it is,
/// another moment of it each of the `clear` times, or out of focus. Nothing
/// is fetched for this but a photograph that was looked at before.
fn stood_behind(
    asker: &Asker,
    one: &Chosen,
    each: f64,
    name: &str,
    clear: Option<usize>,
) -> Option<String> {
    let (video, dirs) = (&one.details.video, &asker.dirs);
    let wide = if clear.is_some() { 1920 } else { 480 };
    let frame = match &video.still {
        Some(still) if clear.is_some() => {
            // The very file: the camera goes over it as over any other.
            return (concat_host::stock::picture(dirs, &still.url, 480).ok())
                .map(|_| still.url.clone());
        }
        Some(still) => concat_host::stock::picture(dirs, &still.url, wide).ok()?,
        None => {
            // Only what was cut.
            let cut = footage::path_of(dirs, video, one.at, one.at + each, asker.lines);
            if !cut.is_file() {
                return None;
            }
            let parts = [0.5, 0.2, 0.8, 0.35, 0.65];
            let part = parts[clear.unwrap_or_default() % parts.len()];
            concat_host::media::still_at(&cut.to_string_lossy(), each * part, wide).ok()?
        }
    };
    let made = match clear {
        Some(times) => concat_host::stock::clear(dirs, &format!("{name} {times}"), &frame),
        None => concat_host::stock::ground(dirs, name, &frame),
    };
    made.map_err(|why| log::warn!("footage: nothing to put behind words: {why}"))
        .ok()
}

/// In which order scenes are to stand behind words, the nearest first, by how
/// many times each did: which, and whether it is to be seen as it is. Those
/// that did not stand there often, then the others again, the least seen
/// first. Only where not one of them can be had is it out of focus: nobody
/// takes that for a picture, and it came back from version to version.
fn behind_in_turn(times: &[usize]) -> Vec<(usize, bool)> {
    let (mut again, fresh): (Vec<_>, Vec<_>) =
        (0..times.len()).partition(|nth| times[*nth] >= BEHIND);
    again.sort_by_key(|nth| times[*nth]);
    (fresh.into_iter().chain(again).map(|nth| (nth, true)))
        .chain((0..times.len()).map(|nth| (nth, false)))
        .collect()
}

/// Which parts of what is `placed` are words or a drawing that a film would
/// do better for: each that comes right after another that stands still. By
/// passage and by part of it; words that move stay.
fn words_in_a_row(placed: &[(Task, Settled)]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut stood = false;
    for (nth, (_, settled)) in placed.iter().enumerate() {
        let Settled::Found(first, more, _) = settled else {
            stood = false;
            continue;
        };
        for (at, one) in std::iter::once(first).chain(more).enumerate() {
            let card = one.details.video.still.as_ref().map(|still| &still.card);
            let words = matches!(card, Some(Some(card)) if card.is_words() && !matches!(card, Card::Moving(_)));
            if words && stood {
                found.push((nth, at));
                stood = false;
            } else {
                stood = card.is_some();
            }
        }
    }
    found
}

/// Whether what is right for a passage of `there` may be behind one of
/// `here`: none where they are of different countries, and else whether it is
/// known to be the same.
fn same_country(here: &str, there: &str) -> Option<bool> {
    let (here, there) = (script::nations(here), script::nations(there));
    if here.is_empty() || there.is_empty() {
        return Some(here.is_empty() && there.is_empty());
    }
    here.iter().any(|one| there.contains(one)).then_some(true)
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
    task.block = None;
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
    task.block = None;
    one.near = Near::Akin;
}

/// How far a film in the first minute may be from what is told, one after
/// another.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Eased {
    /// A library's film of the thing.
    Kind,
    /// Whom it names, or the country it is of, on any day.
    Whom,
    /// What the whole is of.
    Whole,
    /// Another piece of a film that is up.
    Piece,
}

/// Has a passage of nobody and of nothing that happened take any film of what
/// stands for it. Whether it may.
fn of_the_kind(one: &mut Open) -> bool {
    let task = &mut one.task;
    let may = task.sort != Sort::Event && task.who.trim().is_empty() && !task.signs.is_empty();
    if may {
        task.common = true;
        one.near = Near::Kind;
    }
    may
}

/// Has a passage show whom it names, or else the country it is of, whenever
/// that was. Whether it names any.
fn of_any_day(one: &mut Open) -> bool {
    if named(&one.task.who).is_some() {
        portray(one);
        return true;
    }
    // Of somebody else than is told of it would say something wrong.
    let nation = one.task.nation.split(',').next().unwrap_or_default().trim();
    if nation.is_empty() || !one.task.who.trim().is_empty() {
        return false;
    }
    let nation = nation.to_owned();
    *one = of_a_side(one, &nation);
    one.task.any_day = true;
    one.near = Near::Akin;
    true
}

/// Other moments of the films in `placed` for `task`, the nearest first, and
/// none of another country.
fn other_pieces(task: &Task, placed: &[(Task, Settled)]) -> Vec<Offered> {
    let each = task.each();
    let mut found: Vec<Offered> = Vec::new();
    for (other, settled) in placed {
        let Settled::Found(first, more, _) = settled else {
            continue;
        };
        if other.id == task.id || same_country(&task.nation, &other.nation).is_none() {
            continue;
        }
        let held = other.sought.seconds / (1 + more.len()) as f64;
        for one in std::iter::once(first)
            .chain(more)
            .filter(|one| !one.still())
        {
            let most = one.details.video.duration - each;
            for at in [one.at + held + APART + 1.0, one.at - each - APART - 1.0] {
                if !(0.0..=most).contains(&at) {
                    continue;
                }
                found.push(Offered {
                    worth: 90 - other.id.abs_diff(task.id).min(40) as i32,
                    what: String::new(),
                    shot: Shot::Tube(Chosen {
                        details: Arc::clone(&one.details),
                        at,
                        until: 0.0,
                        sure: false,
                        why: t("footage.fitPiece"),
                    }),
                });
            }
        }
    }
    found.sort_by_key(|one| std::cmp::Reverse(one.worth));
    found
}

/// Whether `settled` shows something of video `id`.
fn has_video(settled: &Settled, id: &str) -> bool {
    matches!(settled, Settled::Found(first, more, _)
        if std::iter::once(first).chain(more).any(|one| one.details.video.id == id))
}

/// `one` as looked for by one of the two it tells of, `name`.
fn of_a_side(one: &Open, name: &str) -> Open {
    let mut one = one.clone();
    let task = &mut one.task;
    let country = !script::nations(name).is_empty();
    task.see = format!("{name}, nhìn là nhận ra ngay");
    task.sought.vi = name.to_owned();
    task.sought.en = name.to_owned();
    task.who = if country {
        String::new()
    } else {
        name.to_owned()
    };
    task.nation = if country {
        name.to_owned()
    } else {
        String::new()
    };
    task.signs.clear();
    task.sort = Sort::Place;
    task.block = None;
    one.plan.paper.clear();
    one
}

/// For how long the page of a paper is up in a passage of so many seconds.
fn paged_for(seconds: f64) -> f64 {
    if seconds > PAGES.1 {
        seconds / 2.0
    } else {
        seconds
    }
}

/// For how long its page is up in `task`: there is nothing to go with one in
/// the first minute.
fn paged_in(task: &Task) -> f64 {
    if task.moves {
        task.sought.seconds
    } else {
        paged_for(task.sought.seconds)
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
    let fits = |one: &Open| {
        let most = if one.task.moves { PAGES.1 } else { PAGED };
        (PAGES.0..=most).contains(&one.task.sought.seconds)
    };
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
    /// Which cut of it was taken for what its name says, and for whom: there
    /// is to be one at the most.
    alleged: HashMap<String, (i32, f64)>,
}

impl Faults {
    /// Whether the cut from `at` is the only one of `video` that is taken for
    /// what its name says.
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

    /// Which passage is shown already by what is at `place`, as far as that was
    /// cut before for any passage: it need not be fetched to be seen again.
    fn known_double(&self, one: &Open, place: (&str, f64)) -> Option<i32> {
        const NEAR: f64 = 0.7;
        let known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        let look = (known.get(place.0)?.iter()).find(|(at, _)| (at - place.1).abs() < NEAR)?;
        let look = look.1.clone();
        drop(known);
        Self::up_already(&self.shown(), one, place, &look, self.again())
    }

    /// Which passage is shown already by what `look` is, but for this very
    /// place in this very passage.
    /// With `again` it may be, some way from here and not for long.
    fn up_already(
        shown: &[Shown],
        one: &Open,
        place: (&str, f64),
        look: &Look,
        again: bool,
    ) -> Option<i32> {
        let at = place.1;
        let others = || {
            (shown.iter()).filter(|held| {
                held.id != one.task.id || held.place.0 != place.0 || held.place.1 != place.1
            })
        };
        let again = match (one.task.by_story, again) {
            // Another moment of it is another scene; the same one is not.
            (true, _) => {
                let same = others().find(|held| {
                    let place = held.place.0 == place.0 && (held.place.1 - place.1).abs() < 0.05;
                    // Photographs begin at nothing, and are copied by every paper.
                    let photos = held.place.1 == 0.0 && at == 0.0;
                    let most = if photos { eye::ONE_PICTURE } else { ONE_MOMENT };
                    place || look.alike(&held.look) >= most
                });
                if let Some(same) = same {
                    return Some(same.id);
                }
                Some(BREATH)
            }
            (false, true) => Some(BETWEEN),
            (false, false) => None,
        };
        let alike: Vec<i32> = others()
            .filter(|held| {
                look.alike(&held.look) >= one_scene((&one.task.who, &held.who), one.near)
            })
            .map(|held| held.id)
            .collect();
        in_the_way(&alike, one.task.id, again)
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
            let fits = room >= seconds && !one.task.moves;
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

    /// Films for what is still open in the first minute, each time of
    /// something further from what is told: of the kind, of whom or where it
    /// is of on any day, of what the whole is of, and at last another piece of
    /// a film that is up already. Every one of them is looked at as the others
    /// are. What none is found for is given back as it was, and stays empty.
    fn sooner_moving(&self, asker: &mut Asker, open: Vec<Open>) -> Result<Vec<Open>, Failed> {
        let (mut scenes, mut lacking): (Vec<Open>, Vec<Open>) =
            open.into_iter().partition(|one| one.task.moves);
        for eased in [Eased::Kind, Eased::Whom, Eased::Whole, Eased::Piece] {
            if scenes.is_empty() {
                break;
            }
            self.doing(tf("footage.doOpening", &[&scenes.len()]));
            let mut before: HashMap<i32, Open> = (scenes.iter())
                .map(|one| (one.task.id, one.clone()))
                .collect();
            let (posed, mut rest): (Vec<Open>, Vec<Open>) = (scenes.into_iter())
                .map(|mut one| {
                    let posed = match eased {
                        Eased::Kind => of_the_kind(&mut one),
                        Eased::Whom => of_any_day(&mut one),
                        Eased::Whole => self.as_the_whole(&mut one),
                        // Its own words, where nobody said what the whole is of.
                        Eased::Piece => {
                            self.as_the_whole(&mut one);
                            true
                        }
                    };
                    // By other words what was named before may be right.
                    one.titles.clear();
                    (posed, one)
                })
                .fold((Vec::new(), Vec::new()), |mut both, (posed, one)| {
                    if posed {
                        both.0.push(one);
                    } else {
                        both.1.push(one);
                    }
                    both
                });
            if !posed.is_empty() {
                log::info!(
                    "footage: first minute: {} passages are looked for by {eased:?}",
                    posed.len()
                );
                rest.extend(match eased {
                    Eased::Kind => self.symbols(asker, posed, true)?,
                    Eased::Whom | Eased::Whole => {
                        self.on_any_day(&posed);
                        self.all(asker, topics(posed))?
                    }
                    Eased::Piece => self.another_piece(asker, posed)?,
                });
            }
            scenes = (rest.into_iter())
                .map(|one| before.remove(&one.task.id).unwrap_or(one))
                .collect();
            scenes.sort_by_key(|one| one.task.id);
        }
        lacking.extend(scenes);
        lacking.sort_by_key(|one| one.task.id);
        Ok(lacking)
    }

    /// Turned down for being of another day alone, a film may show `scenes`
    /// now that any day will do.
    fn on_any_day(&self, scenes: &[Open]) {
        let faults = self.faults.lock().unwrap_or_else(PoisonError::into_inner);
        (self.refused.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|(id, video, _)| {
                let by = |list: &HashMap<String, HashSet<i32>>| {
                    list.get(video).is_some_and(|by| by.contains(id))
                };
                let of = scenes.iter().any(|one| one.task.id == *id);
                !(of && by(&faults.elsewhen) && !by(&faults.spoilt))
            });
    }

    /// Shows `open` by other moments of the films that are up, the nearest to
    /// each first.
    fn another_piece(&self, asker: &mut Asker, open: Vec<Open>) -> Result<Vec<Open>, Failed> {
        let placed: Vec<(Task, Settled)> = (self.placed.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .cloned()
            .collect();
        let offered: Vec<Vec<Offered>> = (open.iter())
            .map(|one| other_pieces(&one.task, &placed))
            .collect();
        // It is of the same place: so it may look, some way from the first.
        self.again.store(true, Ordering::Relaxed);
        let dealt = self.deal(&open, &offered);
        let back = self.cut(asker, open, offered, dealt);
        self.again.store(false, Ordering::Relaxed);
        back
    }

    /// Where words come right after what stands still, another moment of a film
    /// that is up, once all is chosen: it is cut, looked at and held to what is
    /// said there like any other. Eighty seconds of a real narration were
    /// photographs and words, and forty-five of another.
    fn films_for_words(&self, asker: &mut Asker) -> Result<(), Failed> {
        /// How often another is tried for one of them.
        const TURNS: usize = 2;
        let mut placed: Vec<(Task, Settled)> = (self.placed.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .cloned()
            .collect();
        let eye = eye::open(self.reader.dirs);
        let mut open: Vec<((usize, usize), Open, VecDeque<Offered>)> = Vec::new();
        for (nth, at) in words_in_a_row(&placed) {
            let (task, settled) = &placed[nth];
            let Settled::Found(_, more, _) = settled else {
                continue;
            };
            if task.moves {
                continue;
            }
            let mut part = task.clone();
            part.sought.seconds /= (1 + more.len()) as f64;
            part.shots = 1;
            let found = other_pieces(&part, &placed);
            // What is beside it looks like it.
            let (far, near): (Vec<_>, Vec<_>) = found.into_iter().partition(|one| {
                (placed.iter()).any(|(other, settled)| {
                    (other.id - part.id).abs() >= BREATH && has_video(settled, one.place().0)
                })
            });
            let offered: VecDeque<Offered> = far.into_iter().chain(near).collect();
            if !offered.is_empty() {
                open.push(((nth, at), begun_with(part), offered));
            }
        }
        open.truncate(FILMED);
        if open.is_empty() {
            return Ok(());
        }
        self.doing(tf("footage.doAgain", &[&open.len()]));
        let asked = open.len();
        let mut came = 0;
        for _ in 0..TURNS {
            let mut held = Vec::new();
            for (which, (_, one, offered)) in open.iter_mut().enumerate() {
                halted(asker)?;
                let seconds = one.task.sought.seconds;
                let Some(spare) = self.next_piece(one, offered) else {
                    continue;
                };
                let id = spare.details.video.id.clone();
                let span = super::script::span(spare.at, seconds, 1, spare.details.video.duration);
                let cut = match cut_clean(asker, &spare, span) {
                    Ok(cut) => Some(cut),
                    Err(None) => return Err(None),
                    Err(Some(_)) => None,
                };
                let Some((path, fresh, by)) = cut else {
                    released(&mut lock(self.used), &id, spare.at);
                    continue;
                };
                let pictures = frames(&path, true);
                let all: Vec<_> = pictures.iter().map(|(_, frame)| frame).collect();
                let look = eye.as_ref().map(|eye| eye.look(&all));
                let place = (id.as_str(), span.0 + by);
                let up = look.as_ref().and_then(|look| {
                    Self::up_already(&self.shown(), one, place, look, self.again())
                });
                let sheet = look::strip(&pictures).filter(|_| up.is_none() && !look::narrow(&all));
                let Some(sheet) = sheet else {
                    released(&mut lock(self.used), &id, spare.at);
                    if fresh {
                        super::forget_cut(&path);
                    }
                    continue;
                };
                let scene = gemini::Needed {
                    from: called(&spare.details),
                    ..needed(&one.task)
                };
                let plain = pictures.into_iter().map(|(_, frame)| frame).collect();
                let words = (worded(&one.task), plain);
                let mut new = spare.clone();
                new.at = span.0 + by;
                held.push((
                    which,
                    spare.at,
                    new,
                    (path, fresh),
                    look,
                    (scene, sheet),
                    words,
                ));
            }
            if held.is_empty() {
                continue;
            }
            let scenes: Vec<_> = held.iter().map(|one| one.5.clone()).collect();
            let plain: Vec<_> = held.iter().map(|one| one.6.clone()).collect();
            let said = self.judged(asker, &scenes, &plain)?;
            let mut done = HashSet::new();
            for ((which, at, mut new, (path, fresh), look, ..), said) in held.into_iter().zip(said)
            {
                let ((nth, part), one, _) = &open[which];
                let id = new.details.video.id.clone();
                let good = said.ok && !said.headless && said.band.is_none() && said.logo.is_none();
                let place = (id.as_str(), new.at);
                let good = good && look.is_none_or(|look| self.show(one, place, look).is_ok());
                log::info!(
                    "footage: passage {}: in place of words, {id} {}: {}",
                    one.task.id,
                    if good { "will do" } else { "will not do" },
                    said.seen
                );
                released(&mut lock(self.used), &id, at);
                if !good {
                    if fresh {
                        super::forget_cut(&path);
                    }
                    continue;
                }
                let until = new.at + one.task.sought.seconds;
                (lock(self.used).entry(id).or_default()).push((new.at, until));
                new.sure = said.sure;
                self.put_in(&mut placed[*nth], *part, new);
                done.insert(which);
                came += 1;
            }
            let mut which = 0;
            open.retain(|_| {
                which += 1;
                !done.contains(&(which - 1))
            });
        }
        log::info!("footage: films in place of words: {came} of {asked}");
        if came > 0 {
            self.counted_anew();
        }
        Ok(())
    }

    /// The next of `offered` that is free and was not turned down for `one`,
    /// taken.
    fn next_piece(&self, one: &Open, offered: &mut VecDeque<Offered>) -> Option<Chosen> {
        let seconds = one.task.sought.seconds;
        while let Some(next) = offered.pop_front() {
            let Shot::Tube(spare) = next.shot else {
                continue;
            };
            let (id, at) = (spare.details.video.id.clone(), spare.at);
            let refused = (self.refused.lock())
                .unwrap_or_else(PoisonError::into_inner)
                .iter()
                .any(|(of, video, from)| {
                    *of == one.task.id && *video == id && (*from - at).abs() < seconds
                });
            let mut used = lock(self.used);
            if refused || !free(&used, (&id, at), seconds) || often(&used, &id, self.most()) {
                continue;
            }
            used.entry(id).or_default().push((at, at + seconds));
            return Some(spare);
        }
        None
    }

    /// Puts `new` in the place of part `at` of what is placed, and tells of it.
    fn put_in(&self, (task, settled): &mut (Task, Settled), at: usize, new: Chosen) {
        let Settled::Found(first, more, _) = settled else {
            return;
        };
        let was = first.details.video.id.clone();
        match at.checked_sub(1) {
            None => *first = new,
            Some(at) => more[at] = new,
        }
        (self.placed.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .insert(task.id, (task.clone(), settled.clone()));
        (self.tell)(ScriptMsg::Reviewed(self.run, task.id, was, settled.clone()));
    }

    /// By what it is shown now, after some of it was changed.
    fn counted_anew(&self) {
        let mut came = Came::default();
        for (task, settled) in (self.placed.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .values()
        {
            came.add(task.sought.seconds, settled);
        }
        *self.came() = came;
    }

    /// Takes `look` for `one`, where nothing like it is up.
    fn show(&self, one: &Open, place: (&str, f64), look: Look) -> Result<(), i32> {
        let mut shown = self.shown();
        if let Some(id) = Self::up_already(&shown, one, place, &look, self.again()) {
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

    fn settle(&self, task: &Task, settled: Settled) {
        let found = !matches!(settled, Settled::Nothing);
        let settled = if task.moves {
            only_moving(settled)
        } else {
            not_too_long(task, settled)
        };
        if found && matches!(settled, Settled::Nothing) {
            log::warn!(
                "footage: passage {}: in the first minute: what was chosen does not move, and is left out",
                task.id
            );
        }
        let mut now = Came::default();
        now.add(task.sought.seconds, &settled);
        if !matches!(settled, Settled::Nothing) {
            clock::shown(task.id);
        }
        if let Settled::Found(first, more, _) = &settled {
            for chosen in std::iter::once(first).chain(more) {
                let video = &chosen.details.video;
                if let Some(still) = &video.still {
                    let what = match &still.card {
                        None | Some(Card::Struck {}) => "a photograph",
                        Some(Card::Page { .. }) => "a page",
                        Some(_) => "words",
                    };
                    log::info!("footage: passage {}: shown by {what}", task.id);
                    continue;
                }
                let own = self.favours(video);
                log::info!(
                    "footage: passage {}: shown by {} of {} ({})",
                    task.id,
                    video.id,
                    video.channel,
                    clock::whose(own)
                );
                clock::of_channel(&video.channel, own, None);
            }
        }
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
        if changed > 0 {
            self.counted_anew();
        }
        Ok(())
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

    /// The same for those of `open` nobody thought about before.
    fn plan(&self, asker: &mut Asker, open: &mut Vec<Open>) -> Result<(), Failed> {
        let (mut new, held): (Vec<Open>, Vec<Open>) =
            (std::mem::take(open).into_iter()).partition(|one| !one.planned);
        if !new.is_empty() {
            self.planned(asker, &mut new)?;
            new.iter_mut().for_each(|one| one.planned = true);
        }
        new.extend(held);
        new.sort_by_key(|one| one.task.id);
        *open = new;
        Ok(())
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
            let directed = scope.spawn(clock::carried(|| gemini::directed(&keys, &needed, &stop)));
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
                let whole = Whole {
                    names: names.collect(),
                    looks: directed.looks.clone(),
                    brief: self.brief().to_owned(),
                };
                // What a run before this one was told of all of it stands.
                if self
                    .main
                    .set((whole.names.clone(), whole.looks.clone()))
                    .is_ok()
                {
                    (self.tell)(ScriptMsg::Whole(self.run, whole));
                }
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
            .map(|card| chosen(carded(card, &[]), t("footage.autoCard")))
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
                    .filter(|one| one.task.front || late && one.task.moves)
                    .filter(|one| !one.task.common)
                {
                    paper_by_words(one);
                }
            }
            let fits = |one: &Open| {
                let seconds = one.task.sought.seconds;
                let there = one.task.front || late && one.task.moves;
                let asked = there && !one.papered && !one.plan.paper.is_empty();
                if !asked || first && !one.plan.first {
                    return false;
                }
                if !(PAGES.0..=PAGED).contains(&seconds) {
                    why_not(one, &format!("{seconds:.1} s is no time for it"));
                    return false;
                }
                // In the first minute there is no photograph to go with it: for
                // all of a long one only where no film was found.
                if one.task.moves && !late && seconds > PAGES.1 {
                    why_not(one, "it is long, and a film is looked for first");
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

    /// What was marked of a piece that is not shown is there for another.
    fn given_back(&self, link: &str, quote: &str) {
        let mut paged = self.paged.lock().unwrap_or_else(PoisonError::into_inner);
        unmarked(&mut paged, link, quote);
    }

    /// Pieces found, read and photographed for `few`; those none bears out
    /// are given back.
    fn papers(&self, asker: &mut Asker, few: Vec<Open>) -> Result<Vec<Open>, Failed> {
        let _at = clock::passages(few.iter().map(|one| one.task.id));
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
                        .map(|one| {
                            scope.spawn(clock::carried(|| press::heads(&one.plan.paper, stop)))
                        })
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
                        scope.spawn(clock::carried(move || {
                            concat_host::drawn::can_be_shown(dirs, link, words, stop)
                        }));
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
                    .fitted(paged_in(&one.task));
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
                        self.given_back(&piece.link, &quote);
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
                if paged_in(&one.task) < one.task.sought.seconds {
                    match self.beside_a_page(asker, &one)? {
                        Some(photo) => after.push(Details::kept(photo)),
                        None => {
                            why_not(&one, "it is long, and there is no photograph to go with it");
                            self.given_back(&piece.link, &quote);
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
        let own = self
            .under(asker, &[one], &[1])?
            .into_iter()
            .flatten()
            .next();
        if own.is_some() {
            return Ok(own);
        }
        let mut whole = one.clone();
        if !self.as_the_whole(&mut whole) {
            return Ok(None);
        }
        Ok(self
            .under(asker, &[&whole], &[1])?
            .into_iter()
            .flatten()
            .next())
    }

    /// Takes the words from those of `open` that say something else than what
    /// is told. Who wrote them is asked once more, told why; what is said
    /// itself is written only after that.
    fn trued(&self, asker: &mut Asker, open: &mut [Open]) -> Result<(), Failed> {
        let mut few: Vec<&mut Open> = (open.iter_mut()).filter(|one| !one.trued).collect();
        if few.is_empty() {
            return Ok(());
        }
        for one in &mut few {
            one.trued = true;
        }
        let mut why = self.held_true(asker, &mut few)?;
        few.retain(|one| one.plan.card.is_none());
        if few.is_empty() {
            return Ok(());
        }
        let asked: Vec<gemini::Needed> = few.iter().map(|one| needed(&one.task)).collect();
        let why: Vec<String> = (few.iter())
            .map(|one| {
                why.remove(&one.task.id).unwrap_or_else(|| {
                    "quá dài, thiếu ý, hay có con số không có trong lời đọc".to_owned()
                })
            })
            .collect();
        let keys = &asker.gemini;
        let again = gemini::written_again(keys, self.brief(), &asked, &why, &asker.stop);
        halted(asker)?;
        match again {
            Ok(plans) => {
                for (one, plan) in few.iter_mut().zip(plans) {
                    one.plan.card = plan.card;
                    one.plan.moving = plan.moving;
                    if one.plan.say.is_empty() {
                        one.plan.say = plan.say;
                    }
                }
                self.held_true(asker, &mut few)?;
            }
            Err(why) => log::info!("footage: no other words for {}: {why:?}", few.len()),
        }
        Ok(())
    }

    /// Holds the words of `open` against what is said, and takes those away
    /// that are not that. Gives what was wrong with each.
    fn held_true(
        &self,
        asker: &mut Asker,
        open: &mut [&mut Open],
    ) -> Result<HashMap<i32, String>, Failed> {
        let mut wrong = HashMap::new();
        // Which passage, and whether they are those that move.
        let mut whose: Vec<(usize, bool)> = Vec::new();
        let mut cards: Vec<(String, String)> = Vec::new();
        for (nth, one) in open.iter().enumerate() {
            for (moves, card) in [(false, &one.plan.card), (true, &one.plan.moving)] {
                if let Some(card) = card {
                    whose.push((nth, moves));
                    cards.push((one.task.text.clone(), card.told()));
                }
            }
        }
        if cards.is_empty() {
            return Ok(wrong);
        }
        let ask = |asker: &Asker| gemini::true_to(&asker.gemini, self.brief(), &cards, &asker.stop);
        // Once more where nobody was reached: all of them were lost to that.
        let said = ask(asker).or_else(|_| ask(asker));
        halted(asker)?;
        let said = said.unwrap_or_else(|why| {
            log::warn!("footage: the words were not held against what is said: {why:?}");
            vec![false; cards.len()]
        });
        for (((nth, moves), (_, card)), right) in whose.into_iter().zip(cards).zip(said) {
            if right {
                continue;
            }
            let one = &mut open[nth];
            log::info!("footage: passage {}: not written: {card:?}", one.task.id);
            if moves {
                one.plan.moving = None;
            } else {
                wrong.insert(
                    one.task.id,
                    format!("{card:?} nói khác lời đọc hay cụt nghĩa"),
                );
                one.plan.card = None;
            }
        }
        Ok(wrong)
    }

    /// Shows passages by a few large words over a photograph of what they are
    /// of, or on what is dark where there is none.
    fn carded(
        &self,
        asker: &mut Asker,
        open: Vec<Open>,
        which: Cards,
    ) -> Result<Vec<Open>, Failed> {
        // Nothing is told by words alone in the first minute, were it empty.
        let (mut lacking, open): (Vec<Open>, Vec<Open>) =
            open.into_iter().partition(|one| one.task.moves);
        // And whether there is no room for words beside it, or none any more:
        // photographs alone, then.
        let mut cards: Vec<(Open, Card, bool)> = Vec::new();
        let last = which == Cards::Last;
        let mut open = open;
        self.trued(asker, &mut open)?;
        // Those best shown so have the room first.
        let liked = |one: &Open| one.plan.strong || one.plan.moving.is_some();
        open.sort_by_key(|one| (!last && !liked(one), one.task.id));
        // One after another: each is to know of those before it.
        for one in open {
            let seconds = one.task.sought.seconds;
            let room = self.room_to_draw(one.task.id) && self.has_words(of_words(seconds));
            // None as it opens: nobody believes news that is only written.
            let may = last || !one.task.front && room;
            // Sooner than nothing at all, what is said itself.
            let spoken =
                || Card::lined(one.plan.say.clone()).or_else(|| Card::spoken(&one.task.text));
            // Words that move were thought of for it and none that stand: it
            // was passed over for that, and thirteen of them were never drawn.
            let stands = one.plan.card.clone();
            let own = (stands.or_else(|| one.plan.moving.as_ref().and_then(|_| spoken())))
                .filter(|_| may);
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
                    cards.push((one, card, !room));
                }
                None => lacking.push(one),
            }
        }
        let back = abreast(asker, parted(cards, PICTURED), |asker, few| {
            let scenes: Vec<&Open> = few.iter().map(|(one, ..)| one).collect();
            let photos = self.under_each(asker, &scenes)?;
            let mut back = Vec::new();
            for ((one, card, crowded), (photos, sides)) in few.into_iter().zip(photos) {
                let seconds = one.task.sought.seconds;
                // Without a photograph all of its parts are words.
                let more = seconds - of_words(seconds);
                // As many as it takes for none to be up too long.
                let alone = (seconds / STILL_MOST).ceil().max(1.0) as usize;
                match photos.first() {
                    Some(photo) if crowded && photos.len() >= alone => {
                        log::info!(
                            "footage: passage {}: {alone} photographs alone, {:?}",
                            one.task.id,
                            photo.title
                        );
                        *self.words() += of_words(seconds);
                        let mut kept = photos.into_iter().take(alone).map(Details::kept);
                        if let Some(first) = kept.next() {
                            self.drawn(&one, first, t("footage.autoPhoto"), kept.collect());
                        }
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
                    _ => {}
                }
                let (card, photos) = match self.moved(&one, &photos, &sides) {
                    Some(moving) => (moving, if sides.is_empty() { photos } else { sides }),
                    None => (card, photos),
                };
                log::info!(
                    "footage: passage {}: drawn here, {card:?}, over {:?}, in {} parts",
                    one.task.id,
                    photos.iter().map(|photo| &photo.title).collect::<Vec<_>>(),
                    parts(seconds)
                );
                let ground = if photos.is_empty() {
                    self.ground(asker, &one.task)
                } else {
                    Vec::new()
                };
                let said = (one.task.text.as_str(), one.plan.say.as_slice());
                let laid = laid_out(card, said, &photos, &ground, seconds);
                // What was set aside for it, put right.
                *self.words() += of_words(seconds) - words_in(&laid, seconds);
                let mut laid = laid.into_iter();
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

    /// The words of `one` that move, where there are photographs enough for
    /// them and nothing near it moves the same way.
    fn moved(&self, one: &Open, photos: &[Video], sides: &[Video]) -> Option<Card> {
        /// How many passages are between two of one kind, at the least.
        const NEAR: i32 = 4;
        let why_not = |why: &str| {
            log::info!(
                "footage: passage {}: its words stand still: {why}",
                one.task.id
            );
            None
        };
        let Some(card) = one.plan.moving.as_ref() else {
            return why_not("none that move were thought of");
        };
        let Card::Moving(moving) = card else {
            return None;
        };
        // A photograph seen through letters: nobody could read it. None are
        // thought of any more, and a run taken up again may have one yet.
        if matches!(moving, Moving::Place { .. }) {
            return why_not("seen through letters is not drawn any more");
        }
        let each = one.task.sought.seconds / parts(one.task.sought.seconds) as f64;
        let there = if moving.least() > 1 { sides } else { photos };
        if there.len() < moving.least() {
            let (had, needs) = (there.len(), moving.least());
            return why_not(&format!("{had} photographs of the {needs} it needs"));
        }
        if card.fitted(each).is_none() {
            return why_not(&format!("it does not fit in {each:.1} s"));
        }
        if concat_host::drawn::browser().is_none() {
            return why_not("no browser to draw it with");
        }
        let mut kinds = self.kinds.lock().unwrap_or_else(PoisonError::into_inner);
        let (id, kind) = (one.task.id, moving.kind());
        if (kinds.iter()).any(|(at, held)| *held == kind && (at - id).abs() < NEAR) {
            return why_not("one like it is near");
        }
        kinds.push((id, kind));
        Some(card.clone())
    }

    /// The photographs for the words of each of `few`: of what it is of, and
    /// of either side where it tells of two against each other.
    #[allow(clippy::type_complexity)]
    fn under_each(
        &self,
        asker: &mut Asker,
        few: &[&Open],
    ) -> Result<Vec<(Vec<Video>, Vec<Video>)>, Failed> {
        /// The most that are looked for for one passage.
        const MOST: usize = 3;
        let mut sides: Vec<(usize, Open)> = Vec::new();
        for (nth, one) in few.iter().enumerate() {
            if let Some(Card::Moving(Moving::Sides { left, right })) = &one.plan.moving {
                sides.extend([left, right].map(|(name, _)| (nth, of_a_side(one, name))));
            }
        }
        let most: Vec<usize> = (few.iter())
            .map(|one| {
                let own = match &one.plan.moving {
                    Some(Card::Moving(moving @ Moving::Beats { .. })) => moving.most(),
                    _ => 1,
                };
                own.max(parts(one.task.sought.seconds)).min(MOST)
            })
            .collect();
        let whole = self.under(asker, few, &most)?;
        let of_sides: Vec<&Open> = sides.iter().map(|(_, one)| one).collect();
        let found = if of_sides.is_empty() {
            Vec::new()
        } else {
            self.under(asker, &of_sides, &vec![1; of_sides.len()])?
        };
        let mut all: Vec<_> = whole.into_iter().map(|one| (one, Vec::new())).collect();
        for ((nth, _), photo) in sides.iter().zip(found) {
            all[*nth].1.extend(photo);
        }
        // One side by itself is none.
        for (whole, sides) in &mut all {
            if sides.len() == 1 {
                whole.append(sides);
            }
        }
        Ok(all)
    }

    fn words(&self) -> MutexGuard<'_, f64> {
        self.words.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Photographs for each of `few` to stand under words, as many as `most`
    /// says, of what they are of; none where none is right. That Gemini does not answer is no trouble
    /// here.
    fn under(
        &self,
        asker: &mut Asker,
        few: &[&Open],
        most: &[usize],
    ) -> Result<Vec<Vec<Video>>, Failed> {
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
            let best = fits.iter().map(|fit| fit.fit).max();
            let mut offered: Vec<Offered> = (fits.iter())
                // No more than for one by itself, which this is not: it asked
                // for more, and words stood on nothing.
                .filter(|fit| fit.fit >= FITS)
                .filter_map(|fit| weigh(one, fit, sources.get(fit.sheet)?, None))
                .collect();
            offered.sort_by_key(|one| -one.worth);
            let good = offered.len();
            let photos = (offered.into_iter())
                .filter_map(|one| match one.shot {
                    Shot::Tube(chosen) => {
                        let video = &chosen.details.video;
                        let url = video.still.as_ref()?.url.clone();
                        let mut written =
                            self.written.lock().unwrap_or_else(PoisonError::into_inner);
                        written.insert(url.clone()).then(|| (url, video.clone()))
                    }
                    Shot::Film(..) => None,
                })
                .take(most.get(nth).copied().unwrap_or(1));
            let before = held.len();
            for (url, video) in photos {
                // As it is: with black put around it, it was turned down for
                // being narrow.
                if let Ok(frame) = concat_host::stock::picture(self.reader.dirs, &url, 960)
                    && let Some(sheet) = look::as_it_is(&frame)
                {
                    let scene = gemini::Needed {
                        from: video.title.clone(),
                        ..needed(&one.task)
                    };
                    held.push((nth, video, (scene, sheet)));
                }
            }
            if held.len() == before {
                log::info!(
                    "footage: passage {}: no photograph for the words: the best of {} was {best:?}, {good} would do and were up already or not to be had",
                    one.task.id,
                    fits.len()
                );
            }
        }
        halted(asker)?;
        if held.is_empty() {
            return Ok(found);
        }
        // Seen large before it stands under words: of another country, or
        // with writing of its own, it is worse than paper.
        let scenes: Vec<_> = held.iter().map(|(_, _, scene)| scene.clone()).collect();
        let said = looked_over(asker, self.brief(), &scenes);
        halted(asker)?;
        match said {
            Ok(said) => {
                for ((nth, video, _), said) in held.into_iter().zip(said) {
                    let right = said.as_ref().is_some_and(|said| {
                        // Of another country it is not taken here either.
                        said.ground && said.band.is_none() && said.reads.chars().count() < 12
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

    /// What is behind words where no photograph of it is to be had: a scene
    /// that was right for another passage, to be seen as it is. Of its own
    /// country sooner than of one that is not known, the nearest first, and
    /// never of another country or of somebody else. Each is behind a few
    /// before any is behind more.
    fn ground(&self, asker: &Asker, task: &Task) -> Vec<Video> {
        /// How many of them, for a passage of several parts.
        const MOST: usize = 2;
        let mut there: Vec<((bool, u32), i32, Chosen, f64)> = Vec::new();
        for (id, (other, settled)) in (self.placed.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
        {
            let (Settled::Found(first, more, _), Some(same)) =
                (settled, same_country(&task.nation, &other.nation))
            else {
                continue;
            };
            if somebody_else(&task.who, &other.who) {
                continue;
            }
            let each = other.sought.seconds / (1 + more.len()) as f64;
            for one in std::iter::once(first).chain(more) {
                let drawn = (one.details.video.still.as_ref())
                    .is_some_and(|still| still.card.is_some() || still.url.is_empty());
                if !drawn {
                    there.push(((!same, id.abs_diff(task.id)), *id, one.clone(), each));
                }
            }
        }
        there.sort_by_key(|(far, ..)| *far);
        let name = |one: &Chosen| format!("{} {:.1}", one.details.video.id, one.at);
        let times: Vec<usize> = {
            let held = self.grounds.lock().unwrap_or_else(PoisonError::into_inner);
            (there.iter())
                .map(|(_, _, one, _)| held.get(&name(one)).copied().unwrap_or_default())
                .collect()
        };
        let mut found: Vec<Video> = Vec::new();
        for (nth, clear) in behind_in_turn(&times) {
            if found.len() >= if clear { MOST } else { 1 } {
                break;
            }
            let (_, from, one, each) = &there[nth];
            let name = name(one);
            let Some(url) = stood_behind(asker, one, *each, &name, clear.then_some(times[nth]))
            else {
                continue;
            };
            *(self.grounds.lock())
                .unwrap_or_else(PoisonError::into_inner)
                .entry(name)
                .or_default() += 1;
            log::info!(
                "footage: passage {}: behind its words the scene of passage {from}, {}",
                task.id,
                if clear { "as it is" } else { "out of focus" }
            );
            let video = &one.details.video;
            found.push(Video {
                id: format!("g{}", video.id),
                title: video.title.clone(),
                channel: video.channel.clone(),
                still: Some(footage::Still {
                    url,
                    page: one.details.page(one.at),
                    license: (video.still.as_ref())
                        .map_or_else(|| "YouTube".to_owned(), |still| still.license.clone()),
                    ..footage::Still::default()
                }),
                ..Video::default()
            });
        }
        if found.is_empty() {
            log::warn!(
                "footage: passage {}: nothing behind its words, of {} scenes",
                task.id,
                there.len()
            );
        }
        found
    }

    /// Something else to look for, a step further away.
    fn reword(&self, asker: &mut Asker, open: &mut [Open], near: Near) -> Result<(), Failed> {
        // Those with another way thought of from the first take that, and so do
        // those whose event was told a wider way to look for.
        let mut open: Vec<&mut Open> = (open.iter_mut())
            .filter_map(|one| if wider(one, near) { None } else { Some(one) })
            .filter_map(|one| match one.ideas.pop_front() {
                Some(idea) => {
                    take_idea(&mut one.task, idea);
                    None
                }
                None => Some(one),
            })
            .collect();
        for few in open.chunks_mut(20) {
            let lacking: Vec<gemini::Lacking> = (few.iter())
                .map(|one| gemini::Lacking {
                    text: one.task.text.clone(),
                    see: one.task.see.clone(),
                    tried: one.tried.join(" / "),
                    titles: one.titles.iter().take(6).cloned().collect(),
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
                put_otherwise(&mut one.task, near);
                one.task.who = words.who;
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
        let lacking = Mutex::new(Vec::new());
        let cores = std::thread::available_parallelism().map_or(4, usize::from);
        let count = lots_at_once(asker.story && bought(asker), cores);
        let ends: Vec<(Result<(), Failed>, Vec<String>)> = std::thread::scope(|scope| {
            let hands: Vec<_> = (0..count)
                .map(|_| {
                    let mut asker = asker.clone();
                    let (waiting, lacking) = (&waiting, &lacking);
                    scope.spawn(clock::carried(move || {
                        let left = || waiting.lock().unwrap_or_else(PoisonError::into_inner);
                        loop {
                            let next = left().pop_front();
                            let Some((lot, again)) = next else {
                                return (Ok(()), asker.lost);
                            };
                            match self.lot(&mut asker, lot, again) {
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
                    }))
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
            scope.spawn(clock::carried(move || self.ahead(own, words, over)));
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
                scope.spawn(clock::carried(move || {
                    while !over.load(Ordering::Relaxed) && !own.stop.load(Ordering::Relaxed) {
                        let nth = next.fetch_add(1, Ordering::Relaxed);
                        let Some((english, vi, nation)) = words.get(nth) else {
                            return;
                        };
                        let found = own.photographs(english, vi, nation);
                        let dirs = self.reader.dirs;
                        std::thread::scope(|scope| {
                            for item in found.iter().take(PHOTOS) {
                                scope.spawn(clock::carried(move || {
                                    let _ = concat_host::stock::picture(dirs, &item.thumb, 480);
                                }));
                            }
                        });
                    }
                }));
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
        let ids = |lot: &[Topic]| -> Vec<i32> {
            let scenes = lot.iter().flat_map(|topic| &topic.scenes);
            scenes.map(|one| one.task.id).collect()
        };
        let _lot = clock::lot();
        let _at = clock::passages(ids(&lot));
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
                        scope.spawn(clock::carried(move || {
                            let _at = clock::passages(ids(std::slice::from_ref(topic)));
                            (self.search(&mut own, topic), own.lost)
                        }))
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
            first.extend(topic.likely(&seen, &|video| self.favours(video)));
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
        let _at = clock::passages(scenes.iter().map(|one| one.task.id));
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
        // None for the first minute, which has no photographs.
        let for_photos: Vec<&Open> = (poor.iter())
            .map(|nth| &scenes[*nth])
            .filter(|one| !one.task.moves)
            .collect();
        let (photos, stills) = if for_photos.is_empty() || !wide {
            (Vec::new(), Vec::new())
        } else {
            let poor = for_photos;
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
                    .filter(|found| !(one.task.moves && found.still()))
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
            if !self.room_to_draw(one.task.id) {
                for still in offered.iter_mut().filter(|one| one.still()) {
                    still.worth -= THIRD;
                }
            }
            // Nobody claims what is of a favourite channel: it goes first, and
            // is looked at as strictly as the rest.
            let tried = {
                let refused = self.refused.lock().unwrap_or_else(PoisonError::into_inner);
                (refused.iter())
                    .filter(|(task, ..)| *task == one.task.id)
                    .count()
            };
            for one_of in offered.iter_mut() {
                one_of.worth += self.favour(one_of, tried);
            }
            // Turned down for this passage before; another may have it.
            let mut refused = (self.refused.lock())
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            let mut spent = HashSet::new();
            if !self.again() {
                let doubles = self.doubles.lock().unwrap_or_else(PoisonError::into_inner);
                // Told by stories it may do further on, where it does not here.
                if !one.task.by_story {
                    spent = all_alike(&doubles);
                }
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

    /// Whether `video` is of a favourite channel.
    fn favours(&self, video: &Video) -> bool {
        video.chosen || video.is_by(self.channels)
    }

    /// How much more `one` is worth for whose it is, where so many were tried
    /// for the passage.
    fn favour(&self, one: &Offered, tried: usize) -> i32 {
        match &one.shot {
            Shot::Tube(chosen) if !chosen.still() && self.favours(&chosen.details.video) => {
                favour(tried)
            }
            _ => 0,
        }
    }

    fn most(&self) -> usize {
        self.most.load(Ordering::Relaxed)
    }

    /// Nothing of `video` is to be had for passage `id` any more.
    fn refuse_all(&self, id: i32, video: &str) {
        self.told_down(id, video, WHOLE, false);
        (self.refused.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .push((id, video.to_owned(), WHOLE));
    }

    /// What was told of the whole in a run before this one.
    fn told_of(&self, whole: Whole) {
        let _ = self.brief.set(whole.brief);
        let _ = self.main.set((whole.names, whole.looks));
    }

    /// What a run before this one turned down for passage `id`.
    fn turned_before(&self, id: i32, begun: &Begun) {
        for (list, before) in [(&self.refused, &begun.refused), (&self.wrong, &begun.wrong)] {
            (list.lock())
                .unwrap_or_else(PoisonError::into_inner)
                .extend(before.iter().map(|(video, at)| (id, video.clone(), *at)));
        }
    }

    /// Each of `open` came through so many stages.
    fn through(&self, open: &mut [Open], stages: usize) {
        for one in open.iter_mut() {
            one.stages = stages;
        }
        self.left_at(open);
    }

    /// Has it kept how far each of `open` is: whoever stops here goes on from
    /// here.
    fn left_at(&self, open: &[Open]) {
        let refused = (self.refused.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let wrong = (self.wrong.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let begun = (open.iter())
            .map(|one| (one.task.id, Box::new(Begun::of(one, &refused, &wrong))))
            .collect();
        (self.tell)(ScriptMsg::Begun(self.run, begun));
    }

    /// Tells that `video` will not do for passage `id` there.
    fn told_down(&self, id: i32, video: &str, at: f64, wrong: bool) {
        (self.tell)(ScriptMsg::TurnedDown(
            self.run,
            id,
            video.to_owned(),
            at,
            wrong,
        ));
    }

    /// Gives back the place of a cut that passage `id_of` will not have:
    /// counted as used it would shut out a video nothing was shown of.
    fn refuse(&self, id_of: i32, chosen: &Chosen) {
        if chosen.still() {
            // Wrong here it may be right elsewhere.
            let id = &chosen.details.video.id;
            self.told_down(id_of, id, WHOLE, false);
            (self.refused.lock())
                .unwrap_or_else(PoisonError::into_inner)
                .push((id_of, id.clone(), WHOLE));
            released(&mut lock(self.used), id, chosen.at);
            return;
        }
        let video = &chosen.details.video.id;
        self.told_down(id_of, video, chosen.at, false);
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
            chosen.why = t("footage.fitNearly");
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
                        scope.spawn(clock::carried(move || {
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
                        }))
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
            if !held.is_empty() {
                clock::known(&one.details.video.id);
            }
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
        let _at = clock::passages(open.iter().map(|one| one.task.id));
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
                    scope.spawn(clock::carried(move || {
                        gemini::matched(&asker.gemini, needed, &tales, &asker.stop)
                    }))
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
                        scope.spawn(clock::carried(move || {
                            self.at_places(asker, scenes, seen, told, LOOKS)
                        }))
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
        let _at = clock::passages(scenes.iter().map(|one| one.task.id));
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
        let (scenes, mut lacking): (Vec<Open>, Vec<Open>) = open.into_iter().partition(|one| {
            let of = one.task.sort == sort || sort == Sort::Event && !one.task.common;
            of && !one.task.moves
        });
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
        open: Vec<Open>,
        pose: impl Fn(&mut Open),
    ) -> Result<Vec<Open>, Failed> {
        // No photograph is up in the first minute: none is looked for.
        let (moving, mut open): (Vec<Open>, Vec<Open>) =
            open.into_iter().partition(|one| one.task.moves);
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
        back.extend(moving);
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
        task.block = None;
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
            let photographs = last && few.iter().any(|one| !one.task.moves);
            let back = self.held_against(asker, few, photographs, least)?;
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
        let _at = clock::passages(few.iter().map(|one| one.task.id));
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
            let answer = looked_over(asker, self.brief(), &few);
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
                    let right = like.is_some_and(|like| like >= eye::LIKE);
                    gemini::Verdict::by_machine(right, &format!("{like:?} by this machine"))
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
            /// Which it was of those tried for it, the first being one.
            nth: HashMap<usize, usize>,
            /// How many gave way to another.
            others: usize,
        }
        let _lot = clock::lot();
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
                nth: taken.iter().map(|at| (*at, 1)).collect(),
                others: 0,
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
            // Cut at least once.
            let mut once: HashSet<(i32, usize)> = HashSet::new();
            self.doing(tf("footage.doCut", &[&few.len()]));
            for turn in 0..TRIES {
                // No other turn after this one.
                let mut last = turn + 1 == TRIES;
                let _turn = clock::turn(turn + 1);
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
                let ids: Vec<i32> = (work.iter())
                    .map(|(nth, ..)| few[*nth].open.task.id)
                    .collect();
                for (id, (_, at, ..)) in ids.iter().zip(&work) {
                    if !once.insert((*id, *at)) {
                        clock::again();
                    }
                }
                clock::cut(ids.iter().copied());
                type Cut = Result<(PathBuf, bool, f64), Failed>;
                let (cut, took): (Vec<Cut>, Vec<f64>) = std::thread::scope(|scope| {
                    let hands: Vec<_> = (work.iter().zip(&ids))
                        .map(|((_, _, shot, span), id)| {
                            let asker = &*asker;
                            scope.spawn(clock::carried(move || {
                                let _at = clock::passages([*id]);
                                let begun = Instant::now();
                                let cut = match shot {
                                    Shot::Tube(chosen) => cut_clean(asker, chosen, *span),
                                    Shot::Film(item, _) => {
                                        glimpsed(asker, item).map(|path| (path, false, 0.0))
                                    }
                                };
                                (cut, begun.elapsed().as_secs_f64())
                            }))
                        })
                        .collect();
                    (hands.into_iter())
                        .map(|hand| hand.join().unwrap_or((Err(None), 0.0)))
                        .unzip()
                });
                clock::together(&took);
                let took: HashMap<(usize, usize), f64> = (work.iter().zip(took))
                    .map(|((nth, at, ..), took)| ((*nth, *at), took))
                    .collect();
                halted(asker)?;
                // Why each was turned down, where it is not for what it shows.
                let mut reasons: HashMap<(usize, usize), clock::Why> = HashMap::new();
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
                            let still = few[*nth].offered[*at].still();
                            let pictures = frames(&path, asker.story && !still);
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
                                reasons.insert((*nth, *at), clock::Why::Spoilt);
                                turned.insert((*nth, *at));
                                continue;
                            }
                            // What is up already is not asked about.
                            if let Some(eye) = &eye {
                                let one = &few[*nth];
                                let look = eye.look(&all);
                                let place = one.offered[*at].place();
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
                                    self.again(),
                                )
                                .or(beside.then_some(task.id));
                                if let Some(up) = up {
                                    log::info!(
                                        "footage: passage {}: {} looks like what passage {up} is shown by",
                                        task.id,
                                        place.0
                                    );
                                    reasons.insert((*nth, *at), clock::Why::Double);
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
                                reasons.insert((*nth, *at), clock::Why::Spoilt);
                                turned.insert((*nth, *at));
                            }
                        }
                        Err(Some(why)) => {
                            log::info!(
                                "footage: passage {}: {} would not be cut: {why}",
                                few[*nth].open.task.id,
                                few[*nth].offered[*at].place().0
                            );
                            reasons.insert((*nth, *at), clock::Why::Spoilt);
                            turned.insert((*nth, *at));
                        }
                        Err(None) => {
                            reasons.insert((*nth, *at), clock::Why::Spoilt);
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
                    let ids: Vec<i32> = (places.iter())
                        .map(|(place, ..)| few[place.0].open.task.id)
                        .collect();
                    clock::judged(ids.iter().copied());
                    let said = {
                        let _at = clock::passages(ids);
                        self.judged(asker, &scenes, &plain)?
                    };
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
                        } else if said.headless
                            && said.ok
                            && !last
                            && let Shot::Tube(chosen) = &mut one.offered[place.1].shot
                            && !chosen.still()
                            && chosen.details.video.crop.is_some()
                        {
                            // Its edges were cut away before anybody saw it:
                            // that took the head, and not who filmed it.
                            Arc::make_mut(&mut chosen.details).video.crop = None;
                            if *fresh {
                                super::forget_cut(path);
                            }
                            one.again = true;
                            said.logo = None;
                            said.seen.push_str(
                                ", all of its picture: a head was cut off with its edges",
                            );
                        } else if said.headless && !asker.story {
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
                                    reasons.insert(*place, clock::Why::Spoilt);
                                    said.seen.push_str(", its words cannot be cut away");
                                }
                            }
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
                            reasons.insert(*place, clock::Why::Double);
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
                        // A favourite channel's film with another house's mark
                        // on it may be claimed by that one.
                        if let Shot::Tube(chosen) = &mut one.offered[place.1].shot
                            && !chosen.still()
                            && said.ok
                            && self.favours(&chosen.details.video)
                            && gemini::another_mark(
                                &said.whose,
                                &[&chosen.details.video.channel, &chosen.details.video.handle],
                            )
                        {
                            let told = tf("footage.fitMarked", &[&said.whose]);
                            log::info!(
                                "footage: passage {}: {} of a favourite channel has the mark of {:?}",
                                one.open.task.id,
                                chosen.details.video.id,
                                said.whose
                            );
                            chosen.sure = false;
                            if !chosen.why.contains(&told) {
                                chosen.why = format!("{told} · {}", chosen.why);
                            }
                        }
                        // Where there is a turn left to look at it.
                        if let Some(edge) = said.logo
                            && said.ok
                            && *fresh
                            && asker.reframe
                            && !last
                            && one.framed.insert(place.1)
                            && let Shot::Tube(chosen) = &mut one.offered[place.1].shot
                        {
                            let still = chosen.still();
                            let video = &mut Arc::make_mut(&mut chosen.details).video;
                            let named = !one.open.task.who.trim().is_empty();
                            match without_logo(video, edge, named, still) {
                                Unmarked::Cut(crop) => {
                                    one.before.insert(place.1, (video.crop, edge, LOGO));
                                    video.crop = Some(crop);
                                }
                                Unmarked::Soft => video.soft = Some((edge, LOGO)),
                                Unmarked::Left => {}
                            }
                            if framed(&one.offered[place.1].shot) != was {
                                super::forget_cut(path);
                                one.again = true;
                            }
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
                            if said.spoilt {
                                reasons.insert(*place, clock::Why::Spoilt);
                            }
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
                                    self.told_down(of, &id, chosen.at, true);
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
                                if said.nearly && !chosen.still() {
                                    let path = fresh.then(|| path.clone());
                                    held = self.nearly.put(one.open.task.id, chosen, path);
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
                for place in &turned {
                    let why = reasons.get(place).copied().unwrap_or(clock::Why::Wrong);
                    if let Shot::Tube(chosen) = &few[place.0].offered[place.1].shot
                        && !chosen.still()
                    {
                        let video = &chosen.details.video;
                        let own = self.favours(video);
                        log::info!(
                            "footage: passage {}: {} of {} ({}) was turned down: {}",
                            few[place.0].open.task.id,
                            video.id,
                            video.channel,
                            clock::whose(own),
                            why.told()
                        );
                        clock::of_channel(&video.channel, own, Some(why));
                    }
                    clock::tried(
                        few[place.0].nth.get(&place.1).copied().unwrap_or(1),
                        Some(why),
                        took.get(place).copied().unwrap_or(0.0),
                    );
                }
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
                                self.known_double(&one.open, place).is_none()
                            })
                            .filter(|at| {
                                let film = matches!(one.offered[*at].shot, Shot::Film(..));
                                one.taken.is_empty() || !film
                            })
                            .filter(|at| !one.offered[*at].still() || *self.left() > 0.5)
                            .filter(|at| !(one.open.task.moves && one.offered[*at].still()))
                            .filter(|at| {
                                let place = one.offered[*at].place();
                                free(&used, place, each) && !often(&used, place.0, self.most())
                            })
                            .max_by_key(|at| {
                                let offered = &one.offered[*at];
                                let same = one.same.as_deref() == Some(offered.place().0);
                                let favour = self.favour(offered, one.others);
                                (same, offered.worth_for(each) + favour)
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
                                one.others += 1;
                                one.nth.insert(next, one.others + 1);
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
                    for at in &one.taken {
                        clock::tried(one.nth.get(at).copied().unwrap_or(1), None, 0.0);
                    }
                    // Right for a part of the time, and turned down for all of
                    // it: that is better than words, and to be looked at.
                    if one.taken.is_empty()
                        && let Some(at) = (one.passed.keys().copied()).max_by_key(|at| {
                            let offered = &one.offered[*at];
                            (
                                offered.worth + self.favour(offered, 0),
                                std::cmp::Reverse(*at),
                            )
                        })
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
                        tubes.iter_mut().for_each(softly);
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
                    .map(|one| match &one.task.block {
                        Some(block) if !block.near.is_empty() => {
                            format!("{}; hoặc: {}", one.task.see, block.near)
                        }
                        _ => one.task.see.clone(),
                    })
                    .collect(),
                titles: (topic.videos.iter())
                    .map(|video| {
                        let minutes = (video.duration / 60.0).ceil();
                        let own = if self.favours(video) {
                            ", KÊNH TIN CẬY"
                        } else {
                            ""
                        };
                        format!("{} ({}{own}, {minutes} phút)", video.title, video.channel)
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
                    scope.spawn(clock::carried(move || ask(query, own, nth == 0)))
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
        // Those of the favourite channels are not to fall off the end: they
        // were asked for in one of three ways. Nor are they to be all.
        let (own, others): (Vec<Video>, Vec<Video>) =
            videos.into_iter().partition(|video| self.favours(video));
        let videos = own_first(own, others);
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
                        scope.spawn(clock::carried(move || {
                            let small = concat_host::stock::picture(dirs, &item.thumb, 480).ok()?;
                            let size = if item.width > 0 {
                                (item.width, item.height)
                            } else {
                                concat_host::stock::size_at(dirs, &item.thumb).ok()?
                            };
                            (size.0 >= WIDTHS.0 && !unlike(eye, &small, words))
                                .then(|| (item.clone(), size, small))
                        }))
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
                        scope.spawn(clock::carried(move || {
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
                        }))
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
            more: Vec::new(),
            thumb: item.thumb.clone(),
            page: item.page.clone(),
            license: item.license.clone(),
            press,
        }),
        ..Video::default()
    }))
}

/// A few large words over `photos`, as something to pick: over the first, or
/// as many as there is room for.
fn carded(card: Card, photos: &[Video]) -> Details {
    let title = format!("{} · {}", t("footage.card"), card.told());
    let most = match &card {
        Card::Moving(moving) => moving.most(),
        _ => 1,
    };
    let mut made = drawn_here(card, title, "HBHStudio", "");
    let mut stills = (photos.iter().take(most)).filter_map(|one| Some((one, one.still.as_ref()?)));
    if let Some((photo, still)) = stills.next() {
        let more: Vec<String> = stills.map(|(_, still)| still.url.clone()).collect();
        let video = &mut made.video;
        // With how they are drawn: of the same words over the same photograph
        // the file of an earlier version would be taken as it is.
        let told = format!("{}{}{} {DRAWN}", video.id, still.url, more.concat());
        let mark = concat_host::media::fnv1a(told.as_bytes());
        video.id = format!("b{:010x}", mark & 0xff_ffff_ffff);
        // Whose the photograph is goes with it.
        video.channel = photo.channel.clone();
        video.still = Some(footage::Still {
            card: video.still.take().and_then(|own| own.card),
            more,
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
    fn likely(&self, seen: &[Arc<Seen>], favours: &dyn Fn(&Video) -> bool) -> Vec<String> {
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
                // Liked by its name as the others were: watched before them.
                worth += 8 * i32::from(favours(video));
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
        block: task.block.clone(),
        beside: task.beside.clone(),
    }
}

/// [`gemini::checked`], and where the user asked for it all of what was looked
/// at and said is kept: by that two ways to judge are held against each other.
fn looked_over(
    asker: &Asker,
    brief: &str,
    scenes: &[(gemini::Needed, Sheet)],
) -> Result<Vec<Option<gemini::Verdict>>, gemini::Trouble> {
    let checked = if asker.story {
        gemini::checked
    } else {
        gemini::v31::checked
    };
    let said = checked(&asker.gemini, brief, scenes, &asker.stop);
    if let (Some(folder), Ok(said)) = (&asker.looks, &said)
        && let Err(why) = kept_looks(folder, scenes, said)
    {
        log::warn!("footage: what was looked at was not kept: {why}");
    }
    said
}

/// A picture for each of `scenes` in `folder`, and a line of `soat.jsonl` with
/// what was wanted and what was said of it.
fn kept_looks(
    folder: &Path,
    scenes: &[(gemini::Needed, Sheet)],
    said: &[Option<gemini::Verdict>],
) -> std::io::Result<()> {
    use std::io::Write;
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    std::fs::create_dir_all(folder)?;
    let mut lines = String::new();
    for ((scene, sheet), said) in scenes.iter().zip(said) {
        let Some(said) = said else { continue };
        let name = loop {
            let name = format!("{:04}.jpg", NEXT.fetch_add(1, Ordering::Relaxed));
            if !folder.join(&name).exists() {
                break name;
            }
        };
        std::fs::write(folder.join(&name), &sheet.jpeg)?;
        let line = serde_json::json!({
            "picture": name, "text": scene.text, "see": scene.see, "who": scene.who,
            "nation": scene.nation, "never": scene.never, "from": scene.from,
            "event": scene.event, "block": scene.block,
            "ok": said.ok, "fit": said.fit, "seen": said.seen,
        });
        lines.push_str(&line.to_string());
        lines.push('\n');
    }
    let mut file =
        (std::fs::OpenOptions::new().create(true).append(true)).open(folder.join("soat.jsonl"))?;
    file.write_all(lines.as_bytes())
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
            match open.near {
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
            match open.near {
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
                            // Found for another passage and named for this
                            // one: for the first minute it is none at all.
                            && !(scenes[nth].task.moves && one.still())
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
                        scope.spawn(clock::carried(move || {
                            if !task.videos.is_empty() {
                                return (Ok(task.videos.clone()), Vec::new());
                            }
                            (or_none(own.tubes(&task.sought)), own.lost)
                        }))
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

    #[test]
    fn an_end_that_is_black_is_moved_off_and_a_night_is_left() {
        assert_eq!(past_black(6.0, 0.4, 0, 0), None);
        assert!((past_black(6.0, 0.4, 2, 0).expect("moved") - 1.0).abs() < 1e-9);
        assert!((past_black(6.0, 0.4, 0, 1).expect("moved") + 0.6).abs() < 1e-9);
        // Most of it, or both ends: no scene to be mended.
        assert_eq!(past_black(6.0, 0.4, 7, 0), None);
        assert_eq!(past_black(6.0, 0.4, 1, 1), None);
        let frame = |lit: usize| {
            let mut pixels = [4, 4, 6, 255].repeat(100 * 100);
            for one in pixels.chunks_exact_mut(4).take(lit) {
                one[..3].fill(220);
            }
            concat_core::Frame::from_rgba(100, 100, pixels).expect("a frame")
        };
        assert!(is_black(&frame(0)) && is_black(&frame(50)));
        assert!(!is_black(&frame(300)), "a night has lights in it");
    }

    /// Two against each other go over a photograph of each; other words that
    /// move over as many as there is room for.
    #[test]
    fn words_take_as_many_photographs_as_they_have_room_for() {
        let photos: Vec<Video> = (["a", "b", "c", "d"].iter())
            .map(|id| {
                let mut item = still(id, "bến cảng");
                item.files[0].url = format!("https://bao.vn/{id}.jpg");
                photograph(&item).expect("a photograph").video
            })
            .collect();
        let held = |card: Moving, photos: &[Video]| {
            let made = carded(Card::Moving(card), photos);
            let still = made.video.still.expect("a still");
            usize::from(!still.url.is_empty()) + still.more.len()
        };
        let side = |name: &str| (name.to_owned(), "một câu".to_owned());
        let sides = || Moving::Sides {
            left: side("A"),
            right: side("B"),
        };
        assert_eq!(held(sides(), &photos), 2);
        assert_eq!(held(sides(), &photos[..1]), 1);
        let beats = Moving::Beats {
            beats: vec![side("một"), side("hai"), side("ba")],
        };
        assert_eq!(held(beats, &photos), 3);
        // Over other photographs it is another picture.
        let one = carded(Card::Moving(sides()), &photos[..2]).video.id;
        assert_ne!(one, carded(Card::Moving(sides()), &photos[2..]).video.id);
    }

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
            moves: false,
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
            begun: None,
            block: None,
            not: Vec::new(),
            beside: String::new(),
            by_story: false,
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

    fn open(id: i32, vi: &str, who: &str) -> Open {
        Open {
            task: Task {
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
                moves: false,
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
                begun: None,
                block: None,
                not: Vec::new(),
                beside: String::new(),
                by_story: false,
            },
            near: Near::Same,
            tried: Vec::new(),
            titles: Vec::new(),
            plan: gemini::Plan::default(),
            ideas: VecDeque::new(),
            papered: false,
            trued: false,
            stages: 0,
            planned: false,
        }
    }

    /// One cut by what is to be seen.
    fn stepped(id: i32, kind: Kind) -> Open {
        let mut one = open(id, "Mỹ không kích Cuba", "");
        one.task.sought.en = "US strikes Cuba".into();
        one.task.block = Some(Block {
            kind,
            near: "phố Havana".into(),
            wide: "Cuba after US strikes".into(),
            ..Block::default()
        });
        one
    }

    #[test]
    fn a_wider_way_to_look_is_taken_once_and_nobody_is_asked() {
        let mut one = stepped(1, Kind::Event);
        assert!(wider(&mut one, Near::Akin));
        assert_eq!(one.task.sought.en, "Cuba after US strikes");
        assert_eq!(one.near, Near::Akin);
        assert!(one.task.block.as_ref().is_some_and(|block| block.late));
        // It is still held against the same three steps.
        assert_eq!(needed(&one.task).block, one.task.block);
        assert!(!wider(&mut one, Near::Akin), "there is none left");
        assert!(
            !wider(&mut open(2, "a", ""), Near::Akin),
            "it was cut the old way"
        );
        assert!(!wider(&mut stepped(3, Kind::Event), Near::Kind));
        put_otherwise(&mut one.task, Near::Akin);
        assert!(one.task.block.is_some(), "it is held against the steps yet");
        let mut last = stepped(4, Kind::Event).task;
        put_otherwise(&mut last, Near::Kind);
        assert!(last.block.is_none());
        // Stopped and gone on with, it is where it was.
        let begun = Begun::of(&one, &[], &[]);
        let again = begun.again(stepped(1, Kind::Event).task);
        assert_eq!(again.task.block, one.task.block);
    }

    #[test]
    fn what_was_cut_by_what_is_seen_is_not_steered_away() {
        let steer = || gemini::Steer {
            ideas: vec![gemini::Idea {
                see: "Fidel Castro".into(),
                ..gemini::Idea::default()
            }],
            ..gemini::Steer::default()
        };
        let mut all = [
            stepped(1, Kind::Speech),
            stepped(2, Kind::Lead),
            open(3, "a", ""),
        ];
        let directed = gemini::Directed {
            steers: vec![Some(steer()), Some(steer()), Some(steer())],
            ..gemini::Directed::default()
        };
        super::steer(&mut all, directed);
        assert!(all[0].task.see.is_empty() && all[0].task.block.is_some());
        assert!(
            all[1..]
                .iter()
                .all(|one| one.task.see == "Fidel Castro" && one.task.block.is_none())
        );
    }

    #[test]
    fn what_was_looked_over_is_kept_with_what_was_said() {
        let folder = std::env::temp_dir().join(format!("concat-soat-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let sheet = Sheet {
            jpeg: vec![1, 2, 3],
            moments: vec![0.0],
        };
        let scenes = [
            (needed(&stepped(1, Kind::Event).task), sheet.clone()),
            (needed(&open(2, "a", "").task), sheet),
        ];
        let said = gemini::Verdict::by_machine(false, "sai vật");
        kept_looks(&folder, &scenes, &[Some(said.clone()), None]).expect("kept");
        kept_looks(&folder, &scenes, &[None, Some(said)]).expect("kept beside");
        let lines = std::fs::read_to_string(folder.join("soat.jsonl")).expect("a list");
        let lines: Vec<serde_json::Value> = (lines.lines())
            .map(|line| serde_json::from_str(line).expect("json"))
            .collect();
        assert_eq!(lines.len(), 2, "one nothing was said of is not there");
        assert_eq!(lines[0]["block"]["near"], "phố Havana");
        assert!(lines[1]["block"].is_null() && lines[1]["ok"] == false);
        for line in &lines {
            assert!(
                folder
                    .join(line["picture"].as_str().expect("a name"))
                    .is_file()
            );
        }
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn more_goes_on_at_once_only_where_there_is_room_for_it() {
        assert_eq!(lots_at_once(true, 16), MORE_LOTS);
        // Questions that are free, or a machine that is small: as ever.
        assert_eq!(lots_at_once(false, 16), LOTS);
        assert_eq!(lots_at_once(true, 8), LOTS);
        use super::super::Line;
        for cores in [1, 2, 4, 8, 16, 64] {
            assert!(
                Line::Fetched.abreast(cores) <= 4,
                "YouTube is asked as ever"
            );
            assert!(Line::Drawn.abreast(cores) <= cores.max(3) / 3);
        }
        assert_eq!(Line::Drawn.abreast(16), 5);
    }

    #[test]
    fn a_passage_goes_on_from_where_it_was_left() {
        let mut one = open(4, "tàu tuần tra", "Nhật Bản");
        one.stages = 2;
        one.task.see = "a patrol ship at sea".into();
        one.task.any_day = true;
        one.tried = vec!["tàu tuần tra".into()];
        one.titles = vec!["Tàu mới".into()];
        one.plan.paper = "tàu tuần tra Nhật Bản".into();
        one.papered = true;
        let refused = [(4, "xyz".to_owned(), 12.5), (5, "abc".to_owned(), 1.0)];
        let begun = Begun::of(&one, &refused, &[]);
        // As it is kept in the project.
        let kept = serde_json::to_string(&begun).expect("written");
        let mut read: Begun = serde_json::from_str(&kept).expect("read");
        assert_eq!(read, begun);
        read.turned_down("xyz".into(), 40.0, true);
        assert_eq!(read.refused, [("xyz".to_owned(), 12.5)]);
        assert_eq!(read.wrong, [("xyz".to_owned(), 40.0)]);
        let again = read.again(open(4, "", "").task);
        assert!(again.planned && again.papered && again.task.any_day);
        assert_eq!(again.stages, 2);
        assert_eq!(again.task.see, one.task.see);
        assert_eq!(again.task.sought.vi, "tàu tuần tra");
        assert_eq!((again.tried, again.titles), (one.tried, one.titles));
        assert_eq!(again.plan, one.plan);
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
        // In the first minute none, however right it is and with nothing else
        // there: taken, it would cost the passage its turn at a film.
        let mut scenes = scenes;
        scenes[0].task.moves = true;
        let none = dealt(&scenes, &all, &mut HashMap::new(), &mut 1e9, OFTEN);
        assert_eq!(none, [Vec::<usize>::new()]);
        let mut both = all;
        both[0].push(offered("film", 0.0, 50));
        let film = dealt(&scenes, &both, &mut HashMap::new(), &mut 1e9, OFTEN);
        assert_eq!(film, [vec![1]]);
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
        assert_eq!(in_the_way(&[], 20, None), None);
        assert_eq!(in_the_way(&[3], 20, None), Some(3));
        assert_eq!(in_the_way(&[3], 20, Some(BETWEEN)), None);
        assert_eq!(in_the_way(&[3, 14], 20, Some(BETWEEN)), Some(14));
        assert_eq!(in_the_way(&[1, 9, 40], 20, Some(BETWEEN)), Some(1));
        // Who a story is about is back sooner, and still not at once.
        assert_eq!(in_the_way(&[14, 17], 20, Some(BREATH)), None);
        assert_eq!(in_the_way(&[18], 20, Some(BREATH)), Some(18));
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
        // Dropped for want of a photograph beside it: the next one may.
        unmarked(&mut paged, "a", "one");
        assert!(!marked(&mut paged, "a", "two"), "that one is up yet");
        assert!(marked(&mut paged, "a", "one"));
    }

    #[test]
    fn pages_of_papers_are_three_at_the_most() {
        assert_eq!([20.0, 95.0, 300.0, 1200.0].map(pages_for), [1, 2, 3, 3]);
    }

    fn photo() -> Video {
        let of = photograph(&still("p", "bến cảng")).expect("a photograph");
        of.video
    }

    /// The card of each part, where it has one.
    fn cards_of(laid: &[Details]) -> Vec<Option<Card>> {
        (laid.iter())
            .map(|one| {
                one.video
                    .still
                    .as_ref()
                    .and_then(|still| still.card.clone())
            })
            .collect()
    }

    #[test]
    fn no_words_are_up_for_longer_than_seven_seconds() {
        const TEXT: &str =
            "Ông nói hôm qua tại đây, mọi người đã dọn dẹp, dựng lại chợ, mở lại trường";
        let said = || Card::spoken(TEXT).expect("words");
        for seconds in [4.0, 7.0, 7.1, 13.9, 14.2, 20.0, 29.0] {
            for photo in [None, Some(photo())] {
                let photos = photo.as_slice();
                let laid = laid_out(said(), (TEXT, &[]), photos, &[], seconds);
                let each = seconds / laid.len() as f64;
                assert!(each <= CARDS + 0.1, "{seconds} s in {} parts", laid.len());
                // None of it is there twice.
                let ids: HashSet<&str> = laid.iter().map(|one| &*one.video.id).collect();
                assert_eq!(ids.len(), laid.len(), "{seconds} s");
                // What is counted is what is shown.
                let words = cards_of(&laid).iter().flatten().count() as f64;
                assert!((words * each - words_in(&laid, seconds)).abs() < 0.1);
                let alone = laid.len() as f64 - words;
                assert!(alone <= photos.len() as f64);
            }
        }
        // Its own card first, over the photograph, which is alone after it;
        // then what is said, and not the same photograph again.
        let own = Card::Dates {
            points: vec![("2020".into(), "mở".into()), ("2024".into(), "đóng".into())],
        };
        let laid = laid_out(own.clone(), (TEXT, &[]), &[photo()], &[], 20.0);
        let cards = cards_of(&laid);
        assert_eq!(cards.len(), 3);
        assert!(cards[0] == Some(own) && cards[1].is_none() && cards[2].is_some());
        assert!((laid.iter()).all(|one| !one.video.still.as_ref().expect("still").url.is_empty()));
    }

    /// Somebody wrote it short and whole, and half of what is said was shown
    /// in its place for want of a second.
    #[test]
    fn a_card_written_whole_is_not_lost_for_half_a_sentence() {
        const TEXT: &str = "Chính phủ vừa công bố gói hỗ trợ nhà ở xã hội lớn nhất từ trước tới nay cho \
            người thu nhập thấp, với lãi suất thấp hơn hẳn thị trường trong suốt mười lăm năm đầu tiên";
        let own = Card::Said {
            lead: "Gói hỗ trợ nhà ở xã hội lớn nhất".into(),
            main: "lãi suất thấp suốt mười lăm năm đầu".into(),
            tail: String::new(),
        };
        // Two parts of under four seconds: it takes six to read.
        assert!(own.fitted(3.6).is_none());
        let laid = laid_out(own.clone(), (TEXT, &[]), &[photo()], &[], 7.4);
        assert_eq!(cards_of(&laid)[0], Some(own));
        // A list goes on in the next, each point of it whole.
        let list = Card::Lines {
            head: "Ba việc phải làm".into(),
            lines: vec![
                "xây thêm nhà cho người thu nhập thấp".into(),
                "giữ lãi suất thấp suốt mười lăm năm".into(),
            ],
        };
        let laid = laid_out(list, (TEXT, &[]), &[], &[photo()], 9.0);
        let told: Vec<String> = (cards_of(&laid).iter().flatten()).map(Card::told).collect();
        assert_eq!(told.len(), 2);
        assert!(told[0].contains("xây thêm") && told[1].contains("giữ lãi suất"));
        assert!(told.iter().all(|one| one.contains("Ba việc phải làm")));
    }

    #[test]
    fn words_always_stand_on_something_where_there_is_anything() {
        const TEXT: &str = "Ông nói hôm qua tại đây, mọi người đã dọn dẹp, dựng lại chợ";
        let mut behind = photo();
        behind.still.as_mut().expect("still").url = "ground:x".into();
        for seconds in [5.0, 13.0, 20.0] {
            let card = Card::spoken(TEXT).expect("words");
            let laid = laid_out(card, (TEXT, &[]), &[], &[behind.clone()], seconds);
            // What is only to be behind words is never shown by itself.
            assert!(cards_of(&laid).iter().all(Option::is_some), "{seconds}");
            assert!(
                (laid.iter()).all(|one| one.video.still.as_ref().expect("still").url == "ground:x")
            );
        }
        // Another country's is behind nothing.
        assert_eq!(same_country("Cuba", "Mỹ"), None);
        assert_eq!(same_country("Cuba", "Cuba, Mỹ"), Some(true));
        assert_eq!(same_country("Cuba", ""), Some(false));
        assert_eq!(same_country("", ""), Some(true));
    }

    #[test]
    fn a_favourite_channel_goes_first_and_not_for_ever() {
        // The best of the others is not before the least of these, until three
        // of them would not do.
        assert!(FITS as i32 + favour(0) > 100 + 12);
        assert!(favour(FAVOURED_TRIES) < SURELY as i32 - FITS as i32);
        let of = |name: &str, many: usize| -> Vec<Video> {
            (0..many)
                .map(|nth| video(&format!("{name}{nth}"), name))
                .collect()
        };
        let ids = |all: Vec<Video>| all.into_iter().map(|one| one.id).collect::<Vec<_>>();
        // None of theirs falls off the end, and the others keep six places.
        let all = ids(own_first(of("own", 12), of("other", 24)));
        assert_eq!(all.len(), 16);
        assert_eq!(all.iter().filter(|id| id.starts_with("own")).count(), 10);
        assert!(all[0].starts_with("own") && all[10] == "other0");
        assert_eq!(ids(own_first(of("own", 20), Vec::new())).len(), 16);
        assert_eq!(ids(own_first(Vec::new(), of("other", 3))).len(), 3);
    }

    #[test]
    fn a_mark_is_cut_away_where_no_head_goes_with_it_and_else_out_of_focus() {
        let plain = video("x", "họp báo");
        // Nobody is named: the corner goes.
        let cut = without_logo(&plain, Edge::TopRight, false, false);
        assert!(matches!(cut, Unmarked::Cut(_)), "{cut:?}");
        // Somebody is: the top stays, and the foot may go.
        for edge in [Edge::TopLeft, Edge::Top, Edge::TopRight] {
            assert_eq!(without_logo(&plain, edge, true, false), Unmarked::Soft);
        }
        let cut = without_logo(&plain, Edge::BottomRight, true, false);
        assert!(matches!(cut, Unmarked::Cut(_)), "{cut:?}");
        // Too little would be left of it: out of focus as well.
        let mut small = plain.clone();
        small.crop = Some(Crop {
            x: 0.0,
            y: 0.0,
            part: Crop::LEAST,
        });
        assert_eq!(
            without_logo(&small, Edge::BottomLeft, false, false),
            Unmarked::Soft
        );
        // One side is out of focus already, and a photograph never is.
        small.soft = Some((Edge::Bottom, 0.2));
        assert_eq!(
            without_logo(&small, Edge::BottomLeft, false, false),
            Unmarked::Left
        );
        small.soft = None;
        assert_eq!(
            without_logo(&small, Edge::BottomLeft, false, true),
            Unmarked::Left
        );

        let mut chosen = Chosen {
            details: Arc::new(Details::kept(plain.clone())),
            at: 1.0,
            until: 0.0,
            sure: true,
            why: String::new(),
        };
        softly(&mut chosen);
        assert!(chosen.sure, "nothing was done to it");
        Arc::make_mut(&mut chosen.details).video.soft = Some((Edge::TopRight, LOGO));
        softly(&mut chosen);
        assert!(
            chosen.sure && !chosen.why.is_empty() && blurred(&chosen.details.video),
            "as right as before, and somebody is to see it"
        );
    }

    #[test]
    fn the_first_minute_has_films_and_pages_and_nothing_else() {
        let one = |still: Option<footage::Still>, id: &str| {
            let mut video = video(id, id);
            video.still = still;
            Chosen {
                details: Arc::new(Details::kept(video)),
                at: 0.0,
                until: 0.0,
                sure: true,
                why: String::new(),
            }
        };
        let of = |card: Option<Card>| {
            Some(footage::Still {
                card,
                ..footage::Still::default()
            })
        };
        let film = || one(None, "film");
        let photo = || one(of(None), "photo");
        let words = || {
            one(
                of(Card::spoken("Ông nói hôm qua tại đây, sau trận bão lớn")),
                "words",
            )
        };
        let struck = || one(of(Some(Card::Struck {})), "struck");
        let page = || {
            let card = Card::Page {
                link: "https://a.example/1".into(),
                quote: "giá gạo tăng mạnh".into(),
            };
            one(of(Some(card)), "page")
        };
        let ids = |settled: Settled| match settled {
            Settled::Found(first, more, spares) => {
                let name = |one: &Chosen| one.details.video.id.clone();
                let shown: Vec<String> = std::iter::once(&first).chain(&more).map(name).collect();
                let held: Vec<String> = spares.iter().map(name).collect();
                format!("{} / {}", shown.join(" "), held.join(" "))
            }
            Settled::Free(..) => "free".to_owned(),
            Settled::Nothing => "nothing".to_owned(),
        };
        // Alone, whatever it is that does not move.
        for still in [photo(), words(), struck()] {
            let found = Settled::Found(still, vec![words()], vec![photo()]);
            assert_eq!(ids(only_moving(found)), "nothing");
        }
        // Beside a page, beside a film, before one, and held for when it will
        // not come: a page had the words it was to prove for that.
        let found = Settled::Found(page(), vec![photo()], vec![words()]);
        assert_eq!(ids(only_moving(found)), "page / ");
        let found = Settled::Found(film(), vec![words(), film()], vec![photo(), film()]);
        assert_eq!(ids(only_moving(found)), "film film / film");
        let found = Settled::Found(photo(), vec![film()], Vec::new());
        assert_eq!(ids(only_moving(found)), "film / ");
        assert_eq!(ids(only_moving(Settled::Nothing)), "nothing");
    }

    #[test]
    fn what_may_open_it_is_eased_one_step_after_another() {
        let mut thing = open(1, "mía", "");
        thing.task.sort = Sort::Place;
        (thing.task.who, thing.task.common) = (String::new(), false);
        thing.task.signs = "sugar cane, old car".into();
        thing.task.nation = "Cuba".into();
        thing.task.moves = true;
        let mut kind = thing.clone();
        assert!(of_the_kind(&mut kind) && kind.task.common && kind.near == Near::Kind);
        // What happened is shown by no library's film, nor is who has a name.
        let mut event = thing.clone();
        event.task.sort = Sort::Event;
        assert!(!of_the_kind(&mut event));
        let mut country = event.clone();
        assert!(of_any_day(&mut country) && country.task.any_day);
        assert_eq!(country.task.sought.en, "Cuba");
        assert!(country.task.moves, "the rule goes with it");
        let mut whom = event.clone();
        whom.task.who = "Donald Trump".into();
        assert!(!of_the_kind(&mut whom));
        assert!(of_any_day(&mut whom) && whom.task.sought.en == "Donald Trump");
        // Somebody nobody could look for is not shown by a country.
        event.task.who = "ngư dân".into();
        assert!(!of_any_day(&mut event));
    }

    #[test]
    fn another_piece_is_of_a_film_that_is_up_and_of_no_other_country() {
        let mut task = open(3, "họp", "").task;
        task.sought.seconds = 6.0;
        task.nation = "Cuba".into();
        let placed = |id: i32, nation: &str, at: f64, still: bool| {
            let mut of = open(id, "họp", "").task;
            of.sought.seconds = 6.0;
            of.nation = nation.into();
            let mut video = video(&format!("v{id}"), "họp");
            video.duration = 60.0;
            video.still = still.then(footage::Still::default);
            let chosen = Chosen {
                details: Arc::new(Details::kept(video)),
                at,
                until: 0.0,
                sure: true,
                why: String::new(),
            };
            (of, Settled::Found(chosen, Vec::new(), Vec::new()))
        };
        let all = [
            placed(9, "Cuba", 30.0, false),
            placed(2, "Cuba", 0.0, false),
            placed(4, "Mỹ", 30.0, false),
            placed(1, "Cuba", 30.0, true),
        ];
        let found = other_pieces(&task, &all);
        let places: Vec<(&str, f64)> = found.iter().map(Offered::place).collect();
        assert_eq!(places, [("v2", 11.0), ("v9", 41.0), ("v9", 19.0)]);
        // None of it touches what is up.
        let used = HashMap::from([
            ("v2".to_owned(), vec![(0.0, 6.0)]),
            ("v9".to_owned(), vec![(30.0, 36.0)]),
        ]);
        assert!(places.iter().all(|place| free(&used, *place, 6.0)));
    }

    /// Of a real narration seven passages of a ship's visit told only where
    /// she lay, and her own flag had her turned down.
    #[test]
    fn who_is_in_the_event_as_well_is_known_to_every_passage() {
        let task = |id: i32, nation: &str| Task {
            nation: nation.into(),
            ..open(id, "a", "").task
        };
        let beside = |about: &str, nations: &[&str]| -> Vec<String> {
            let mut tasks: Vec<Task> = (nations.iter().enumerate())
                .map(|(nth, nation)| task(nth as i32, nation))
                .collect();
            told_together(about, &mut tasks);
            assert!(tasks.iter().all(|one| one.by_story));
            tasks.into_iter().map(|one| one.beside).collect()
        };
        assert_eq!(
            beside("", &["Việt Nam", "Việt Nam; Ấn Độ", ""]),
            ["ấn độ", "", ""]
        );
        // By what is said, where it is said more than once.
        let often = "Tàu Ấn Độ đến Việt Nam. Việt Nam và Ấn Độ hợp tác. Nga cũng bán cho Việt Nam.";
        assert_eq!(beside(often, &["Việt Nam"]), ["ấn độ"]);
        assert_eq!(beside("Tàu Ấn Độ đến Việt Nam.", &["Việt Nam"]), [""]);
        // Three at once are of a meeting, and not a pair.
        assert_eq!(beside("", &["Cuba", "Cuba, Mỹ, Nga"]), ["", ""]);
        assert_eq!(
            needed(&Task {
                beside: "ấn độ".into(),
                ..task(1, "Việt Nam")
            })
            .beside,
            "ấn độ"
        );
    }

    #[test]
    fn nobody_reads_the_same_words_on_two_cards() {
        let text = "Hai bên ký thỏa thuận về an ninh hàng hải, rồi cùng luyện tập tìm kiếm cứu nạn trên biển";
        let card = |line: &str| Card::Lines {
            head: "Thỏa thuận".into(),
            lines: vec![line.into()],
        };
        let told = |one: Card| -> Vec<String> {
            let laid = laid_out(one, (text, &[]), &[], &[], 13.0);
            cards_of(&laid)
                .into_iter()
                .flatten()
                .map(|one| one.told())
                .collect()
        };
        let again = told(card("cùng luyện tập tìm kiếm"));
        assert!(
            again.len() == 2 && !again[0].contains("Thỏa thuận"),
            "{again:?}"
        );
        let other = told(card("An ninh hàng hải"));
        assert!(
            other.len() == 2 && other[0].contains("Thỏa thuận"),
            "{other:?}"
        );
    }

    #[test]
    fn what_one_says_is_not_written_over_another() {
        assert!(somebody_else("Donald Trump", "Pete Hegseth"));
        assert!(!somebody_else("Donald Trump", "donald trump, Pete Hegseth"));
        assert!(!somebody_else("Donald Trump", "") && !somebody_else("", ""));
    }

    #[test]
    fn words_stand_on_what_is_seen_however_many_of_them_there_are() {
        // Three scenes for ten passages of words: a clear one comes first for
        // each, and none is much oftener there than another.
        let mut times = [0; 3];
        for _ in 0..10 {
            let (nth, clear) = behind_in_turn(&times)[0];
            assert!(clear, "{times:?}");
            times[nth] += 1;
        }
        assert_eq!(times.iter().max(), Some(&4));
        assert_eq!(
            behind_in_turn(&[2, 0]),
            [(1, true), (0, true), (0, false), (1, false)]
        );
        assert!(behind_in_turn(&[]).is_empty());
    }

    #[test]
    fn words_after_what_stands_still_give_way_to_a_film() {
        let chosen = |card: Option<Card>, film: bool| {
            let mut video = photo();
            if film {
                video.still = None;
            } else if let Some(still) = &mut video.still {
                still.card = card;
            }
            Chosen {
                details: Arc::new(Details::kept(video)),
                at: 0.0,
                until: 0.0,
                sure: true,
                why: String::new(),
            }
        };
        let words = || chosen(Card::spoken("Cảng đóng cửa từ sáng hôm qua"), false);
        let (film, photo) = (|| chosen(None, true), || chosen(None, false));
        let of = |parts: Vec<Chosen>| {
            let mut parts = parts.into_iter();
            let first = parts.next().expect("one");
            (
                open(1, "a", "").task,
                Settled::Found(first, parts.collect(), Vec::new()),
            )
        };
        let rows = |all: &[(Task, Settled)]| words_in_a_row(all);
        // A film before them, and they may stay; five in a row leave three.
        assert!(rows(&[of(vec![film(), words()]), of(vec![film()])]).is_empty());
        assert_eq!(
            rows(&[
                of(vec![film()]),
                of(vec![words(), words()]),
                of(vec![words(), words(), words()])
            ]),
            [(1, 1), (2, 1)]
        );
        // One photograph, and all that is said over it again and again.
        assert_eq!(
            rows(&[of(vec![photo(), words(), words(), words()])]),
            [(0, 1), (0, 3)]
        );
        let (task, settled) = of(vec![words(), film()]);
        assert!(has_video(&settled, "p") || !task.moves);
    }

    #[test]
    fn a_photograph_left_alone_is_not_up_for_all_of_a_long_passage() {
        let chosen = || Chosen {
            details: Arc::new(Details::kept(photo())),
            at: 0.0,
            until: 0.0,
            sure: true,
            why: String::new(),
        };
        let mut task = open(28, "bến cảng", "").task;
        task.text = "Cảng đóng cửa từ sáng, tàu nằm chờ ngoài khơi, hàng hóa ùn lại trên bờ".into();
        let shown = |task: &Task, settled: Settled| match not_too_long(task, settled) {
            Settled::Found(first, more, _) => (std::iter::once(first).chain(more))
                .map(|one| {
                    one.details
                        .video
                        .still
                        .as_ref()
                        .and_then(|still| still.card.clone())
                })
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        };
        task.sought.seconds = 13.7;
        let all = shown(&task, Settled::Found(chosen(), Vec::new(), Vec::new()));
        assert!(
            all.len() == 2 && all[0].is_none() && all[1].is_some(),
            "{all:?}"
        );
        // Short enough, or two of them: as it was.
        task.sought.seconds = 9.8;
        assert_eq!(
            shown(&task, Settled::Found(chosen(), Vec::new(), Vec::new())),
            [None]
        );
        task.sought.seconds = 13.7;
        let two = shown(&task, Settled::Found(chosen(), vec![chosen()], Vec::new()));
        assert_eq!(two, [None, None]);
        // What moves may be up for as long as it lasts.
        let mut film = chosen();
        film.details = Arc::new(Details::kept(video("x", "cảng")));
        assert_eq!(
            shown(&task, Settled::Found(film, Vec::new(), Vec::new())),
            [None]
        );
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
        let words = || carded(Card::spoken("một hai ba bốn").expect("words"), &[]);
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
