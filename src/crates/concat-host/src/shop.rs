// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! What a shop that passes questions on sells, which changes from one week
//! to the next: which models there are, what each counts its tokens as, how
//! each did in the test the app brings ([`crate::exam`]), and which to offer
//! the user in place of the one in use.
//!
//! Nothing here changes what is used. What is new is put to the test within
//! an allowance and offered; the user takes it or leaves it.

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::exam;
use crate::gemini::{Compared, Key, Maker, Trouble};

const FILE: &str = "shop.json";
/// What the tests of a week may take at the most, as the shop counts it.
pub const ALLOWANCE: u64 = 200_000;
/// One that counts each token as more than this is told of and not tried by
/// itself.
const DEAR: f64 = 2.0;
/// What a test takes before any was made, before what the shop counts it as.
const GUESS: u64 = 55_000;
/// Longer than this over one question is too long for a whole narration.
const SLOW: f64 = 60.0;
/// And longer than this is not waited for at all, hard or not: two of a
/// shop's took 127 and 142 seconds and had everything right.
const LOST: f64 = 100.0;

/// Who makes a model, as its name says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Family {
    /// Google's.
    Gemini,
    /// OpenAI's.
    Gpt,
    /// Anthropic's.
    Claude,
    /// xAI's.
    Grok,
    /// Anybody else's: listed, and never chosen by itself.
    Other,
}

impl Family {
    /// As they stand on the page.
    pub const ALL: [Family; 5] = [
        Family::Gemini,
        Family::Gpt,
        Family::Claude,
        Family::Grok,
        Family::Other,
    ];

    /// Whose `model` is.
    pub fn of(model: &str) -> Family {
        let name = model.rsplit('/').next().unwrap_or(model).to_lowercase();
        let begins = |with: &str| name.starts_with(with);
        if begins("gemini") {
            Family::Gemini
        } else if begins("gpt") {
            Family::Gpt
        } else if begins("claude") {
            Family::Claude
        } else if begins("grok") {
            Family::Grok
        } else {
            Family::Other
        }
    }
}

/// A model as the shop has it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Sold {
    /// What it is asked for by.
    pub name: String,
    /// How many tokens of the key one of its own takes; none where the shop
    /// does not say.
    pub times: Option<f64>,
    /// Whether it is shown pictures, where that is known.
    pub sees: Option<bool>,
    /// It makes pictures, films or sound, and writes nothing.
    pub maker: bool,
    /// What the shop makes of it, a hundred being good.
    pub quality: f64,
}

impl Sold {
    /// Whether it may do this app's work: it reads, writes, and is not known
    /// to be blind.
    pub fn is_of_use(&self) -> bool {
        const NOT: [&str; 12] = [
            "tts",
            "audio",
            "image",
            "embedding",
            "embed",
            "transcribe",
            "scribe",
            "video",
            "omni",
            "realtime",
            "uncensored",
            "abliterated",
        ];
        let odd = (self.name.split(['-', '/', '_', ':']))
            .any(|part| NOT.contains(&part.to_lowercase().as_str()));
        !self.maker && !odd && self.sees != Some(false)
    }

    /// The model it is an early or a dated state of, where its name says so.
    fn state_of(&self) -> Option<String> {
        let parts: Vec<&str> = self.name.split('-').collect();
        let marks = |part: &str| {
            matches!(part, "preview" | "exp" | "experimental" | "latest" | "beta")
                || part.len() == 8 && part.starts_with("20") && part.parse::<u32>().is_ok()
        };
        let dated = |at: usize| {
            parts[at].len() == 4 && parts[at].starts_with("20") && parts[at].parse::<u32>().is_ok()
        };
        let at = (1..parts.len()).find(|at| marks(parts[*at]) || dated(*at))?;
        Some(parts[..at].join("-"))
    }
}

/// How a model did in the test.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Mark {
    /// Whose mark it is.
    pub model: String,
    /// Which test it was, [`exam::EDITION`].
    pub edition: u32,
    /// How many it had right; none where it did not come to an end.
    pub right: Option<usize>,
    /// How long it was over a question, and over the longest.
    pub seconds: f64,
    /// The longest of them.
    pub longest: f64,
    /// What it took, before what the shop counts it as.
    pub tokens: u64,
    /// What it was wrong about, and how often.
    pub slips: Vec<(exam::Slip, usize)>,
    /// How far apart two marks of the same picture were at the most.
    pub leapt: u32,
}

impl Mark {
    fn passed(&self) -> bool {
        self.right
            .is_some_and(|right| right * 100 >= exam::WHOLE * 85)
    }
}

/// Two models to use, for what is ordinary and for what is hard.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Pair {
    /// For what is ordinary, which is most of it.
    pub ordinary: String,
    /// For the few hard questions.
    pub hard: String,
}

/// What came of reading the shop's list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct News {
    /// There now and not before, and of use here.
    pub fresh: Vec<String>,
    /// How many are there; none where neither list could be read.
    pub count: usize,
}

/// All that is known of the shop, kept from one day to the next. The key is
/// not in it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Shop {
    /// Which shop it is of.
    of: String,
    /// The day it was last read, and whether it was then.
    pub read: Option<u64>,
    /// What it sells.
    pub sold: Vec<Sold>,
    /// Every name ever there.
    known: Vec<String>,
    /// How they did.
    pub marks: Vec<Mark>,
    /// Those the user wants held against each other.
    pub ticked: Vec<String>,
    /// What a week's tests may take; none for [`ALLOWANCE`], and nought for
    /// no test that was not asked for.
    pub allowance: Option<u64>,
    week: u64,
    /// What this week's took so far.
    pub spent: u64,
    /// New ones not tried yet.
    waiting: Vec<String>,
    /// New ones the user is told of.
    pub fresh: Vec<String>,
    /// What to use instead, until the user says.
    pub offer: Option<Pair>,
    /// What was used before the user took an offer.
    pub before: Option<Pair>,
    declined: Vec<Pair>,
}

/// Where what is known of the shop at `base` is kept.
fn file_of(base: &str) -> String {
    format!("shop-{:016x}.json", crate::media::fnv1a(base.as_bytes()))
}

/// The day it is, from the first of 1970.
pub fn today() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() / 86_400)
}

impl Shop {
    /// What is kept of the shop at `base`; nothing of another.
    pub fn of(config: &Path, base: &str) -> Shop {
        let read = |file: &str| {
            std::fs::read(config.join(file))
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Shop>(&bytes).ok())
        };
        let last = read(FILE);
        if let Some(shop) = last.clone().filter(|shop| shop.of == base) {
            return shop;
        }
        match read(&file_of(base)).filter(|shop| shop.of == base) {
            Some(shop) => shop,
            None => Shop {
                of: base.to_owned(),
                // What the user set is the user's, whichever shop it is.
                allowance: last.and_then(|shop| shop.allowance),
                ..Shop::default()
            },
        }
    }

    /// Whether it is of the shop at `base`.
    pub fn is_of(&self, base: &str) -> bool {
        self.of == base
    }

    /// Keeps it beside the settings.
    pub fn save(&self, config: &Path) {
        let written = serde_json::to_vec_pretty(self).map_err(|error| error.to_string());
        let done = written.and_then(|bytes| {
            // One of its own, for there may be several shops, and the one that
            // was there before there were.
            std::fs::create_dir_all(config).map_err(|error| error.to_string())?;
            for file in [file_of(&self.of).as_str(), FILE] {
                let beside = config.join(format!("{file}.new"));
                std::fs::write(&beside, &bytes)
                    .and_then(|()| std::fs::rename(&beside, config.join(file)))
                    .map_err(|error| error.to_string())?;
            }
            Ok(())
        });
        if let Err(why) = done {
            log::warn!("shop: not kept: {why}");
        }
    }

    /// `model` as the shop has it now.
    pub fn sells(&self, model: &str) -> Option<&Sold> {
        self.sold.iter().find(|sold| sold.name == model)
    }

    /// Those of a family that may do this app's work.
    pub fn family(&self, family: Family) -> Vec<&Sold> {
        (self.sold.iter())
            .filter(|sold| Family::of(&sold.name) == family && sold.is_of_use())
            .collect()
    }

    /// How `model` did in the test as it is now.
    pub fn mark(&self, model: &str) -> Option<&Mark> {
        (self.marks.iter()).find(|mark| mark.model == model && mark.edition == exam::EDITION)
    }

    /// Takes in what the key opens and what the shop tells everybody of its
    /// models. Where only one of the two could be read that one is it, and
    /// where neither could all stays as it was.
    pub fn heard(&mut self, opens: &[String], told: Vec<Sold>, day: u64) -> News {
        let mut sold: Vec<Sold> = if opens.is_empty() {
            told
        } else {
            (opens.iter())
                .map(|name| {
                    (told.iter().find(|one| one.name == *name))
                        .or(self.sells(name).filter(|_| told.is_empty()))
                        .cloned()
                        .unwrap_or_else(|| Sold {
                            name: name.clone(),
                            ..Sold::default()
                        })
                })
                .collect()
        };
        if sold.is_empty() {
            return News::default();
        }
        sold.sort_by(|a, b| a.name.cmp(&b.name));
        let first = self.known.is_empty();
        let fresh: Vec<String> = (sold.iter())
            .filter(|one| !first && one.is_of_use() && !self.known.contains(&one.name))
            // An early state of one that is there is nothing new.
            .filter(|one| {
                (one.state_of()).is_none_or(|whole| !sold.iter().any(|two| two.name == whole))
            })
            .map(|one| one.name.clone())
            .collect();
        for one in &sold {
            if !self.known.contains(&one.name) {
                self.known.push(one.name.clone());
            }
        }
        let there = |name: &String| sold.iter().any(|one| one.name == *name);
        self.waiting.retain(there);
        self.fresh.retain(there);
        self.ticked.retain(there);
        self.waiting.extend(fresh.iter().cloned());
        self.fresh.extend(fresh.iter().cloned());
        if (self.offer.as_ref()).is_some_and(|pair| !there(&pair.ordinary) || !there(&pair.hard)) {
            self.offer = None;
        }
        self.sold = sold;
        self.read = Some(day);
        News {
            fresh,
            count: self.sold.len(),
        }
    }

    /// What a test of `model` will take, as the shop counts it; none where
    /// it does not say what that is.
    pub fn estimate(&self, model: &str) -> Option<u64> {
        let times = self.sells(model)?.times?;
        let tokens = match self.mark(model).filter(|mark| mark.tokens > 0) {
            Some(mark) => mark.tokens,
            None => {
                let made: Vec<u64> = (self.marks.iter())
                    .filter(|mark| mark.edition == exam::EDITION && mark.right.is_some())
                    .map(|mark| mark.tokens)
                    .collect();
                if made.is_empty() {
                    GUESS
                } else {
                    made.iter().sum::<u64>() / made.len() as u64
                }
            }
        };
        Some((tokens as f64 * times) as u64)
    }

    /// What a mark cost, as the shop counts it now.
    fn cost(&self, mark: &Mark) -> Option<f64> {
        Some(mark.tokens as f64 * self.sells(&mark.model)?.times?)
    }

    /// What a week's tests may take.
    pub fn allowed(&self) -> u64 {
        self.allowance.unwrap_or(ALLOWANCE)
    }

    /// Whether a new one is tried without being asked for: of a maker the
    /// user trusts, seeing, not dear, and no early state of anything.
    fn sits(&self, sold: &Sold) -> bool {
        Family::of(&sold.name) != Family::Other
            && sold.is_of_use()
            && sold.sees == Some(true)
            && sold.times.is_some_and(|times| times <= DEAR)
            && sold.state_of().is_none()
    }

    /// The new ones to be put to the test now, and `used` before them where
    /// it never was: without its mark there is nothing to hold theirs
    /// against. None where this week's allowance does not reach.
    pub fn due(&mut self, used: &str, day: u64) -> Vec<String> {
        // Weeks begin on a Monday; the first day of all was a Thursday.
        let week = (day + 3) / 7;
        if self.week != week {
            (self.week, self.spent) = (week, 0);
        }
        let waiting = std::mem::take(&mut self.waiting);
        // Those that are not tried by themselves are told of and no more.
        self.waiting = (waiting.into_iter())
            .filter(|name| self.sells(name).is_some_and(|sold| self.sits(sold)))
            .filter(|name| self.mark(name).is_none())
            .collect();
        let mut left = self.allowed().saturating_sub(self.spent);
        let mut due = Vec::new();
        let base =
            (self.mark(used).is_none() && self.sells(used).is_some()).then(|| used.to_owned());
        for name in base.iter().chain(&self.waiting) {
            match self.estimate(name) {
                Some(takes) if takes <= left => {
                    left -= takes;
                    due.push(name.clone());
                }
                // Without it the others say nothing.
                _ if base.as_ref() == Some(name) => return Vec::new(),
                _ => {}
            }
        }
        if due.iter().all(|name| Some(name) == base.as_ref()) {
            return Vec::new();
        }
        due
    }

    /// Writes down how one did, and what it took of the week's allowance
    /// where nobody had asked for it.
    pub fn marked(&mut self, one: &Compared, unasked: bool) {
        let mark = Mark {
            model: one.model.clone(),
            edition: exam::EDITION,
            right: one.right.as_ref().ok().copied(),
            seconds: one.seconds,
            longest: one.longest,
            tokens: one.tokens,
            slips: one.slips.clone(),
            leapt: one.leapt,
        };
        if unasked {
            let times = self.sells(&one.model).and_then(|sold| sold.times);
            self.spent += (one.tokens as f64 * times.unwrap_or(DEAR)) as u64;
        }
        // The shop out of reach or its key empty says nothing of the model.
        let unheard = |why: &Trouble| {
            matches!(
                why,
                Trouble::Cancelled
                    | Trouble::Key
                    | Trouble::Spent
                    | Trouble::Drained
                    | Trouble::Offline(_)
            )
        };
        if one.right.as_ref().is_err_and(unheard) {
            return;
        }
        self.waiting.retain(|name| *name != one.model);
        self.marks
            .retain(|held| held.model != one.model && held.edition == exam::EDITION);
        self.marks.push(mark);
    }

    /// Those that passed, are sold, and may be offered: of the four makers, or
    /// put to the test by the user's own hand.
    fn good(&self) -> impl Iterator<Item = (&Mark, f64)> {
        (self.marks.iter())
            .filter(|mark| mark.edition == exam::EDITION && mark.passed())
            .filter(|mark| {
                Family::of(&mark.model) != Family::Other || self.ticked.contains(&mark.model)
            })
            .filter_map(|mark| Some((mark, self.cost(mark)?)))
    }

    /// Works out what to offer in place of `used`. As good as what is in use
    /// is within a question of it, for less by three tenths or that much
    /// sooner; better is three questions, for about as much.
    pub fn weigh(&mut self, used: &Pair) {
        let ordinary = self.instead(&used.ordinary, true);
        let hard = self.instead(&used.hard, false);
        let pair = Pair {
            ordinary: ordinary.unwrap_or_else(|| used.ordinary.clone()),
            hard: hard.unwrap_or_else(|| used.hard.clone()),
        };
        self.offer = (pair != *used && !self.declined.contains(&pair)).then_some(pair);
    }

    fn instead(&self, used: &str, ordinary: bool) -> Option<String> {
        let now = self.mark(used);
        let stands = now.is_some_and(Mark::passed) && self.sells(used).is_some();
        let costs = now.and_then(|mark| self.cost(mark));
        let right = |mark: &Mark| mark.right.unwrap_or(0);
        let better = |one: &Mark, cost: f64| {
            let Some(now) = now.filter(|_| stands) else {
                return true;
            };
            // What the one in use costs may not be known: then only what is
            // sooner or knows more is better.
            let share = costs.map_or(1.0, |costs| cost / costs.max(1.0));
            let sooner = one.seconds / now.seconds.max(0.1);
            let level = right(one) + 1 >= right(now);
            level && (share <= 0.7 && sooner <= 1.3 || sooner <= 0.7 && share <= 1.1)
                || right(one) >= right(now) + 3 && share <= if ordinary { 1.1 } else { 2.0 }
        };
        let quality = |mark: &Mark| self.sells(&mark.model).map_or(0.0, |sold| sold.quality);
        let found = (self.good())
            .filter(|(mark, _)| mark.model != used)
            .filter(|(mark, _)| mark.longest <= if ordinary { SLOW } else { LOST })
            .filter(|(mark, cost)| better(mark, *cost));
        // What is ordinary is most of it, and there the least dear of the good
        // ones does; what is hard is a few questions for the best there is.
        if ordinary {
            found
                .min_by(|a, b| {
                    a.1.total_cmp(&b.1)
                        .then(a.0.seconds.total_cmp(&b.0.seconds))
                })
                .map(|(mark, _)| mark.model.clone())
        } else {
            found
                .max_by(|a, b| {
                    (right(a.0).cmp(&right(b.0)))
                        .then(quality(a.0).total_cmp(&quality(b.0)))
                        .then(b.1.total_cmp(&a.1))
                })
                .map(|(mark, _)| mark.model.clone())
        }
    }

    /// The user does not want what is offered: it is not offered again.
    pub fn decline(&mut self) {
        self.declined.extend(self.offer.take());
    }

    /// The user takes what is offered, and `used` is kept to go back to.
    pub fn take(&mut self, used: Pair) -> Option<Pair> {
        let pair = self.offer.take()?;
        self.fresh
            .retain(|name| *name != pair.ordinary && *name != pair.hard);
        self.before = Some(used);
        Some(pair)
    }

    /// Back to what was used before; what was tried is not offered again.
    pub fn give_back(&mut self, used: Pair) -> Option<Pair> {
        let before = self.before.take()?;
        self.declined.push(used);
        Some(before)
    }

    /// One that passed to go on with where another stops, the least dear.
    pub fn spare(&self, used: &Pair) -> Option<String> {
        (self.good())
            .filter(|(mark, _)| mark.model != used.ordinary && mark.model != used.hard)
            // Taken over without a word from the user: only of makers the user
            // trusts.
            .filter(|(mark, _)| Family::of(&mark.model) != Family::Other)
            .filter(|(mark, _)| mark.longest <= SLOW)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(mark, _)| mark.model.clone())
    }

    /// `used` without what the shop no longer has, where it was heard today
    /// and one that passed is there to take over; else none.
    pub fn without_gone(&self, used: &Pair) -> Option<Pair> {
        let gone = |name: &str| self.read.is_some() && self.sells(name).is_none();
        if !gone(&used.ordinary) && !gone(&used.hard) {
            return None;
        }
        let spare = self.spare(used).or_else(|| {
            [&used.ordinary, &used.hard]
                .into_iter()
                .find(|name| !gone(name))
                .cloned()
        })?;
        let or_spare = |name: &String| {
            if gone(name) {
                spare.clone()
            } else {
                name.clone()
            }
        };
        Some(Pair {
            ordinary: or_spare(&used.ordinary),
            hard: or_spare(&used.hard),
        })
    }
}

/// What the shop tells everybody of its models, on its own first page: a
/// list as programs write them, among all else. Nothing where it has none.
pub fn told_by(key: &Key) -> Vec<Sold> {
    // Those who make models tell nobody there what they count.
    let Some(base) = key.shop().filter(|base| Maker::at(base).is_none()) else {
        return Vec::new();
    };
    let Some(root) = root_of(base) else {
        return Vec::new();
    };
    // The key is not for this page, and is not sent there.
    let page = crate::net::get(
        &root,
        Duration::from_secs(10),
        Duration::from_secs(30),
        crate::net::Trust::System,
        &|request| request,
    );
    let mut whole = String::new();
    if let Ok(response) = page {
        use std::io::Read as _;
        let _ = (response.into_reader().take(8_000_000)).read_to_string(&mut whole);
    }
    let found = listed_in(&whole);
    log::info!("shop: its page tells of {} models", found.len());
    found
}

/// The first page of whoever is at `base`.
fn root_of(base: &str) -> Option<String> {
    let (scheme, rest) = base.split_once("://")?;
    let host = rest.split('/').next().filter(|host| !host.is_empty())?;
    Some(format!("{scheme}://{host}/"))
}

/// Every model told of in `page` with what its tokens count as.
fn listed_in(page: &str) -> Vec<Sold> {
    const BEGINS: &str = "{\"id\":\"";
    let mut found: Vec<Sold> = Vec::new();
    for (at, _) in page.match_indices(BEGINS) {
        let mut read = serde_json::Deserializer::from_str(&page[at..]).into_iter::<Value>();
        let Some(Ok(one)) = read.next() else {
            continue;
        };
        let (Some(name), Some(times)) = (one["id"].as_str(), one["multiplier"].as_f64()) else {
            continue;
        };
        let fits = !name.is_empty()
            && name.len() <= 80
            && (name.chars()).all(|c| c.is_ascii_alphanumeric() || "-._:/".contains(c));
        if !fits || !times.is_finite() || times < 0.0 || found.iter().any(|held| held.name == name)
        {
            continue;
        }
        found.push(Sold {
            name: name.to_owned(),
            times: Some(times),
            // "t" for text, "v" for pictures, or all there is.
            sees: (one["modalities"].as_str()).map(|told| told == "full" || told.contains('v')),
            maker: one["mediaKind"]
                .as_str()
                .is_some_and(|kind| !kind.is_empty()),
            quality: one["quality"].as_f64().unwrap_or(0.0),
        });
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sold(name: &str, times: f64) -> Sold {
        Sold {
            name: name.into(),
            times: Some(times),
            sees: Some(true),
            ..Sold::default()
        }
    }

    fn did(model: &str, right: usize, seconds: f64, tokens: u64) -> Compared {
        Compared {
            model: model.into(),
            // As many wrong as there were of thirty.
            right: Ok((right + exam::WHOLE).saturating_sub(30)),
            wavered: 0,
            slips: Vec::new(),
            leapt: 0,
            seconds,
            longest: seconds * 1.5,
            tokens,
        }
    }

    fn names(sold: &[Sold]) -> Vec<String> {
        sold.iter().map(|one| one.name.clone()).collect()
    }

    fn pair(ordinary: &str, hard: &str) -> Pair {
        Pair {
            ordinary: ordinary.into(),
            hard: hard.into(),
        }
    }

    #[test]
    fn the_page_of_a_shop_is_read_for_its_models() {
        let page = r#"<html><script>x={"id":"news","text":"gpt | x2"};m=[
            {"id":"gpt-6-luna","multiplier":0.3,"modalities":"vt","quality":100.0,"mediaKind":"","p":{"a":[1]}},
            {"id":"gemini-3.8-flash","multiplier":2,"modalities":"full","quality":null,"mediaKind":""},
            {"id":"words-only","multiplier":1,"modalities":"t","mediaKind":""},
            {"id":"gpt-image-2","multiplier":1,"modalities":"t","mediaKind":"image"},
            {"id":"broken","multiplier":</script>"#;
        let found = listed_in(page);
        assert_eq!(found.len(), 4);
        assert_eq!((found[0].times, found[0].quality), (Some(0.3), 100.0));
        let of_use: Vec<bool> = found.iter().map(Sold::is_of_use).collect();
        assert_eq!(of_use, [true, true, false, false]);
        assert!(listed_in("").is_empty());
        assert_eq!(
            root_of("https://a.example/v1").as_deref(),
            Some("https://a.example/")
        );
    }

    #[test]
    fn families_and_what_is_of_no_use_go_by_their_names() {
        assert_eq!(Family::of("gpt-6-luna"), Family::Gpt);
        assert_eq!(Family::of("anthropic/claude-x"), Family::Claude);
        for other in [
            "glm-5.3-flash",
            "kimi-k3",
            "hy4.1-flash",
            "qwen4",
            "deepseek-v4",
        ] {
            assert_eq!(Family::of(other), Family::Other);
        }
        for name in ["gpt-4o-transcribe", "gemini-tts", "glm-5.3-uncensored"] {
            assert!(!sold(name, 1.0).is_of_use(), "{name}");
        }
        let state = |name: &str| sold(name, 1.0).state_of();
        assert_eq!(state("gpt-7-2026-12-01").as_deref(), Some("gpt-7"));
        assert_eq!(state("claude-x-20261201").as_deref(), Some("claude-x"));
        assert_eq!(
            state("gemini-4-flash-preview").as_deref(),
            Some("gemini-4-flash")
        );
        assert_eq!(state("gemini-3.8-flash"), None);
    }

    #[test]
    fn only_new_ones_that_are_not_dear_are_tried_unasked_and_within_the_allowance() {
        let mut shop = Shop::default();
        let mut all = vec![sold("gpt-old", 0.5), sold("grok-old", 1.0)];
        assert!(shop.heard(&names(&all), all.clone(), 100).fresh.is_empty());
        assert!(
            shop.due("gpt-old", 100).is_empty(),
            "nothing is new at first"
        );
        all.extend([
            sold("gpt-new", 0.5),
            sold("claude-dear", 4.0),
            sold("glm-new", 0.1),
            sold("gpt-new-2026-12-01", 0.5),
            Sold {
                times: None,
                ..sold("grok-unsaid", 0.0)
            },
        ]);
        let news = shop.heard(&names(&all), all.clone(), 101);
        assert_eq!(
            news.fresh,
            ["claude-dear", "glm-new", "gpt-new", "grok-unsaid"]
        );
        assert_eq!(shop.due("gpt-old", 101), ["gpt-old", "gpt-new"]);
        // Read again before they were tried: still due, and not new again.
        assert!(shop.heard(&names(&all), all.clone(), 102).fresh.is_empty());
        assert_eq!(shop.due("gpt-old", 102).len(), 2);
        shop.marked(&did("gpt-old", 28, 10.0, 40_000), true);
        assert_eq!(shop.spent, 20_000);
        let cut = Compared {
            right: Err(Trouble::Offline(String::new())),
            tokens: 0,
            ..did("gpt-new", 0, 1.0, 0)
        };
        shop.marked(&cut, true);
        assert!(shop.mark("gpt-new").is_none(), "a cut line is no mark");
        shop.allowance = Some(30_000);
        assert!(
            shop.due("gpt-old", 102).is_empty(),
            "this week's is used up"
        );
        assert_eq!(shop.due("gpt-old", 109), ["gpt-new"]);
        shop.allowance = Some(0);
        assert!(shop.due("gpt-old", 116).is_empty(), "turned off");
    }

    #[test]
    fn what_is_as_good_for_less_is_offered_and_can_be_given_back() {
        let mut shop = Shop::default();
        let all = vec![
            sold("gemini-now", 2.0),
            sold("gpt-less", 0.3),
            sold("claude-best", 2.0),
            sold("glm-least", 0.01),
            sold("grok-poor", 0.1),
        ];
        shop.heard(&names(&all), all, 1);
        for one in [
            did("gemini-now", 27, 12.0, 40_000),
            did("gpt-less", 26, 12.0, 40_000),
            did("claude-best", 30, 14.0, 40_000),
            did("glm-least", 30, 5.0, 40_000),
            did("grok-poor", 20, 5.0, 40_000),
        ] {
            shop.marked(&one, false);
        }
        let used = pair("gemini-now", "gemini-now");
        shop.weigh(&used);
        assert_eq!(shop.offer, Some(pair("gpt-less", "claude-best")));
        assert_eq!(shop.spent, 0, "asked for by the user");
        // One of the others only where the user's own hand ticked it.
        shop.ticked = vec!["glm-least".into()];
        shop.weigh(&used);
        // As right as the best there is, and the least dear of those.
        assert_eq!(shop.offer, Some(pair("glm-least", "glm-least")));
        shop.ticked.clear();
        shop.weigh(&used);
        let taken = shop.take(used.clone()).expect("an offer");
        shop.weigh(&taken);
        assert_eq!(shop.offer, None, "nothing better than that");
        assert_eq!(shop.spare(&taken).as_deref(), Some("gemini-now"));
        assert_eq!(shop.give_back(taken), Some(used.clone()));
        shop.weigh(&used);
        assert_eq!(shop.offer, None, "it was tried and given back");
    }

    #[test]
    fn one_that_is_right_and_takes_minutes_is_not_offered() {
        let mut shop = Shop::default();
        let all = vec![sold("gemini-now", 2.0), sold("gpt-slow", 0.1)];
        shop.heard(&names(&all), all, 1);
        shop.marked(&did("gemini-now", 26, 20.0, 40_000), false);
        shop.marked(&did("gpt-slow", 30, 95.0, 40_000), false);
        shop.weigh(&pair("gemini-now", "gemini-now"));
        assert_eq!(shop.offer, None);
    }

    #[test]
    fn a_small_difference_is_no_reason_to_change() {
        let mut shop = Shop::default();
        let all = vec![sold("gemini-now", 1.0), sold("gpt-like", 0.9)];
        shop.heard(&names(&all), all, 1);
        shop.marked(&did("gemini-now", 27, 12.0, 40_000), false);
        shop.marked(&did("gpt-like", 29, 11.0, 40_000), false);
        shop.weigh(&pair("gemini-now", "gemini-now"));
        assert_eq!(shop.offer, None);
    }

    #[test]
    fn one_that_is_gone_gives_way_to_one_that_passed() {
        let mut shop = Shop::default();
        let all = vec![
            sold("gemini-now", 2.0),
            sold("gpt-spare", 0.3),
            sold("glm-x", 0.1),
        ];
        shop.heard(&names(&all), all.clone(), 1);
        shop.marked(&did("gpt-spare", 28, 12.0, 40_000), false);
        shop.marked(&did("glm-x", 30, 2.0, 40_000), false);
        let used = pair("gemini-now", "gemini-now");
        assert_eq!(shop.without_gone(&used), None);
        // The shop out of reach is nothing gone.
        assert_eq!(shop.heard(&[], Vec::new(), 2), News::default());
        assert_eq!(shop.without_gone(&used), None);
        // Only its page out of reach: what was known of them stands.
        shop.heard(&names(&all[1..]), Vec::new(), 3);
        assert_eq!(shop.sells("gpt-spare").and_then(|one| one.times), Some(0.3));
        assert_eq!(
            shop.without_gone(&used),
            Some(pair("gpt-spare", "gpt-spare"))
        );
    }

    #[test]
    fn it_is_kept_for_its_own_shop() {
        let dir = std::env::temp_dir().join(format!("concat-shop-{}", std::process::id()));
        let mut shop = Shop::of(&dir, "https://a.example/v1");
        shop.ticked = vec!["gpt-x".into()];
        shop.allowance = Some(5);
        shop.save(&dir);
        assert_eq!(Shop::of(&dir, "https://a.example/v1"), shop);
        let other = Shop::of(&dir, "https://b.example/v1");
        assert_eq!((other.ticked.len(), other.allowance), (0, Some(5)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
