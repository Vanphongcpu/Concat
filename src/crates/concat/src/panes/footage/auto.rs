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

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use concat_host::footage::{self, Details, Tongue, Transcript, Trouble, Video};
use concat_host::gemini;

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
    /// Its scene, and those after it where it is long enough for more.
    Found(Chosen, Vec<Chosen>),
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

/// Chooses for each of `tasks`, telling as it goes. An error is why it could
/// not go on; what was told before stands.
pub(super) fn run(
    asker: &mut Asker,
    key: Option<String>,
    mut tasks: Vec<Task>,
    mut used: HashMap<String, Vec<(f64, f64)>>,
    run: u64,
    tell: &dyn Fn(ScriptMsg),
) -> Result<(), Failed> {
    let kit = the_kit(&asker.dirs, false, &asker.stop)?;
    asker.kit = Some(kit.clone());
    let mut key = key;
    let mut read: HashMap<String, Option<Arc<Seen>>> = HashMap::new();
    let mut failing = 0;
    for batch in tasks.chunks_mut(BATCH) {
        // Fewer at a time where each search is one of every channel too.
        let mut at = 0;
        while at < batch.len() {
            let wide = match asker.channels.len() {
                0 => 3,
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

        let told = liked(&mut key, batch, asker);
        halted(asker)?;
        for (task, liked) in batch.iter().zip(told) {
            let each = task.sought.seconds / task.shots.max(1) as f64;
            let mut scenes: Vec<Chosen> = Vec::new();
            for _ in 0..task.shots.max(1) {
                let mut order = ranked(task, &liked, &used);
                // Another video before another part of the same one.
                let shown = |at: &usize| {
                    (scenes.iter()).any(|one| one.details.video.id == task.videos[*at].id)
                };
                order.sort_by_key(shown);
                let Some(one) = choose(asker, &kit, task, each, &order, &mut read, &used)? else {
                    break;
                };
                // One more that may not fit is worse than the first held.
                if !scenes.is_empty() && !one.sure {
                    break;
                }
                (used.entry(one.details.video.id.clone()).or_default())
                    .push((one.at, one.at + each));
                scenes.push(one);
            }
            let settled = if scenes.is_empty() {
                Settled::Nothing
            } else {
                Settled::Found(scenes.remove(0), scenes)
            };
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
fn liked(key: &mut Option<String>, batch: &[Task], asker: &Asker) -> Vec<Vec<usize>> {
    let none = vec![Vec::new(); batch.len()];
    let Some(held) = key.as_ref() else {
        return none;
    };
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
    match gemini::fitting(held, &offers, &asker.stop) {
        Ok(liked) => liked,
        Err(why) => {
            log::warn!("footage: the videos are chosen without Gemini: {why:?}");
            if !matches!(why, gemini::Trouble::Wrong | gemini::Trouble::Refused) {
                *key = None;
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
/// says where. An error is YouTube turning everything away.
fn choose(
    asker: &Asker,
    kit: &footage::Kit,
    task: &Task,
    seconds: f64,
    order: &[usize],
    read: &mut HashMap<String, Option<Arc<Seen>>>,
    used: &HashMap<String, Vec<(f64, f64)>>,
) -> Result<Option<Chosen>, Failed> {
    let words = task.sought.spoken(2);
    let tongues: Vec<Tongue> = words.iter().map(|(tongue, _)| *tongue).collect();
    let mut best: Option<(usize, Chosen)> = None;
    let mut spare = None;
    for (turn, pair) in order[..order.len().min(READ)].chunks(2).enumerate() {
        halted(asker)?;
        let answers: Vec<_> = std::thread::scope(|scope| {
            let asked: Vec<_> = (pair.iter())
                .map(|at| task.videos[*at].id.as_str())
                .filter(|id| !read.contains_key(*id))
                .map(|id| {
                    let tongues = &tongues;
                    scope.spawn(move || {
                        let seen = footage::inspect(kit, id, &asker.stop).map(|details| Seen {
                            said: footage::transcripts(&details, tongues),
                            details: Arc::new(details),
                        });
                        (id.to_owned(), seen)
                    })
                })
                .collect();
            asked
                .into_iter()
                .filter_map(|one| one.join().ok())
                .collect()
        });
        for (id, seen) in answers {
            match seen {
                Ok(seen) => {
                    read.insert(id, Some(Arc::new(seen)));
                }
                // Every video after this one would be turned away too.
                Err(
                    trouble @ (Trouble::Cancelled
                    | Trouble::Verify
                    | Trouble::Busy
                    | Trouble::Offline(_)),
                ) => return Err(video_words(&trouble)),
                Err(trouble) => {
                    log::info!("footage: {id} is passed over: {trouble:?}");
                    read.insert(id, None);
                }
            }
        }
        for (nth, at) in pair.iter().enumerate() {
            let Some(Some(seen)) = read.get(&task.videos[*at].id) else {
                continue;
            };
            let taken: Vec<(f64, f64)> = (used.get(&seen.details.video.id).into_iter().flatten())
                .map(|(from, to)| (from - APART, to + APART))
                .collect();
            match place(seen, &words, &task.text, seconds, &taken) {
                (Some((at, score)), _) => {
                    // One lower in the order has to say more to be taken.
                    let score = score.saturating_sub((turn * 2 + nth) * 60).max(1);
                    if best.as_ref().is_none_or(|(held, _)| score > *held) {
                        let details = Arc::clone(&seen.details);
                        best = Some((
                            score,
                            Chosen {
                                details,
                                at,
                                sure: true,
                            },
                        ));
                    }
                }
                (None, Some(at)) if spare.is_none() => {
                    let details = Arc::clone(&seen.details);
                    spare = Some(Chosen {
                        details,
                        at,
                        sure: false,
                    });
                }
                _ => {}
            }
        }
        if best.as_ref().is_some_and(|(score, _)| *score >= 900) {
            break;
        }
    }
    Ok(best.map(|(_, chosen)| chosen).or(spare))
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
            channel: String::new(),
            duration: 100.0,
            views: 0,
            short: false,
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
