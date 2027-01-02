// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Scenes made on this machine, for what no camera was there for.
//!
//! Two kinds: a piece of a newspaper, its page photographed by the browser
//! that is here and the words that count marked on it; and a card of a few
//! large words. Who watches does so on a telephone, once, while someone
//! talks: a card is one thought, in letters that can be seen from there, and
//! stays up for as long as it takes to be read. What there is no time for is
//! left out, not made smaller.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use concat_text::{Align, Fonts, TitleStyle};

use crate::dirs::AppDirs;

/// What is drawn.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Card {
    /// A piece in a paper, and words that are in it.
    Page {
        /// Its address.
        link: String,
        /// As printed.
        quote: String,
    },
    /// One thing said, read as one sentence from top to bottom: what leads to
    /// it, itself as large as it goes, and what is left of it.
    Said {
        /// Small, over it.
        lead: String,
        /// What is to be remembered.
        main: String,
        /// Small, under it; empty for most.
        tail: String,
    },
    /// A number, with what it is of over it: as earlier versions drew it.
    Figure {
        /// What of.
        over: String,
        /// With its unit.
        figure: String,
    },
    /// A few points, one under another as they are said.
    Lines {
        /// Over them.
        head: String,
        /// Each of them.
        lines: Vec<String>,
    },
    /// Days, one after another, each by itself.
    Dates {
        /// A day and what is on it.
        points: Vec<(String, String)>,
    },
    /// One that moves, over photographs; see motion.rs.
    Moving(crate::motion::Moving),
    /// Nothing written: a photograph of what is over, struck through. Two who
    /// shake hands, for two who do not any more.
    Struck {},
}

/// How many syllables are read in a second by someone who listens as well.
const READ: f64 = 3.2;
/// How long the eye takes to find a new thing.
const FIND: f64 = 0.6;
/// How long a paper is looked at before anything moves, while it moves, and
/// at the least once the words are marked.
const TOP: f64 = 2.0;
const GOES: f64 = 1.2;
const HOLDS: f64 = 1.8;

/// The most letters there are in a large line, and in a small one.
const LARGE: usize = 44;
const SMALL: usize = 46;
/// And the most lines there are of what is said, for a passage of twenty
/// seconds: with eight one of fifteen was left with nothing at all.
const LINES: usize = 14;

/// Whether `before` and `after` are the two halves of one word: written apart,
/// with nothing to tell that they are, "co | quan" came on two lines. The most
/// common of them are in a list; what is not there is parted as before.
fn one_word(before: &str, after: &str) -> bool {
    static HELD: std::sync::LazyLock<std::collections::HashSet<&str>> =
        std::sync::LazyLock::new(|| include_str!("../assets/tu-ghep.txt").lines().collect());
    // A comma after the first ends it.
    if before.ends_with(|c: char| !c.is_alphanumeric()) {
        return false;
    }
    let bare = |word: &str| {
        word.trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
    };
    HELD.contains(format!("{} {}", bare(before), bare(after)).as_str())
}

/// What it costs to end a line with `before` and to begin one with `after`:
/// nothing where a part of a sentence begins, and most within a name, a
/// number, or after "of".
fn apart(before: &str, after: &str) -> f64 {
    const OPENS: &str = "và nhưng khi để mà thì nên vì hoặc rồi trong cùng với bởi tới cho tại là của từ đến do nếu như \
        cũng đã đang sẽ không chưa chỉ còn vẫn lại đều được bị có phải cần muốn theo về trên dưới ngoài sau trước giữa \
        các những một mỗi mọi này đó hơn gần khoảng ở vào ra";
    let capital = |word: &str| word.chars().next().is_some_and(char::is_uppercase);
    let opens = |word: &str| {
        let word = word.to_lowercase();
        OPENS.split_whitespace().any(|one| one == word)
    };
    let number = before.starts_with(|c: char| c.is_ascii_digit());
    if one_word(before, after) {
        return 150.0;
    }
    if capital(before) && capital(after) || number || opens(before) {
        60.0
    } else if opens(after) {
        0.0
    } else {
        25.0
    }
}

/// A clause in lines of no more than `most` letters, or a few more: parted
/// where a part of a sentence begins, sooner than within what belongs
/// together. Vietnamese writes a word in two or three pieces with nothing to
/// tell where it ends: these are those that never end one.
fn parted(words: &[&str], most: usize) -> Vec<String> {
    let long = |from: usize, to: usize| {
        words[from..to]
            .iter()
            .map(|word| word.chars().count() + 1)
            .sum::<usize>()
            - 1
    };
    // What it costs to begin a line at `at`.
    let cut = |at: usize| -> f64 {
        if at == words.len() {
            return 0.0;
        }
        apart(words[at - 1], words[at])
    };
    let whole = long(0, words.len());
    let even = whole as f64 / whole.div_ceil(most) as f64;
    // The cheapest way to each word from the first.
    let mut best: Vec<(f64, usize)> = vec![(f64::MAX, 0); words.len() + 1];
    best[0] = (0.0, 0);
    for to in 1..=words.len() {
        for from in 0..to {
            let length = long(from, to);
            if best[from].0 == f64::MAX || length > most + 6 && to - from > 1 {
                continue;
            }
            let over = length.saturating_sub(most) as f64 * 3.0;
            let uneven = (length as f64 - even).abs().powi(2) * 0.06;
            let cost = best[from].0 + cut(to) + over + uneven + 6.0;
            if cost < best[to].0 {
                best[to] = (cost, from);
            }
        }
    }
    let mut lines = Vec::new();
    let mut to = words.len();
    while to > 0 {
        let from = best[to].1;
        lines.push(words[from..to].join(" "));
        to = from;
    }
    lines.reverse();
    lines
}

/// The sentences of `text`, and the parts of them that a comma ends. A point
/// or a comma within a number ends nothing: "1.000" was "1" on one line and
/// "000" on the next.
fn clauses(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut from = 0;
    let mut before = ' ';
    for (at, c) in text.char_indices() {
        let end = at + c.len_utf8();
        let after = text[end..].chars().next();
        let number = before.is_ascii_digit() && after.is_some_and(|c| c.is_ascii_digit());
        // A dash between two names makes one of them.
        let next = text[end..].trim_start().chars().next();
        let name = c == '–'
            && next.is_some_and(char::is_uppercase)
            && (text[..at].split_whitespace().next_back())
                .and_then(|word| word.chars().next())
                .is_some_and(char::is_uppercase);
        if ",.;:!?…–".contains(c) && !number && !name {
            found.push(&text[from..end]);
            from = end;
        }
        before = c;
    }
    found.push(&text[from..]);
    found
}

/// How long `text` takes to be read.
fn read(text: &str) -> f64 {
    FIND + text.split_whitespace().count() as f64 / READ
}

impl Card {
    /// The same with no more on it than can be read in `seconds`; none where
    /// that is nothing.
    pub fn fitted(&self, seconds: f64) -> Option<Card> {
        let short = |text: &str, most: usize| {
            let text = text.trim().trim_end_matches(['.', ',', ';', ':']).trim();
            (!text.is_empty() && text.chars().count() <= most).then(|| text.to_owned())
        };
        match self {
            Card::Page { quote, .. } => {
                let (count, long) = (quote.split_whitespace().count(), quote.chars().count());
                // Half of it is read while it is being marked.
                let least = (count as f64 / READ * 0.5 + FIND).max(HOLDS);
                let fits = count >= 4 && long <= 170 && seconds >= TOP + GOES + least;
                fits.then(|| self.clone())
            }
            Card::Struck {} => Some(self.clone()),
            // What is too long is not cut: half a sentence says nothing.
            Card::Moving(card) => {
                (card.whole() && read(&card.read()) <= seconds + 0.6).then(|| self.clone())
            }
            Card::Figure { over, figure } => Card::Said {
                lead: over.clone(),
                main: figure.clone(),
                tail: String::new(),
            }
            .fitted(seconds),
            Card::Said { lead, main, tail } => {
                let main = short(main, LARGE)?;
                let lead = match short(lead, SMALL) {
                    Some(lead) => lead,
                    None if lead.trim().is_empty() => String::new(),
                    // Without its beginning the rest says something else.
                    None => return None,
                };
                // A name or a number by itself is no sentence.
                if lead.is_empty() && main.split_whitespace().count() < 4 {
                    return None;
                }
                let mut tail = short(tail, SMALL).unwrap_or_default();
                if read(&format!("{lead} {main} {tail}")) > seconds + 0.6 {
                    tail.clear();
                }
                (read(&format!("{lead} {main}")) <= seconds + 0.6).then_some(Card::Said {
                    lead,
                    main,
                    tail,
                })
            }
            Card::Lines { head, lines } => {
                let head = short(head, SMALL).unwrap_or_default();
                let lines: Option<Vec<String>> = lines
                    .iter()
                    .take(5)
                    .map(|line| short(line, LARGE))
                    .collect();
                let mut lines = lines?;
                match lines.len() {
                    0 => None,
                    1 => Card::Said {
                        lead: head,
                        main: lines.remove(0),
                        tail: String::new(),
                    }
                    .fitted(seconds),
                    // Of a list with parts missing one would ask where they are.
                    2..=4 => {
                        let whole: f64 = lines.iter().map(|line| read(line)).sum();
                        let over = head.split_whitespace().count() as f64 / READ;
                        (whole + over <= seconds + 0.6).then_some(Card::Lines { head, lines })
                    }
                    _ => None,
                }
            }
            Card::Dates { points } => {
                let each =
                    |(day, what): &(String, String)| Some((short(day, 16)?, short(what, LARGE)?));
                let mut points: Vec<_> = points.iter().filter_map(each).collect();
                // The last is what they lead to: those before it go first.
                while points.len() > 1 {
                    let whole: f64 = (points.iter())
                        .map(|(day, what)| read(&format!("{day} {what}")))
                        .sum();
                    if whole <= seconds + 0.6 {
                        return Some(Card::Dates { points });
                    }
                    points.remove(0);
                }
                let (day, what) = points.pop()?;
                Card::Said {
                    lead: day,
                    main: what,
                    tail: String::new(),
                }
                .fitted(seconds)
            }
        }
    }

    /// The words of a passage themselves, as large as the rest and as fast as
    /// they are said: where there is nothing else to show it by.
    pub fn spoken(text: &str) -> Option<Card> {
        const MOST: usize = 34;
        /// More lines than this are made fewer by longer ones.
        const MANY: usize = 8;
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut lines: Vec<String> = Vec::new();
        for clause in clauses(&text) {
            let clause =
                clause.trim_matches(|c: char| c.is_whitespace() || ",.;:…–\"“”".contains(c));
            let words: Vec<&str> = clause.split_whitespace().collect();
            if words.is_empty() {
                continue;
            }
            for part in parted(&words, MOST) {
                match lines.last_mut() {
                    // A word or two do not stand alone.
                    Some(last) if last.chars().count() + part.chars().count() < MOST / 2 => {
                        last.push(' ');
                        last.push_str(&part);
                    }
                    _ => lines.push(part),
                }
            }
        }
        // Short clauses share a line where there are too many of them.
        while lines.len() > MANY {
            let long = |at: usize| lines[at].chars().count() + lines[at + 1].chars().count() + 2;
            let Some(at) = (0..lines.len() - 1)
                .filter(|at| long(*at) <= LARGE)
                .min_by_key(|at| long(*at))
            else {
                break;
            };
            let after = lines.remove(at + 1);
            lines[at].push_str(", ");
            lines[at].push_str(&after);
        }
        // What goes on from the passage before says so.
        if let Some(first) = lines.first_mut()
            && first.chars().next().is_some_and(char::is_lowercase)
        {
            first.insert_str(0, "… ");
        }
        Card::lined(lines)
    }

    /// Lines of what is said, one after another.
    pub fn lined(lines: Vec<String>) -> Option<Card> {
        let fine = !lines.is_empty() && lines.len() <= LINES;
        let fine = fine && lines.iter().all(|line| line.chars().count() <= LARGE);
        fine.then(|| Card::Lines {
            head: String::new(),
            lines,
        })
    }

    /// The same with "nearly" and "over" before the numbers `text` has them
    /// before: without them they are other numbers.
    pub fn guarded(self, text: &str) -> Card {
        let said: Vec<String> = (text.split_whitespace())
            .map(|word| {
                word.trim_matches(|c: char| !c.is_alphanumeric())
                    .to_lowercase()
            })
            .filter(|word| !word.is_empty())
            .collect();
        let mark = |of: &str, before: &str| -> String {
            let words: Vec<&str> = of.split_whitespace().collect();
            let mut out: Vec<String> = Vec::new();
            for word in &words {
                let first = word.chars().next().is_some_and(|c| c.is_ascii_digit());
                let last = (out.last().map(String::as_str))
                    .or_else(|| before.split_whitespace().last())
                    .unwrap_or_default()
                    .to_lowercase();
                if first && !ABOUT.contains(&last.as_str()) {
                    let number = figures(word);
                    let about = said.iter().enumerate().find(|(at, word)| {
                        let run: Vec<&str> = (said[at + 1..].iter())
                            .map(String::as_str)
                            .take_while(|word| counts(word))
                            .collect();
                        ABOUT.contains(&word.as_str())
                            && !number.is_empty()
                            && number
                                .iter()
                                .all(|one| numbers(&run.join(" ")).contains(one))
                    });
                    if let Some((_, about)) = about {
                        out.push(about.clone());
                    }
                }
                out.push((*word).to_owned());
            }
            out.join(" ")
        };
        match self {
            Card::Said { lead, main, tail } => Card::Said {
                lead: mark(&lead, ""),
                main: mark(&main, &lead),
                tail: mark(&tail, &main),
            },
            Card::Lines { head, lines } => Card::Lines {
                lines: lines.iter().map(|line| mark(line, "")).collect(),
                head,
            },
            other => other,
        }
    }

    /// `text` on `count` cards, one after another as it is said: parted
    /// where a sentence ends, or else a part of one, and within a part only
    /// where there is no other way. `say` is the same in lines somebody
    /// thought of; empty for none.
    ///
    /// Cut by the count of lines alone it left half a sentence on each.
    pub fn told_on(text: &str, say: &[String], count: usize) -> Vec<Card> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let long = |lines: &[String]| -> usize {
            lines.iter().map(|one| one.split_whitespace().count()).sum()
        };
        // Lines with the words in them that are said, and no others.
        let mut lines: Vec<String> = say.to_vec();
        for most in [34, 22, 14, 1] {
            if lines.len() >= count && long(&lines) == words.len() {
                break;
            }
            lines = (clauses(text).into_iter())
                .map(|one| one.split_whitespace().collect::<Vec<_>>())
                .filter(|one| !one.is_empty())
                .flat_map(|one| parted(&one, most))
                .collect();
        }
        if lines.is_empty() {
            return Vec::new();
        }
        let count = count.clamp(1, lines.len());
        // How many words there are up to the end of each line, and what it
        // costs to go on to another card there.
        let mut ends = vec![(0_usize, 0.0)];
        for line in &lines {
            let at = ends[ends.len() - 1].0 + line.split_whitespace().count();
            let last = (words.get(at - 1))
                .and_then(|word| word.trim_end_matches(['"', '”', '’', ')']).chars().last());
            ends.push((
                at,
                match last {
                    Some('.' | '!' | '?' | '…') => 0.0,
                    Some(',' | ';' | ':' | '–') => 0.35,
                    _ => 3.0,
                },
            ));
        }
        let even = words.len() as f64 / count as f64;
        let cost = |from: usize, to: usize| {
            let off = (ends[to].0 - ends[from].0) as f64 / even - 1.0;
            let there = if to == lines.len() { 0.0 } else { ends[to].1 };
            off * off + there
        };
        // The cheapest way to the end of each line with so many cards.
        let mut best = vec![vec![(f64::MAX, 0_usize); lines.len() + 1]; count + 1];
        best[0][0] = (0.0, 0);
        for card in 1..=count {
            for to in card..=lines.len() {
                for from in card - 1..to {
                    let whole = best[card - 1][from].0 + cost(from, to);
                    if best[card - 1][from].0 < f64::MAX && whole < best[card][to].0 {
                        best[card][to] = (whole, from);
                    }
                }
            }
        }
        let mut cards = Vec::new();
        let mut to = lines.len();
        for card in (1..=count).rev() {
            let from = best[card][to].1;
            let own = (lines[from..to].iter())
                .map(|line| {
                    line.trim_matches(|c: char| c.is_whitespace() || ",.;:…–\"“”".contains(c))
                        .to_owned()
                })
                .filter(|line| !line.is_empty())
                .collect();
            cards.push(Card::Lines {
                head: String::new(),
                lines: own,
            });
            to = from;
        }
        cards.reverse();
        cards
    }

    /// Lines of what is said on `count` cards, one after another: a few words
    /// do not stand for a quarter of a minute. Any other card is itself.
    pub fn split(self, count: usize) -> Vec<Card> {
        let Card::Lines { head, mut lines } = self else {
            return vec![self];
        };
        // As many lines as cards at the least: the longest in two.
        while lines.len() < count {
            let Some(at) = (0..lines.len())
                .filter(|at| lines[*at].split_whitespace().count() > 1)
                .max_by_key(|at| lines[*at].chars().count())
            else {
                break;
            };
            let words: Vec<String> = lines[at].split_whitespace().map(str::to_owned).collect();
            // Near the middle, and not within a word.
            let middle = words.len() as f64 / 2.0;
            let cost = |at: &usize| {
                apart(&words[*at - 1], &words[*at]) + (*at as f64 - middle).abs() * 12.0
            };
            let middle = (1..words.len())
                .min_by(|one, other| cost(one).total_cmp(&cost(other)))
                .unwrap_or(1);
            let (one, other) = words.split_at(middle);
            lines[at] = one.join(" ");
            lines.insert(at + 1, other.join(" "));
        }
        let (each, more) = (lines.len() / count.max(1), lines.len() % count.max(1));
        let mut left = lines.into_iter();
        (0..count.max(1))
            .map(|nth| left.by_ref().take(each + usize::from(nth < more)).collect())
            .filter(|lines: &Vec<String>| !lines.is_empty())
            .map(|lines| Card::Lines {
                head: head.clone(),
                lines,
            })
            .collect()
    }

    /// Whether it is words drawn here: neither a page, which is a paper's own,
    /// nor a photograph struck through.
    pub fn is_words(&self) -> bool {
        !matches!(self, Card::Page { .. } | Card::Struck {})
    }

    /// Whether its words are those of `text`, but for a name put for a "they".
    pub fn words_of(&self, text: &str) -> bool {
        let said = crate::footage::heard(text);
        let own: Vec<String> = (crate::footage::heard(&self.told()).into_iter())
            .filter(|word| !word.chars().any(|c| c.is_ascii_digit()))
            .collect();
        let there = own.iter().filter(|word| said.contains(word)).count();
        there * 2 >= own.len()
    }

    /// Everything written on it, to be held against what it was made from.
    pub fn told(&self) -> String {
        match self {
            Card::Page { quote, .. } => quote.clone(),
            Card::Struck {} => String::new(),
            Card::Moving(card) => card.told(),
            Card::Said { lead, main, tail } => format!("{lead} {main} {tail}").trim().to_owned(),
            Card::Figure { over, figure } => format!("{over} {figure}"),
            Card::Lines { head, lines } => format!("{head} {}", lines.join(" ")),
            Card::Dates { points } => (points.iter())
                .map(|(day, what)| format!("{day} {what} "))
                .collect(),
        }
    }

    /// Whether every number on it is in `text`, in figures or in words.
    pub fn is_of(&self, text: &str) -> bool {
        let there = numbers(text);
        figures(&self.told()).iter().all(|one| there.contains(one))
    }
}

/// What makes another number of the one behind it.
const ABOUT: [&str; 6] = ["gần", "trên", "hơn", "khoảng", "dưới", "chừng"];

/// Whether a word is part of a number.
fn counts(word: &str) -> bool {
    word.chars()
        .all(|c| c.is_ascii_digit() || c == '.' || c == ',')
        || [
            "không", "một", "mốt", "hai", "ba", "bốn", "tư", "năm", "lăm", "sáu", "bảy", "tám",
            "chín", "mười", "mươi", "trăm", "nghìn", "ngàn", "triệu", "tỷ", "tỉ", "lẻ", "linh",
            "phẩy", "rưỡi",
        ]
        .contains(&word)
}

/// Every number in `text`, written one way: no marks between the thousands,
/// a comma before the parts. Of one in words also what it is without its
/// thousands or millions, for that is how it may be written.
pub fn numbers(text: &str) -> Vec<String> {
    let mut found = figures(text);
    let mut add = |one: String| {
        if !found.contains(&one) {
            found.push(one);
        }
    };
    in_words(text, &mut add);
    found
}

/// Those in figures.
pub(crate) fn figures(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut add = |one: String| {
        if !found.contains(&one) {
            found.push(one);
        }
    };
    let chars: Vec<char> = text.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        if !chars[at].is_ascii_digit() {
            at += 1;
            continue;
        }
        let mut one = String::new();
        while let Some(c) = chars.get(at) {
            let next = chars.get(at + 1).is_some_and(char::is_ascii_digit);
            match c {
                '0'..='9' => one.push(*c),
                '.' if next => {
                    // A mark between thousands, if three follow it.
                    let run = (chars[at + 1..].iter())
                        .take_while(|c| c.is_ascii_digit())
                        .count();
                    if run != 3 {
                        break;
                    }
                }
                ',' if next => one.push(','),
                _ => break,
            }
            at += 1;
        }
        at += usize::from(chars.get(at).is_some_and(|c| *c == '.' || *c == ','));
        let bare = one.trim_start_matches('0');
        add(if bare.is_empty() || bare.starts_with(',') {
            format!("0{bare}")
        } else {
            bare.to_owned()
        });
    }
    found
}

fn in_words(text: &str, add: &mut dyn FnMut(String)) {
    let words = crate::footage::heard(text);
    let mut at = 0;
    while at < words.len() {
        let run = (words[at..].iter())
            .take_while(|word| digit(word).is_some() || scale(word).is_some())
            .count();
        if run == 0 {
            at += 1;
            continue;
        }
        let said = &words[at..at + run];
        at += run;
        let mut cut = said.splitn(2, |word| matches!(word.as_str(), "phẩy" | "phảy"));
        let whole = cut.next().unwrap_or_default();
        let values = valued(whole);
        if let Some(rest) = cut.next() {
            // The parts, and then what all of it is counted in.
            let end = (rest.iter())
                .position(|word| matches!(word.as_str(), "triệu" | "tỷ" | "tỉ"))
                .unwrap_or(rest.len());
            let parts = &rest[..end];
            let one = |word: &String| digit(word).map(|digit| digit.to_string());
            let spelt: Option<String> = parts.iter().map(one).collect();
            if let Some(whole) = values.last() {
                if let Some(parts) = valued(parts).last() {
                    add(format!("{whole},{parts}"));
                }
                if let Some(spelt) = &spelt {
                    add(format!("{whole},{spelt}"));
                }
            }
        }
        values.into_iter().for_each(|one| add(one.to_string()));
    }
}

fn digit(word: &str) -> Option<u64> {
    Some(match word {
        "không" => 0,
        "một" | "mốt" => 1,
        "hai" => 2,
        "ba" => 3,
        "bốn" | "tư" => 4,
        "năm" | "lăm" | "nhăm" => 5,
        "sáu" => 6,
        "bảy" | "bẩy" => 7,
        "tám" => 8,
        "chín" => 9,
        _ => return None,
    })
}

/// What a word that is no digit does within a number: what it counts in, and
/// nought for one that only joins.
fn scale(word: &str) -> Option<u64> {
    Some(match word {
        "linh" | "lẻ" | "phẩy" | "phảy" => 0,
        "mười" | "mươi" => 10,
        "trăm" => 100,
        "nghìn" | "ngàn" => 1000,
        "triệu" => 1_000_000,
        "tỷ" | "tỉ" => 1_000_000_000,
        _ => return None,
    })
}

/// What a run of such words may be: each part of it by itself, and the whole
/// last. Digits read out one by one are each their own.
fn valued(words: &[String]) -> Vec<u64> {
    let mut found = Vec::new();
    let (mut total, mut part, mut last, mut any) = (0_u64, 0_u64, None::<u64>, false);
    for word in words {
        if let Some(digit) = digit(word) {
            if let Some(before) = last.replace(digit) {
                // Two beside one another: the first was its own.
                found.push(total + part + before);
                (total, part) = (0, 0);
            }
            any = true;
            continue;
        }
        any = true;
        match scale(word) {
            Some(10) => part += last.take().unwrap_or(1) * 10,
            Some(100) => part += last.take().unwrap_or(1) * 100,
            Some(big @ 1000..) => {
                let here = part + last.take().unwrap_or(0);
                found.push(here);
                total = total.saturating_add(here.max(1).saturating_mul(big));
                part = 0;
            }
            _ => {}
        }
    }
    if any {
        found.push(total + part + last.unwrap_or(0));
    }
    found
}

/// A picture laid over the ground: where, from when, and how far from its
/// place it comes in; and when it goes, if it does.
struct Layer {
    file: PathBuf,
    at: (i32, i32),
    from: f64,
    until: Option<f64>,
    rise: i32,
}

/// The arguments that make a film of a card, but for how it is encoded; and
/// what is to be gone once it is made.
pub struct Film {
    /// What is read, with its options.
    pub inputs: Vec<OsString>,
    /// The graph, from those to `[out]`.
    pub filter: String,
    folder: PathBuf,
}

impl Drop for Film {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// How many frames there are in a second.
pub const RATE: u32 = 30;

/// Draws `card` for a film `seconds` long and `lines` high: over `photos`,
/// which for most is the first of them, or on what is dark where there is
/// none.
pub fn film(
    dirs: &AppDirs,
    card: &Card,
    photos: &[PathBuf],
    seconds: f64,
    lines: u32,
    stop: &AtomicBool,
) -> Result<Film, String> {
    let photo = photos.first().map(PathBuf::as_path);
    static TURN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let turn = TURN.fetch_add(1, Ordering::Relaxed);
    let folder = std::env::temp_dir().join(format!("concat-card-{}-{turn}", std::process::id()));
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let mut film = Film {
        inputs: Vec::new(),
        filter: String::new(),
        folder,
    };
    match card {
        Card::Page { link, quote } => paged(dirs, &mut film, (link, quote), seconds, lines, stop)?,
        Card::Struck {} => {
            let photo = photo.ok_or("there is no photograph to strike through")?;
            struck(&mut film, photo, seconds, lines)?;
        }
        Card::Moving(moving) => {
            let made = browser()
                .ok_or_else(|| "there is no browser on this machine".to_owned())
                .and_then(|with| {
                    let folder = &film.folder;
                    crate::motion::film(folder, &with, moving, photos, seconds, lines, stop)
                });
            match made {
                Ok((inputs, filter)) => (film.inputs, film.filter) = (inputs, filter),
                Err(why) if stop.load(Ordering::Relaxed) => return Err(why),
                // The same words as they were drawn before, sooner than none.
                Err(why) => {
                    log::warn!("footage: {card:?} does not move: {why}");
                    let plain = Card::spoken(&moving.plain()).ok_or(why)?;
                    carded(&mut film, &plain, photo, seconds, lines)?;
                }
            }
        }
        _ => carded(&mut film, card, photo, seconds, lines)?,
    }
    Ok(film)
}

/// Puts `layers` over the first of the inputs, which are `seconds` long.
fn layered(film: &mut Film, ground: &Path, layers: &[Layer], seconds: f64) -> String {
    let ground = laid_under(ground, seconds);
    film.inputs = ground;
    format!("[0]format=yuv444p[b0]{}", stacked(film, layers, seconds))
}

/// A picture as an input that lasts.
fn laid_under(file: &Path, seconds: f64) -> Vec<OsString> {
    let mut args: Vec<OsString> = ["-loop", "1", "-framerate", &RATE.to_string(), "-t"]
        .map(Into::into)
        .to_vec();
    args.extend([format!("{seconds:.3}").into(), "-i".into(), file.into()]);
    args
}

/// Adds `layers` to the inputs, over what the graph calls `[b0]`.
fn stacked(film: &mut Film, layers: &[Layer], seconds: f64) -> String {
    let mut filter = String::new();
    for (nth, layer) in layers.iter().enumerate() {
        film.inputs.extend(laid_under(&layer.file, seconds));
        let (n, from) = (nth + 1, layer.from);
        let gone = (layer.until)
            .map(|until| format!(",fade=t=out:st={:.3}:d=0.2:alpha=1", until - 0.2))
            .unwrap_or_default();
        // What is there from before the beginning does not come.
        let come = if from < 0.0 {
            String::new()
        } else {
            format!(",fade=t=in:st={from:.3}:d=0.3:alpha=1")
        };
        let (x, y, rise) = (layer.at.0, layer.at.1, layer.rise);
        filter.push_str(&format!(
            ";[{n}]format=rgba{come}{gone}[l{n}];\
             [b{nth}][l{n}]overlay=x={x}:y='{y}+{rise}*pow(1-min(max((t-{from:.3})/0.35,0),1),2)':\
             eval=frame:format=yuv444[b{n}]"
        ));
    }
    filter.push_str(&format!(";[b{}]", layers.len()));
    filter
}

/// Words as a picture of their own, and where its corner is from theirs.
fn words(
    fonts: &Fonts,
    text: &str,
    (size, weight): (f64, f64),
    color: &str,
    high: u32,
) -> Result<Words, String> {
    let style = TitleStyle {
        content: text.to_owned(),
        font_family: "Be Vietnam Pro".into(),
        tracking: if weight > 700.0 { size * -0.03 } else { 0.0 },
        font_size: size,
        font_weight: weight,
        color: color.into(),
        // It breaks lines at the edge of its canvas, and one that begins in
        // the middle has but half of it.
        align: Align::Center,
        line_height: 1.2,
        ..concat_text_style()
    };
    let drawn = concat_text::render_frame(fonts, &style, high * 4, high)
        .map_err(|error| error.to_string())?;
    let (wide, tall) = (drawn.width as usize, drawn.height as usize);
    let inked = |x: usize, y: usize| drawn.rgba[(y * wide + x) * 4 + 3] > 0;
    let rows: Vec<usize> = (0..tall)
        .filter(|y| (0..wide).any(|x| inked(x, *y)))
        .collect();
    let (Some(top), Some(bottom)) = (rows.first(), rows.last()) else {
        return Err("nothing was written".into());
    };
    let (mut left, mut right) = (wide, 0);
    for y in *top..=*bottom {
        for x in (0..wide).filter(|x| inked(*x, y)) {
            left = left.min(x);
            right = right.max(x);
        }
    }
    let size = (right + 1 - left, bottom + 1 - top);
    let mut rgba = Vec::with_capacity(size.0 * size.1 * 4);
    for y in *top..=*bottom {
        rgba.extend_from_slice(&drawn.rgba[(y * wide + left) * 4..(y * wide + right + 1) * 4]);
    }
    // From the middle of the canvas, where the middle of the line is.
    let middle = tall as i32 / 2 + drawn.block_dy;
    Ok(Words {
        rgba,
        size: (size.0 as u32, size.1 as u32),
        over: *top as i32 - middle,
    })
}

struct Words {
    rgba: Vec<u8>,
    size: (u32, u32),
    /// How far its top is from the middle of its line.
    over: i32,
}

fn concat_text_style() -> TitleStyle {
    TitleStyle {
        content: String::new(),
        font_family: String::new(),
        font_size: 0.1,
        font_weight: 700.0,
        italic: false,
        underline: false,
        strikethrough: false,
        color: "#ffffff".into(),
        align: Align::Left,
        stroke_width: 0.0,
        stroke_color: "#000000".into(),
        shadow: false,
        background: String::new(),
        background_radius: 0.0,
        background_padding_x: 0.0,
        background_padding_y: 0.0,
        line_height: 1.2,
        tracking: 0.0,
        max_width: 0.0,
        max_height: 0.0,
        runs: Vec::new(),
    }
}

/// Writes pixels where [`layered`] reads them from.
pub(crate) fn kept(file: &Path, rgba: &[u8], (width, height): (u32, u32)) -> Result<(), String> {
    let out = std::fs::File::create(file).map_err(|error| error.to_string())?;
    let mut coder = png::Encoder::new(std::io::BufWriter::new(out), width, height);
    coder.set_color(png::ColorType::Rgba);
    coder.set_depth(png::BitDepth::Eight);
    coder.set_compression(png::Compression::Fast);
    coder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(rgba))
        .map_err(|error| error.to_string())
}

fn rgba(color: &str) -> [u8; 4] {
    let part = |at: usize| u8::from_str_radix(&color[at..at + 2], 16).unwrap_or(0);
    [part(1), part(3), part(5), 255]
}

/// How words are set, all of it in parts of the picture's height.
struct Look {
    lead: f64,
    /// The sizes tried for the large ones, the first that fits is taken.
    main: [f64; 3],
    tail: f64,
    side: f64,
    /// Of the small ones, of the large ones, and of what stands out of them.
    colors: [&'static str; 3],
    /// In the middle, and not at the foot of it.
    middle: bool,
}

/// White over a photograph, from the foot of it.
const OVER: Look = Look {
    lead: 0.062,
    main: [0.132, 0.11, 0.096],
    tail: 0.062,
    side: 0.09,
    colors: ["#e8edf2", "#ffffff", ACCENT],
    middle: false,
};
/// A number or a day by itself, over a photograph that is only just there.
const NUMBER: Look = Look {
    lead: 0.066,
    main: [0.27, 0.2, 0.15],
    tail: 0.074,
    side: 0.1,
    colors: ["#dbe3ee", ACCENT, ACCENT],
    middle: true,
};
/// Words with no photograph under them: large and in the middle, for there
/// is nothing else to look at.
const ALONE: Look = Look {
    lead: 0.07,
    main: [0.17, 0.138, 0.11],
    tail: 0.07,
    side: 0.1,
    colors: ["#dbe3ee", "#ffffff", ACCENT],
    middle: true,
};
const ACCENT: &str = "#ffc93c";
/// The bar between a photograph and a list, and what the list stands on.
const BAR: &str = "#e5383b";
const PANEL: &str = "#101a2b";

/// How a card is made up. None of them is words on white: that looked like
/// nothing had been found, which was so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    /// All of it a photograph, words at the foot of it.
    Over,
    /// A photograph beside a list.
    Beside,
    /// One number, or one day after another, large in the middle.
    Number,
}

impl Shape {
    fn of(card: &Card) -> Shape {
        match card {
            Card::Lines { head, .. } if !head.trim().is_empty() => Shape::Beside,
            Card::Dates { .. } | Card::Figure { .. } => Shape::Number,
            Card::Said { main, .. } if main.chars().count() <= 18 && !figures(main).is_empty() => {
                Shape::Number
            }
            _ => Shape::Over,
        }
    }
}

/// What is up at one time.
struct Screen<'a> {
    lead: &'a str,
    main: &'a str,
    tail: &'a str,
}

/// What a card shows, one after another.
fn screens(card: &Card) -> Vec<Screen<'_>> {
    let one = |lead, main, tail| Screen { lead, main, tail };
    match card {
        Card::Page { .. } | Card::Struck {} | Card::Moving(_) => Vec::new(),
        Card::Said { lead, main, tail } => vec![one(lead, main, tail)],
        Card::Figure { over, figure } => vec![one(over, figure, "")],
        Card::Lines { lines, .. } => lines.iter().map(|line| one("", line, "")).collect(),
        Card::Dates { points } => (points.iter())
            .map(|(day, what)| one("", day, what))
            .collect(),
    }
}

/// What points at the word before it, and stays with that.
const POINTS: [&str; 5] = ["này", "kia", "ấy", "đó", "nay"];

/// The ways `text` is broken into `count` lines as even as can be, a number
/// kept with what it counts.
fn broken(text: &str, count: usize) -> Option<Vec<String>> {
    let mut parts: Vec<String> = Vec::new();
    let mut held = false;
    for word in text.split_whitespace() {
        let number = word.starts_with(|c: char| c.is_ascii_digit());
        let scale = ["tỷ", "triệu", "nghìn", "%", "usd", "đồng"];
        let after = parts.last().is_some_and(|last| {
            last.starts_with(|c: char| c.is_ascii_digit())
                || last.contains(" tỷ")
                || last.contains(" triệu")
        }) && scale.contains(&word.to_lowercase().as_str());
        match parts.last_mut() {
            // "This" and "that" stay with what they point at.
            Some(last) if held || after || POINTS.contains(&word) => {
                last.push(' ');
                last.push_str(word);
            }
            _ => parts.push(word.to_owned()),
        }
        held = number || ABOUT.contains(&word.to_lowercase().as_str());
    }
    if parts.len() < count {
        return None;
    }
    let long = |from: usize, to: usize| parts[from..to].join(" ").chars().count();
    // Each way of up to three lines is few enough to try.
    let mut best: Option<(usize, Vec<usize>)> = None;
    let mut consider = |ends: Vec<usize>| {
        let mut from = 0;
        let mut worst = 0;
        for to in &ends {
            worst = worst.max(long(from, *to));
            from = *to;
        }
        // A little less even sooner than within a word of two pieces.
        for to in &ends[..ends.len() - 1] {
            let before = parts[to - 1].split(' ').next_back().unwrap_or_default();
            let after = parts[*to].split(' ').next().unwrap_or_default();
            // After "this" and "that" a part is over, and where another begins
            // it is a good place, whatever is before it.
            let cost = if POINTS.contains(&before) {
                0.0
            } else if one_word(before, after) {
                apart(before, after)
            } else if apart("", after) == 0.0 {
                apart(before, after).min(5.0)
            } else {
                apart(before, after)
            };
            worst += (cost / 5.0) as usize;
        }
        if best.as_ref().is_none_or(|(held, _)| worst < *held) {
            best = Some((worst, ends));
        }
    };
    let all = parts.len();
    match count {
        1 => consider(vec![all]),
        2 => (1..all).for_each(|one| consider(vec![one, all])),
        _ => (1..all - 1)
            .flat_map(|one| (one + 1..all).map(move |two| (one, two)))
            .for_each(|(one, two)| consider(vec![one, two, all])),
    }
    let (_, ends) = best?;
    let mut from = 0;
    Some(
        (ends.into_iter())
            .map(|to| {
                let line = parts[from..to].join(" ");
                from = to;
                line
            })
            .collect(),
    )
}

/// A picture that several are put into.
struct Canvas {
    rgba: Vec<u8>,
    size: (u32, u32),
}

impl Canvas {
    fn new(size: (u32, u32)) -> Canvas {
        Canvas {
            rgba: vec![0; (size.0 * size.1 * 4) as usize],
            size,
        }
    }

    fn put(&mut self, x: i32, y: i32, color: [u8; 4]) {
        let (wide, high) = (self.size.0 as i32, self.size.1 as i32);
        if color[3] == 0 || x < 0 || y < 0 || x >= wide || y >= high {
            return;
        }
        let at = ((y * wide + x) * 4) as usize;
        let under = &mut self.rgba[at..at + 4];
        let (over, below) = (f32::from(color[3]) / 255.0, f32::from(under[3]) / 255.0);
        let alpha = over + below * (1.0 - over);
        for nth in 0..3 {
            let mixed = f32::from(color[nth]) * over + f32::from(under[nth]) * below * (1.0 - over);
            under[nth] = (mixed / alpha).round() as u8;
        }
        under[3] = (alpha * 255.0).round() as u8;
    }

    fn write(&mut self, words: &Words, x: i32, middle: i32) {
        let wide = words.size.0 as usize;
        for (at, one) in words.rgba.chunks_exact(4).enumerate() {
            let (dx, dy) = ((at % wide) as i32, (at / wide) as i32);
            self.put(
                x + dx,
                middle + words.over + dy,
                [one[0], one[1], one[2], one[3]],
            );
        }
    }

    fn fill(&mut self, (x, y): (i32, i32), (wide, high): (i32, i32), color: [u8; 4]) {
        for y in y..y + high {
            for x in x..x + wide {
                self.put(x, y, color);
            }
        }
    }
}

/// What goes dark towards the foot of a photograph, for the words to be read.
fn shade(file: &Path, (wide, high): (u32, u32)) -> Result<(), String> {
    const STOPS: [(f64, f64); 5] = [
        (0.0, 0.95),
        (0.34, 0.82),
        (0.62, 0.25),
        (0.8, 0.0),
        (1.0, 0.0),
    ];
    let mut pixels = Vec::with_capacity((wide * high * 4) as usize);
    for y in 0..high {
        let up = 1.0 - f64::from(y) / f64::from(high.max(2) - 1);
        let dark = (STOPS.windows(2))
            .find(|pair| up <= pair[1].0)
            .map_or(0.0, |pair| {
                let part = (up - pair[0].0) / (pair[1].0 - pair[0].0);
                pair[0].1 + (pair[1].1 - pair[0].1) * part
            });
        let one = [5, 9, 13, (dark * 255.0).round() as u8];
        for _ in 0..wide {
            pixels.extend_from_slice(&one);
        }
    }
    kept(file, &pixels, (wide, high))
}

/// One stroke of a brush from `from` to `to`, `wide` across, round at its ends.
fn stroke(size: (u32, u32), from: (f64, f64), to: (f64, f64), wide: f64) -> Vec<u8> {
    /// Red, and light around it to be seen on what is dark or red itself.
    const RED: [f64; 3] = [214.0, 24.0, 32.0];
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let long = dx * dx + dy * dy;
    let edge = wide * 0.13;
    let mut pixels = Vec::with_capacity((size.0 * size.1 * 4) as usize);
    for y in 0..size.1 {
        for x in 0..size.0 {
            let (x, y) = (f64::from(x) + 0.5 - from.0, f64::from(y) + 0.5 - from.1);
            let along = ((x * dx + y * dy) / long).clamp(0.0, 1.0);
            let far = (x - along * dx).hypot(y - along * dy);
            let red = (wide / 2.0 - far + 0.5).clamp(0.0, 1.0);
            let there = (wide / 2.0 + edge - far + 0.5).clamp(0.0, 1.0);
            let mixed = RED.map(|one| (one * red + 255.0 * (1.0 - red)).round() as u8);
            pixels.extend([mixed[0], mixed[1], mixed[2], (there * 242.0).round() as u8]);
        }
    }
    pixels
}

/// A photograph with the camera moving over it, seen for a moment as it is and
/// then struck through, one stroke after the other.
fn struck(film: &mut Film, photo: &Path, seconds: f64, lines: u32) -> Result<(), String> {
    const FIRST: f64 = 0.9;
    const SECOND: f64 = 1.25;
    let size = crate::stock::size_of(photo).ok_or("the photograph will not open")?;
    let high = lines / 2 * 2;
    // As high as it is wide, in the middle.
    let part = |of: f64| of * f64::from(high);
    let side = (part(0.74) / 2.0) as u32 * 2;
    let (near, far) = (part(0.07), f64::from(side) - part(0.07));
    let at = (
        (lines * 16 / 9 / 2 * 2) as i32 / 2 - side as i32 / 2,
        high as i32 / 2 - side as i32 / 2,
    );
    let mut layers = Vec::new();
    // In a short scene it comes sooner.
    let soon = (seconds / 4.0).min(1.0);
    for (nth, (from, to, when)) in [
        ((near, near), (far, far), FIRST),
        ((far, near), (near, far), SECOND),
    ]
    .into_iter()
    .enumerate()
    {
        let file = film.folder.join(format!("stroke{nth}.png"));
        kept(
            &file,
            &stroke((side, side), from, to, part(0.075)),
            (side, side),
        )?;
        layers.push(Layer {
            file,
            at,
            from: when * soon,
            until: None,
            rise: 0,
        });
    }
    film.inputs = vec!["-i".into(), photo.into()];
    let frames = (seconds * f64::from(RATE)).ceil().max(1.0) as u64;
    let moving = crate::footage::moving(&photo.to_string_lossy(), size, None, lines, frames);
    let stack = stacked(film, &layers, seconds);
    film.filter = format!("[0]{moving},hue=s=0.7,format=yuv444p[b0]{stack}format=yuv420p[out]");
    Ok(())
}

/// What words stand on where there is no photograph at all: dark, lit from
/// behind the words, with broad bands across it. Plain from one side to the
/// other it looked like something that had not loaded.
fn dusk(file: &Path, (wide, high): (u32, u32)) -> Result<(), String> {
    const LIT: [f64; 3] = [32.0, 55.0, 86.0];
    const EDGE: [f64; 3] = [8.0, 14.0, 26.0];
    let (across, down) = (f64::from(wide.max(2)), f64::from(high.max(2)));
    let mut pixels = Vec::with_capacity((wide * high * 4) as usize);
    for y in 0..high {
        for x in 0..wide {
            let (x, y) = (f64::from(x), f64::from(y));
            let far = ((x / across - 0.5) / 0.62).hypot((y / down - 0.46) / 0.72);
            let light = (1.0 - far).clamp(0.0, 1.0).powf(1.3);
            let band = ((x + y * 0.6) / (down * 0.42)).rem_euclid(1.0);
            let light = light * if band < 0.5 { 1.0 } else { 0.86 };
            for (edge, lit) in EDGE.iter().zip(LIT) {
                pixels.push((edge + (lit - edge) * light).round() as u8);
            }
            pixels.push(255);
        }
    }
    kept(file, &pixels, (wide, high))
}

/// `text` on one line, no wider than `room`.
fn small(
    fonts: &Fonts,
    text: &str,
    (size, color): (f64, &str),
    room: i32,
    high: u32,
) -> Result<Option<Words>, String> {
    if text.is_empty() {
        return Ok(None);
    }
    let drawn = words(fonts, text, (size, 500.0), color, high)?;
    if drawn.size.0 as i32 <= room {
        return Ok(Some(drawn));
    }
    let size = size * f64::from(room) / f64::from(drawn.size.0);
    words(fonts, text, (size, 500.0), color, high).map(Some)
}

fn carded(
    film: &mut Film,
    card: &Card,
    photo: Option<&Path>,
    seconds: f64,
    lines: u32,
) -> Result<(), String> {
    let photo = photo.and_then(|photo| Some((photo, crate::stock::size_of(photo)?)));
    let shape = Shape::of(card);
    match card {
        Card::Lines { head, lines: list } if shape == Shape::Beside => {
            listed(film, (head, list), photo, seconds, lines)
        }
        _ => written(film, card, shape, photo, seconds, lines),
    }
}

/// A photograph on the left, and beside it a list whose points come one after
/// another and stay.
fn listed(
    film: &mut Film,
    (head, list): (&str, &[String]),
    photo: Option<(&Path, (u32, u32))>,
    seconds: f64,
    lines: u32,
) -> Result<(), String> {
    let (high, wide) = (lines / 2 * 2, lines * 16 / 9 / 2 * 2);
    let fonts = Fonts::bundled();
    let part = |of: f64| (of * f64::from(high)).round() as i32;
    // How much of it the photograph is.
    let half = if photo.is_some() {
        (f64::from(wide) * 0.456 / 2.0) as u32 * 2
    } else {
        0
    };
    let bar = part(0.015).max(2);
    let side = half as i32 + bar + part(0.08);
    let room = wide as i32 - side - part(0.07);
    let over = small(&fonts, head, (0.052, "#aebbd0"), room, high)?;
    // As large as all of them go on.
    let mut set: Option<(f64, Vec<Vec<Words>>)> = None;
    for size in [0.092, 0.08, 0.07, 0.06] {
        let mut all = Vec::new();
        let mut fits = true;
        for point in list {
            let mut own: Option<Vec<Words>> = None;
            for count in 1..=3 {
                let Some(broken) = broken(point, count) else {
                    continue;
                };
                let drawn: Vec<Words> = (broken.iter())
                    .map(|line| words(&fonts, line, (size, 800.0), "#ffffff", high))
                    .collect::<Result<_, _>>()?;
                let goes = drawn.iter().all(|line| line.size.0 as i32 <= room);
                own = Some(drawn);
                if goes {
                    break;
                }
            }
            let own = own.ok_or("there is nothing to write")?;
            fits &= own.iter().all(|line| line.size.0 as i32 <= room);
            all.push(own);
        }
        let rows: usize = all.iter().map(Vec::len).sum();
        let tall = rows as f64 * size * 1.24 + all.len() as f64 * 0.066 + 0.1;
        set = Some((size, all));
        if fits && tall <= 0.86 {
            break;
        }
    }
    let (size, all) = set.ok_or("there is nothing to write")?;
    let row = part(size * 1.24);
    let gap = part(0.066);
    let slim = if over.is_some() { part(0.13) } else { 0 };
    let rows: usize = all.iter().map(Vec::len).sum();
    let block = slim + row * rows as i32 + gap * (all.len() as i32 - 1).max(0);
    let mut y = ((high as i32 - block) / 2).max(part(0.04));
    let mut layers: Vec<Layer> = Vec::new();
    let mut layer = |canvas: &Canvas, at: (i32, i32), from: f64| -> Result<(), String> {
        let file = film.folder.join(format!("{}.png", layers.len()));
        kept(&file, &canvas.rgba, canvas.size)?;
        layers.push(Layer {
            file,
            at,
            from,
            until: None,
            rise: if from < 0.0 { 0 } else { part(0.02) },
        });
        Ok(())
    };
    let mut line = Canvas::new((bar as u32, high));
    line.fill((0, 0), (bar, high as i32), rgba(BAR));
    layer(&line, (half as i32, 0), -1.0)?;
    let own = (wide as i32 - side) as u32;
    if let Some(over) = &over {
        let mut canvas = Canvas::new((own, slim as u32));
        canvas.write(over, 0, slim * 2 / 5);
        layer(&canvas, (side, y), -1.0)?;
        y += slim;
    }
    let whole: f64 = list.iter().map(|point| read(point)).sum();
    let mut from = 0.0;
    for (nth, point) in all.iter().enumerate() {
        let rule = if nth > 0 { gap } else { 0 };
        let tall = rule + row * point.len() as i32;
        let mut canvas = Canvas::new((own, tall as u32));
        if nth > 0 {
            canvas.fill(
                (0, rule / 2),
                (room, part(0.004).max(1)),
                [255, 255, 255, 56],
            );
        }
        for (at, line) in point.iter().enumerate() {
            canvas.write(line, 0, rule + row * at as i32 + row / 2);
        }
        // What is first is there from the first frame.
        layer(&canvas, (side, y), if nth == 0 { -1.0 } else { from })?;
        y += tall;
        from += read(&list[nth]) / whole * seconds;
    }
    match photo {
        Some((photo, size)) => {
            film.inputs = vec!["-i".into(), photo.into()];
            let frames = (seconds * f64::from(RATE)).ceil().max(1.0) as u64;
            let name = photo.to_string_lossy();
            let moving = crate::footage::moving(&name, size, None, lines, frames);
            let stack = stacked(film, &layers, seconds);
            let panel = PANEL.replace('#', "0x");
            film.filter = format!(
                "[0]{moving},crop={half}:{high}:(iw-{half})/2:0,pad={wide}:{high}:0:0:color={panel},format=yuv444p[b0]{stack}"
            );
        }
        None => {
            let ground = film.folder.join("ground.png");
            dusk(&ground, (wide, high))?;
            film.filter = layered(film, &ground, &layers, seconds);
        }
    }
    film.filter.push_str("format=yuv420p[out]");
    Ok(())
}

/// How much quieter than it was taken a photograph is behind words: behind a
/// number, which is in the middle of it, darker, and never out of focus. It was
/// until version 43, and the right photograph was there and nobody saw it.
fn quiet(number: bool) -> &'static str {
    if number {
        "hue=s=0.8,format=gbrp,colorchannelmixer=rr=0.5:gg=0.52:bb=0.55"
    } else {
        "hue=s=0.85,format=gbrp,colorchannelmixer=rr=0.92:gg=0.92:bb=0.92"
    }
}

/// A few large words, over a photograph where there is one.
fn written(
    film: &mut Film,
    card: &Card,
    shape: Shape,
    photo: Option<(&Path, (u32, u32))>,
    seconds: f64,
    lines: u32,
) -> Result<(), String> {
    let (high, wide) = (lines / 2 * 2, lines * 16 / 9 / 2 * 2);
    let fonts = Fonts::bundled();
    let number = shape == Shape::Number;
    let look = match (number, photo) {
        (true, _) => &NUMBER,
        (false, Some(_)) => &OVER,
        (false, None) => &ALONE,
    };
    let part = |of: f64| (of * f64::from(high)).round() as i32;
    let side = part(look.side);
    let room = wide as i32 - side * 2;
    // Where a line begins.
    let begins = |line: &Words| {
        if look.middle {
            (wide as i32 - line.size.0 as i32) / 2
        } else {
            side
        }
    };
    let mut layers: Vec<Layer> = Vec::new();
    if photo.is_some() && !number {
        let file = film.folder.join("shade.png");
        shade(&file, (wide, high))?;
        layers.push(Layer {
            file,
            at: (0, 0),
            from: -1.0,
            until: None,
            rise: 0,
        });
    }
    let all = screens(card);
    let told = |one: &Screen<'_>| read(&format!("{} {} {}", one.lead, one.main, one.tail));
    let whole: f64 = all.iter().map(told).sum();
    let mut from = 0.0;
    for (nth, one) in all.iter().enumerate() {
        // The large ones: on as few lines as they go on, and as large.
        let mut main: Option<(f64, Vec<Words>)> = None;
        'fits: for (size, most) in look.main.into_iter().zip([2, 2, 3]) {
            // A number is not parted from what it counts.
            for count in 1..=if number { 1 } else { most } {
                let Some(broken) = broken(one.main, count) else {
                    continue;
                };
                let last = broken.len() - 1;
                let drawn: Result<Vec<Words>, String> = (broken.iter().enumerate())
                    .map(|(at, line)| {
                        // What it comes to stands out of what is said.
                        let ends = last > 0 && at == last && matches!(card, Card::Said { .. });
                        let color = look.colors[if ends { 2 } else { 1 }];
                        words(&fonts, line, (size, 800.0), color, high)
                    })
                    .collect();
                let drawn = drawn?;
                let fits = drawn.iter().all(|line| line.size.0 as i32 <= room);
                main = Some((size, drawn));
                if fits {
                    break 'fits;
                }
            }
        }
        let (size, main) = main.ok_or("there is nothing to write")?;
        let above = small(&fonts, one.lead, (look.lead, look.colors[0]), room, high)?;
        let below = small(&fonts, one.tail, (look.tail, look.colors[0]), room, high)?;
        // From top to bottom, each on a line as high as this.
        let row = part(size * 1.16);
        let gap = part(0.014);
        let tall = |there: bool, size: f64| if there { part(size * 1.25) + gap } else { 0 };
        let (over, under) = (
            tall(above.is_some(), look.lead),
            tall(below.is_some(), look.tail),
        );
        // A short bar over words at the foot.
        let bar = if number { 0 } else { part(0.044) };
        let block = bar + over + row * main.len() as i32 + under;
        let top = if look.middle {
            (high as i32 - block) / 2
        } else {
            high as i32 - part(0.078) - block
        };
        // The next comes as this one goes, and what is first is there from the
        // first frame: before, there was nothing at all to see.
        let until = (nth + 1 < all.len()).then(|| from + told(one) / whole * seconds);
        let lag = if nth == 0 { 0.2 } else { 0.0 };
        let mut layer = |canvas: &Canvas, after: f64| -> Result<(), String> {
            let file = film.folder.join(format!("{}.png", layers.len()));
            kept(&file, &canvas.rgba, canvas.size)?;
            layers.push(Layer {
                file,
                at: (0, top),
                from: from + after,
                until,
                rise: part(0.02),
            });
            Ok(())
        };
        let mut y = bar;
        let mut first = Canvas::new((wide, (block + part(0.05)) as u32));
        if bar > 0 {
            let long = part(0.14);
            let at = if look.middle {
                (wide as i32 - long) / 2
            } else {
                side
            };
            first.fill((at, 0), (long, part(0.013)), rgba(ACCENT));
        }
        let mut large = Canvas::new(first.size);
        if let Some(above) = &above {
            first.write(above, begins(above), y + (over - gap) / 2);
            y += over;
        }
        let apart = above.is_some();
        if apart {
            layer(&first, if nth == 0 { -1.0 } else { 0.0 })?;
        } else {
            large = first;
        }
        for line in &main {
            large.write(line, begins(line), y + row / 2);
            y += row;
        }
        if let Some(below) = &below {
            large.write(below, begins(below), y + gap + (under - gap) / 2);
        }
        layer(&large, if apart { lag } else { 0.05 })?;
        from = until.unwrap_or(from);
    }
    match photo {
        Some((photo, size)) => {
            film.inputs = vec!["-i".into(), photo.into()];
            let frames = (seconds * f64::from(RATE)).ceil().max(1.0) as u64;
            let name = photo.to_string_lossy();
            let moving = crate::footage::moving(&name, size, None, lines, frames);
            let stack = stacked(film, &layers, seconds);
            // Seen to once, on the photograph the camera goes over, which is
            // three times as large: on every frame of it that took a fifth of
            // the time it takes to draw one of these.
            let quiet = quiet(number);
            let (still, camera) =
                (moving.rsplit_once("format=yuv444p,zoompan")).ok_or("the camera does not move")?;
            film.filter = format!(
                "[0]{still}{quiet},format=yuv444p,zoompan{camera},format=yuv444p[b0]{stack}"
            );
        }
        None => {
            let ground = film.folder.join("ground.png");
            dusk(&ground, (wide, high))?;
            film.filter = layered(film, &ground, &layers, seconds);
        }
    }
    film.filter.push_str("format=yuv420p[out]");
    Ok(())
}

/// A browser that is on this machine; Windows comes with one.
pub fn browser() -> Option<PathBuf> {
    if let Some(named) = std::env::var_os("CONCAT_BROWSER") {
        return Some(PathBuf::from(named)).filter(|path| path.is_file());
    }
    let mut places: Vec<PathBuf> = Vec::new();
    for root in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
        let Some(root) = std::env::var_os(root).map(PathBuf::from) else {
            continue;
        };
        places.push(root.join("Microsoft/Edge/Application/msedge.exe"));
        places.push(root.join("Google/Chrome/Application/chrome.exe"));
    }
    places.extend(
        [
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            "/usr/bin/google-chrome",
            "/usr/bin/chromium",
            "/usr/bin/microsoft-edge",
        ]
        .map(PathBuf::from),
    );
    places.into_iter().find(|path| path.is_file())
}

/// How large a page is photographed, in its own points, and how many of the
/// picture's there are to one.
const PAGE: (u32, u32) = (1280, 4200);
const DENSE: u32 = 2;
/// How wide its text is at the most, in its own points: over all of a wide
/// page the lines are too long to go near to.
const COLUMN: u32 = 580;
/// How much larger the words that are marked become at the least, and at the
/// most. Marked and as small as before nobody reads them on a telephone: such
/// a page is not shown.
const NEARER: (f64, f64) = (1.4, 2.4);

/// The page as it came with nothing of it that runs or is laid over the rest,
/// and `quote` marked where `marked` says so.
fn sober(page: &str, link: &str, quote: &str, marked: bool) -> String {
    let mut bare = String::with_capacity(page.len());
    let mut rest = page;
    'all: while let Some(at) = rest.find('<') {
        bare.push_str(&rest[..at]);
        rest = &rest[at..];
        for tag in ["script", "iframe", "noscript", "video", "object", "embed"] {
            let named = rest
                .get(1..=tag.len())
                .is_some_and(|name| name.eq_ignore_ascii_case(tag));
            if !named {
                continue;
            }
            let end = format!("</{tag}");
            let close = rest.to_ascii_lowercase().find(&end);
            let close = close.and_then(|at| Some(at + rest[at..].find('>')? + 1));
            let Some(close) = close.or_else(|| rest.find('>').map(|at| at + 1)) else {
                break 'all;
            };
            rest = &rest[close..];
            continue 'all;
        }
        bare.push('<');
        rest = &rest[1..];
    }
    bare.push_str(rest);
    let text = |of: &str| {
        serde_json::Value::from(of)
            .to_string()
            .replace('<', "\\u003c")
    };
    let quote: String = (quote.chars().filter(|c| !c.is_whitespace()))
        .map(crate::gemini::alike)
        .collect();
    // Only what is written here runs, whatever the page has left.
    let head = format!(
        "<meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'nonce-concat'; frame-src 'none'\">\
         <base href=\"{}\"><style>html{{scroll-behavior:auto!important}}\
         *{{animation:none!important;transition:none!important}}\
         h1,h2,h3,p{{max-width:{COLUMN}px!important}}\
         mark.concat{{background:#ffe14a!important;color:inherit!important}}</style>",
        link.replace(['"', '<', '>'], "")
    );
    let tail = format!(
        "<script nonce=\"concat\">addEventListener('DOMContentLoaded',()=>{{const quote={},marked={marked};\
         for(const e of document.querySelectorAll('body *')){{const p=getComputedStyle(e).position;\
         if(p=='fixed')e.style.setProperty('display','none','important');\
         else if(p=='sticky')e.style.setProperty('position','static','important')}}\
         for(const e of document.querySelectorAll('div,ins,aside,section,span,a')){{\
         const c=(e.id+' '+(typeof e.className=='string'?e.className:'')).toLowerCase(),\
         v=c+' '+(e.getAttribute('type')||'').toLowerCase();\
         const n=e.querySelector('h1')?9:e.querySelectorAll('p').length;\
         if((/video|player/.test(v)&&n<3||/(^|[\\s_-])(ads?|advert\\w*|adsbygoogle|quangcao|banner|tooltip\\w*|sponsor\\w*)($|[\\s_-])/.test(c)&&n<1)\
         &&!e.closest('p'))e.style.setProperty('display','none','important')}}\
         for(const i of document.images){{const d=i.dataset.src||i.dataset.original;if(d&&d.startsWith('http'))i.src=d}}\
         const w=document.createTreeWalker(document.body,4),n=[];let t='';\
         const f=c=>'“”„«»'.includes(c)?'\"':'‘’'.includes(c)?\"'\":'–—‑'.includes(c)?'-':c;\
         while(w.nextNode()){{const x=w.currentNode;if(!x.parentElement.closest('h1,h2,p')||!x.parentElement.offsetParent)continue;\
         for(let k=0;k<x.data.length;k++)if(!/\\s/.test(x.data[k])){{t+=f(x.data[k]);n.push([x,k])}}}}\
         const a=t.indexOf(quote);if(a<0||!marked)return;const parts=new Map();\
         for(let k=a;k<a+quote.length;k++){{const[x,o]=n[k],r=parts.get(x)||[o,o];r[1]=o;parts.set(x,r)}}\
         for(const[x,[f,g]]of parts){{const r=document.createRange();r.setStart(x,f);r.setEnd(x,g+1);\
         const m=document.createElement('mark');m.className='concat';r.surroundContents(m)}}}})</script>",
        text(&quote)
    );
    let lower = bare.to_ascii_lowercase();
    let at = (lower
        .find("<head")
        .and_then(|at| Some(at + bare[at..].find('>')? + 1)))
    .unwrap_or(0);
    format!("{}{head}{}{tail}", &bare[..at], &bare[at..])
}

/// A photograph of `html`, which the browser `with` makes at `to`.
fn photographed(with: &Path, html: &Path, to: &Path, stop: &AtomicBool) -> Result<(), String> {
    photographed_at(with, html, "", (PAGE.0, PAGE.1), DENSE, to, stop)
}

/// The same of a page as large as `size`, with `part` after its address: what
/// it is to show of itself.
pub(crate) fn photographed_at(
    with: &Path,
    html: &Path,
    part: &str,
    size: (u32, u32),
    dense: u32,
    to: &Path,
    stop: &AtomicBool,
) -> Result<(), String> {
    let own = to.with_extension("browser");
    let mut args: Vec<OsString> = [
        "--headless",
        "--disable-gpu",
        "--hide-scrollbars",
        "--no-first-run",
        "--no-default-browser-check",
        "--disable-extensions",
        "--disable-sync",
        "--mute-audio",
        "--virtual-time-budget=9000",
    ]
    .map(Into::into)
    .to_vec();
    #[cfg(target_os = "linux")]
    args.push("--no-sandbox".into());
    args.push(format!("--force-device-scale-factor={dense}").into());
    args.push(format!("--window-size={},{}", size.0, size.1).into());
    let with_path = |name: &str, path: &Path| {
        let mut arg = OsString::from(name);
        arg.push(path);
        arg
    };
    args.push(with_path("--user-data-dir=", &own));
    args.push(with_path("--screenshot=", to));
    let mut address = String::from("file://");
    let path = html.to_string_lossy().replace('\\', "/");
    if !path.starts_with('/') {
        address.push('/');
    }
    address.push_str(
        &path
            .replace('%', "%25")
            .replace(' ', "%20")
            .replace('#', "%23"),
    );
    address.push_str(part);
    args.push(address.into());
    let mut command = Command::new(with);
    command
        .args(&args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No window of its own.
        command.creation_flags(0x0800_0000);
    }
    let mut child = command.spawn().map_err(|error| error.to_string())?;
    let begun = Instant::now();
    let whole = || {
        let told = std::fs::read(to).ok()?;
        let png = told.ends_with(&[b'I', b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82]);
        (png || told.ends_with(&[0xff, 0xd9])).then_some(())
    };
    let ended = loop {
        if stop.load(Ordering::Relaxed) {
            break Err("stopped".to_owned());
        }
        // Some hand it to another process and are gone at once.
        let over = child.try_wait().map_err(|error| error.to_string())?;
        if whole().is_some() {
            break Ok(());
        }
        let patience = if over.is_some_and(|how| !how.success()) {
            3
        } else {
            45
        };
        if begun.elapsed() > Duration::from_secs(patience) {
            break Err(format!("no picture came of the page: {over:?}"));
        }
        std::thread::sleep(Duration::from_millis(120));
    };
    if matches!(child.try_wait(), Ok(None)) {
        std::thread::sleep(Duration::from_millis(300));
        let _ = child.kill();
    }
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&own);
    ended
}

/// A picture's pixels, three bytes to each.
struct Pixels {
    rgb: Vec<u8>,
    width: usize,
    height: usize,
}

fn opened(file: &Path) -> Result<Pixels, String> {
    let held = std::fs::File::open(file).map_err(|error| error.to_string())?;
    let mut reader = (png::Decoder::new(std::io::BufReader::new(held)).read_info())
        .map_err(|error| error.to_string())?;
    let mut bytes = vec![0; reader.output_buffer_size()];
    let told = reader
        .next_frame(&mut bytes)
        .map_err(|error| error.to_string())?;
    let rgb = match told.color_type {
        png::ColorType::Rgb => bytes,
        png::ColorType::Rgba => (bytes.chunks_exact(4))
            .flat_map(|one| [one[0], one[1], one[2]])
            .collect(),
        other => return Err(format!("a picture in {other:?}")),
    };
    Ok(Pixels {
        rgb,
        width: told.width as usize,
        height: told.height as usize,
    })
}

/// What the words are marked in: `#ffe14a`, as [`sober`] has it.
const YELLOW: [u8; 3] = [0xff, 0xe1, 0x4a];

/// Where the second picture of a page is marked: a box for each line of words.
fn marks(plain: &Pixels, marked: &Pixels) -> Vec<(usize, usize, usize, usize)> {
    if (plain.width, plain.height) != (marked.width, marked.height) {
        return Vec::new();
    }
    let row = plain.width * 3;
    let mut found: Vec<(usize, usize, usize, usize)> = Vec::new();
    for y in 0..plain.height {
        let (a, b) = (&plain.rgb[y * row..][..row], &marked.rgb[y * row..][..row]);
        if a == b {
            continue;
        }
        // Only what is yellow now and was not: a picture further down may have
        // come for the one and not for the other.
        let differs =
            |x: &usize| b[x * 3..x * 3 + 3] == YELLOW && a[x * 3..x * 3 + 3] != b[x * 3..x * 3 + 3];
        let Some(first) = (0..plain.width).find(differs) else {
            continue;
        };
        let last = (0..plain.width).rev().find(differs).unwrap_or(0);
        match found.last_mut() {
            Some(line) if line.3 == y => {
                *line = (line.0.min(first), line.1, line.2.max(last + 1), y + 1);
            }
            _ => found.push((first, y, last + 1, y + 1)),
        }
    }
    found.retain(|line| line.3 - line.1 >= 12);
    found
}

/// Takes out of both pictures of a page what is a tall stretch of nothing: an
/// advertisement that did not come leaves its room, grey as often as white.
fn closed_up(plain: &mut Pixels, marked: &mut Pixels) {
    /// As tall as this it is no space between two things, and this is left.
    const TALL: usize = 170;
    const LEFT: usize = 40;
    let row = plain.width * 3;
    if row == 0 || marked.width != plain.width || marked.height != plain.height {
        return;
    }
    let same = |y: usize| {
        let is = |of: &Pixels| of.rgb[(y - 1) * row..y * row] == of.rgb[y * row..(y + 1) * row];
        is(plain) && is(marked)
    };
    let mut kept: Vec<usize> = Vec::with_capacity(plain.height);
    let mut y = 0;
    while y < plain.height {
        let mut end = y + 1;
        while end < plain.height && same(end) {
            end += 1;
        }
        let most = if end - y >= TALL { LEFT } else { end - y };
        kept.extend(y..y + most);
        y = end;
    }
    // What is under the last of it is the ground of the page, and is left.
    let gone = plain.height - kept.len();
    if gone == 0 {
        return;
    }
    for one in [plain, marked] {
        one.rgb = (kept.iter())
            .flat_map(|y| &one.rgb[y * row..(y + 1) * row])
            .copied()
            .collect();
        one.height = kept.len();
    }
}

/// How far to both sides the text goes that `(left, right)` is within, over
/// `rows`: up to where nothing is for as wide as there is between columns.
fn column(page: &Pixels, rows: (usize, usize), (left, right): (usize, usize)) -> (usize, usize) {
    const BETWEEN: usize = 44;
    // The ground is what there is most of.
    let mut counts: std::collections::HashMap<[u8; 3], usize> = std::collections::HashMap::new();
    let at = |x: usize, y: usize| {
        let from = (y * page.width + x) * 3;
        [page.rgb[from], page.rgb[from + 1], page.rgb[from + 2]]
    };
    for y in (rows.0..rows.1).step_by(3) {
        for x in (left..right).step_by(5) {
            *counts.entry(at(x, y)).or_default() += 1;
        }
    }
    let Some((ground, _)) = counts.into_iter().max_by_key(|(_, count)| *count) else {
        return (left, right);
    };
    let any = |x: usize| {
        (rows.0..rows.1).any(|y| {
            let here = at(x, y);
            (0..3).any(|nth| here[nth].abs_diff(ground[nth]) > 60)
        })
    };
    let (mut from, mut bare) = (left, 0);
    for x in (0..left).rev() {
        bare = if any(x) { 0 } else { bare + 1 };
        if bare == 0 {
            from = x;
        } else if bare >= BETWEEN {
            break;
        }
    }
    let (mut to, mut bare) = (right, 0);
    for x in right..page.width {
        bare = if any(x) { 0 } else { bare + 1 };
        if bare == 0 {
            to = x + 1;
        } else if bare >= BETWEEN {
            break;
        }
    }
    (from, to)
}

/// What of a page is shown when the camera has come to the words marked in
/// `boxes`: from where to where across it, and how much larger. None where it
/// cannot come near.
///
/// The whole of the column goes with them, for no line to be cut; and where
/// something wide stands over or under it, a picture or a table, only the lines
/// about the words themselves.
fn closer(page: &Pixels, boxes: &[(usize, usize, usize, usize)]) -> Option<((usize, usize), f64)> {
    let (first, last) = (boxes.first()?, boxes.last()?);
    let left = boxes.iter().map(|line| line.0).min()?;
    let right = boxes.iter().map(|line| line.2).max()?;
    let tall = boxes.iter().map(|line| line.3 - line.1).max()?;
    let window = page.width * 9 / 16;
    let ways = [window / 3, tall * 2, 0].map(|about| {
        let rows = (
            first.1.saturating_sub(about),
            (last.3 + about).min(page.height),
        );
        let (from, to) = column(page, rows, (left, right));
        let zoom = page.width as f64 / ((to - from) as f64 * 1.12 + 40.0);
        ((from, to), zoom.min(NEARER.1))
    });
    let nearest = (ways.iter()).map(|(_, zoom)| *zoom).fold(0.0, f64::max);
    // The most of what is about them that costs next to nothing of it.
    (ways.into_iter()).find(|(_, zoom)| *zoom >= NEARER.0 && *zoom >= nearest * 0.9)
}

fn paged(
    dirs: &AppDirs,
    film: &mut Film,
    (link, quote): (&str, &str),
    seconds: f64,
    lines: u32,
    stop: &AtomicBool,
) -> Result<(), String> {
    let (plain, marked) = shots(dirs, link, quote, stop)?;
    let (mut plain, mut marked) = (opened(&plain)?, opened(&marked)?);
    closed_up(&mut plain, &mut marked);
    let boxes = marks(&plain, &marked);
    let (Some(first), Some(last)) = (boxes.first(), boxes.last()) else {
        return Err("the words are not on the page".into());
    };
    let row = plain.width * 3;
    let even = |y: usize| {
        let line = &plain.rgb[y * row..][..row];
        line.chunks_exact(3).all(|one| one == &line[..3])
    };
    // An advertisement that is not there leaves its room at the top.
    let blank = (0..plain.height).take_while(|y| even(*y)).count();
    let window = plain.width * 9 / 16;
    let top = blank.saturating_sub(24).min(first.1);
    let (above, below) = (first.1, last.3);
    // Down to what is under the words, for the camera to stand on.
    let middle = (above + below) / 2;
    let end = (middle + window).max(top + window).min(plain.height);
    if below - above > window * 2 / 3 || end < top + window {
        return Err("the words are all over the page".into());
    }
    let ground = film.folder.join("page.png");
    let cut = |of: &Pixels, (x0, y0, x1, y1): (usize, usize, usize, usize)| -> Vec<u8> {
        (y0..y1)
            .flat_map(|y| of.rgb[(y * of.width + x0) * 3..(y * of.width + x1) * 3].chunks_exact(3))
            .flat_map(|one| [one[0], one[1], one[2], 255])
            .collect()
    };
    let size = (plain.width as u32, (end - top) as u32);
    kept(&ground, &cut(&plain, (0, top, plain.width, end)), size)?;
    // Marked from left to right, a line after another.
    const SLICES: usize = 6;
    let begin = TOP + GOES;
    let reach: usize = boxes.iter().map(|line| line.2 - line.0).sum();
    let sweep = ((seconds - begin - HOLDS).max(0.5)).min(1.4);
    let mut layers = Vec::new();
    let mut gone = 0;
    for (x0, y0, x1, y1) in &boxes {
        for nth in 0..SLICES {
            let from = x0 + (x1 - x0) * nth / SLICES;
            let to = x0 + (x1 - x0) * (nth + 1) / SLICES;
            if to <= from {
                continue;
            }
            let file = film.folder.join(format!("mark{}.png", layers.len()));
            let size = ((to - from) as u32, (y1 - y0) as u32);
            kept(&file, &cut(&marked, (from, *y0, to, *y1)), size)?;
            layers.push(Layer {
                file,
                at: (from as i32, (y0 - top) as i32),
                from: begin + sweep * gone as f64 / reach.max(1) as f64,
                until: None,
                rise: 0,
            });
            gone += to - from;
        }
    }
    let filter = layered(film, &ground, &layers, seconds);
    // Close enough to read, and no closer than shows the lines whole.
    let ((left, right), zoom) = closer(&plain, &boxes).ok_or("the words cannot be gone near to")?;
    let wide = plain.width as f64;
    let half = window as f64 / zoom / 2.0;
    let x = ((left + right) as f64 / 2.0 - wide / zoom / 2.0).clamp(0.0, wide - wide / zoom);
    let y = ((middle - top) as f64 - half * 1.05).clamp(0.0, (end - top) as f64 - half * 2.0);
    let (across, high) = (lines * 16 / 9 / 2 * 2, lines);
    let turn =
        |from: f64| format!("(st(0,clip((on/{RATE}-{from})/{GOES},0,1));ld(0)*ld(0)*(3-2*ld(0)))");
    let go = turn(TOP);
    // The page is taller than the picture: it is put on a ground of the same
    // shape first, whose width stands for more than the page has.
    let tall = (end - top) as f64;
    let whole = (tall * 16.0 / 9.0).max(wide);
    let (whole, tall) = (
        (whole / 2.0).ceil() * 2.0,
        (whole * 9.0 / 32.0).ceil() * 2.0,
    );
    let far = whole / wide;
    film.filter = format!(
        "{filter}pad={whole}:{tall}:0:0:white,zoompan=z='{far:.5}*(1+({zoom:.5}-1)*{go})':x='{x:.2}*{go}':y='{y:.2}*{go}':\
         d=1:s={across}x{high}:fps={RATE},format=yuv420p[out]"
    );
    Ok(())
}

/// Two photographs of a piece: as it is, and with the words marked. Kept for
/// as long as thumbnails are.
fn shots(
    dirs: &AppDirs,
    link: &str,
    quote: &str,
    stop: &AtomicBool,
) -> Result<(PathBuf, PathBuf), String> {
    let folder = crate::stock::folder(dirs).join("thumbs");
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let mark = crate::media::fnv1a(format!("{link}\n{quote}\n{COLUMN}").as_bytes());
    let place = |kind: &str| folder.join(format!("{mark:016x}.{kind}.png"));
    let (plain, marked) = (place("page"), place("mark"));
    if plain.is_file() && marked.is_file() {
        return Ok((plain, marked));
    }
    let with = browser().ok_or("there is no browser here")?;
    let page = crate::press::page(link, stop).map_err(|trouble| format!("{trouble:?}"))?;
    let ends: Vec<Result<(), String>> = std::thread::scope(|scope| {
        let hands: Vec<_> = [(&plain, false), (&marked, true)]
            .into_iter()
            .map(|(to, on)| {
                let (page, with) = (&page, &with);
                scope.spawn(move || {
                    let html = to.with_extension("html");
                    let part = to.with_extension("part.png");
                    let _ = std::fs::remove_file(&part);
                    std::fs::write(&html, sober(page, link, quote, on))
                        .map_err(|error| error.to_string())?;
                    let made = photographed(with, &html, &part, stop);
                    let _ = std::fs::remove_file(&html);
                    made?;
                    std::fs::rename(&part, to).map_err(|error| error.to_string())
                })
            })
            .collect();
        (hands.into_iter())
            .map(|hand| hand.join().unwrap_or(Err("it fell over".into())))
            .collect()
    });
    ends.into_iter().collect::<Result<Vec<()>, String>>()?;
    Ok((plain, marked))
}

/// Whether the words can be marked on the page and gone near to: the page is
/// photographed for it, which is what takes time, and kept.
pub fn can_be_shown(dirs: &AppDirs, link: &str, quote: &str, stop: &AtomicBool) -> bool {
    let told = shots(dirs, link, quote, stop).and_then(|(plain, marked)| {
        let (mut plain, mut marked) = (opened(&plain)?, opened(&marked)?);
        closed_up(&mut plain, &mut marked);
        let boxes = marks(&plain, &marked);
        let near = closer(&plain, &boxes);
        Ok((boxes, near))
    });
    match told {
        // Not more than there is room for: see [`paged`].
        Ok((lines, near))
            if (lines.first().zip(lines.last())).is_some_and(|(a, b)| b.3 - a.1 < 900) =>
        {
            match near {
                Some((_, zoom)) => log::info!("footage: {link} is gone near to, {zoom:.2} times"),
                None => log::info!("footage: the words cannot be gone near to on {link}"),
            }
            near.is_some()
        }
        Ok(_) => {
            log::info!("footage: the words are not on the page {link}");
            false
        }
        Err(why) => {
            log::warn!("footage: no picture of the page {link}: {why}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A white page `wide` and `high`, with `ink` in some places of it.
    fn page((wide, high): (usize, usize), ink: &[((usize, usize), (usize, usize))]) -> Pixels {
        let mut rgb = vec![255_u8; wide * high * 3];
        for ((x0, y0), (x1, y1)) in ink {
            for y in *y0..*y1 {
                // Not the same from row to row, as letters are not.
                for x in (*x0..*x1).filter(|x| (x + y) % 3 != 0) {
                    rgb[(y * wide + x) * 3..][..3].fill(20);
                }
            }
        }
        Pixels {
            width: wide,
            height: high,
            rgb,
        }
    }

    /// Each of these came on two lines in front of somebody.
    #[test]
    fn no_word_is_parted_in_two() {
        const SAID: [&str; 6] = [
            "Tổng thống nhận thấy cơ quan lễ tân đã chuẩn bị chu đáo cho đoàn khách quý từ phương xa",
            "An ninh hàng hải và pháp luật trên biển là điều nhân dân hai nước quan tâm sâu sắc nhất",
            "Hai bên luyện tập ứng phó sự cố tràn dầu và cứu nạn theo chiều sâu hợp tác quốc phòng",
            "Quan hệ song phương rơi xuống đáy kể từ sau cuộc khủng hoảng tên lửa lịch sử năm đó",
            "Nước này là nhà cung cấp nhiên liệu lớn thứ ba cho hòn đảo đang thiếu điện trầm trọng",
            "Vô hiệu hóa và phá hủy toàn bộ kho vũ khí tấn công có số lượng rất lớn tại địa điểm này",
        ];
        let whole = |lines: &[String], what: &str| {
            for pair in lines.windows(2) {
                let before = pair[0].split_whitespace().next_back().unwrap_or_default();
                let after = pair[1].split_whitespace().next().unwrap_or_default();
                assert!(!one_word(before, after), "{what}: {lines:?}");
            }
        };
        for said in SAID {
            let words: Vec<&str> = said.split_whitespace().collect();
            for most in [34, 22, 14] {
                whole(&parted(&words, most), "parted");
            }
            for count in [2, 3] {
                whole(&broken(said, count).expect("lines"), "broken");
            }
            for count in 2..=4 {
                let card = Card::Lines {
                    head: String::new(),
                    lines: vec![said.to_owned()],
                };
                let lines: Vec<String> = card.split(count).iter().map(Card::told).collect();
                whole(&lines, "split");
            }
        }
        assert!(one_word("Cơ", "quan,") && !one_word("cơ,", "quan"));
        // Two names with a dash between are one.
        let port = "Tàu cập bến Nhà Rồng – Khánh Hội sáng nay – một tin vui";
        assert_eq!(clauses(port).len(), 2, "{:?}", clauses(port));
    }

    #[test]
    fn a_page_is_closed_up_where_an_advertisement_was_to_be() {
        let ink = [((10, 0), (90, 40)), ((10, 400), (90, 440))];
        let (mut plain, mut marked) = (page((100, 460), &ink), page((100, 460), &ink));
        // Grey between white sides, as they are.
        for one in [&mut plain, &mut marked] {
            for y in 60..380 {
                one.rgb[(y * 100 + 20) * 3..(y * 100 + 80) * 3].fill(230);
            }
        }
        closed_up(&mut plain, &mut marked);
        assert_eq!((plain.height, marked.height), (460 - 280, 460 - 280));
        assert_eq!(plain.rgb.len(), 100 * 180 * 3);
        assert_eq!(plain.rgb, marked.rgb);
        // What has no such room is as it was.
        let (mut plain, mut marked) = (page((100, 120), &ink[..1]), page((100, 120), &ink[..1]));
        closed_up(&mut plain, &mut marked);
        assert_eq!(plain.height, 120);
    }

    #[test]
    fn the_whole_column_is_shown_and_not_the_one_beside_it() {
        // A line marked, a longer one under it, and a list far to the right.
        let ink = [
            ((200, 20), (300, 40)),
            ((120, 60), (420, 80)),
            ((520, 20), (600, 80)),
        ];
        let page = page((640, 100), &ink);
        let (from, to) = column(&page, (0, 100), (200, 300));
        assert!(
            from.abs_diff(120) <= 2 && to.abs_diff(420) <= 2,
            "{from} {to}"
        );
    }

    #[test]
    fn words_that_are_marked_are_gone_near_to_or_the_page_is_not_shown() {
        // The words, among lines of a column and under a picture wider than it.
        let words = [(300, 600, 900, 640)];
        let lines = |to: usize| {
            [
                ((300, 540), (to, 570)),
                ((300, 600), (to, 640)),
                ((300, 670), (to, 700)),
            ]
        };
        let (_, zoom) = closer(&page((2560, 1600), &lines(1700)), &words).expect("near");
        assert!((1.5..1.7).contains(&zoom), "{zoom}");
        let mut under = lines(1700).to_vec();
        under.push(((100, 200), (2500, 500)));
        let ((from, to), zoom) = closer(&page((2560, 1600), &under), &words).expect("near");
        assert!(zoom >= NEARER.0 && from.abs_diff(300) <= 2 && to.abs_diff(1700) <= 2);
        // Lines over all of the page: no nearer than it is, and not shown.
        assert!(closer(&page((2560, 1600), &lines(2500)), &words).is_none());
        assert!(closer(&page((2560, 1600), &lines(1700)), &[]).is_none());
    }

    #[test]
    fn what_is_said_goes_on_cards_by_whole_sentences() {
        let told = |text: &str, say: &[&str], count: usize| -> Vec<String> {
            let say: Vec<String> = say.iter().map(|one| (*one).to_owned()).collect();
            (Card::told_on(text, &say, count).iter())
                .map(|card| match card {
                    Card::Lines { lines, .. } => lines.join(" "),
                    other => panic!("{other:?}"),
                })
                .collect()
        };
        let text = "Giá cà phê tăng gấp đôi chỉ trong một năm. Nông dân ở nhiều nơi trồng lại vườn cũ đã bỏ";
        let two = [
            "Giá cà phê tăng gấp đôi chỉ trong một năm",
            "Nông dân ở nhiều nơi trồng lại vườn cũ đã bỏ",
        ];
        assert_eq!(told(text, &[], 2), two);
        // Nor does it matter how somebody put it in lines.
        let say = [
            "Giá cà phê",
            "tăng gấp đôi chỉ trong một năm.",
            "Nông dân ở nhiều nơi",
            "trồng lại vườn cũ đã bỏ",
        ];
        assert_eq!(told(text, &say, 2), two);
        // Lines that are not what is said are none.
        assert_eq!(told(text, &["Giá cà phê", "tăng"], 2), two);
        // One sentence goes apart at its comma, and not by half.
        assert_eq!(
            told("Sau nhiều năm chờ đợi, cây cầu mới được khởi công", &[], 2),
            ["Sau nhiều năm chờ đợi", "cây cầu mới được khởi công"]
        );
        // However many there are to be, all of it is there and in its order.
        for count in 1..=6 {
            let all = told(text, &[], count);
            assert_eq!(all.len(), count, "{all:?}");
            assert_eq!(all.join(" "), text.replace('.', ""));
        }
        assert!(Card::told_on("", &[], 2).is_empty());
    }

    #[test]
    fn a_number_is_not_parted_at_its_point() {
        let card = Card::spoken("Ngân sách gần 1.000 tỷ USD, tăng 2,5 % so với năm trước");
        let Some(Card::Lines { lines, .. }) = card else {
            panic!("{card:?}");
        };
        let all = lines.join(" ");
        assert!(
            all.contains("1.000 tỷ USD") && all.contains("2,5 %"),
            "{lines:?}"
        );
    }

    #[test]
    fn a_long_passage_is_told_on_several_cards_and_none_of_it_twice() {
        let text = "Ông nói hôm qua tại đây, mọi người đã cùng nhau dọn dẹp, sửa nhà, dựng lại chợ, mở lại trường";
        let cards = Card::spoken(text).expect("words").split(2);
        assert_eq!(cards.len(), 2);
        let told: Vec<String> = cards.iter().map(Card::told).collect();
        let words = |text: &str| crate::footage::heard(&text.replace('…', " "));
        assert_eq!(words(&told.join(" ")), words(text));
        let few = Card::lined(vec!["một hai ba bốn năm".into()]).expect("one line");
        assert_eq!(few.split(3).len(), 3);
        assert!(cards.iter().all(Card::is_words) && !Card::Struck {}.is_words());
        // It is kept in a project, and read again.
        let held = serde_json::to_string(&Card::Struck {}).expect("written");
        assert_eq!(
            serde_json::from_str::<Card>(&held).ok(),
            Some(Card::Struck {})
        );
    }

    #[test]
    fn a_stroke_goes_from_corner_to_corner() {
        let pixels = stroke((100, 100), (10.0, 10.0), (90.0, 90.0), 12.0);
        let at = |x: usize, y: usize| &pixels[(y * 100 + x) * 4..][..4];
        assert!(at(50, 50)[0] > 200 && at(50, 50)[1] < 60 && at(50, 50)[3] > 230);
        assert_eq!(at(90, 10)[3], 0);
    }

    #[test]
    fn a_number_is_known_in_figures_and_in_words() {
        let there = numbers(
            "gần sáu nghìn dự án, trên tám mươi mốt tỷ đô la, năm hai nghìn không trăm hai mươi sáu, \
             ba mươi chín phảy hai trăm năm mươi sáu tỷ yên, ba phảy tám tỷ, ngày hai mươi ba tháng mười hai, \
             mùng chín tháng mười một, 1.234,5 đồng, 7/2026.",
        );
        for one in [
            "6000", "81", "2026", "39,256", "3,8", "23", "12", "9", "11", "1234,5", "7",
        ] {
            assert!(there.contains(&one.to_owned()), "{one} in {there:?}");
        }
        let card = |figure: &str| Card::Figure {
            over: String::new(),
            figure: figure.into(),
        };
        assert!(card("81 tỷ USD").is_of("hơn tám mươi mốt tỷ đô la"));
        assert!(card("6.000 dự án").is_of("gần sáu nghìn dự án"));
        assert!(!card("82 tỷ USD").is_of("hơn tám mươi mốt tỷ đô la"));
    }

    #[test]
    fn no_more_is_shown_than_can_be_read() {
        let day = |day: &str| (day.to_owned(), "Hai bộ trưởng hội đàm".to_owned());
        let dates = Card::Dates {
            points: vec![day("Tháng 7"), day("Tháng 10"), day("9/11"), day("23/12")],
        };
        let count = |seconds: f64| match dates.fitted(seconds) {
            Some(Card::Dates { points }) => {
                assert_eq!(points.last().map(|one| one.0.as_str()), Some("23/12"));
                points.len()
            }
            _ => 0,
        };
        assert_eq!(count(12.0), 4);
        assert!((1..4).contains(&count(6.0)));
        assert_eq!(count(1.0), 0);
        let list = Card::Lines {
            head: "BỐN KHÔNG".into(),
            lines: vec!["Không liên minh quân sự".into(); 4],
        };
        assert_eq!(list.fitted(14.0), Some(list.clone()));
        // All of a list or nothing of it: a name alone says nothing.
        assert_eq!(list.fitted(4.0), None);
        let said = |lead: &str, main: &str| Card::Said {
            lead: lead.into(),
            main: main.into(),
            tail: String::new(),
        };
        assert_eq!(said("", "BỐN KHÔNG").fitted(9.0), None);
        assert!(
            said("Việt Nam sẽ", "đăng cai APEC 2027")
                .fitted(5.0)
                .is_some()
        );
        let page = Card::Page {
            link: "https://a.vn".into(),
            quote: "kim ngạch đạt 945 tỷ".into(),
        };
        assert!(page.fitted(3.0).is_none() && page.fitted(7.0).is_some());
    }

    #[test]
    fn a_number_keeps_what_makes_it_another() {
        let card = Card::Said {
            lead: "Nhật Bản rót vào Việt Nam".into(),
            main: "81 tỷ USD".into(),
            tail: "6.000 dự án".into(),
        };
        let text = "Nhật Bản rót vào Việt Nam trên tám mươi mốt tỷ đô la, gần 6.000 dự án";
        let whole = card.clone().guarded(text);
        assert_eq!(
            whole.told(),
            "Nhật Bản rót vào Việt Nam trên 81 tỷ USD gần 6.000 dự án"
        );
        assert_eq!(whole.clone().guarded(text), whole);
        assert_eq!(card.clone().guarded("đúng 81 tỷ và 6.000 dự án"), card);
        assert!(whole.words_of(text) && !whole.words_of("trời hôm nay đẹp quá"));
    }

    #[test]
    fn large_words_are_broken_evenly_and_numbers_kept_whole() {
        let two = |text| broken(text, 2).expect("two lines");
        assert_eq!(two("Không theo nước này chống nước kia").len(), 2);
        assert_eq!(two("thu về trên 81 tỷ USD"), ["thu về", "trên 81 tỷ USD"]);
        assert_eq!(broken("81 tỷ USD", 2), None);
        assert_eq!(
            two("Không theo nước này chống nước kia")[1],
            "chống nước kia"
        );
        let card = Card::spoken("Vậy thì, chuyện này nghĩa là gì với người Việt mình ở quê?");
        let Some(Card::Lines { lines, .. }) = card else {
            panic!("no card");
        };
        assert!(
            lines.iter().all(|line| line.chars().count() <= LARGE),
            "{lines:?}"
        );
    }

    #[test]
    fn a_long_passage_of_short_clauses_is_not_left_with_nothing() {
        let text = "Ông nói, hôm qua, tại đây, mọi người, cả già lẫn trẻ, đã cùng nhau, dọn dẹp, sửa nhà, dựng lại chợ, \
                    mở lại trường, đón học sinh, và rồi, khi trời tối, họ thắp đèn, nấu cơm, kể chuyện, chờ ngày mai tới";
        let Some(Card::Lines { lines, .. }) = Card::spoken(text) else {
            panic!("no card");
        };
        assert!(lines.len() <= LINES, "{lines:?}");
        assert!(
            lines.iter().all(|line| line.chars().count() <= LARGE),
            "{lines:?}"
        );
        let words = |text: &str| crate::footage::heard(&text.replace('…', " "));
        assert_eq!(
            words(&lines.join(" ")),
            words(text),
            "all of it, in its order"
        );
    }

    #[test]
    fn nothing_of_a_page_runs() {
        let page = "<html><head><title>a</title><SCRIPT src=x>bad()</script></head><body><p>Đạt 9 tỷ</p>\
                    <iframe src=y></iframe></body></html>";
        let sober = sober(page, "https://a.vn/b", "Đạt 9 tỷ", true);
        assert!(!sober.contains("bad()") && !sober.contains("<iframe"));
        assert!(sober.contains("<base href=\"https://a.vn/b\">") && sober.contains("\"Đạt9tỷ\""));
    }

    #[test]
    fn a_line_does_not_end_within_what_belongs_together() {
        for (said, whole) in [
            (
                "Hai nước đã thống nhất lập một cơ chế đối thoại mới về quốc phòng và an ninh trên biển",
                "đối thoại",
            ),
            (
                "Tokyo cũng dành cho Hà Nội một gói hỗ trợ an ninh trị giá hơn 80 tỷ đồng trong năm nay",
                "80 tỷ",
            ),
            (
                "Bộ trưởng Phan Văn Giang đón đoàn của ông Koizumi Shinjiro tại trụ sở của Bộ Quốc phòng",
                "Phan Văn Giang",
            ),
        ] {
            let words: Vec<&str> = said.split(' ').collect();
            let lines = parted(&words, 34);
            assert_eq!(lines.join(" "), said);
            assert!(lines.iter().any(|line| line.contains(whole)), "{lines:?}");
            assert!(
                lines.iter().all(|line| line.chars().count() <= 40),
                "{lines:?}"
            );
            println!("{lines:?}");
        }
    }

    #[test]
    fn each_card_is_made_up_as_what_it_tells() {
        let said = |lead: &str, main: &str| Card::Said {
            lead: lead.into(),
            main: main.into(),
            tail: String::new(),
        };
        let list = |head: &str| Card::Lines {
            head: head.into(),
            lines: vec!["một điều".into(), "điều nữa".into()],
        };
        assert_eq!(Shape::of(&said("Vốn đăng ký", "81 tỷ USD")), Shape::Number);
        assert_eq!(Shape::of(&said("", "Hai nước cùng lên tiếng")), Shape::Over);
        assert_eq!(
            Shape::of(&said("", "Hơn 200 người đã rời khỏi hiện trường")),
            Shape::Over
        );
        assert_eq!(Shape::of(&list("Ba lý do")), Shape::Beside);
        assert_eq!(Shape::of(&list("")), Shape::Over);
        // Nor does a large line end within a word of two pieces.
        let lines = broken("Chúng tôi không tìm kiếm một cuộc chiến mới", 2).expect("two");
        assert!(
            lines[0].ends_with("tìm kiếm") || lines[1].contains("tìm kiếm"),
            "{lines:?}"
        );
    }

    /// The colour in the middle and at the edges of a card with nothing behind
    /// it, for each way it is made up: white it was, once.
    /// The right photograph was there, and put out of focus as it was drawn.
    #[test]
    fn a_photograph_behind_words_is_to_be_seen() {
        for number in [false, true] {
            let how = quiet(number);
            assert!(!how.contains("blur"), "{how}");
            let left = how
                .split("rr=")
                .nth(1)
                .and_then(|one| one.split(':').next());
            let left: f64 = left.expect("red").parse().expect("how much");
            assert!(left >= 0.45, "{how}");
        }
    }

    #[test]
    fn no_card_is_white() {
        let folder = std::env::temp_dir().join(format!("concat-dusk-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let file = folder.join("ground.png");
        dusk(&file, (64, 36)).expect("drawn");
        let ground = opened(&file).expect("there");
        std::fs::remove_dir_all(&folder).expect("gone");
        assert!(ground.rgb.iter().all(|one| *one < 90));
    }

    /// Cards as they are, into `CONCAT_CARDS`, over the photograph
    /// `CONCAT_PHOTO` and over none.
    #[test]
    #[ignore = "is for looking at"]
    fn cards_to_look_at() {
        let folder = PathBuf::from(std::env::var("CONCAT_CARDS").expect("a folder"));
        let photo = std::env::var("CONCAT_PHOTO").expect("a photograph");
        let dirs = AppDirs {
            config: folder.join("config"),
            data: folder.join("data"),
        };
        let said = |lead: &str, main: &str, tail: &str| Card::Said {
            lead: lead.into(),
            main: main.into(),
            tail: tail.into(),
        };
        let words = |all: &[&str]| all.iter().map(|one| (*one).to_owned()).collect::<Vec<_>>();
        let cards = [
            said(
                "Ngoại trưởng nói",
                "Chúng tôi không tìm kiếm một cuộc chiến mới",
                "",
            ),
            said(
                "Vốn đăng ký đạt",
                "81 tỷ USD",
                "tính đến hết tháng mười một",
            ),
            Card::Lines {
                head: "Ba lý do chính".into(),
                lines: words(&[
                    "Vị trí ngay sát bờ biển",
                    "Kho nhiên liệu lớn nhất vùng",
                    "Nơi đóng quân của cả một hạm đội phía đông",
                ]),
            },
            Card::Lines {
                head: String::new(),
                lines: words(&["Không ai lên tiếng nhận trách nhiệm", "Cả vùng im lặng"]),
            },
            Card::Dates {
                points: vec![
                    ("1959".into(), "cách mạng thành công".into()),
                    ("tháng 10/1962".into(), "khủng hoảng tên lửa".into()),
                ],
            },
        ];
        std::thread::scope(|scope| {
            for (nth, card) in cards.iter().enumerate() {
                for photo in [Some(Path::new(&photo)), None] {
                    let (dirs, folder) = (&dirs, &folder);
                    scope.spawn(move || {
                        let stop = AtomicBool::new(false);
                        let held: Vec<PathBuf> = photo.iter().map(|at| at.to_path_buf()).collect();
                        let film = film(dirs, card, &held, 5.0, 1080, &stop).expect("made");
                        let over = if photo.is_some() { "anh" } else { "khong" };
                        let done = std::process::Command::new("ffmpeg")
                            .args(["-v", "error", "-y"])
                            .args(&film.inputs)
                            .arg("-filter_complex")
                            .arg(format!("{};[out]fps=1/1.6[few]", film.filter))
                            .args(["-map", "[few]", "-t", "5"])
                            .arg(folder.join(format!("{nth}-{over}-%d.png")))
                            .status();
                        assert!(done.expect("run").success());
                    });
                }
            }
        });
    }

    /// `CONCAT_PAGES` is a file of them, a line each: the link, a tab, and
    /// words that are there. What was photographed is kept in `CONCAT_CARDS`.
    #[test]
    #[ignore = "needs a browser and the network"]
    fn real_pages_are_gone_near_to() {
        let folder = PathBuf::from(std::env::var("CONCAT_CARDS").expect("a folder"));
        let dirs = AppDirs {
            config: folder.join("config"),
            data: folder.join("data"),
        };
        let all = std::fs::read_to_string(std::env::var("CONCAT_PAGES").expect("pages"));
        for line in all.expect("read").lines() {
            let (link, quote) = line.split_once('\t').expect("a tab");
            let stop = AtomicBool::new(false);
            let near = shots(&dirs, link, quote, &stop).and_then(|(plain, marked)| {
                let (mut plain, mut marked) = (opened(&plain)?, opened(&marked)?);
                closed_up(&mut plain, &mut marked);
                let boxes = marks(&plain, &marked);
                Ok((boxes.len(), closer(&plain, &boxes)))
            });
            println!("{near:?} {link}");
        }
    }
}
