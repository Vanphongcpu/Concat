// SPDX-License-Identifier: AGPL-3.0-or-later
//! The ways to deal scenes out that are held against each other. The first is
//! the app's own, by the app's own functions; what wins here goes into
//! `auto/dealing.rs`, and only then into the app.

use crate::dealing::{self, Clip, Held, Kind, Rules, Scene};
use crate::gpt45;

/// What there is to show a passage by: from when to when it is so. What nobody
/// watched has one moment and no end.
#[derive(Clone, Debug)]
pub struct Stretch {
    pub id: String,
    pub from: f64,
    pub to: f64,
    pub worth: i32,
    pub kind: Kind,
    pub title: String,
}

/// A passage and all there is for it.
#[derive(Clone, Debug)]
pub struct Wanted {
    pub id: i32,
    pub seconds: f64,
    pub same: bool,
    pub moves: bool,
    pub all: Vec<Stretch>,
}

pub struct Case {
    pub wanted: Vec<Wanted>,
    pub used: Held,
    pub left: f64,
    pub often: usize,
}

/// A piece given: which of its stretches, and from when.
pub type Piece = (usize, f64);

/// What a cut more is to be worth: some four seconds of what it shows. Each is
/// one more that the model may turn down, and the passage with it.
const CUT: f64 = 300.0;
/// What a second is worth past the end of what is right, and past what is known
/// of a video nobody watched: it may well go on, it is looked at once it is cut,
/// and a passage with nothing is lost for certain.
const WRONG: f64 = -60.0;
const UNKNOWN: f64 = 20.0;
const UNWATCHED: f64 = 8.0;
const STILL: f64 = 9.0;
const STILL_MOST: f64 = 10.0;

pub const ALL: [&str; 9] = [
    "app",
    "noi",
    "dai",
    "nhieu-lan",
    "noi-nhieu",
    "doi-cho",
    "chung",
    "chung-ky",
    "gpt45",
];

/// How often one video may be used: three times in five minutes, as the app has
/// it, and more in a longer narration. By hand it was up to six in fifteen.
fn often(case: &Case) -> usize {
    // Of all of it: what has its scenes already is no longer among the wanted.
    let whole = case.wanted.iter().map(|one| one.seconds).sum::<f64>()
        + (case.used.values().flatten())
            .map(|(from, to)| to - from)
            .sum::<f64>();
    case.often.max((whole / 100.0).round() as usize).min(8)
}

pub fn deal(way: &str, case: &Case) -> Option<Vec<Vec<Piece>>> {
    let now = Rules::NOW;
    // Two scenes of one video may touch: in the films cut by hand half of those
    // used again do.
    let touch = Rules { apart: 0.0, ..now };
    // One that was watched to its end stays up for as long as it is right.
    let long = Rules {
        longest: 40.0,
        stretch: 20.0,
        ..now
    };
    Some(match way {
        "app" => as_the_app(&now, case, false, case.often),
        "noi" => as_the_app(&touch, case, false, case.often),
        "dai" => as_the_app(&long, case, true, case.often),
        "nhieu-lan" => as_the_app(&now, case, false, often(case)),
        "noi-nhieu" => as_the_app(&touch, case, false, often(case)),
        // The app's rules, and only who gives way to whom is new.
        "doi-cho" => together(&now, case, case.often, 0.0),
        "chung" => together(&touch, case, often(case), 0.0),
        // And what is just let through is worth next to nothing: a model turns
        // most of that down, or lets what is wrong by.
        "chung-ky" => together(&touch, case, often(case), 45.0),
        "gpt45" => as_gpt45(case),
        _ => return None,
    })
}

/// The pieces of each stretch for scenes of `each` seconds, as the app cuts
/// them.
fn windows(rules: &Rules, one: &Wanted, each: f64) -> (Vec<Clip>, Vec<Piece>) {
    let (mut clips, mut pieces) = (Vec::new(), Vec::new());
    for (nth, stretch) in one.all.iter().enumerate() {
        let moments = if stretch.to > stretch.from && stretch.kind == Kind::Video {
            dealing::moments(rules, (stretch.from, stretch.to), each)
        } else {
            vec![stretch.from]
        };
        for at in moments {
            let reach = match stretch.kind {
                Kind::Still => STILL,
                _ if stretch.to > stretch.from => stretch.to - at,
                _ => UNWATCHED,
            };
            clips.push(Clip {
                id: stretch.id.clone(),
                at,
                reach,
                worth: stretch.worth,
                kind: stretch.kind,
                title: stretch.title.clone(),
            });
            pieces.push((nth, at));
        }
    }
    (clips, pieces)
}

fn as_the_app(rules: &Rules, case: &Case, anew: bool, often: usize) -> Vec<Vec<Piece>> {
    let (mut scenes, mut offered, mut places) = (Vec::new(), Vec::new(), Vec::new());
    for one in &case.wanted {
        let first = (one.seconds / rules.stretch).ceil().clamp(1.0, 4.0);
        let (mut clips, mut pieces) = windows(rules, one, one.seconds / first);
        let long: Vec<(f64, Kind)> = clips.iter().map(|one| (one.reach, one.kind)).collect();
        let shots = dealing::pieces(rules, one.seconds, &long);
        if anew {
            (clips, pieces) = windows(rules, one, one.seconds / shots as f64);
        }
        scenes.push(Scene {
            id: one.id,
            seconds: one.seconds,
            shots,
            same: one.same,
            moves: one.moves,
        });
        offered.push(clips);
        places.push(pieces);
    }
    let mut used = case.used.clone();
    let mut left = case.left;
    let given = dealing::dealt(rules, &scenes, &offered, &mut used, &mut left, often);
    (given.iter().zip(places))
        .map(|(given, places)| given.iter().map(|at| places[*at]).collect())
        .collect()
}

/// HBHStudio GPT 45's planner, offered a moment each five seconds of a stretch.
fn as_gpt45(case: &Case) -> Vec<Vec<Piece>> {
    let mut places: Vec<Vec<Piece>> = Vec::new();
    let needs: Vec<gpt45::Need> = (case.wanted.iter())
        .map(|one| {
            let (mut options, mut pieces) = (Vec::new(), Vec::new());
            for (nth, stretch) in one.all.iter().enumerate() {
                let watched = stretch.to > stretch.from;
                let begin = stretch.from
                    + if watched && stretch.from > 0.5 {
                        0.8
                    } else {
                        0.0
                    };
                let moments = if watched {
                    ((stretch.to - begin) / 5.0).ceil().max(1.0)
                } else {
                    1.0
                };
                for step in 0..moments.min(12.0) as usize {
                    let at = begin + step as f64 * 5.0;
                    options.push(gpt45::Clip {
                        source: stretch.id.clone(),
                        start: at,
                        end: match stretch.kind {
                            Kind::Still => at + STILL_MOST,
                            _ if watched => stretch.to,
                            _ => at + UNWATCHED,
                        },
                        score: stretch.worth,
                        timed: watched && stretch.kind == Kind::Video,
                        photo: stretch.kind == Kind::Still,
                        solo: false,
                    });
                    pieces.push((nth, at));
                }
            }
            places.push(pieces);
            gpt45::Need {
                seconds: one.seconds,
                priority: 0,
                max_uses: 20,
                options,
            }
        })
        .collect();
    (gpt45::assign(&needs, &case.used, case.left, false)
        .iter()
        .zip(places))
    .map(|(given, places)| given.iter().map(|at| places[*at]).collect())
    .collect()
}

fn past(stretch: &Stretch) -> f64 {
    if stretch.kind == Kind::Video && stretch.to <= stretch.from {
        UNKNOWN
    } else {
        WRONG
    }
}

/// What one passage is given, where the others keep theirs.
struct Table<'a> {
    rules: &'a Rules,
    case: &'a Case,
    often: usize,
    given: Vec<Vec<Piece>>,
    /// What a stretch is worth that is as good as none, of a hundred.
    least: f64,
}

impl Table<'_> {
    fn value(&self, stretch: &Stretch) -> f64 {
        ((f64::from(stretch.worth) - self.least) * 100.0 / (100.0 - self.least)).max(3.0)
    }

    /// The moments taken but for those of passage `but`.
    fn taken(&self, id: &str, but: usize) -> Vec<(f64, f64)> {
        let mut found = self.case.used.get(id).cloned().unwrap_or_default();
        for (nth, given) in self.given.iter().enumerate().filter(|(nth, _)| *nth != but) {
            let one = &self.case.wanted[nth];
            let each = one.seconds / given.len().max(1) as f64;
            found.extend(
                (given.iter().filter(|(at, _)| one.all[*at].id == id))
                    .map(|(_, at)| (*at, at + each)),
            );
        }
        found
    }

    fn stills(&self, but: usize) -> f64 {
        (self.given.iter().enumerate())
            .filter(|(nth, _)| *nth != but)
            .map(|(nth, given)| {
                let one = &self.case.wanted[nth];
                let each = one.seconds / given.len().max(1) as f64;
                let still = |piece: &&Piece| one.all[piece.0].kind == Kind::Still;
                given.iter().filter(still).count() as f64 * each
            })
            .sum()
    }

    /// The first moment of `stretch` from which `each` seconds are free, and how
    /// many of them it is right for.
    fn place(&self, stretch: &Stretch, each: f64, taken: &[(f64, f64)]) -> Option<(f64, f64)> {
        if stretch.to <= stretch.from || stretch.kind != Kind::Video {
            let reach = match stretch.kind {
                Kind::Still => STILL_MOST,
                _ if stretch.to > stretch.from => stretch.to - stretch.from,
                _ => UNWATCHED,
            };
            let free = taken
                .iter()
                .all(|(a, b)| stretch.from >= *b || stretch.from + each <= *a)
                && (stretch.kind != Kind::Still || taken.is_empty());
            return free.then_some((stretch.from, reach));
        }
        let begin = if stretch.from > 0.5 {
            stretch.from + 0.8
        } else {
            stretch.from
        };
        let mut starts = vec![begin];
        starts.extend(
            taken
                .iter()
                .map(|(_, to)| to + self.rules.apart)
                .filter(|at| *at > begin),
        );
        starts.sort_by(f64::total_cmp);
        (starts.into_iter())
            .filter(|at| stretch.to - at >= (each * 0.5).max(3.0))
            .filter(|at| {
                (taken.iter()).all(|(a, b)| {
                    *at >= b + self.rules.apart - 1e-6 || at + each + self.rules.apart <= a + 1e-6
                })
            })
            .map(|at| (at, stretch.to - at))
            .max_by(|one, other| {
                let whole = |one: &(f64, f64)| one.1.min(each);
                whole(one)
                    .total_cmp(&whole(other))
                    .then(other.0.total_cmp(&one.0))
            })
    }

    /// The best that passage `nth` can be shown by, and what that is worth.
    fn best(&self, nth: usize) -> (f64, Vec<Piece>) {
        let one = &self.case.wanted[nth];
        let taken: Vec<Vec<(f64, f64)>> = one
            .all
            .iter()
            .map(|stretch| self.taken(&stretch.id, nth))
            .collect();
        let room = self.case.left - self.stills(nth);
        let mut found: (f64, Vec<Piece>) = (0.0, Vec::new());
        for shots in 1..=4usize {
            let each = one.seconds / shots as f64;
            if shots > 1 && each < 4.5 {
                break;
            }
            let most = if one.same {
                self.often
            } else {
                self.often.min(self.rules.like)
            };
            let mut ranked: Vec<(f64, usize, f64)> = (one.all.iter().enumerate())
                .filter(|(at, _)| taken[*at].len() < most)
                .filter(|(_, stretch)| {
                    stretch.kind != Kind::Still || !one.moves && each <= STILL_MOST
                })
                .filter_map(|(at, stretch)| {
                    let (from, reach) = self.place(stretch, each, &taken[at])?;
                    // What is not right is worth nothing, and takes from what is.
                    let right = reach.min(each);
                    let worth = right * self.value(stretch) + (each - right) * past(stretch)
                        - (each - self.rules.longest).max(0.0) * 40.0;
                    (worth > 0.0).then_some((worth, at, from))
                })
                .collect();
            ranked.sort_by(|one, other| other.0.total_cmp(&one.0).then(one.1.cmp(&other.1)));
            let (mut worth, mut given, mut photos) = (0.0, Vec::<Piece>::new(), 0.0);
            for (each_worth, at, from) in ranked {
                let stretch = &one.all[at];
                let clash = (given.iter()).any(|(other, begun)| {
                    one.all[*other].id == stretch.id && from < begun + each && *begun < from + each
                });
                let still = stretch.kind == Kind::Still;
                if clash || still && photos + each > room + 0.5 {
                    continue;
                }
                photos += if still { each } else { 0.0 };
                worth += each_worth;
                given.push((at, from));
                if given.len() == shots {
                    break;
                }
            }
            worth -= CUT * (shots - 1) as f64;
            if given.len() == shots && worth > found.0 {
                found = (worth, given);
            }
        }
        found
    }

    fn worth(&self, nth: usize) -> f64 {
        let one = &self.case.wanted[nth];
        let given = &self.given[nth];
        let each = one.seconds / given.len().max(1) as f64;
        let all: f64 = (given.iter())
            .map(|(at, from)| {
                let stretch = &one.all[*at];
                let reach = match stretch.kind {
                    Kind::Still => STILL_MOST,
                    _ if stretch.to > stretch.from => stretch.to - from,
                    _ => UNWATCHED,
                };
                let right = reach.min(each);
                right * self.value(stretch) + (each - right) * past(stretch)
                    - (each - self.rules.longest).max(0.0) * 40.0
            })
            .sum();
        all - CUT * given.len().saturating_sub(1) as f64
    }
}

/// All passages at once: the one with the least to choose among first, and then
/// each gives way to another where both together are worth more for it.
fn together(rules: &Rules, case: &Case, often: usize, least: f64) -> Vec<Vec<Piece>> {
    let count = case.wanted.len();
    let mut table = Table {
        rules,
        case,
        often,
        given: vec![Vec::new(); count],
        least,
    };
    let mut order: Vec<usize> = (0..count).collect();
    order.sort_by_key(|nth| (case.wanted[*nth].all.len(), *nth));
    for nth in &order {
        table.given[*nth] = table.best(*nth).1;
    }
    for _ in 0..3 {
        let mut better = false;
        for nth in 0..count {
            // Those who hold what this one could be shown by.
            let rivals: Vec<usize> = (0..count)
                .filter(|other| *other != nth)
                .filter(|other| {
                    table.given[*other].iter().any(|(at, _)| {
                        let id = &case.wanted[*other].all[*at].id;
                        case.wanted[nth].all.iter().any(|one| one.id == *id)
                    })
                })
                .collect();
            for other in std::iter::once(nth).chain(rivals) {
                let before = (table.given[nth].clone(), table.given[other].clone());
                let held = table.worth(nth)
                    + if other == nth {
                        0.0
                    } else {
                        table.worth(other)
                    };
                table.given[nth].clear();
                table.given[other].clear();
                table.given[nth] = table.best(nth).1;
                if other != nth {
                    table.given[other] = table.best(other).1;
                }
                let now = table.worth(nth)
                    + if other == nth {
                        0.0
                    } else {
                        table.worth(other)
                    };
                if now > held + 1.0 {
                    better = true;
                } else {
                    (table.given[nth], table.given[other]) = before;
                    if other == nth {
                        table.given[nth] = table.given[other].clone();
                    }
                }
            }
        }
        if !better {
            break;
        }
    }
    table.given
}
