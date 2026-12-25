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

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use concat_host::footage::{self, Crop, Details, Tongue, Transcript, Trouble, Video};
use concat_host::gemini::{self, Near};
use concat_host::look::{self, Sheet};
use concat_host::script;
use concat_host::stock::Item;

use super::script::{Asker, Find, ScriptMsg, Sought};
use super::{AppDirs, Failed, Path, PathBuf, t, tf, the_kit, video_words};

/// How many passages go through together: one question to Gemini each.
const BATCH: usize = 20;
/// The most videos read for one passage, two at a time.
const READ: usize = 4;
/// A video used this often leaves the turn to others.
pub(super) const OFTEN: usize = 3;
/// How far apart two scenes of one video are kept.
const APART: f64 = 4.0;
/// How many scenes are held against pictures in one question, and the most
/// sheets that go with it; and how many such lots are at work at once.
const SCENES: usize = 14;
const SHEETS: usize = 14;
const LOTS: usize = 2;
/// A video as long as this at the most is watched whole; and how much of
/// them, and how many, go in one question: so many seconds are so much of
/// a minute's allowance.
const WATCHED: f64 = 480.0;
const FILMS: usize = 3;
/// How long one stretch of a video stays up where nothing asks for less,
/// and at the most; and how long one is good for that nobody watched.
const STRETCH: f64 = 12.0;
const LONGEST: f64 = 20.0;
const UNWATCHED: f64 = 8.0;
/// How many scenes are cut and looked at together: no more, so that the
/// first are on the timeline soon.
const CUT: usize = 6;
/// How often a scene that does not show what it was taken for is given
/// another.
const TRIES: usize = 3;
/// How well a picture is to fit to be used at all, and to be used without
/// a word.
const FITS: u32 = 45;
const SURELY: u32 = 65;
/// Below this a video is not used.
const LINES: u32 = 720;
/// How many others are held for a scene whose video will not be cut.
const SPARES: usize = 2;
/// So many searches failing one after another is YouTube, not the words.
const FAILING: usize = 3;

/// A passage to choose for.
pub(super) struct Task {
    pub id: i32,
    pub text: String,
    /// What its picture is to show, and whether any of the kind will do.
    pub see: String,
    pub common: bool,
    /// Whose names tell that it is the right one, and the countries it is
    /// of.
    pub who: String,
    pub nation: String,
    /// How many scenes it is to be shown in.
    pub shots: usize,
    pub sought: Sought,
    /// What was found before.
    pub videos: Vec<Video>,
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
                Err(trouble @ (Trouble::Cancelled | Trouble::Verify | Trouble::Busy)) => {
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

/// A passage still without a scene.
struct Open {
    task: Task,
    /// How far it may be from the very thing, by this time.
    near: Near,
    /// Every search made for it, and the names they brought.
    tried: Vec<String>,
    titles: Vec<String>,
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
}

impl Offered {
    /// How long it may go on for.
    fn reach(&self) -> f64 {
        match &self.shot {
            Shot::Tube(chosen) if chosen.until > 0.0 => chosen.until - chosen.at,
            Shot::Tube(_) => UNWATCHED,
            Shot::Film(item, _) => item.duration,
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

type Held = HashMap<String, Vec<(f64, f64)>>;
type Used = Mutex<Held>;

fn lock(used: &Used) -> MutexGuard<'_, Held> {
    used.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether another piece of video `id` is one too many.
fn often(held: &Held, id: &str) -> bool {
    held.get(id).map_or(0, Vec::len) >= OFTEN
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
    tasks: Vec<Task>,
    used: &Used,
    run: u64,
    tell: &(dyn Fn(ScriptMsg) + Sync),
) -> Result<(), Failed> {
    // The same search is made once, whoever asks.
    let searched = Mutex::new(HashMap::new());
    let sieve = Sieve {
        reader,
        about,
        searched: &searched,
        used,
        run,
        tell,
        blind: AtomicBool::new(false),
        turned: AtomicUsize::new(0),
        spare: Mutex::default(),
    };
    let mut open: Vec<Open> = (tasks.into_iter())
        .map(|task| Open {
            task: Task {
                shots: (task.sought.seconds / STRETCH).ceil().clamp(1.0, 4.0) as usize,
                ..task
            },
            near: Near::Same,
            tried: Vec::new(),
            titles: Vec::new(),
        })
        .collect();
    for near in [Near::Same, Near::Akin, Near::Kind] {
        if open.is_empty() {
            break;
        }
        if near != Near::Same {
            sieve.doing(tf("footage.doAgain", &[&open.len()]));
            sieve.reword(asker, &mut open, near)?;
        }
        open = sieve.all(asker, topics(std::mem::take(&mut open)))?;
        // What is beside it is of the same story: rather more of that than
        // something of another.
        // And from further off, sooner than leave a hole.
        if near != Near::Same && !open.is_empty() {
            let reach = if near == Near::Akin { 4 } else { 10 };
            open = sieve.borrow(asker, open, reach)?;
        }
    }
    halted(asker)?;
    for one in open {
        sieve.settle(one.task.id, Settled::Nothing);
    }
    Ok(())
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

/// What every lot goes through.
struct Sieve<'a> {
    reader: &'a Reader<'a>,
    about: &'a str,
    searched: &'a Mutex<HashMap<String, Vec<Video>>>,
    used: &'a Used,
    run: u64,
    tell: &'a (dyn Fn(ScriptMsg) + Sync),
    /// Gemini watches no more videos today: pictures of them will do.
    blind: AtomicBool,
    /// How many times in a row it would not.
    turned: AtomicUsize,
    /// What was good and not needed where it was found.
    spare: Mutex<Vec<Spare>>,
}

/// A scene left over, and the passage it was found for.
struct Spare {
    id: i32,
    see: String,
    who: String,
    nation: String,
    offered: Offered,
}

impl Sieve<'_> {
    fn doing(&self, what: String) {
        (self.tell)(ScriptMsg::Doing(self.run, what));
    }

    fn settle(&self, id: i32, settled: Settled) {
        (self.tell)(ScriptMsg::Settled(self.run, id, settled));
    }

    /// Something else to look for, a step further away.
    fn reword(&self, asker: &mut Asker, open: &mut [Open], near: Near) -> Result<(), Failed> {
        for few in open.chunks_mut(20) {
            let lacking: Vec<gemini::Lacking> = (few.iter())
                .map(|one| gemini::Lacking {
                    text: one.task.text.clone(),
                    see: one.task.see.clone(),
                    tried: one.tried.join(" / "),
                    titles: one.titles.iter().take(6).cloned().collect(),
                })
                .collect();
            let words = gemini::reworded(&asker.gemini, self.about, &lacking, near, &asker.stop);
            let words = match words {
                Ok(words) => words,
                Err(why) => {
                    log::warn!("footage: no other words: {why:?}");
                    if passing(&why) {
                        continue;
                    }
                    return Err(silent(asker, &why));
                }
            };
            for (one, words) in few.iter_mut().zip(words) {
                one.near = near;
                one.task.common |= near == Near::Kind;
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
            }
        }
        halted(asker)
    }

    /// Every topic once through: those nothing showed.
    fn all(&self, asker: &mut Asker, topics: Vec<Topic>) -> Result<Vec<Open>, Failed> {
        let waiting = Mutex::new(lots(topics));
        let lacking = Mutex::new(Vec::new());
        let ends: Vec<(Result<(), Failed>, Vec<String>)> = std::thread::scope(|scope| {
            let hands: Vec<_> = (0..LOTS)
                .map(|_| {
                    let mut asker = asker.clone();
                    let (waiting, lacking) = (&waiting, &lacking);
                    scope.spawn(move || {
                        let left = || waiting.lock().unwrap_or_else(PoisonError::into_inner);
                        loop {
                            let next = left().pop_front();
                            let Some(lot) = next else {
                                return (Ok(()), asker.lost);
                            };
                            match self.lot(&mut asker, lot) {
                                Ok(back) => (lacking.lock())
                                    .unwrap_or_else(PoisonError::into_inner)
                                    .extend(back),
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
    /// and looked at again. Those left with nothing are given back.
    fn lot(&self, asker: &mut Asker, mut lot: Vec<Topic>) -> Result<Vec<Open>, Failed> {
        // Fewer at a time where each search is one of every channel too.
        let wide = if asker.channels.is_empty() { 2 } else { 1 };
        for few in lot.chunks_mut(wide) {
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
        self.sift(asker, &mut lot)?;
        let hoped: Vec<Hoped> = lot.iter().flat_map(Topic::hoped).collect();
        self.doing(tf("footage.doRead", &[&hoped.len()]));
        self.reader.ahead(hoped.iter().cloned());

        let (mut shown, mut sources, seen) = self.sheets(asker, &lot, &hoped)?;
        let mut scenes: Vec<Open> = lot.into_iter().flat_map(|one| one.scenes).collect();
        scenes.sort_by_key(|one| one.task.id);
        let mut offered: Vec<Vec<Offered>> = vec![Vec::new(); scenes.len()];
        let unwatched = self.watch(asker, &scenes, seen, &mut offered)?;
        for seen in unwatched {
            if shown.len() < SHEETS
                && let Some(one) = as_shown(&seen)
            {
                shown.push(one);
                sources.push(Source::Tube(seen));
            }
        }
        if !shown.is_empty() {
            self.doing(tf("footage.doLook", &[&scenes.len(), &shown.len()]));
        }
        for (nth, few) in scenes.chunks(SCENES).enumerate() {
            if shown.is_empty() {
                break;
            }
            let needed: Vec<gemini::Needed> = few.iter().map(|one| needed(&one.task)).collect();
            let found = gemini::seen(&asker.gemini, self.about, &needed, &shown, &asker.stop);
            halted(asker)?;
            let found = match found {
                Ok(found) => found,
                Err(why) => {
                    log::warn!("footage: the pictures were not looked at: {why:?}");
                    if passing(&why) {
                        break;
                    }
                    return Err(silent(asker, &why));
                }
            };
            for (at, (one, fits)) in few.iter().zip(found).enumerate() {
                let kept: Vec<Offered> = (fits.iter())
                    .filter_map(|fit| weigh(one, fit, sources.get(fit.sheet)?, None))
                    .collect();
                log::info!(
                    "footage: passage {}: {} pictures named, {} let through",
                    one.task.id,
                    fits.len(),
                    kept.len()
                );
                offered[nth * SCENES + at].extend(kept);
            }
        }
        for (one, offered) in scenes.iter_mut().zip(&offered) {
            one.task.shots = pieces(&one.task, offered);
        }
        let dealt = dealt(&scenes, &offered, &mut lock(self.used));
        self.cut(asker, scenes, offered, dealt)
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
        if short.is_empty() {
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
                            let found = gemini::watched(keys, self.about, needed, &films, stop);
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
                        if !passing(&why) || turned >= 4 {
                            self.blind.store(true, Ordering::Relaxed);
                        }
                        unwatched.extend(lot.iter().cloned());
                    }
                }
            }
        }
        Ok(unwatched)
    }

    fn blind(&self) -> bool {
        self.blind.load(Ordering::Relaxed)
    }

    /// For passages nothing was found for: more of what is beside them, of
    /// the same countries, that was good and not needed.
    fn borrow(&self, asker: &mut Asker, open: Vec<Open>, reach: i32) -> Result<Vec<Open>, Failed> {
        let mut lacking = Vec::new();
        let (mut scenes, mut offered) = (Vec::new(), Vec::new());
        {
            let mut spare = self.spare.lock().unwrap_or_else(PoisonError::into_inner);
            spare.sort_by_key(|one| std::cmp::Reverse(one.offered.worth));
            for mut one in open {
                let near = |spare: &&Spare| (spare.id - one.task.id).abs();
                let nations = script::nations(&one.task.nation);
                let source = (spare.iter())
                    .filter(|spare| near(spare) <= reach)
                    .filter(|spare| nations.is_empty() || nations == script::nations(&spare.nation))
                    .min_by_key(near)
                    .map(|spare| (spare.id, spare.see.clone(), spare.who.clone()));
                let Some((from, see, who)) = source else {
                    lacking.push(one);
                    continue;
                };
                let found: Vec<Offered> = (spare.iter())
                    .filter(|spare| spare.id == from)
                    .map(|spare| {
                        let mut offered = spare.offered.clone();
                        if let Shot::Tube(chosen) = &mut offered.shot {
                            chosen.why = format!("{} · {}", chosen.why, t("footage.fitBeside"));
                            chosen.sure &= (from - one.task.id).abs() <= 2;
                        }
                        offered
                    })
                    .collect();
                // It is held against what it was found for.
                (one.task.see, one.task.who) = (see, who);
                one.task.shots = pieces(&one.task, &found);
                scenes.push(one);
                offered.push(found);
            }
        }
        if !scenes.is_empty() {
            let dealt = dealt(&scenes, &offered, &mut lock(self.used));
            lacking.extend(self.cut(asker, scenes, offered, dealt)?);
        }
        lacking.sort_by_key(|one| one.task.id);
        Ok(lacking)
    }

    /// Cuts what was dealt out, a few scenes at a time, and looks at what
    /// came: one that is not what it was taken for gives way to the next.
    /// Each few are told of as soon as they are done. Those left with
    /// nothing are given back.
    fn cut(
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
            /// Those cut again to leave a mark out: once is enough.
            framed: HashSet<usize>,
            /// One of them is to be.
            again: bool,
            /// Looked at and passed, or not to be looked at.
            done: bool,
        }
        let mut lacking = Vec::new();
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
                framed: HashSet::new(),
                again: false,
                done: false,
            })
            .collect();
        while !all.is_empty() {
            let mut few: Vec<Cutting> = all.drain(..all.len().min(CUT)).collect();
            self.doing(tf("footage.doCut", &[&few.len()]));
            for turn in 0..TRIES {
                // What is a film of a library's is fetched when it is laid.
                let work: Vec<(usize, usize, Chosen, (f64, f64))> = (few.iter().enumerate())
                    .filter(|(_, one)| !one.done)
                    .flat_map(|(nth, one)| {
                        let count = one.taken.len();
                        let seconds = one.open.task.sought.seconds;
                        (one.taken.iter()).filter_map(move |at| match &one.offered[*at].shot {
                            Shot::Tube(chosen) => {
                                let length = chosen.details.video.duration;
                                let span = super::script::span(chosen.at, seconds, count, length);
                                Some((nth, *at, chosen.clone(), span))
                            }
                            Shot::Film(..) => None,
                        })
                    })
                    .collect();
                let cut: Vec<Result<(PathBuf, bool), Failed>> = std::thread::scope(|scope| {
                    let hands: Vec<_> = (work.iter())
                        .map(|(_, _, chosen, span)| {
                            let asker = &*asker;
                            scope.spawn(move || super::cut_here(asker, &chosen.details, *span))
                        })
                        .collect();
                    (hands.into_iter())
                        .map(|hand| hand.join().unwrap_or(Err(None)))
                        .collect()
                });
                halted(asker)?;
                let mut turned: HashSet<(usize, usize)> = HashSet::new();
                let mut looked = Vec::new();
                for ((nth, at, _, _), cut) in work.iter().zip(cut) {
                    match cut {
                        Ok((path, fresh)) => {
                            if let Some(sheet) = frames(&path) {
                                let scene = (needed(&few[*nth].open.task), sheet);
                                looked.push(((*nth, *at), path, fresh, scene));
                            }
                        }
                        Err(Some(why)) => {
                            if why == t("footage.verify") {
                                return Err(Some(why));
                            }
                            log::info!("footage: a scene would not be cut: {why}");
                            turned.insert((*nth, *at));
                        }
                        Err(None) => {
                            turned.insert((*nth, *at));
                        }
                    }
                }
                if !looked.is_empty() {
                    let scenes: Vec<_> = (looked.iter())
                        .map(|(_, _, _, scene)| scene.clone())
                        .collect();
                    let said = gemini::checked(&asker.gemini, self.about, &scenes, &asker.stop);
                    halted(asker)?;
                    match said {
                        Ok(said) => {
                            for ((place, path, fresh, _), said) in looked.iter().zip(said) {
                                let one = &mut few[place.0];
                                // Where there is a turn left to look at it.
                                if let Some(edge) = said.logo
                                    && said.ok
                                    && *fresh
                                    && asker.reframe
                                    && turn + 1 < TRIES
                                    && one.framed.insert(place.1)
                                    && let Shot::Tube(chosen) = &mut one.offered[place.1].shot
                                    && let Some(crop) =
                                        Crop::without(chosen.details.video.crop, edge)
                                {
                                    Arc::make_mut(&mut chosen.details).video.crop = Some(crop);
                                    super::forget_cut(path);
                                    one.again = true;
                                }
                                if !said.ok {
                                    turned.insert(*place);
                                    // One the user had before is theirs.
                                    if *fresh {
                                        super::forget_cut(path);
                                    }
                                }
                            }
                        }
                        // Not looked at: as good as it seemed.
                        Err(why) => log::warn!("footage: the cuts were not looked at: {why:?}"),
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
                    one.taken.retain(|at| !turned.contains(&(nth, *at)));
                    if one.taken.len() == whole {
                        one.done = !std::mem::take(&mut one.again) || turn + 1 == TRIES;
                        continue;
                    }
                    one.again = false;
                    let each = one.open.task.sought.seconds / one.taken.len().max(1) as f64;
                    let long = |at: &usize| one.offered[*at].reach() >= each - 0.7;
                    if !one.taken.is_empty() && one.taken.iter().all(long) {
                        // Fewer scenes, each longer: enough, and cut anew.
                        one.done = turn + 1 == TRIES;
                    } else if turn + 1 < TRIES {
                        let each = one.open.task.sought.seconds / (one.taken.len() + 1) as f64;
                        let mut used = lock(self.used);
                        let next = (0..one.offered.len())
                            .filter(|at| !one.tried.contains(at))
                            .filter(|at| {
                                let film = matches!(one.offered[*at].shot, Shot::Film(..));
                                one.taken.is_empty() || !film
                            })
                            .filter(|at| {
                                let place = one.offered[*at].place();
                                free(&used, place, each) && !often(&used, place.0)
                            })
                            .max_by_key(|at| one.offered[*at].worth_for(each));
                        match next {
                            Some(next) => {
                                let (id, at) = one.offered[next].place();
                                used.entry(id.to_owned()).or_default().push((at, at + each));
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
                for one in over {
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
                            Some((item, sure)) => Settled::Free(item, sure),
                            None => Settled::Nothing,
                        }
                    } else {
                        let first = tubes.remove(0);
                        let spares = (one.offered.iter().enumerate())
                            .filter(|(at, _)| !one.tried.contains(at))
                            .filter_map(|(_, offered)| match &offered.shot {
                                Shot::Tube(chosen) => Some(chosen.clone()),
                                Shot::Film(..) => None,
                            })
                            .take(SPARES)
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
                    self.settle(one.open.task.id, settled);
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
            !tried.contains(at)
                && matches!(one.shot, Shot::Tube(_))
                && one.worth >= SURELY as i32
                && open.near != Near::Kind
        });
        let mut spare = self.spare.lock().unwrap_or_else(PoisonError::into_inner);
        spare.extend(good.map(|(_, one)| Spare {
            id: open.task.id,
            see: open.task.see.clone(),
            who: open.task.who.clone(),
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
        match gemini::fitting(&asker.gemini, self.about, &offers, &asker.stop) {
            Ok(liked) => {
                for (topic, liked) in lot.iter_mut().zip(liked) {
                    topic.liked = liked;
                }
            }
            Err(why) => {
                halted(asker)?;
                log::warn!("footage: the names were not sifted: {why:?}");
                if !passing(&why) {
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
        let ask = |query: &Vec<(Tongue, String)>, mut own: Asker| {
            let name = named(query);
            if let Some(held) = searched().get(&name) {
                return (Ok(held.clone()), Vec::new());
            }
            let found = own.tubes_for(query, sought.seconds);
            if let Ok(videos) = &found {
                searched().insert(name, videos.clone());
            }
            (found, own.lost)
        };
        let answers: Vec<_> = std::thread::scope(|scope| {
            let asked: Vec<_> = (queries.iter())
                .map(|query| {
                    let own = asker.clone();
                    let ask = &ask;
                    scope.spawn(move || ask(query, own))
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
        static FAILED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        if failed == queries.len() && failed > 0 {
            if FAILED.fetch_add(1, Ordering::Relaxed) + 1 >= FAILING {
                FAILED.store(0, Ordering::Relaxed);
                return Err(why);
            }
        } else {
            FAILED.store(0, Ordering::Relaxed);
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

    /// What a lot is held against, once its videos are read: the free
    /// libraries' on sheets, where any film of the kind will do, and the
    /// videos.
    fn sheets(
        &self,
        asker: &mut Asker,
        lot: &[Topic],
        hoped: &[Hoped],
    ) -> Result<(Vec<gemini::Shown>, Vec<Source>, Vec<Arc<Seen>>), Failed> {
        let mut shown: Vec<gemini::Shown> = Vec::new();
        let mut sources: Vec<Source> = Vec::new();
        let mut held: HashSet<String> = HashSet::new();
        for topic in lot {
            let common = topic.scenes.iter().any(|one| one.task.common);
            if !common || sources.len() >= SHEETS / 3 {
                continue;
            }
            let longest = (topic.scenes.iter()).map(|one| one.task.sought.seconds);
            let found = asker.films(&topic.en, longest.fold(0.0, f64::max));
            let mut items = Vec::new();
            let mut pictures = Vec::new();
            for item in found {
                if held.insert(item.id.clone())
                    && let Ok(frame) =
                        concat_host::stock::picture(self.reader.dirs, &item.thumb, 480)
                {
                    pictures.push((items.len() as f64, frame));
                    items.push(item);
                }
            }
            halted(asker)?;
            if let Some(sheet) = look::sheet(&pictures) {
                let name = format!(
                    "kho phim miễn phí, mỗi khung một phim khác nhau ({})",
                    topic.en
                );
                shown.push(gemini::Shown {
                    name,
                    sheet: Arc::new(sheet),
                    said: Vec::new(),
                });
                sources.push(Source::Films(items));
            }
        }
        let mut wanted: Vec<Hoped> = (hoped.iter())
            .filter(|one| held.insert(one.video.id.clone()))
            .cloned()
            .collect();
        wanted.truncate(SHEETS - sources.len());
        let seen = (self.reader.read(&wanted)?.into_iter().flatten())
            .filter(|seen| asker.takes(&seen.details) && seen.details.lines() >= LINES)
            .collect();
        Ok((shown, sources, seen))
    }
}

/// What a video is called, by whom, and when: for one who is to tell what
/// it is of.
fn called(details: &Details) -> String {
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
    }
}

/// Some pictures of a scene that is here, one each few seconds.
fn frames(path: &Path) -> Option<Sheet> {
    let path = path.to_string_lossy();
    let length = concat_host::media::probe(&path).ok()?.duration?;
    let count = (length / 2.2).ceil().clamp(3.0, 9.0) as usize;
    let pictures: Vec<_> = (0..count)
        .filter_map(|nth| {
            let part = nth as f64 / (count - 1) as f64;
            let at = length * (0.04 + 0.92 * part);
            let frame = concat_host::media::still_at(&path, at, 640).ok()?;
            Some((at, frame))
        })
        .collect();
    look::strip(&pictures)
}

/// Where a stretch that was watched begins and ends, and whether it is to
/// be slowed.
#[derive(Clone, Copy)]
struct Spot {
    at: f64,
    until: f64,
    slow: bool,
}

/// Whether a picture may show a passage, and what it is worth: some gates,
/// and only what is through them is weighed. It is to be of the right
/// country, by what is seen and not by what is asked for; the people and
/// the event are to be the right ones, by what is said there or what the
/// video is called; it is to be filmed, and nobody presenting; and it
/// is to be sharp, which was seen to when it was read.
fn weigh(open: &Open, fit: &gemini::Fit, source: &Source, spot: Option<Spot>) -> Option<Offered> {
    let task = &open.task;
    if !fit.clean || fit.fit < FITS || !(fit.right || task.common && fit.fit >= SURELY + 10) {
        return None;
    }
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
            // Nobody in a library's film has a name.
            if !task.who.trim().is_empty() && !task.common || !nations("") {
                return None;
            }
            // Free for anyone to use: first where only the kind matters.
            worth += if open.near == Near::Kind { 12 } else { -6 };
            Shot::Film(
                item.clone(),
                fit.right && fit.fit >= SURELY && open.near == Near::Same,
            )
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
            if !nations(&told) {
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
    Some(Offered { shot, worth })
}

/// What each scene is given, by its places in what it was `offered`: dealt
/// out for all of them together. The one that stands to lose most by
/// waiting chooses first, a video used before is worth less each time, and
/// less still beside the scene it was used in. What is given is noted in
/// `used`.
fn dealt(scenes: &[Open], offered: &[Vec<Offered>], used: &mut Held) -> Vec<Vec<usize>> {
    let mut given: Vec<Vec<usize>> = vec![Vec::new(); scenes.len()];
    let most = scenes.iter().map(|one| one.task.shots.max(1)).max();
    for turn in 0..most.unwrap_or(0) {
        let mut waiting: Vec<usize> = (0..scenes.len())
            .filter(|nth| turn < scenes[*nth].task.shots.max(1))
            // Another scene only for one that has its first.
            .filter(|nth| given[*nth].len() == turn)
            .collect();
        while !waiting.is_empty() {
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
                            && !often(used, one.place().0)
                            && one.reach() >= each * 0.5
                    })
                    .map(|(at, one)| {
                        let id = one.place().0;
                        let before = used.get(id).map_or(0, Vec::len) as i32;
                        let mut worth = one.worth_for(each) - before * 4;
                        if beside(id) {
                            worth -= 4;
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
                            (own.tubes(&task.sought), own.lost)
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
    fn the_likeliest_are_read_first_and_one_used_often_last() {
        let task = Task {
            id: 1,
            text: String::new(),
            see: String::new(),
            common: false,
            who: String::new(),
            nation: String::new(),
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

    fn open(id: i32, vi: &str, who: &str) -> Open {
        Open {
            task: Task {
                id,
                text: String::new(),
                see: String::new(),
                common: false,
                who: who.into(),
                nation: String::new(),
                shots: 1,
                sought: Sought {
                    vi: vi.into(),
                    en: String::new(),
                    seconds: 5.0,
                },
                videos: Vec::new(),
            },
            near: Near::Same,
            tried: Vec::new(),
            titles: Vec::new(),
        }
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
        assert_eq!(dealt(&scenes, &all, &mut used), [vec![1], vec![0], vec![]]);
        assert_eq!(used["a"], [(11.0, 16.0)]);
        // The next is of another video where it can be.
        let all = [
            vec![offered("c", 10.0, 90)],
            vec![offered("c", 40.0, 85), offered("d", 10.0, 75)],
            vec![offered("a", 12.0, 99), offered("c", 70.0, 60)],
        ];
        assert_eq!(
            dealt(&scenes, &all, &mut used),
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
        let given = dealt(&[long], &all, &mut HashMap::new());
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
            },
            calm: true,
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

    #[test]
    fn no_video_is_used_more_than_three_times() {
        let scenes: Vec<Open> = (1..=5).map(|id| open(id, "", "")).collect();
        let all: Vec<Vec<Offered>> = (0..5)
            .map(|nth| vec![offered("a", nth as f64 * 15.0, 90)])
            .collect();
        let dealt = dealt(&scenes, &all, &mut HashMap::new());
        assert_eq!(
            dealt.iter().filter(|given| !given.is_empty()).count(),
            OFTEN
        );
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
