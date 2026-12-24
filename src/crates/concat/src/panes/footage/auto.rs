// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! A script's videos found and chosen with nobody asked.
//!
//! With a key to Gemini they are chosen by sight ([`by_sight`]). What a
//! video is called and what is said in it do not tell what it shows: chosen
//! by those alone, half the scenes were a presenter at a desk or a board of
//! text. So each passage's search goes through a sieve, coarse to fine: the
//! names that could show it, then the pictures along those few videos,
//! looked at, and the very picture that shows it. A passage nothing shows
//! is looked for again in its second words, then in new ones written from
//! what the first brought. One still without is left without: no picture is
//! mended in a minute, a wrong one goes out unseen.
//!
//! Without a key they are chosen by name and by what is said
//! ([`by_words`]): the place is where the video says what the passage does.
//!
//! Reading a video is what takes the time, some ten seconds each, so a few
//! are read at once and ahead of being needed: the likeliest of every
//! passage while the first is being chosen for.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use concat_host::footage::{self, Details, Tongue, Transcript, Trouble, Video};
use concat_host::gemini;
use concat_host::look::{self, Sheet};
use concat_host::stock::Item;

use super::script::{Asker, Find, ScriptMsg, Sought};
use super::{AppDirs, Failed, the_kit, video_words};

/// How many passages go through together: one question to Gemini each.
const BATCH: usize = 20;
/// The most videos read for one passage, two at a time.
const READ: usize = 4;
/// A video used this often leaves the turn to others.
pub(super) const OFTEN: usize = 3;
/// How far apart two scenes of one video are kept.
const APART: f64 = 4.0;
/// How many passages are chosen for by sight together, and how many such
/// lots at once.
const LOT: usize = 16;
const LOTS: usize = 2;
/// How many of them are held against pictures in one question, and the most
/// sheets that go with it.
const SCENES: usize = 8;
const SHEETS: usize = 14;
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
    /// The words are said there.
    pub sure: bool,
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
    text: String,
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
        let length = details.video.duration;
        let mut sheet = None;
        if (self.sheets || self.reframe)
            && let Some(board) = &details.board
        {
            // Where it speaks of what is hoped for, and all along it.
            let mut spoken: Vec<f64> = Vec::new();
            for (tongue, words) in &hoped.words {
                let Some(said) = said.iter().find(|said| said.tongue == *tongue) else {
                    continue;
                };
                for _ in 0..3 {
                    let taken: Vec<(f64, f64)> =
                        spoken.iter().map(|at| (at - 8.0, at + 12.0)).collect();
                    let Some((at, _)) = said.moment(words, &hoped.text, 1.0, &taken) else {
                        break;
                    };
                    spoken.extend([at, at + board.step().max(4.0)]);
                }
            }
            let pictures = look::along(self.dirs, board, length, &spoken);
            if self.reframe {
                let frames: Vec<_> = pictures.iter().map(|(_, frame)| frame).collect();
                details.video.crop = look::framing(&frames);
            }
            if self.sheets {
                sheet = look::sheet(&pictures).map(Arc::new);
            }
        }
        Ok(Seen {
            said,
            details: Arc::new(details),
            sheet,
        })
    }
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
        let left = if asker.gemini.is_empty() {
            tasks
        } else {
            by_sight(asker, &reader, about, tasks, &used, run, tell)?
        };
        let used = used.into_inner().unwrap_or_else(PoisonError::into_inner);
        by_words(asker, &reader, about, left, used, run, tell)
    })
}

/// A passage on its way through the sieve.
struct Sifted {
    task: Task,
    /// What it is looked for by this time, and what was found.
    query: Vec<(Tongue, String)>,
    en: String,
    videos: Vec<Video>,
    /// Those whose names could show it, by their places.
    liked: Vec<usize>,
    /// Every search made for it, and the names they brought.
    tried: Vec<String>,
    titles: Vec<String>,
    /// The scenes that show it.
    scenes: Vec<Shot>,
}

/// A scene seen to fit: of a video, or a free library's film.
enum Shot {
    Tube(Chosen),
    Film(Item),
}

/// One sheet shown: a video's pictures, or a picture of each of some films.
enum Source {
    Tube(Arc<Seen>),
    Films(Vec<Item>),
}

type Used = Mutex<HashMap<String, Vec<(f64, f64)>>>;

fn lock(used: &Used) -> MutexGuard<'_, HashMap<String, Vec<(f64, f64)>>> {
    used.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Chooses for `tasks` by looking at pictures, a few lots at once. Those it
/// could not go on with, Gemini having stopped answering, are given back.
fn by_sight(
    asker: &mut Asker,
    reader: &Reader<'_>,
    about: &str,
    tasks: Vec<Task>,
    used: &Used,
    run: u64,
    tell: &(dyn Fn(ScriptMsg) + Sync),
) -> Result<Vec<Task>, Failed> {
    let mut lots: Vec<Vec<Task>> = Vec::new();
    for task in tasks {
        match lots.last_mut() {
            Some(lot) if lot.len() < LOT => lot.push(task),
            _ => lots.push(vec![task]),
        }
    }
    let waiting = Mutex::new(VecDeque::from(lots));
    let left = Mutex::new(Vec::new());
    // The same search is made once, whoever asks.
    let searched = Mutex::new(HashMap::new());
    let deaf = AtomicBool::new(false);
    let ends: Vec<(Result<(), Failed>, Vec<String>)> = std::thread::scope(|scope| {
        let hands: Vec<_> = (0..LOTS)
            .map(|_| {
                let mut asker = asker.clone();
                let (waiting, left, searched, deaf) = (&waiting, &left, &searched, &deaf);
                scope.spawn(move || {
                    loop {
                        let next = waiting
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .pop_front();
                        let Some(lot) = next else {
                            return (Ok(()), asker.lost);
                        };
                        if deaf.load(Ordering::Relaxed) {
                            left.lock()
                                .unwrap_or_else(PoisonError::into_inner)
                                .extend(lot);
                            continue;
                        }
                        let sieve = Sieve {
                            reader,
                            about,
                            searched,
                            used,
                            run,
                            tell,
                        };
                        match sieve.lot(&mut asker, lot) {
                            Ok(back) if back.is_empty() => {}
                            Ok(back) => {
                                deaf.store(true, Ordering::Relaxed);
                                left.lock()
                                    .unwrap_or_else(PoisonError::into_inner)
                                    .extend(back);
                            }
                            Err(why) => return (Err(why), asker.lost),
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
        for channel in lost {
            asker.channels.retain(|held| *held != channel);
            if !asker.lost.contains(&channel) {
                asker.lost.push(channel);
            }
        }
        end?;
    }
    let mut left = left.into_inner().unwrap_or_else(PoisonError::into_inner);
    left.sort_by_key(|task| task.id);
    Ok(left)
}

/// What every lot goes through.
struct Sieve<'a> {
    reader: &'a Reader<'a>,
    about: &'a str,
    searched: &'a Mutex<HashMap<String, Vec<Video>>>,
    used: &'a Used,
    run: u64,
    tell: &'a (dyn Fn(ScriptMsg) + Sync),
}

impl Sieve<'_> {
    /// Chooses for a lot; what Gemini would not answer for is given back.
    fn lot(&self, asker: &mut Asker, lot: Vec<Task>) -> Result<Vec<Task>, Failed> {
        let mut all: Vec<Sifted> = (lot.into_iter())
            .map(|task| Sifted {
                query: asker.first(&task.sought),
                en: task.sought.en.clone(),
                videos: Vec::new(),
                liked: Vec::new(),
                tried: Vec::new(),
                titles: Vec::new(),
                scenes: Vec::new(),
                task,
            })
            .collect();
        for round in 0..3 {
            let mut open: Vec<&mut Sifted> =
                all.iter_mut().filter(|one| one.scenes.is_empty()).collect();
            if open.is_empty() {
                break;
            }
            match round {
                0 => {}
                1 => {
                    for one in &mut open {
                        one.query = asker.second(&one.task.sought);
                    }
                    // Those with no second words wait for new ones.
                    open.retain(|one| !one.query.is_empty());
                }
                _ => {
                    let lacking: Vec<gemini::Lacking> = (open.iter())
                        .map(|one| gemini::Lacking {
                            text: one.task.text.clone(),
                            see: one.task.see.clone(),
                            tried: one.tried.join(" / "),
                            titles: one.titles.iter().take(8).cloned().collect(),
                        })
                        .collect();
                    let words = gemini::reworded(&asker.gemini, self.about, &lacking, &asker.stop);
                    halted(asker)?;
                    let Ok(words) = words else {
                        break;
                    };
                    for (one, (vi, en)) in open.iter_mut().zip(words) {
                        one.query = asker.worded(&vi, &en);
                        if !en.is_empty() {
                            one.en = en;
                        }
                    }
                }
            }
            if !self.round(asker, &mut open, round > 0)? {
                // What was found before it stopped answering stands.
                let (done, left): (Vec<_>, Vec<_>) =
                    (all.into_iter()).partition(|one| !one.scenes.is_empty());
                self.settle(done);
                return Ok(left.into_iter().map(|one| one.task).collect());
            }
        }
        self.settle(all);
        Ok(Vec::new())
    }

    fn settle(&self, all: Vec<Sifted>) {
        for one in all {
            let mut tubes = Vec::new();
            let mut film = None;
            for shot in one.scenes {
                match shot {
                    Shot::Tube(chosen) => tubes.push(chosen),
                    Shot::Film(item) if tubes.is_empty() && film.is_none() => film = Some(item),
                    Shot::Film(_) => {}
                }
            }
            let settled = match film {
                Some(item) => Settled::Free(item, true),
                None if tubes.is_empty() => Settled::Nothing,
                None => {
                    let spares = tubes.split_off(one.task.shots.clamp(1, tubes.len()));
                    let first = tubes.remove(0);
                    Settled::Found(first, tubes, spares)
                }
            };
            (self.tell)(ScriptMsg::Settled(self.run, one.task.id, settled));
        }
    }

    /// One time through: searched, sifted by name, read, looked at. False
    /// when Gemini answers no more.
    fn round(
        &self,
        asker: &mut Asker,
        open: &mut [&mut Sifted],
        films: bool,
    ) -> Result<bool, Failed> {
        self.search(asker, open)?;
        let offers: Vec<gemini::Offer> = (open.iter())
            .map(|one| gemini::Offer {
                text: one.task.text.clone(),
                see: one.task.see.clone(),
                titles: (one.videos.iter())
                    .map(|video| {
                        let minutes = (video.duration / 60.0).ceil();
                        format!("{} ({}, {minutes} phút)", video.title, video.channel)
                    })
                    .collect(),
            })
            .collect();
        if offers.iter().any(|offer| !offer.titles.is_empty()) {
            match gemini::fitting(&asker.gemini, self.about, &offers, &asker.stop) {
                Ok(liked) => {
                    for (one, liked) in open.iter_mut().zip(liked) {
                        one.liked = liked;
                    }
                }
                Err(why) => {
                    halted(asker)?;
                    log::warn!("footage: the names were not sifted: {why:?}");
                    if !matches!(why, gemini::Trouble::Wrong | gemini::Trouble::Refused) {
                        return Ok(false);
                    }
                    for one in open.iter_mut() {
                        one.liked = (0..one.videos.len().min(2)).collect();
                    }
                }
            }
        }
        // The first of every passage before the second of any.
        for nth in 0..3 {
            self.reader
                .ahead(open.iter().filter_map(|one| one.hoped(nth)));
        }
        for few in open.chunks_mut(SCENES) {
            if !self.look(asker, few, films)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Searches for each, the same words once.
    fn search(&self, asker: &mut Asker, open: &mut [&mut Sifted]) -> Result<(), Failed> {
        let named = |query: &[(Tongue, String)]| {
            let words: Vec<String> = query
                .iter()
                .map(|(_, words)| words.to_lowercase())
                .collect();
            words.join("|")
        };
        let searched = || self.searched.lock().unwrap_or_else(PoisonError::into_inner);
        let mut wanted: Vec<(String, Vec<(Tongue, String)>, f64)> = Vec::new();
        for one in open.iter() {
            let name = named(&one.query);
            if !one.query.is_empty()
                && !searched().contains_key(&name)
                && wanted.iter().all(|(held, ..)| *held != name)
            {
                wanted.push((name, one.query.clone(), one.task.sought.seconds));
            }
        }
        // Fewer at a time where each search is one of every channel too.
        let wide = match asker.channels.len() {
            0 => hands(),
            1 => 2,
            _ => 1,
        };
        let mut failing = 0;
        for few in wanted.chunks(wide) {
            let answers: Vec<_> = std::thread::scope(|scope| {
                let asked: Vec<_> = (few.iter())
                    .map(|(_, query, seconds)| {
                        let mut own = asker.clone();
                        scope.spawn(move || {
                            let found = own.tubes_for(query, *seconds);
                            (found, own.lost)
                        })
                    })
                    .collect();
                asked.into_iter().map(|one| one.join()).collect()
            });
            for ((name, ..), answer) in few.iter().zip(answers) {
                let (found, lost) = answer.unwrap_or((Err(None), Vec::new()));
                asker.lose(lost);
                halted(asker)?;
                match found {
                    Ok(videos) => {
                        failing = 0;
                        searched().insert(name.clone(), videos);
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
        for one in open.iter_mut() {
            one.liked.clear();
            let found = searched().get(&named(&one.query)).cloned();
            one.videos = found.unwrap_or_default();
            one.videos
                .retain(|video| !one.titles.contains(&video.title));
            one.tried
                .extend(one.query.iter().map(|(_, words)| words.clone()));
            one.titles
                .extend(one.videos.iter().map(|video| video.title.clone()));
            if !one.videos.is_empty() {
                let finds = one.videos.iter().cloned().map(Find::Tube).collect();
                (self.tell)(ScriptMsg::Looked(self.run, one.task.id, Ok(finds)));
            }
        }
        Ok(())
    }

    /// Holds a few passages against the pictures of what was found for
    /// them all: one's video may show another's scene better.
    fn look(
        &self,
        asker: &mut Asker,
        few: &mut [&mut Sifted],
        films: bool,
    ) -> Result<bool, Failed> {
        let mut shown: Vec<gemini::Shown> = Vec::new();
        let mut sources: Vec<Source> = Vec::new();
        let mut held: HashSet<String> = HashSet::new();
        for one in few.iter() {
            if !(films || one.task.common) || sources.len() >= SHEETS / 2 {
                continue;
            }
            let found = asker.films(&one.en, one.task.sought.seconds);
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
                    one.en
                );
                let sheet = Arc::new(sheet);
                shown.push(gemini::Shown { name, sheet });
                sources.push(Source::Films(items));
            }
        }
        for nth in 0..3 {
            let hoped: Vec<Hoped> = (few.iter())
                .filter_map(|one| one.hoped(nth))
                .filter(|one| held.insert(one.video.id.clone()))
                .take(SHEETS.saturating_sub(sources.len()))
                .collect();
            for seen in self.reader.read(&hoped)?.into_iter().flatten() {
                let Some(sheet) = &seen.sheet else {
                    continue;
                };
                if asker.takes(&seen.details) && seen.details.lines() >= LINES {
                    let name = seen.details.video.title.clone();
                    let sheet = Arc::clone(sheet);
                    shown.push(gemini::Shown { name, sheet });
                    sources.push(Source::Tube(seen));
                }
            }
        }
        if shown.is_empty() {
            return Ok(true);
        }
        let scenes: Vec<(String, String)> = (few.iter())
            .map(|one| (one.task.text.clone(), one.task.see.clone()))
            .collect();
        let found = gemini::seen(&asker.gemini, self.about, &scenes, &shown, &asker.stop);
        halted(asker)?;
        let found = match found {
            Ok(found) => found,
            Err(why) => {
                log::warn!("footage: the pictures were not looked at: {why:?}");
                return Ok(matches!(
                    why,
                    gemini::Trouble::Wrong | gemini::Trouble::Refused
                ));
            }
        };
        let empty = found.iter().filter(|best| best.is_empty()).count();
        log::info!(
            "footage: {} passages held against {} sheets, {empty} without a picture",
            few.len(),
            shown.len()
        );
        for (one, best) in few.iter_mut().zip(found) {
            one.scenes = self.taken(&one.task, &best, &sources);
        }
        Ok(true)
    }

    /// The scenes at the pictures picked for a passage, those still free:
    /// what it is shown in, and what may stand in for that.
    fn taken(&self, task: &Task, best: &[(usize, usize)], sources: &[Source]) -> Vec<Shot> {
        let each = task.sought.seconds / task.shots.max(1) as f64;
        let mut used = lock(self.used);
        let mut found: Vec<Shot> = Vec::new();
        // One used often gives way to another that fits too.
        let often = |place: &(usize, usize)| match &sources[place.0] {
            Source::Tube(seen) => used.get(&seen.details.video.id).map_or(0, Vec::len) >= OFTEN,
            Source::Films(_) => false,
        };
        let mut best = best.to_vec();
        best.sort_by_key(often);
        for (sheet, frame) in best {
            if found.len() >= task.shots + SPARES {
                break;
            }
            match &sources[sheet] {
                Source::Films(items) => {
                    let Some(item) = items.get(frame) else {
                        continue;
                    };
                    if used.contains_key(&item.id) {
                        continue;
                    }
                    if found.is_empty() {
                        used.insert(item.id.clone(), Vec::new());
                    }
                    found.push(Shot::Film(item.clone()));
                }
                Source::Tube(seen) => {
                    let Some(at) =
                        (seen.sheet.as_ref()).and_then(|sheet| sheet.moments.get(frame).copied())
                    else {
                        continue;
                    };
                    let last = (seen.details.video.duration - each).max(0.0);
                    let at = (at.min(last) * 10.0).round() / 10.0;
                    let id = &seen.details.video.id;
                    let free = (used.get(id).into_iter().flatten())
                        .all(|(from, to)| at >= to + APART || at + each + APART <= *from);
                    if !free {
                        continue;
                    }
                    // What only stands by is free for others.
                    if found.len() < task.shots {
                        used.entry(id.clone()).or_default().push((at, at + each));
                    }
                    found.push(Shot::Tube(Chosen {
                        details: Arc::clone(&seen.details),
                        at,
                        sure: true,
                    }));
                }
            }
        }
        found
    }
}

impl Sifted {
    /// The one liked in that place, to be read.
    fn hoped(&self, nth: usize) -> Option<Hoped> {
        let video = self.videos.get(*self.liked.get(nth)?)?;
        Some(Hoped {
            video: video.clone(),
            words: self.query.clone(),
            text: self.task.text.clone(),
        })
    }
}

/// Chooses for `tasks` by what videos are called and what is said in them.
fn by_words(
    asker: &mut Asker,
    reader: &Reader<'_>,
    about: &str,
    mut tasks: Vec<Task>,
    mut used: HashMap<String, Vec<(f64, f64)>>,
    run: u64,
    tell: &(dyn Fn(ScriptMsg) + Sync),
) -> Result<(), Failed> {
    let mut asks_gemini = !asker.gemini.is_empty();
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

        let told = liked(&mut asks_gemini, about, batch, asker);
        halted(asker)?;
        for (task, liked) in batch.iter().zip(&told) {
            let likely = 1 + task.shots.clamp(1, 2);
            let order = ranked(task, liked, &used);
            reader.ahead((order.into_iter().take(likely)).map(|at| hoped(task, at)));
        }
        for (task, liked) in batch.iter().zip(&told) {
            let each = task.sought.seconds / task.shots.max(1) as f64;
            let mut scenes: Vec<Chosen> = Vec::new();
            let mut others: Vec<Chosen> = Vec::new();
            for _ in 0..task.shots.max(1) {
                let mut order = ranked(task, liked, &used);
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

/// Which videos Gemini would take for each passage; none said where it is
/// not asked or does not answer, and then it is not asked again.
fn liked(asks: &mut bool, about: &str, batch: &[Task], asker: &Asker) -> Vec<Vec<usize>> {
    let none = vec![Vec::new(); batch.len()];
    if !*asks {
        return none;
    }
    let offers: Vec<gemini::Offer> = (batch.iter())
        .map(|task| gemini::Offer {
            text: task.text.clone(),
            see: task.see.clone(),
            titles: task
                .videos
                .iter()
                .map(|video| video.title.clone())
                .collect(),
        })
        .collect();
    match gemini::fitting(&asker.gemini, about, &offers, &asker.stop) {
        Ok(liked) => liked,
        Err(why) => {
            log::warn!("footage: the videos are chosen without Gemini: {why:?}");
            if !matches!(why, gemini::Trouble::Wrong | gemini::Trouble::Refused) {
                *asks = false;
            }
            none
        }
    }
}

/// The places of a passage's videos in the order they are worth reading.
fn ranked(task: &Task, liked: &[usize], used: &HashMap<String, Vec<(f64, f64)>>) -> Vec<usize> {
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
            liked
                .iter()
                .position(|held| held == at)
                .unwrap_or(liked.len()),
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
        text: task.text.clone(),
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
                sure,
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
            ranked(&task, &[], &used),
            [2, 1, 0],
            "by name; the short one is out"
        );
        assert_eq!(
            ranked(&task, &[1], &used),
            [1, 2, 0],
            "Gemini's before the rest"
        );
        used.insert("b".to_owned(), vec![(0.0, 5.0); OFTEN]);
        assert_eq!(ranked(&task, &[1], &used), [2, 0, 1]);
    }
}
