// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! A script's videos found and chosen with nobody asked: for each passage
//! YouTube is searched, the likeliest of what it gives are read, and the
//! place is taken where what is said in the video is what the passage says.
//!
//! Three things judge a video, each better than the one before: how much
//! of the words its name has, which names Gemini would take where there is
//! a key, and its captions. A video with none, or that never says the
//! words, may still show them; one is taken only when no other says them,
//! at what is played again most, and is marked to be looked at.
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
use concat_host::stock::Item;

use super::script::{Asker, Find, ScriptMsg, Sought};
use super::{Failed, the_kit, video_words};

/// How many passages go through together: one question to Gemini each.
const BATCH: usize = 20;
/// The most videos read for one passage, two at a time.
const READ: usize = 4;
/// A video used this often leaves the turn to others.
pub(super) const OFTEN: usize = 3;
/// How far apart two scenes of one video are kept.
const APART: f64 = 2.0;
/// How many others are held for a scene whose video will not be cut.
const SPARES: usize = 2;
/// So many searches failing one after another is YouTube, not the words.
const FAILING: usize = 3;

/// A passage to choose for.
pub(super) struct Task {
    pub id: i32,
    pub text: String,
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
    /// Nothing of YouTube's, and a free library's film in its place.
    Free(Item),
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
}

/// The videos read and to be read, by a few hands at once.
struct Reader<'a> {
    kit: &'a footage::Kit,
    stop: &'a AtomicBool,
    held: Mutex<Reading>,
    bell: Condvar,
}

#[derive(Default)]
struct Reading {
    /// None for one that would not be read.
    read: HashMap<String, Option<Arc<Seen>>>,
    /// Everything asked for, read or not.
    asked: HashSet<String>,
    waiting: VecDeque<Video>,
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

    /// `videos` are likely to be wanted.
    fn ahead(&self, videos: impl Iterator<Item = Video>) {
        let mut held = self.held();
        for video in videos {
            if held.asked.insert(video.id.clone()) {
                held.waiting.push_back(video);
            }
        }
        drop(held);
        self.bell.notify_all();
    }

    /// `videos`, waited for: before all that is only likely.
    fn read(&self, videos: &[&Video]) -> Result<Vec<Option<Arc<Seen>>>, Failed> {
        let mut held = self.held();
        for video in videos.iter().rev() {
            if held.asked.insert(video.id.clone()) {
                held.waiting.push_front((*video).clone());
            } else if let Some(at) = held.waiting.iter().position(|one| one.id == video.id)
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
                .map_while(|video| held.read.get(&video.id).cloned())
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
            let video = loop {
                if held.over || held.lost.is_some() || self.stop.load(Ordering::Relaxed) {
                    return;
                }
                match held.waiting.pop_front() {
                    Some(video) => break video,
                    None => held = self.rest(held),
                }
            };
            drop(held);
            let seen = self.look(&video);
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

    fn look(&self, video: &Video) -> Result<Seen, Trouble> {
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
        Ok(Seen {
            said: footage::transcripts(&details, &[Tongue::Vietnamese, Tongue::English]),
            details: Arc::new(details),
        })
    }
}

/// Chooses for each of `tasks`, telling as it goes. An error is why it could
/// not go on; what was told before stands.
pub(super) fn run(
    asker: &mut Asker,
    tasks: Vec<Task>,
    used: HashMap<String, Vec<(f64, f64)>>,
    run: u64,
    tell: &dyn Fn(ScriptMsg),
) -> Result<(), Failed> {
    let kit = the_kit(&asker.dirs, false, &asker.stop)?;
    asker.kit = Some(kit.clone());
    let stop = Arc::clone(&asker.stop);
    let reader = Reader {
        kit: &kit,
        stop: &stop,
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
        through(asker, &reader, tasks, used, run, tell)
    })
}

fn through(
    asker: &mut Asker,
    reader: &Reader<'_>,
    mut tasks: Vec<Task>,
    mut used: HashMap<String, Vec<(f64, f64)>>,
    run: u64,
    tell: &dyn Fn(ScriptMsg),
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
                for channel in lost {
                    asker.channels.retain(|held| *held != channel);
                    if !asker.lost.contains(&channel) {
                        asker.lost.push(channel);
                    }
                }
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

        let told = liked(&mut asks_gemini, batch, asker);
        halted(asker)?;
        for (task, liked) in batch.iter().zip(&told) {
            let likely = 1 + task.shots.clamp(1, 2);
            let order = ranked(task, liked, &used);
            reader.ahead(
                (order.into_iter().take(likely)).filter_map(|at| task.videos.get(at).cloned()),
            );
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
                    .map_or(Settled::Nothing, Settled::Free)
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
fn liked(asks: &mut bool, batch: &[Task], asker: &Asker) -> Vec<Vec<usize>> {
    let none = vec![Vec::new(); batch.len()];
    if !*asks {
        return none;
    }
    let offers: Vec<gemini::Offer> = (batch.iter())
        .map(|task| gemini::Offer {
            text: task.text.clone(),
            titles: task
                .videos
                .iter()
                .map(|video| video.title.clone())
                .collect(),
        })
        .collect();
    match gemini::fitting(&asker.gemini, &offers, &asker.stop) {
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
        let videos: Vec<&Video> = pair.iter().map(|at| &task.videos[*at]).collect();
        for (nth, seen) in reader.read(&videos)?.into_iter().enumerate() {
            // What a video's own page says of it, which a list may not.
            let Some(seen) = seen.filter(|seen| asker.takes(&seen.details)) else {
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
                (None, Some(at)) => spare.push(chosen(at, false)),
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
