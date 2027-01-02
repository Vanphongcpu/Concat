// SPDX-License-Identifier: AGPL-3.0-or-later
//! Who gets which scene, and nothing else: no window, no network, no model and
//! no file. `scripts/thu-thuat-toan` compiles this very file and deals recorded
//! runs out again with it, so what is measured there is what the app does.
//! Nothing but the standard library may be used here, for that.

use std::collections::{HashMap, HashSet};

/// The moments of each video that are taken: from when to when.
pub type Held = HashMap<String, Vec<(f64, f64)>>;

/// What two ways to deal differ by. [`Rules::NOW`] is what the app does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    /// How far apart two scenes of one video are, in seconds.
    pub apart: f64,
    /// How many passages may be shown by pieces of one video that is only like
    /// what is told of.
    pub like: usize,
    /// How long a scene usually is, and how long it may be where that leaves
    /// fewer of them.
    pub stretch: f64,
    pub longest: f64,
    /// How much less a library's film of the same thing again is worth, and a
    /// third photograph in a row.
    pub again: i32,
    pub third: i32,
    /// How many seconds short of a scene are let pass.
    pub short: f64,
    /// What is worth so much will do, and no more is looked for.
    pub plenty: i32,
}

impl Rules {
    pub const NOW: Rules = Rules {
        apart: 4.0,
        like: 2,
        stretch: 12.0,
        longest: 20.0,
        again: 25,
        third: 15,
        short: 0.7,
        plenty: 74,
    };
}

/// A passage to be shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub id: i32,
    pub seconds: f64,
    /// In how many scenes.
    pub shots: usize,
    /// Only the very thing will do, and not what is like it.
    pub same: bool,
    /// Nothing that stands still.
    pub moves: bool,
}

impl Scene {
    pub fn each(&self) -> f64 {
        self.seconds / self.shots.max(1) as f64
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Video,
    Still,
    /// A library's film.
    Film,
}

/// What could show a passage.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    /// Of which video, and from when.
    pub id: String,
    pub at: f64,
    /// For how long it goes on being so.
    pub reach: f64,
    pub worth: i32,
    pub kind: Kind,
    /// What a library's film is labelled; nothing for the others.
    pub title: String,
}

/// What something that is right for `reach` seconds is worth to be up for
/// `each`: where it is shorter something else comes into it.
pub fn worth_for(rules: &Rules, worth: i32, reach: f64, each: f64) -> i32 {
    worth - ((each - rules.short - reach).max(0.0) * 4.0) as i32
}

/// Whether two films of a library are of one thing, by what they are
/// labelled: the same keyboard typed on twice is seen to be.
pub fn alike(one: &str, other: &str) -> bool {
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

/// Whether another piece of video `id` is one more than `most`.
pub fn often(held: &Held, id: &str, most: usize) -> bool {
    held.get(id).map_or(0, Vec::len) >= most
}

/// Whether nothing of `each` seconds from there was taken before.
pub fn free(rules: &Rules, held: &Held, (id, at): (&str, f64), each: f64) -> bool {
    (held.get(id).into_iter().flatten())
        .all(|(from, to)| at >= to + rules.apart || at + each + rules.apart <= *from)
}

/// From when a stretch that was watched from `from` to `to` is cut, for scenes
/// of `each` seconds: a long one is good for several.
pub fn moments(rules: &Rules, (from, to): (f64, f64), each: f64) -> Vec<f64> {
    // A second is as near as it is told: what was before may still be up.
    let mut at = if from > 0.5 { from + 0.8 } else { from };
    let mut found = Vec::new();
    while found.len() < 4 && to - at >= 3.0 && (found.is_empty() || to - at >= each * 0.7) {
        found.push(at);
        at += each + rules.apart + 0.5;
    }
    found
}

/// How many pieces a passage of `seconds` is shown in, by how long each there
/// is for it goes on and whether it is a library's film: as many as leave each
/// some ten seconds, one where one will do for all of it, or more where they
/// are short.
pub fn pieces(rules: &Rules, seconds: f64, offered: &[(f64, Kind)]) -> usize {
    let usual = (seconds / rules.stretch).ceil().clamp(1.0, 4.0) as usize;
    let least = (seconds / rules.longest).ceil().clamp(1.0, 4.0) as usize;
    let enough = |count: &usize| {
        let each = seconds / *count as f64;
        let long = (offered.iter()).filter(|(reach, kind)| {
            *reach >= each - rules.short && (*count == 1 || *kind != Kind::Film)
        });
        long.count() >= *count
    };
    std::iter::once(usual)
        .chain((least..usual).rev())
        .chain(usual + 1..=4)
        .find(enough)
        .unwrap_or(usual)
}

/// Whether each scene has all it is to be shown by, and one more to fall back
/// on, by how much and how long each there is for it is worth.
pub fn served(rules: &Rules, scenes: &[(f64, usize)], offered: &[Vec<(i32, f64)>]) -> bool {
    scenes.iter().zip(offered).all(|((each, shots), offered)| {
        let good = (offered.iter())
            .filter(|(worth, reach)| worth_for(rules, *worth, *reach, *each) >= rules.plenty);
        good.count() > *shots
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
pub fn dealt(
    rules: &Rules,
    scenes: &[Scene],
    offered: &[Vec<Clip>],
    used: &mut Held,
    left: &mut f64,
    often_at: usize,
) -> Vec<Vec<usize>> {
    let still = |clip: &Clip| clip.kind == Kind::Still;
    let mut given: Vec<Vec<usize>> = vec![Vec::new(); scenes.len()];
    let most = scenes.iter().map(|one| one.shots.max(1)).max();
    for turn in 0..most.unwrap_or(0) {
        let mut waiting: Vec<usize> = (0..scenes.len())
            .filter(|nth| turn < scenes[*nth].shots.max(1))
            // Another scene only for one that has its first.
            .filter(|nth| given[*nth].len() == turn)
            .collect();
        while !waiting.is_empty() {
            let room = *left;
            // What is only like it is not all over the place.
            let most_of = |nth: usize| {
                if scenes[nth].same {
                    often_at
                } else {
                    often_at.min(rules.like)
                }
            };
            let ranked = |nth: usize| -> Vec<(i32, usize)> {
                let each = scenes[nth].each();
                let beside = |id: &str| {
                    [nth.checked_sub(1), Some(nth + 1)]
                        .into_iter()
                        .flatten()
                        .filter_map(|other| Some((other, given.get(other)?)))
                        .any(|(other, held)| held.iter().any(|at| offered[other][*at].id == id))
                };
                let mut found: Vec<(i32, usize)> = (offered[nth].iter().enumerate())
                    .filter(|(at, one)| {
                        !given[nth].contains(at)
                            && free(rules, used, (&one.id, one.at), each)
                            && !often(used, &one.id, most_of(nth))
                            && one.reach >= each * 0.5
                            && (!still(one) || room > 0.5)
                            // Found for another passage and named for this
                            // one: for the first minute it is none at all.
                            && !(scenes[nth].moves && still(one))
                    })
                    .map(|(at, one)| {
                        let before = used.get(&one.id).map_or(0, Vec::len) as i32;
                        let mut worth = worth_for(rules, one.worth, one.reach, each) - before * 4;
                        if beside(&one.id) {
                            worth -= 4;
                        }
                        let again = one.kind == Kind::Film
                            && (given.iter().zip(offered)).any(|(held, offered)| {
                                held.iter().any(|at| {
                                    offered[*at].kind == Kind::Film
                                        && alike(&one.title, &offered[*at].title)
                                })
                            });
                        if again {
                            worth -= rules.again;
                        }
                        let stills = given[nth].iter().filter(|at| still(&offered[nth][**at]));
                        if still(one) {
                            worth -= 9 * stills.count() as i32;
                            // Nor a third in a row over passages.
                            let is = |by: isize| {
                                (nth.checked_add_signed(by))
                                    .filter(|other| {
                                        (scenes.get(*other)).is_some_and(|other| {
                                            other.id == scenes[nth].id + by as i32
                                        })
                                    })
                                    .is_some_and(|other| {
                                        !given[other].is_empty()
                                            && (given[other].iter())
                                                .all(|at| still(&offered[other][*at]))
                                    })
                            };
                            if is(-1) && is(-2) || is(-1) && is(1) || is(1) && is(2) {
                                worth -= rules.third;
                            }
                        }
                        // One story from one video hangs together.
                        if (given[nth].iter()).any(|at| offered[nth][*at].id == one.id) {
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
                let one = &offered[nth][at];
                let each = scenes[nth].each();
                (used.entry(one.id.clone()).or_default()).push((one.at, one.at + each));
                if still(one) {
                    *left -= each;
                }
                given[nth].push(at);
            }
        }
    }
    given
}
