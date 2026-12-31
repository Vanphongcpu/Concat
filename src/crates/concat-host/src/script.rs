// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! A narration cut into passages, each with the words to look for a
//! picture by and about how long it takes to say.
//!
//! Each passage has words in two languages. The free libraries of footage
//! answer to English; YouTube answers to whatever its videos are named in,
//! which for a Vietnamese narration is most often Vietnamese. Both are of
//! things that can be seen: "aircraft carrier", not "tension rises".
//!
//! `crate::gemini` cuts and words them best. Without it a Vietnamese
//! passage gives its own noun phrases and names ([`phrases`]), and a
//! glossary of what narrations are about - armies, seas, cities, animals,
//! money - gives the English ([`looked_for`]): plain, and with no key and
//! no network. There is also [`request`], which asks any assistant for the
//! same passages in the shape [`passages`] reads back.

use serde::{Deserialize, Serialize};

/// What a passage is to be shown by, which is where it is looked for first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sort {
    /// Someone, or something that happened: of the very ones, or nothing.
    #[default]
    Event,
    /// A place, a building, a company that has a name.
    Place,
    /// Any of the kind will do.
    Thing,
}

impl Sort {
    /// By the word a table has for it.
    fn named(word: &str) -> Option<Sort> {
        let word = word.trim_matches(['"', '[', ']', '*', '`', '.', ' ']);
        Some(match word.to_lowercase().as_str() {
            "sự kiện" | "người" | "nhân vật" | "event" | "person" => Sort::Event,
            "nơi" | "nơi chốn" | "địa điểm" | "địa danh" | "place" => Sort::Place,
            "vật" | "cảnh" | "cảnh chung" | "chung" | "thing" => Sort::Thing,
            _ => return None,
        })
    }

    /// Where nobody says: a thing with no name of its own is of a kind, and
    /// one with a name is of itself.
    fn guessed(cue: &str) -> Sort {
        // The countries' own names tell whose it is, and not what.
        let named = cue.split(',').any(|phrase| {
            let mut words = phrase.split_whitespace().skip(1);
            let own = |word: &str| word.chars().next().is_some_and(char::is_uppercase);
            let mut rest = phrase.to_lowercase();
            for name in NATIONS.iter().flat_map(|names| names.iter()) {
                rest = rest.replace(name, " ");
            }
            words.any(|word| own(word) && rest.contains(&word.to_lowercase()))
        });
        if named { Sort::Event } else { Sort::Thing }
    }
}

/// How easily one is wrong about a passage's picture, which is who judges
/// it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Level {
    /// A thing, a scene of a kind: anyone sees whether it is.
    Easy,
    /// A place with a name, a trade, a scene that is to be of one country.
    #[default]
    Middle,
    /// Someone by name, an event of one day, a weapon, a ship.
    Hard,
}

impl Level {
    /// No less than what is known of a passage asks for.
    pub(crate) fn at_least(told: Option<Level>, sort: Sort, who: &str, nation: &str) -> Level {
        let least = match sort {
            Sort::Event if !who.trim().is_empty() => Level::Hard,
            Sort::Event | Sort::Place => Level::Middle,
            Sort::Thing if !nation.trim().is_empty() => Level::Middle,
            Sort::Thing => Level::Easy,
        };
        told.unwrap_or(least).max(least)
    }

    pub(crate) fn named(word: &str) -> Option<Level> {
        Some(match word.trim().to_lowercase().as_str() {
            "easy" | "dễ" => Level::Easy,
            "middle" | "medium" | "vừa" => Level::Middle,
            "hard" | "khó" => Level::Hard,
            _ => return None,
        })
    }
}

/// What a story of the narration does, which is how far its picture may be
/// from the very thing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Something that happened.
    #[default]
    Event,
    /// Someone says something.
    Speech,
    /// Their own words are read.
    Quote,
    /// One thing that can be seen.
    Object,
    /// A place with a name.
    Place,
    /// People, their work and their days.
    Life,
    /// What happened long before.
    Past,
    /// A number is what it is about.
    Figures,
    /// How something works or comes to be.
    Working,
    /// What is thought of it all.
    Remark,
    /// A greeting, or what leads on.
    Lead,
    /// The end.
    End,
}

/// How far what is seen may be from what is said, as far as one [`Kind`] goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Air {
    /// From the first.
    Always,
    /// Only where a first search found nothing nearer.
    Late,
    /// Not at all.
    Never,
}

impl Kind {
    /// All of them, by the word each goes by in a question.
    pub(crate) const NAMED: [(&str, Kind); 12] = [
        ("su_kien", Kind::Event),
        ("phat_bieu", Kind::Speech),
        ("trich_dan", Kind::Quote),
        ("vat_cu_the", Kind::Object),
        ("noi_chon", Kind::Place),
        ("doi_song", Kind::Life),
        ("chuyen_cu", Kind::Past),
        ("so_lieu", Kind::Figures),
        ("giai_thich", Kind::Working),
        ("binh_luan", Kind::Remark),
        ("loi_dan", Kind::Lead),
        ("ket", Kind::End),
    ];

    pub(crate) fn named(word: &str) -> Option<Kind> {
        let found = Kind::NAMED.iter().find(|(name, _)| *name == word.trim());
        found.map(|(_, kind)| *kind)
    }

    pub(crate) fn name(self) -> &'static str {
        let found = Kind::NAMED.iter().find(|(_, kind)| *kind == self);
        found.map_or("", |(name, _)| *name)
    }

    /// Whether what is only around it will do: settled by what it is, before
    /// any picture of it was looked at.
    pub fn air(self) -> Air {
        match self {
            Kind::Speech | Kind::Quote | Kind::Object => Air::Never,
            Kind::Event | Kind::Past | Kind::Life | Kind::Working => Air::Late,
            Kind::Place | Kind::Figures | Kind::Remark | Kind::Lead | Kind::End => Air::Always,
        }
    }
}

/// How the narration says a thing: what is not told as true is not to be shown
/// as if it had been.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Claim {
    /// As it was.
    #[default]
    True,
    /// One side says so of another.
    Alleged,
    /// It may be, or might.
    Supposed,
    /// It is said not to be.
    Denied,
}

impl Claim {
    pub(crate) const NAMED: [(&str, Claim); 4] = [
        ("that", Claim::True),
        ("cao_buoc", Claim::Alleged),
        ("gia_dinh", Claim::Supposed),
        ("phu_dinh", Claim::Denied),
    ];

    pub(crate) fn named(word: &str) -> Option<Claim> {
        let found = Claim::NAMED.iter().find(|(name, _)| *name == word.trim());
        found.map(|(_, claim)| *claim)
    }

    pub(crate) fn name(self) -> &'static str {
        let found = Claim::NAMED.iter().find(|(_, claim)| *claim == self);
        found.map_or("", |(name, _)| *name)
    }
}

/// What is known of a passage that was cut where the picture is to change: how
/// near its picture is to be, told in three steps. The first of them, the very
/// thing, is [`Passage::see`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Block {
    /// What it does.
    pub kind: Kind,
    /// And how sure of it the narration is.
    pub claim: Claim,
    /// Whom or what it is of, in a few words: the same for all of the same.
    pub subject: String,
    /// The same event or matter, seen otherwise.
    pub near: String,
    /// What is only around it; to be had by [`Block::around`].
    pub air: String,
    /// Which time of it, where that matters.
    pub when: String,
    /// Which of the narration's events it is of.
    pub event: String,
    /// A wider way to look for that.
    pub wide: String,
    /// The picture before it goes on.
    pub keep: bool,
    /// A first search found nothing.
    pub late: bool,
}

impl Block {
    /// What is only around it, where that will do by now.
    pub fn around(&self) -> &str {
        match self.kind.air() {
            Air::Always => &self.air,
            Air::Late if self.late => &self.air,
            _ => "",
        }
    }
}

/// A piece of the narration.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Passage {
    /// What is said.
    pub text: String,
    /// What to look for, in English.
    pub words: String,
    /// The same in Vietnamese: phrases, a comma between two.
    #[serde(default)]
    pub vi: String,
    /// What its picture is to show, in a sentence: for one who looks at
    /// pictures and not at words.
    #[serde(default)]
    pub see: String,
    /// Any picture of the kind will do, as a library of footage has it;
    /// else it is to be of the very people, place or event.
    #[serde(default)]
    pub common: bool,
    /// Where it is looked for first.
    #[serde(default)]
    pub sort: Sort,
    /// Those by whose names it is known to be the right picture, a comma
    /// between two; empty where it is of nobody in particular.
    #[serde(default)]
    pub who: String,
    /// The countries it is of, the same way: whoever is seen is to be theirs.
    #[serde(default)]
    pub nation: String,
    /// What else would stand for it, thing by thing in English, a comma
    /// between two: for a library of footage, which knows no event.
    #[serde(default)]
    pub signs: String,
    /// What would be wrong to see in it, a comma between two.
    #[serde(default)]
    pub never: String,
    /// How easily one is wrong about it.
    #[serde(default)]
    pub level: Level,
    /// About how long it is said for.
    pub seconds: f64,
    /// What it does and how near its picture is to be, where it was cut by
    /// what is to be seen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block: Option<Block>,
}

/// A sentence of the narration, or a part of a long one: what passages are
/// put together from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unit {
    /// Which line it is on.
    line: usize,
    /// Its words.
    pub text: String,
}

/// Fewer words than this join the sentence after.
const LEAST: usize = 12;
/// More than this is cut at a comma.
const MOST: usize = 34;
/// The most passages one narration gives.
pub const PASSAGES: usize = 400;

/// Whether `script` says itself what to look for, as an assistant's answer
/// to [`request`] does.
pub fn written(script: &str) -> bool {
    script.lines().any(|line| line.contains('|'))
}

/// Texts cut before, each as it is and on a line of its own.
pub(crate) fn as_units(texts: &[String]) -> Vec<Unit> {
    (texts.iter().enumerate())
        .map(|(line, text)| Unit {
            line,
            text: text.clone(),
        })
        .collect()
}

/// The passages of `script`. Lines of `what is said | Vietnamese words |
/// English words | event, place or thing`, or of fewer of those, are taken as
/// they are, a long one shown by one of its words after another; anything
/// else is cut at its sentences.
pub fn passages(script: &str) -> Vec<Passage> {
    if !written(script) {
        return gathered(&units(script));
    }
    let mut found: Vec<Passage> = Vec::new();
    for line in script.lines().map(plain).filter(|line| !line.is_empty()) {
        let mut parts: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
        // The rule under a table's head: what was above it is no passage.
        if (parts.iter()).all(|part| part.chars().all(|c| "-: ".contains(c))) {
            if found.len() == 1 {
                found.clear();
            }
            continue;
        }
        let sort = (parts.len() > 2)
            .then(|| parts.last().and_then(|last| Sort::named(last)))
            .flatten();
        if sort.is_some() {
            parts.pop();
        }
        let (text, vi, en) = match parts.as_slice() {
            [text] => ((*text).to_owned(), "", ""),
            [text, words] if vietnamese(words) => ((*text).to_owned(), *words, ""),
            [text, words] => ((*text).to_owned(), "", *words),
            [text @ .., vi, en] if vietnamese(en) && !vietnamese(vi) => {
                (text.join(" | "), *en, *vi)
            }
            [text @ .., vi, en] => (text.join(" | "), *vi, *en),
            [] => continue,
        };
        // The pattern's own line, given back with the answer.
        if text.is_empty() || text.to_lowercase() == "lời của đoạn" {
            continue;
        }
        if vi.is_empty() && en.is_empty() {
            found.push(passage(&text, vi, en));
        } else {
            found.extend(cued(&text, vi, en, sort));
        }
    }
    found
}

/// A line that says itself what it is to be shown by. One that is said for
/// long, and has words for more than one picture, has one after another.
fn cued(text: &str, vi: &str, en: &str, sort: Option<Sort>) -> Vec<Passage> {
    let cues: Vec<&str> = (vi.split([',', ';']).map(str::trim))
        .filter(|cue| !cue.is_empty())
        .collect();
    let texts = if cues.len() > 1 {
        parted(text)
    } else {
        vec![text.to_owned()]
    };
    let count = texts.len();
    (texts.iter().enumerate())
        .map(|(nth, text)| {
            // Its own first, and the others for want of it.
            let own = if count > 1 { nth % cues.len() } else { 0 };
            let mut order: Vec<&str> = cues.clone();
            order.rotate_left(if cues.is_empty() { 0 } else { own });
            let cue = order.first().copied().unwrap_or_default();
            let mut passage = passage(text, &order.join(", "), en);
            passage.sort = sort.unwrap_or_else(|| Sort::guessed(cue));
            passage.common = passage.sort == Sort::Thing;
            // The English is of the first of them.
            passage.see = match (cue, passage.words.as_str()) {
                ("", en) => en.to_owned(),
                (cue, en) if own == 0 && !en.is_empty() => format!("{cue} ({en})"),
                (cue, _) => cue.to_owned(),
            };
            if own == 0 || passage.sort == Sort::Thing {
                passage.signs = passage.words.to_lowercase().replace(',', " ");
            }
            if passage.sort == Sort::Event {
                passage.who = telling(&phrases(cue));
            }
            let of = nations(&passage.see);
            passage.nation = if of.is_empty() && passage.sort == Sort::Event {
                nations(text).join(", ")
            } else {
                of.join(", ")
            };
            passage.level = Level::at_least(None, passage.sort, &passage.who, &passage.nation);
            passage
        })
        .collect()
}

/// Countries as they are named in a video, a title or an answer; the first
/// is the one gone by.
const NATIONS: [&[&str]; 57] = [
    &["việt nam", "vietnam", "vietnamese"],
    &["nhật bản", "nhật", "japan", "japanese"],
    &["mỹ", "hoa kỳ", "usa", "united states", "american"],
    &["trung quốc", "china", "chinese"],
    &["đài loan", "taiwan"],
    &["hàn quốc", "south korea", "korean"],
    &["triều tiên", "north korea"],
    &["nga", "liên bang nga", "russia", "russian"],
    &["ukraine", "ukraina", "u crai na"],
    &["iran", "iranian"],
    &["israel", "israeli"],
    &["palestine", "gaza"],
    &["ấn độ", "india", "indian"],
    &["pakistan"],
    &["philippines", "phi líp pin", "philippine"],
    &["indonesia"],
    &["malaysia"],
    &["singapore", "xin ga po"],
    &["thái lan", "thailand"],
    &["campuchia", "cambodia"],
    &["lào", "laos"],
    &["myanmar"],
    &["úc", "australia", "ô xtrây li a"],
    &[
        "anh quốc",
        "vương quốc anh",
        "nước anh",
        "united kingdom",
        "britain",
    ],
    &["pháp", "france", "french"],
    &["đức", "germany", "german"],
    &["italy", "ý"],
    &["ba lan", "poland"],
    &["thổ nhĩ kỳ", "turkey", "türkiye"],
    &["syria"],
    &["li băng", "lebanon"],
    &["yemen"],
    &["ả rập xê út", "saudi arabia"],
    &["cuba"],
    &["canada", "canadian"],
    &["thụy sĩ", "thuỵ sĩ", "switzerland", "swiss"],
    &["nước áo", "austria", "austrian"],
    &["hà lan", "netherlands", "dutch"],
    &["nước bỉ", "belgium", "belgian"],
    &["tây ban nha", "spain", "spanish"],
    &["bồ đào nha", "portugal"],
    &["thụy điển", "thuỵ điển", "sweden", "swedish"],
    &["na uy", "norway", "norwegian"],
    &["phần lan", "finland", "finnish"],
    &["đan mạch", "denmark", "danish"],
    &["hy lạp", "greece", "greek"],
    &["brazil", "bra xin", "brazilian"],
    &["argentina"],
    &["mexico", "mê hi cô", "mexican"],
    &["venezuela"],
    &["ai cập", "egypt", "egyptian"],
    &["iraq", "i rắc"],
    &["afghanistan"],
    &["nam phi", "south africa"],
    &["new zealand", "niu di lân"],
    &["mông cổ", "mongolia"],
    &["bangladesh"],
];

/// The countries `text` names, by the first of their names.
pub fn nations(text: &str) -> Vec<&'static str> {
    let said = crate::footage::heard(text);
    (NATIONS.iter())
        .filter(|names| {
            names.iter().any(|name| {
                let name = crate::footage::heard(name);
                said.windows(name.len()).any(|part| part == name)
            })
        })
        .map(|names| names[0])
        .collect()
}

/// Whether a picture of the countries `seen`, in a video that speaks of
/// those in `told`, may stand for one of `need`. At home everyone is seen
/// with someone: it is the other country that tells one visit from another.
pub fn of_nation(need: &str, seen: &str, told: &str) -> bool {
    const HOME: &str = "việt nam";
    let need = nations(need);
    if need.is_empty() {
        return true;
    }
    let abroad: Vec<&str> = need.iter().copied().filter(|one| *one != HOME).collect();
    let wanted = if abroad.is_empty() { &need } else { &abroad };
    let any = |held: &[&str]| held.iter().any(|one| wanted.contains(one));
    let seen = nations(seen);
    if any(&seen) {
        return true;
    }
    // Someone else's.
    if seen.iter().any(|one| *one != HOME && !need.contains(one)) {
        return false;
    }
    any(&nations(told))
}

/// `names`, a comma between two, less the countries and seas where there
/// is anyone or anything else: that a video speaks of Vietnam does not tell
/// whom it shows.
pub(crate) fn telling(names: &str) -> String {
    let all: Vec<&str> = (names.split([',', ';']).map(str::trim))
        .filter(|name| !name.is_empty())
        .collect();
    let place = |name: &&&str| {
        let name = name.to_lowercase();
        PLACES.iter().any(|(vi, _)| *vi == name)
    };
    let others: Vec<&str> = all.iter().filter(|name| !place(name)).copied().collect();
    if others.is_empty() { all } else { others }.join(", ")
}

/// Whether `text` is written with letters English has not.
pub fn vietnamese(text: &str) -> bool {
    text.chars().any(|c| c.is_alphabetic() && !c.is_ascii())
}

/// `text` with its words, those not given had from the text itself.
pub(crate) fn passage(text: &str, vi: &str, en: &str) -> Passage {
    let clean = |words: &str| {
        words
            .trim_matches(['"', '“', '”', '[', ']', '`', '*', ',', ' '])
            .to_owned()
    };
    let (vi, en) = (clean(vi), clean(en));
    Passage {
        text: text.to_owned(),
        words: if en.is_empty() { looked_for(text) } else { en },
        vi: if vi.is_empty() { phrases(text) } else { vi },
        see: String::new(),
        common: false,
        sort: Sort::Event,
        who: String::new(),
        nation: String::new(),
        signs: String::new(),
        never: String::new(),
        level: Level::Middle,
        seconds: seconds(text),
        block: None,
    }
}

/// How few words a piece has and how many: some three seconds of it.
const PIECE: (usize, usize) = (5, 16);

/// The narration in pieces so small that wherever its picture is to change
/// there is most often an end of one: at every mark, and the long ones before a
/// word that leads on. Each with its line, and not a word lost.
pub(crate) fn pieces(script: &str) -> Vec<(usize, String)> {
    let mut found: Vec<(usize, String)> = Vec::new();
    let lines = script.lines().map(plain).filter(|line| !line.is_empty());
    for (line, text) in lines.enumerate() {
        let from = found.len();
        for text in at_marks(text).iter().flat_map(|text| at_words(text)) {
            let ended = |text: &str| {
                let text = text.trim_end_matches(['"', '”', '’']);
                text.ends_with(['.', '!', '?', '…'])
            };
            match found[from..].last_mut() {
                Some((_, last))
                    if !ended(last) && (count(last) < PIECE.0 || count(&text) < PIECE.0) =>
                {
                    last.push(' ');
                    last.push_str(&text);
                }
                _ => found.push((line, text)),
            }
        }
    }
    found
}

/// `line` after each mark a space follows, one that closes what was said going
/// with it, and before a dash that stands by itself.
fn at_marks(line: &str) -> Vec<String> {
    let mut parts: Vec<Vec<&str>> = vec![Vec::new()];
    for word in line.split_whitespace() {
        let dash = matches!(word, "–" | "—");
        let ended = parts
            .last()
            .and_then(|part| part.last())
            .is_some_and(|last| {
                let last = last.strip_suffix(['"', '”', '’']).unwrap_or(last);
                last.ends_with([',', ';', ':', '.', '!', '?', '…'])
            });
        if ended || dash {
            parts.push(Vec::new());
        }
        if let Some(part) = parts.last_mut() {
            part.push(word);
        }
    }
    (parts.iter())
        .filter(|part| !part.is_empty())
        .map(|part| part.join(" "))
        .collect()
}

/// `text` before the words that lead on, nearest the middle first, while it is
/// longer than a [`PIECE`].
fn at_words(text: &str) -> Vec<String> {
    const LEADS: [&str; 19] = [
        "trong khi",
        "đồng thời",
        "thế nhưng",
        "tuy nhiên",
        "ngược lại",
        "qua đó",
        "nhờ thế",
        "bởi vậy",
        "chẳng khác nào",
        "rồi",
        "nhưng",
        "còn",
        "mà",
        "khi",
        "để",
        "cho tới",
        "thì",
        "vì",
        "cũng",
    ];
    /// Where there is none of those.
    const LESS: [&str; 8] = ["đang", "lại", "với", "do", "bằng", "tại", "như", "và"];
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() <= PIECE.1 {
        return vec![text.to_owned()];
    }
    let near = |leads: &[&str]| {
        (PIECE.0..=words.len() - PIECE.0)
            .filter(|at| {
                let next = words[*at..words.len().min(at + 3)].join(" ").to_lowercase();
                (leads.iter()).any(|lead| {
                    next.strip_prefix(lead)
                        .is_some_and(|rest| rest.starts_with(' '))
                })
            })
            .min_by_key(|at| (at * 2).abs_diff(words.len()))
    };
    match near(&LEADS).or_else(|| near(&LESS)) {
        Some(at) => {
            let mut parts = at_words(&words[..at].join(" "));
            parts.extend(at_words(&words[at..].join(" ")));
            parts
        }
        None => vec![text.to_owned()],
    }
}

/// A sentence of more words than the second is parted, at a mark and into
/// parts of no fewer than the first: a picture that changes in the middle of
/// what is being said is of neither half.
const SCENE: (usize, usize) = (12, 42);
/// One with no such mark is parted all the same past this: near twenty
/// seconds of it.
const BREATH: usize = 80;

/// The narration as its pictures may change: its sentences, the long ones
/// parted where they pause, and a short one told with what it opens.
pub(crate) fn scenes(script: &str) -> Vec<Unit> {
    let mut joined: Vec<Unit> = Vec::new();
    let lines = script.lines().map(plain).filter(|line| !line.is_empty());
    for (line, text) in lines.enumerate() {
        let from = joined.len();
        for text in sentences(text).iter().flat_map(|text| parted(text)) {
            match joined[from..].last_mut() {
                Some(last)
                    if count(&last.text) < SCENE.0
                        && count(&last.text) + count(&text) <= SCENE.1 + SCENE.0 =>
                {
                    last.text.push(' ');
                    last.text.push_str(&text);
                }
                _ => joined.push(Unit { line, text }),
            }
        }
        // The last of a line opens nothing: it goes with what is before it.
        if joined.len() > from + 1
            && let Some(last) = joined.pop_if(|last| count(&last.text) < SCENE.0)
            && let Some(before) = joined.last_mut()
        {
            before.text.push(' ');
            before.text.push_str(&last.text);
        }
    }
    joined
}

/// How long one story is shown by one video or a few pieces of it, in words
/// said: some four seconds to twelve. Longer, and the picture is of what was
/// said before.
const BLOCK: (usize, usize) = (18, 54);
/// Fewer words than this are a stub, told with what is beside them.
const STUB: usize = 14;

/// `passages`, each with what it is of by number, joined into the stories
/// they tell: those one after another that are of the same thing, as long
/// as one stretch of footage may stay up. A sentence or two on something
/// else in the midst of one does not break it, unless it names someone.
pub(crate) fn blocks(mut passages: Vec<(usize, Passage)>) -> Vec<Passage> {
    let strict = |passage: &Passage| !passage.common && !passage.who.trim().is_empty();
    for at in 1..passages.len().saturating_sub(1) {
        let around = passages[at - 1].0;
        let (of, passage) = &passages[at];
        if *of != around
            && passages[at + 1].0 == around
            && !strict(passage)
            && count(&passage.text) < BLOCK.0
        {
            let model = passages[at - 1].1.clone();
            let (of, passage) = &mut passages[at];
            *of = around;
            passage.vi = model.vi;
            passage.words = model.words;
            passage.nation = model.nation;
            // What it was to show is of the other thing.
            passage.see = String::new();
        }
    }
    let mut groups: Vec<Vec<(usize, Passage)>> = Vec::new();
    let long = |group: &[(usize, Passage)]| -> usize {
        group.iter().map(|(_, passage)| count(&passage.text)).sum()
    };
    for one in passages {
        match groups.last_mut() {
            Some(group) if group[0].0 == one.0 => group.push(one),
            _ => groups.push(vec![one]),
        }
    }
    // A stub is told with what is before it, or with what follows.
    let mut at = 0;
    while at < groups.len() {
        let stub = long(&groups[at]) < STUB && !groups[at].iter().any(|one| strict(&one.1));
        if stub && at > 0 {
            let group = groups.remove(at);
            groups[at - 1].extend(group);
        } else if stub && at + 1 < groups.len() {
            let mut group = groups.remove(at);
            let next = &mut groups[at];
            // It goes by the name of the one it opens.
            let model = next[0].clone();
            for (of, passage) in &mut group {
                *of = model.0;
                passage.vi.clone_from(&model.1.vi);
                passage.words.clone_from(&model.1.words);
                passage.nation.clone_from(&model.1.nation);
                passage.see.clear();
            }
            group.append(next);
            *next = group;
            at += 1;
        } else {
            at += 1;
        }
    }
    let mut blocks = Vec::new();
    for group in groups {
        let parts = long(&group).div_ceil(BLOCK.1).max(1);
        let each = long(&group).div_ceil(parts);
        let mut held: Vec<Passage> = Vec::new();
        let mut said = 0;
        for (_, passage) in group {
            let words = count(&passage.text);
            // Between two sentences, unless one goes on for too long.
            let ended = held
                .last()
                .is_some_and(|last| last.text.trim_end().ends_with(['.', '!', '?', '…', ':']));
            let full = said + words / 2 > each;
            if full && ended || !held.is_empty() && said + words > BLOCK.1 {
                blocks.push(joined(std::mem::take(&mut held)));
                said = 0;
            }
            said += words;
            held.push(passage);
        }
        if !held.is_empty() {
            blocks.push(joined(held));
        }
    }
    blocks
}

/// One passage of several of the same thing.
fn joined(parts: Vec<Passage>) -> Passage {
    let mut whole = parts[0].clone();
    let texts: Vec<&str> = parts.iter().map(|part| part.text.as_str()).collect();
    whole.text = texts.join(" ");
    whole.seconds = seconds(&whole.text);
    let mut sees: Vec<&str> = Vec::new();
    let mut names: Vec<&str> = Vec::new();
    let mut signs: Vec<&str> = Vec::new();
    // One of each in turn: each part has its own say.
    for nth in 0..4 {
        for part in &parts {
            let sign = part.signs.split(',').nth(nth).unwrap_or_default().trim();
            if !sign.is_empty() && !signs.contains(&sign) {
                signs.push(sign);
            }
        }
    }
    signs.truncate(5);
    for part in &parts {
        let see = part.see.trim().trim_end_matches('.');
        let same = |held: &&str| held.to_lowercase() == see.to_lowercase();
        if !see.is_empty() && !sees.iter().any(same) {
            sees.push(see);
        }
        for name in part.who.split(',').map(str::trim) {
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
    }
    sees.truncate(3);
    names.truncate(4);
    whole.see = sees.join("; ");
    whole.who = names.join(", ");
    whole.signs = signs.join(", ");
    whole.level = parts
        .iter()
        .map(|part| part.level)
        .max()
        .unwrap_or_default();
    let mut nevers: Vec<&str> = Vec::new();
    let mut nations: Vec<&str> = Vec::new();
    for part in &parts {
        for (list, text) in [(&mut nevers, &part.never), (&mut nations, &part.nation)] {
            for one in text.split(',').map(str::trim) {
                if !one.is_empty() && !list.contains(&one) {
                    list.push(one);
                }
            }
        }
    }
    // What one part is not to show another may be of.
    nevers.retain(|one| !nations.contains(one));
    nevers.truncate(5);
    whole.never = nevers.join(", ");
    whole.nation = nations.join(", ");
    whole.common = parts.iter().all(|part| part.common);
    if !whole.common && whole.sort == Sort::Thing {
        whole.sort = (parts.iter().map(|part| part.sort))
            .find(|sort| *sort != Sort::Thing)
            .unwrap_or_default();
    }
    whole
}

/// `text` in pieces of a [`SCENE`] at the most, where it has marks to be
/// parted at; else whole, unless nobody could say it in a [`BREATH`]: then
/// before a word that opens a part of a sentence.
fn parted(text: &str) -> Vec<String> {
    const OPENS: &str = "và nhưng khi để mà thì nên vì hoặc rồi trong cùng với bởi tới cho tại";
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() <= SCENE.1 {
        return vec![text.to_owned()];
    }
    let middle = words.len() / 2;
    let near = |is: &dyn Fn(usize) -> bool| {
        (SCENE.0..=words.len() - SCENE.0)
            .filter(|at| is(*at))
            .min_by_key(|at| at.abs_diff(middle))
    };
    let ends = |at: usize, marks: &[char]| words[at - 1].ends_with(marks);
    // A semicolon parts two things, a comma may only be within one.
    let at = near(&|at| ends(at, &[';', ':'])).or_else(|| near(&|at| ends(at, &[',', '.'])));
    let at = at.or_else(|| {
        let opens = |at: usize| OPENS.split(' ').any(|word| word == words[at]);
        (words.len() > BREATH).then(|| near(&opens)).flatten()
    });
    match at {
        Some(at) => {
            let mut parts = parted(&words[..at].join(" "));
            parts.extend(parted(&words[at..].join(" ")));
            parts
        }
        None => vec![text.to_owned()],
    }
}

/// The narration in its sentences, the long ones cut at a comma: every
/// word of it, in order.
pub fn units(script: &str) -> Vec<Unit> {
    let lines = script.lines().map(plain).filter(|line| !line.is_empty());
    lines
        .enumerate()
        .flat_map(|(line, text)| {
            (sentences(text).into_iter())
                .flat_map(|text| halved(&text))
                .map(move |text| Unit { line, text })
        })
        .collect()
}

/// `units` as passages: the short ones of a line joined.
pub(crate) fn gathered(units: &[Unit]) -> Vec<Passage> {
    let mut joined: Vec<Unit> = Vec::new();
    for unit in units {
        match joined.last_mut() {
            Some(last)
                if last.line == unit.line
                    && count(&last.text) < LEAST
                    && count(&last.text) + count(&unit.text) <= MOST =>
            {
                last.text.push(' ');
                last.text.push_str(&unit.text);
            }
            _ => joined.push(unit.clone()),
        }
    }
    (joined.iter())
        .map(|unit| passage(&unit.text, "", ""))
        .collect()
}

/// A line without a list's mark or number before it.
fn plain(line: &str) -> &str {
    let line = line
        .trim()
        .trim_start_matches(['-', '•', '*', '#', '>'])
        .trim_start();
    let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    match line[digits..].strip_prefix(['.', ')']) {
        Some(rest) if (1..=3).contains(&digits) && rest.starts_with(' ') => rest.trim_start(),
        _ => line,
    }
}

pub(crate) fn count(text: &str) -> usize {
    text.split_whitespace().count()
}

/// How long `text` is said for: a Vietnamese word is one syllable, an
/// English one two or so.
pub(crate) fn seconds(text: &str) -> f64 {
    let pace = if text.is_ascii() { 2.6 } else { 3.6 };
    (count(text) as f64 / pace).max(1.5)
}

/// The sentences of `line`.
fn sentences(line: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut from = 0;
    let letters: Vec<(usize, char)> = line.char_indices().collect();
    for (nth, (at, letter)) in letters.iter().enumerate() {
        let next = letters.get(nth + 1).map(|(_, next)| *next);
        // `3.5` and `v.v` are not ends; a mark followed by a space is.
        let ends = matches!(letter, '.' | '!' | '?' | '…') && next.is_none_or(char::is_whitespace);
        if ends || next.is_none() {
            let end = at + letter.len_utf8();
            let text = line[from..end].trim();
            if !text.is_empty() {
                parts.push(text.to_owned());
            }
            from = end;
        }
    }
    parts
}

/// `text` in pieces of [`MOST`] words or fewer where it has commas to be
/// cut at.
fn halved(text: &str) -> Vec<String> {
    let all = count(text);
    if all <= MOST {
        return vec![text.to_owned()];
    }
    let middle = (text.match_indices([',', ';', ':']))
        .map(|(at, mark)| at + mark.len())
        .filter(|at| text[*at..].starts_with(' '))
        .filter(|at| count(&text[..*at]) >= 6 && count(&text[*at..]) >= 6)
        .min_by_key(|at| count(&text[..*at]).abs_diff(all / 2));
    match middle {
        Some(at) => {
            let mut parts = halved(text[..at].trim());
            parts.extend(halved(text[at..].trim()));
            parts
        }
        None => vec![text.to_owned()],
    }
}

/// The words to look for `text` by: what the glossary knows of it, in its
/// order, a place last; an English text's own; or its names. Empty for
/// a Vietnamese text the glossary knows nothing in: the libraries find
/// nothing by Vietnamese words.
pub fn looked_for(text: &str) -> String {
    let lower = text.to_lowercase();
    let mut taken = vec![false; lower.len()];
    let mut found: Vec<(usize, &str, bool)> = Vec::new();
    let mut entries: Vec<(&str, &str, bool)> = THINGS
        .iter()
        .map(|(vi, en)| (*vi, *en, false))
        .chain(PLACES.iter().map(|(vi, en)| (*vi, *en, true)))
        .collect();
    // The longest first: "tàu sân bay" before "sân bay".
    entries.sort_by_key(|(vi, ..)| std::cmp::Reverse(vi.len()));
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    // A country is written with a capital: "thẩm mỹ" is not the States, nor
    // "thiên nga" Russia.
    let small = |at: usize| {
        text.len() == lower.len()
            && text
                .get(at..)
                .and_then(|rest| rest.chars().next())
                .is_some_and(char::is_lowercase)
    };
    for (vi, en, place) in entries {
        for (at, _) in lower.match_indices(vi) {
            let end = at + vi.len();
            if edge(lower[..at].chars().next_back())
                && edge(lower[end..].chars().next())
                && !taken[at..end].contains(&true)
                && !(place && small(at))
            {
                taken[at..end].fill(true);
                if !found.iter().any(|(_, held, _)| *held == en) {
                    found.push((at, en, place));
                }
            }
        }
    }
    // By their place in the text, a water before a country: it is what the
    // picture is of.
    let water = |en: &str| {
        ["sea", "strait", "canal", "gulf", "ocean"]
            .iter()
            .any(|w| en.contains(w))
    };
    found.sort_unstable_by_key(|(at, en, place)| (*place && !water(en), *at));
    let some = |place: bool, most: usize| -> Vec<&str> {
        let mut held = found.iter().filter(move |entry| entry.2 == place);
        held.by_ref().take(most).map(|(_, en, _)| *en).collect()
    };
    let (things, places) = (some(false, 2), some(true, 1));
    if !things.is_empty() || !places.is_empty() {
        let mut words = things;
        words.extend(places);
        return words.join(" ");
    }
    if text.is_ascii() {
        let words: Vec<&str> = text
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|word| word.len() > 3 && !COMMON.contains(&word.to_lowercase().as_str()))
            .take(4)
            .collect();
        return words.join(" ");
    }
    // Names: words with a capital that do not open a sentence.
    let mut names: Vec<&str> = Vec::new();
    let mut opens = true;
    for word in text.split_whitespace() {
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
        if !opens && bare.chars().next().is_some_and(char::is_uppercase) {
            names.push(bare);
        }
        opens = word.ends_with(['.', '!', '?', '…', ':']);
    }
    names.truncate(4);
    names.join(" ")
}

/// Words that open, join or colour a Vietnamese phrase and are in no
/// picture. A phrase is what is left between two of them.
const LOOSE: &str = "và là của thì mà đã đang sẽ bị được cho với từ đến tới ở trong ngoài trên dưới khi nếu vì nên \
    những các một hai ba này kia đó ấy nọ rất quá lắm cũng vẫn còn chỉ không chưa chẳng có phải cần muốn như hơn \
    nhất lại ra vào lên xuống đi về qua sau trước giữa theo bằng để do bởi tại rồi nữa thế vậy nào gì ai sao đâu \
    mình tôi ta chúng họ nó anh chị ông bà em à ờ ờm ừ vâng nhé nhỉ thôi luôn ngay hết mọi mỗi từng nhiều ít vài \
    cả toàn hay hoặc nhưng tuy dù vừa mới bao cứ hãy đừng khiến làm nói biết thấy nghĩ bảo gọi coi xem chiếc cái \
    cuộc sự việc điều lúc năm ngày tháng giờ hôm nay kiểu tức chính bỗng đều cùng nhau mấy bạn kể nghe đây trở \
    thành bắt đầu tiếp tục xảy đúng thật đột nhiên hiện dần gần khoảng tận suốt nhờ tuyệt";

/// Whether `word`, in small letters, is one of those that say nothing of a
/// picture.
pub(crate) fn loose(word: &str) -> bool {
    static HELD: std::sync::OnceLock<std::collections::HashSet<&str>> = std::sync::OnceLock::new();
    (HELD.get_or_init(|| LOOSE.split_whitespace().collect())).contains(word)
}

/// The Vietnamese words to look for `text` by: the things the glossary
/// knows and the names, as the text writes them; where those are few, the
/// phrases between its loose words. Empty for a text in English.
pub fn phrases(text: &str) -> String {
    const WANTED: usize = 3;
    if !vietnamese(text) {
        return String::new();
    }
    let loose: std::collections::HashSet<&str> = LOOSE.split_whitespace().collect();
    // The syllables, and whether a mark or an end stands before each.
    let mut said: Vec<(&str, bool)> = Vec::new();
    let (mut cut, mut opens) = (true, true);
    let mut opening = Vec::new();
    for word in text.split_whitespace() {
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
        cut |= word.starts_with(['"', '“', '(', '\'', '‘']);
        if !bare.is_empty() {
            said.push((bare, cut));
            opening.push(opens);
            (cut, opens) = (false, false);
        }
        cut |= bare.is_empty() || !word.ends_with(char::is_alphanumeric);
        opens |= word.ends_with(['.', '!', '?', '…', ':']);
    }
    let small: Vec<String> = said.iter().map(|(word, _)| word.to_lowercase()).collect();
    let whole = |from: usize, to: usize| (from + 1..to).all(|at| !said[at].1);

    // What is known: a glossary's phrase, the longest that is there.
    let known: std::collections::HashMap<&str, bool> = (THINGS.iter().map(|(vi, _)| (*vi, false)))
        .chain(PLACES.iter().map(|(vi, _)| (*vi, true)))
        .collect();
    let capital = |at: usize| said[at].0.chars().next().is_some_and(char::is_uppercase);
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut at = 0;
    while at < said.len() {
        let thing = (1..=5.min(said.len() - at)).rev().find(|long| {
            let place = known.get(small[at..at + long].join(" ").as_str());
            whole(at, at + long) && place.is_some_and(|place| !place || capital(at))
        });
        // A name: capitals in a row, a lone one only inside a sentence.
        let name = (at..said.len())
            .take_while(|next| capital(*next) && (*next == at || !said[*next].1))
            .count();
        let named = name > 1 && !(opening[at] && loose.contains(small[at].as_str()))
            || name == 1 && !opening[at];
        let long = thing.unwrap_or(0).max(if named { name } else { 0 });
        if long == 0 {
            at += 1;
            continue;
        }
        match spans.last_mut() {
            // "tàu sân bay" and "Mỹ" side by side are one.
            Some((from, to))
                if *to == at && !said[at].1 && capital(at) && at + long - *from <= 5 =>
            {
                *to = at + long;
            }
            _ => spans.push((at, at + long)),
        }
        at += long;
    }
    spans.truncate(WANTED);

    if spans.len() < 2 {
        let mut from = 0;
        let mut chunks: Vec<(usize, usize)> = Vec::new();
        let taken = |at: usize| spans.iter().any(|(from, to)| (*from..*to).contains(&at));
        let number = |word: &str| {
            word.chars()
                .all(|c| c.is_ascii_digit() || ".,%".contains(c))
        };
        let mut close = |from: usize, to: usize| {
            if to - from >= 2 {
                chunks.push((from, to.min(from + 4)));
            }
        };
        for at in 0..said.len() {
            let breaks = loose.contains(small[at].as_str()) || taken(at) || number(&small[at]);
            if said[at].1 || breaks {
                close(from, at);
                from = if breaks { at + 1 } else { at };
            }
        }
        if from < said.len() {
            close(from, said.len());
        }
        chunks.truncate(2 - spans.len());
        spans.extend(chunks);
        spans.sort_unstable();
    }
    let mut found: Vec<String> = Vec::new();
    for (from, to) in spans {
        let words: Vec<&str> = (from..to)
            .map(|at| {
                // The capital a sentence opens with is not the word's own.
                if opening[at]
                    && !(capital(at) && (at + 1 < to && capital(at + 1) || to - from == 1))
                {
                    small[at].as_str()
                } else {
                    said[at].0
                }
            })
            .collect();
        let phrase = words.join(" ");
        if !found
            .iter()
            .any(|held| held.to_lowercase() == phrase.to_lowercase())
        {
            found.push(phrase);
        }
    }
    found.join(", ")
}

/// When each of `texts`, the passages of a narration in order, begins to be
/// said, by the `words` heard in its recording and when. None where what is
/// heard is not this narration.
///
/// The two never agree to the word - a number is read out, a name is
/// misheard - so what is gone by is every run of three words that is in
/// both and in each once, and the words are counted from there.
pub fn timed(texts: &[&str], words: &[(f64, String)]) -> Option<Vec<f64>> {
    use std::collections::HashMap;
    let mut firsts = Vec::new();
    let mut written: Vec<String> = Vec::new();
    for text in texts {
        firsts.push(written.len());
        written.extend(crate::footage::heard(text));
    }
    let mut spoken: Vec<(f64, String)> = Vec::new();
    for (at, word) in words {
        // One heard "word" may be several here.
        spoken.extend(
            crate::footage::heard(word)
                .into_iter()
                .map(|word| (*at, word)),
        );
    }
    if written.len() < 3 || spoken.len() < 3 {
        return None;
    }
    let heard: Vec<&str> = spoken.iter().map(|(_, word)| word.as_str()).collect();
    let said: Vec<&str> = written.iter().map(String::as_str).collect();
    fn once<'a>(words: &'a [&'a str]) -> HashMap<&'a [&'a str], Option<usize>> {
        let mut found = HashMap::new();
        for (at, run) in words.windows(3).enumerate() {
            found
                .entry(run)
                .and_modify(|held| *held = None)
                .or_insert(Some(at));
        }
        found
    }
    let there = once(&heard);
    let mut pairs: Vec<(usize, usize)> = (once(&said).into_iter())
        .filter_map(|(run, at)| Some((at?, (*there.get(run)?)?)))
        .collect();
    pairs.sort_unstable();
    // The longest chain of them that goes forward in both.
    let mut ends: Vec<usize> = Vec::new();
    let mut before: Vec<Option<usize>> = vec![None; pairs.len()];
    for nth in 0..pairs.len() {
        let place = ends.partition_point(|end| pairs[*end].1 < pairs[nth].1);
        before[nth] = place.checked_sub(1).map(|place| ends[place]);
        if place == ends.len() {
            ends.push(nth);
        } else {
            ends[place] = nth;
        }
    }
    let mut chain = Vec::new();
    let mut next = ends.last().copied();
    while let Some(nth) = next {
        chain.push(pairs[nth]);
        next = before[nth];
    }
    chain.reverse();
    if chain.len() < 3.max(written.len() / 25) {
        return None;
    }
    // Each run is three words, each with its moment.
    let mut held: Vec<(usize, usize)> = (chain.iter())
        .flat_map(|(written, spoken)| (0..3).map(move |nth| (written + nth, spoken + nth)))
        .collect();
    held.sort_unstable();
    held.dedup_by_key(|pair| pair.0);
    let mut starts: Vec<f64> = Vec::new();
    for first in firsts {
        // The first word itself, or as many words before the next one known
        // as it is written before it: a pause is between two words, and no
        // part of it is shared out.
        let next = held.partition_point(|(written, _)| *written < first);
        let floor = next.checked_sub(1).map_or(0, |last| held[last].1 + 1);
        let nth = match held.get(next) {
            Some((written, spoken)) => (spoken + first)
                .saturating_sub(*written)
                .max(floor.min(*spoken)),
            None => held
                .last()
                .map_or(0, |(written, spoken)| spoken + first - written),
        };
        let at = spoken[nth.min(spoken.len() - 1)].0;
        starts.push(at.max(starts.last().copied().unwrap_or(0.0)));
    }
    Some(starts)
}

/// What to ask an assistant so that its answer can be pasted back.
pub fn request(script: &str) -> String {
    format!(
        "Bạn là đạo diễn hình ảnh dựng video tư liệu. Đọc HẾT bài dưới đây để hiểu bài kể chuyện gì, rồi chia thành từng \
         dòng, giữ nguyên từng chữ, đúng thứ tự, không bỏ câu nào. Mỗi dòng đọc khoảng 10 giây (20 đến 40 tiếng); câu dài \
         hơn thì cắt ở dấu phẩy hay dấu chấm phẩy, không bao giờ cắt giữa cụm từ. Mỗi dòng viết đúng mẫu:\n\
         lời của đoạn | từ khóa tiếng Việt | từ khóa tiếng Anh | loại hình\n\n\
         - Loại hình là một trong ba chữ: SỰ KIỆN (người có tên, chuyến thăm, cuộc họp, việc đã xảy ra), NƠI (thành phố, \
         công trình, công ty có tên), VẬT (đồ vật, nghề, cảnh chung, ai quay cũng được).\n\
         - Từ khóa tiếng Việt: 1 đến 2 cụm có dấu, cách nhau bằng dấu phẩy, viết như tên video trên YouTube. Dòng SỰ KIỆN \
         phải có tên người, tên nước hay tên sự kiện.\n\
         - Từ khóa tiếng Anh: 2 đến 5 từ tả đúng cụm đầu, có tên nước khi hình phải là của nước đó (ví dụ: Vietnam garment \
         factory, Japanese yen banknotes).\n\
         - Từ khóa tả thứ NHÌN THẤY được khi nghe câu đó. Trước hết hãy xác định thứ cả bài nói về, rồi để mấy dòng mở đầu \
         cho người xem biết nó là gì, trông ra sao: mỗi dòng một góc khác nhau của chính nó, nghĩ cho riêng bài này chứ đừng \
         theo khuôn. Thứ quan trọng khác được nhắc lần đầu giữa bài cũng cần một dòng thấy rõ nó. Lời chào, câu bình luận, câu \
         chuyển ý, câu kiểu dư luận hay cộng đồng mạng xôn xao thì dùng hình của chuyện đang kể ở đó, không lấy cảnh người lướt điện thoại. Nói bóng gió thì lấy nghĩa thật, đừng lấy \
         nghĩa đen: bàn cờ chính trị không phải quân cờ, dậy sóng không phải sóng biển.\n\
         - Không lặp một từ khóa ở nhiều dòng liền nhau, trừ khi cùng kể một sự kiện.\n\
         Chỉ trả về các dòng đó, không thêm lời dẫn, không đánh số, không kẻ bảng.\n\n\
         KỊCH BẢN:\n{}",
        script.trim()
    )
}

/// English words that say nothing of a picture.
const COMMON: [&str; 40] = [
    "about", "after", "again", "also", "because", "been", "before", "being", "could", "does",
    "even", "every", "from", "have", "here", "into", "just", "like", "many", "more", "most",
    "much", "only", "other", "over", "same", "some", "such", "than", "that", "their", "them",
    "then", "there", "they", "this", "very", "what", "when", "with",
];

/// What narrations speak of, as footage of it is labelled.
const THINGS: [(&str, &str); 247] = [
    ("tàu sân bay", "aircraft carrier"),
    ("tàu ngầm hạt nhân", "nuclear submarine"),
    ("tàu ngầm", "submarine"),
    ("tàu chiến", "warship"),
    ("chiến hạm", "warship"),
    ("tàu khu trục", "destroyer ship"),
    ("hạm đội", "naval fleet"),
    ("hải quân", "navy ships"),
    ("tàu chở dầu", "oil tanker"),
    ("tàu hàng", "cargo ship"),
    ("tàu container", "container ship"),
    ("tàu cá", "fishing boat"),
    ("con tàu", "ship at sea"),
    ("tên lửa siêu thanh", "hypersonic missile launch"),
    ("tên lửa đạn đạo", "ballistic missile launch"),
    ("tên lửa hành trình", "cruise missile launch"),
    ("tên lửa", "missile launch"),
    ("phòng không", "air defense missile"),
    ("ra-đa", "radar station"),
    ("radar", "radar station"),
    ("máy bay không người lái", "military drone"),
    ("drone", "military drone"),
    ("uav", "military drone"),
    ("máy bay ném bom", "bomber aircraft"),
    ("máy bay chiến đấu", "fighter jet"),
    ("tiêm kích", "fighter jet"),
    ("chiến đấu cơ", "fighter jet"),
    ("máy bay tàng hình", "stealth fighter jet"),
    ("trực thăng", "military helicopter"),
    ("không quân", "air force jets"),
    ("máy bay", "airplane flying"),
    ("sân bay", "airport runway"),
    ("xe tăng", "tank military"),
    ("xe bọc thép", "armored vehicle"),
    ("pháo binh", "artillery firing"),
    ("đại bác", "artillery firing"),
    ("khẩu pháo", "artillery firing"),
    ("bom hạt nhân", "nuclear explosion"),
    ("vũ khí hạt nhân", "nuclear weapon"),
    ("hạt nhân", "nuclear power plant"),
    ("bom", "bomb explosion"),
    ("vụ nổ", "explosion"),
    ("nổ tung", "explosion"),
    ("binh sĩ", "soldiers marching"),
    ("người lính", "soldier"),
    ("binh lính", "soldiers"),
    ("lính", "soldiers"),
    ("quân đội", "military parade"),
    ("duyệt binh", "military parade"),
    ("căn cứ quân sự", "military base"),
    ("chiến trường", "battlefield"),
    ("tiền tuyến", "trench frontline"),
    ("chiến tranh", "war ruins"),
    ("xung đột", "war ruins"),
    ("giao tranh", "soldiers combat"),
    ("không kích", "airstrike smoke"),
    ("đống đổ nát", "destroyed buildings"),
    ("đổ nát", "destroyed buildings"),
    ("tị nạn", "refugees walking"),
    ("biên giới", "border fence"),
    ("hàng rào", "fence"),
    ("vũ khí", "weapons"),
    ("súng", "rifle"),
    ("đạn", "ammunition"),
    ("vệ tinh", "satellite orbit"),
    ("tên lửa đẩy", "rocket launch"),
    ("tàu vũ trụ", "spacecraft"),
    ("phi hành gia", "astronaut"),
    ("vũ trụ", "space galaxy"),
    ("mặt trăng", "moon surface"),
    ("mặt trời", "sun"),
    ("trái đất", "earth from space"),
    ("hành tinh", "planet space"),
    ("ngôi sao", "stars night sky"),
    ("thiên hà", "galaxy"),
    ("hố đen", "black hole"),
    ("tổng thống", "president speech podium"),
    ("thủ tướng", "prime minister press conference"),
    ("ngoại trưởng", "diplomats meeting"),
    ("bộ trưởng", "government officials meeting"),
    ("nhà trắng", "white house washington"),
    ("lầu năm góc", "pentagon building"),
    ("điện kremlin", "kremlin moscow"),
    ("liên hợp quốc", "united nations building"),
    ("quốc hội", "parliament building"),
    ("đàm phán", "diplomats handshake"),
    ("ký kết", "signing agreement"),
    ("thỏa thuận", "handshake agreement"),
    ("hội nghị", "conference meeting"),
    ("họp báo", "press conference"),
    ("ngoại giao", "diplomats meeting"),
    ("chính phủ", "government building"),
    ("bầu cử", "people voting"),
    ("biểu tình", "protest crowd"),
    ("đám đông", "crowd of people"),
    ("quốc kỳ", "flag waving"),
    ("lá cờ", "flag waving"),
    ("trừng phạt", "shipping containers port"),
    ("cấm vận", "shipping containers port"),
    ("thuế quan", "shipping containers port"),
    ("dầu mỏ", "oil pump jack"),
    ("giếng dầu", "oil pump jack"),
    ("giá dầu", "oil barrels"),
    ("dầu khí", "oil refinery"),
    ("lọc dầu", "oil refinery"),
    ("khí đốt", "gas pipeline"),
    ("đường ống", "gas pipeline"),
    ("điện hạt nhân", "nuclear power plant"),
    ("nhà máy điện", "power plant"),
    ("nhà máy", "factory production line"),
    ("công nghiệp", "industrial factory"),
    ("chứng khoán", "stock market screen"),
    ("ngân hàng", "bank building"),
    ("đồng đô la", "dollar bills"),
    ("đô la", "dollar bills"),
    ("tiền tệ", "money banknotes"),
    ("tiền", "money banknotes"),
    ("vàng", "gold bars"),
    ("lạm phát", "supermarket prices"),
    ("kinh tế", "city skyline business"),
    ("thương mại", "cargo port"),
    ("xuất khẩu", "cargo port"),
    ("cảng biển", "cargo port"),
    ("hải cảng", "cargo port"),
    ("kênh đào", "ship canal"),
    ("eo biển", "ship strait aerial"),
    ("chip bán dẫn", "semiconductor chip"),
    ("bán dẫn", "semiconductor chip"),
    ("con chip", "semiconductor chip"),
    ("trí tuệ nhân tạo", "artificial intelligence"),
    ("robot", "robot"),
    ("máy tính", "computer screen code"),
    ("tin tặc", "hacker keyboard"),
    ("an ninh mạng", "cyber security"),
    ("điện thoại", "smartphone hand"),
    ("đất hiếm", "mining excavator"),
    ("khai thác mỏ", "mining excavator"),
    ("mỏ than", "coal mine"),
    ("lúa mì", "wheat field"),
    ("lúa gạo", "rice field"),
    ("cánh đồng", "field aerial"),
    ("nông dân", "farmer field"),
    ("lương thực", "grain harvest"),
    ("thành phố", "city aerial"),
    ("thủ đô", "capital city aerial"),
    ("làng quê", "village countryside"),
    ("đường phố", "busy street"),
    ("tòa nhà", "buildings"),
    ("cây cầu", "bridge aerial"),
    ("đường sắt", "train railway"),
    ("tàu hỏa", "train"),
    ("ô tô", "cars traffic"),
    ("xe tải", "trucks highway"),
    ("bản đồ", "world map"),
    ("lịch sử", "old archive footage"),
    ("đế chế", "ancient ruins"),
    ("hoàng đế", "ancient palace"),
    ("lâu đài", "castle"),
    ("kim tự tháp", "pyramids egypt"),
    ("ngôi đền", "ancient temple"),
    ("chiến binh", "ancient warrior"),
    ("bệnh viện", "hospital"),
    ("bác sĩ", "doctor hospital"),
    ("vắc-xin", "vaccine"),
    ("vi-rút", "virus microscope"),
    ("virus", "virus microscope"),
    ("vi khuẩn", "bacteria microscope"),
    ("tế bào", "cells microscope"),
    ("bộ não", "human brain"),
    ("não bộ", "human brain"),
    ("trái tim", "human heart"),
    ("khoa học", "scientist laboratory"),
    ("phòng thí nghiệm", "laboratory"),
    ("thí nghiệm", "laboratory experiment"),
    ("cá mập", "shark underwater"),
    ("cá voi", "whale underwater"),
    ("cá heo", "dolphins"),
    ("bạch tuộc", "octopus underwater"),
    ("con mực", "squid underwater"),
    ("sứa", "jellyfish"),
    ("rùa biển", "sea turtle"),
    ("san hô", "coral reef"),
    ("cá", "fish underwater"),
    ("biển sâu", "deep sea"),
    ("đáy biển", "seabed underwater"),
    ("đại dương", "ocean waves"),
    ("bãi biển", "beach waves"),
    ("hòn đảo", "island aerial"),
    ("đảo", "island aerial"),
    ("con sóng", "ocean waves"),
    ("sóng thần", "tsunami wave"),
    ("bão", "storm hurricane"),
    ("lũ lụt", "flood"),
    ("động đất", "earthquake damage"),
    ("núi lửa", "volcano eruption"),
    ("cháy rừng", "wildfire"),
    ("ngọn lửa", "fire flames"),
    ("sa mạc", "desert dunes"),
    ("rừng rậm", "jungle"),
    ("khu rừng", "forest"),
    ("rừng", "forest"),
    ("ngọn núi", "mountains aerial"),
    ("dãy núi", "mountains aerial"),
    ("dòng sông", "river aerial"),
    ("hồ nước", "lake"),
    ("băng tuyết", "snow ice"),
    ("băng giá", "ice frozen"),
    ("tảng băng", "iceberg"),
    ("bắc cực", "arctic ice"),
    ("nam cực", "antarctica"),
    ("mùa đông", "winter snow"),
    ("tuyết", "snow"),
    ("mưa", "rain"),
    ("sấm sét", "lightning storm"),
    ("biến đổi khí hậu", "melting glacier"),
    ("sư tử", "lion"),
    ("con hổ", "tiger"),
    ("voi", "elephant"),
    ("gấu", "bear"),
    ("chó sói", "wolf"),
    ("đại bàng", "eagle flying"),
    ("con rắn", "snake"),
    ("cá sấu", "crocodile"),
    ("khủng long", "dinosaur skeleton"),
    ("côn trùng", "insect macro"),
    ("con kiến", "ants macro"),
    ("con ong", "bees macro"),
    ("trẻ em", "children"),
    ("người dân", "people street"),
    ("gia đình", "family"),
    ("công nhân", "workers factory"),
    ("học sinh", "students classroom"),
    ("trường học", "school classroom"),
    ("nhà tù", "prison"),
    ("tòa án", "courtroom"),
    ("cảnh sát", "police cars"),
    ("tội phạm", "police lights night"),
    ("ma túy", "police evidence"),
    ("tham nhũng", "money suitcase"),
    ("bí mật", "dark documents"),
    ("gián điệp", "surveillance camera"),
    ("tình báo", "surveillance camera"),
    ("tài liệu", "documents files"),
    ("đồng hồ", "clock ticking"),
    ("ban đêm", "city night"),
    ("bình minh", "sunrise"),
    ("hoàng hôn", "sunset"),
];

/// Where.
const PLACES: [(&str, &str); 71] = [
    ("hoa kỳ", "united states"),
    ("nước mỹ", "united states"),
    ("mỹ", "united states"),
    ("washington", "washington dc"),
    ("nước nga", "russia"),
    ("nga", "russia"),
    ("mát-xcơ-va", "moscow"),
    ("moscow", "moscow"),
    ("trung quốc", "china"),
    ("bắc kinh", "beijing"),
    ("đài loan", "taiwan"),
    ("nhật bản", "japan"),
    ("hàn quốc", "south korea"),
    ("triều tiên", "north korea"),
    ("bắc triều tiên", "north korea"),
    ("iran", "iran"),
    ("tehran", "tehran"),
    ("israel", "israel"),
    ("gaza", "gaza"),
    ("palestine", "palestine"),
    ("ukraine", "ukraine"),
    ("ukraina", "ukraine"),
    ("kiev", "kyiv"),
    ("kyiv", "kyiv"),
    ("châu âu", "europe"),
    ("nước đức", "germany"),
    ("nước pháp", "france"),
    ("nước anh", "united kingdom"),
    ("thổ nhĩ kỳ", "turkey"),
    ("ấn độ", "india"),
    ("pakistan", "pakistan"),
    ("ả rập xê út", "saudi arabia"),
    ("saudi", "saudi arabia"),
    ("yemen", "yemen"),
    ("houthi", "yemen"),
    ("syria", "syria"),
    ("iraq", "iraq"),
    ("afghanistan", "afghanistan"),
    ("ai cập", "egypt"),
    ("châu phi", "africa"),
    ("venezuela", "venezuela"),
    ("cuba", "cuba"),
    ("brazil", "brazil"),
    ("mexico", "mexico"),
    ("canada", "canada"),
    ("úc", "australia"),
    ("philippines", "philippines"),
    ("indonesia", "indonesia"),
    ("thái lan", "thailand"),
    ("lào", "laos"),
    ("campuchia", "cambodia"),
    ("việt nam", "vietnam"),
    ("hà nội", "hanoi"),
    ("sài gòn", "saigon"),
    ("thành phố hồ chí minh", "ho chi minh city"),
    ("biển đông", "south china sea"),
    ("biển đỏ", "red sea"),
    ("biển đen", "black sea"),
    ("vịnh ba tư", "persian gulf"),
    ("hormuz", "strait of hormuz"),
    ("suez", "suez canal"),
    ("panama", "panama canal"),
    ("trung đông", "middle east"),
    ("đông nam á", "southeast asia"),
    ("nato", "nato"),
    ("ba lan", "poland"),
    ("greenland", "greenland"),
    ("địa trung hải", "mediterranean sea"),
    ("thái bình dương", "pacific ocean"),
    ("đại tây dương", "atlantic ocean"),
    ("ấn độ dương", "indian ocean"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_says_what_sort_each_line_is() {
        let table = "Ông tới Hà Nội sáng nay. | Phan Văn Giang tiếp khách | Phan Van Giang meeting | SỰ KIỆN\n\
            Đoàn ghé cảng. | cảng Cát Lái | Cat Lai port Vietnam | nơi\n\
            Tiền về tới tay người dân. | tiền yên Nhật | Japanese yen banknotes | VẬT\n\
            Câu này không ghi loại hình. | công nhân nhà máy | factory workers";
        assert!(written(table));
        let found = passages(table);
        let told: Vec<(Sort, bool, &str)> = (found.iter())
            .map(|one| (one.sort, one.common, one.who.as_str()))
            .collect();
        assert_eq!(
            told,
            [
                (Sort::Event, false, "Phan Văn Giang"),
                (Sort::Place, false, ""),
                (Sort::Thing, true, ""),
                (Sort::Thing, true, ""),
            ]
        );
        assert_eq!(found[2].nation, "nhật bản");
        assert_eq!(found[2].signs, "japanese yen banknotes");
        assert!(found[1].see.contains("cảng Cát Lái"));
        assert!(found[0].text.ends_with("sáng nay."));
    }

    #[test]
    fn a_long_line_is_shown_by_its_words_in_turn() {
        let said = "một hai ba bốn năm sáu bảy tám chín mười, ".repeat(6);
        let line =
            format!("{said} | nhà máy Honda Việt Nam, tiền yên | Honda factory Vietnam | NƠI");
        let found = passages(&line);
        assert!(found.len() > 1, "{}", found.len());
        assert!(found[0].vi.starts_with("nhà máy Honda"));
        assert!(found[1].vi.starts_with("tiền yên"));
        let whole: Vec<&str> = found.iter().map(|one| one.text.as_str()).collect();
        assert_eq!(
            whole.join(" ").split_whitespace().count(),
            said.split_whitespace().count()
        );
        // With one thing to show it by it is one.
        let one = passages(&format!("{said} | cảng Cát Lái | Cat Lai port | NƠI"));
        assert_eq!(one.len(), 1);
    }

    #[test]
    fn a_name_of_its_own_is_no_kind_of_thing() {
        assert_eq!(Sort::guessed("công nhân nhà máy"), Sort::Thing);
        assert_eq!(Sort::guessed("cảng biển Việt Nam"), Sort::Thing);
        assert_eq!(Sort::guessed("Tiền yên Nhật Bản"), Sort::Thing);
        assert_eq!(Sort::guessed("Đại tướng Phan Văn Giang"), Sort::Event);
    }

    #[test]
    fn a_passage_is_looked_for_by_what_can_be_seen() {
        for (text, words) in [
            (
                "Tàu sân bay Mỹ tiến vào Biển Đỏ.",
                "aircraft carrier red sea",
            ),
            ("Gu thẩm mỹ của thiên nga.", ""),
            (
                "Nga phóng tên lửa siêu thanh từ một chiếc tàu ngầm.",
                "hypersonic missile launch submarine russia",
            ),
            // "nga" inside another word is not Russia.
            ("Anh ta đi ngang qua khu rừng.", "forest"),
            (
                "The old lighthouse stood against heavy waves",
                "lighthouse stood against heavy",
            ),
            (
                "Khi ấy ông Napoléon Bonaparte còn trẻ.",
                "Napoléon Bonaparte",
            ),
        ] {
            assert_eq!(looked_for(text), words, "{text}");
        }
    }

    #[test]
    fn pieces_are_small_and_lose_no_word() {
        let text = "Càng cố ngủ, đầu óc lại càng tỉnh. Vì sao vậy? Giá tăng 3.5 phần trăm.\n\
            Nhưng ánh sáng từ màn hình điện thoại có thể làm tín hiệu ấy đến muộn hơn khi ta nằm đọc tin tức mãi.\n\
            Ông nói: \"Chúng tôi không lùi.\" Rồi ông đi – không ai kịp hỏi thêm câu nào nữa cả.";
        let pieces = pieces(text);
        let told: Vec<&str> = pieces.iter().map(|(_, text)| text.as_str()).collect();
        assert_eq!(
            told,
            [
                "Càng cố ngủ, đầu óc lại càng tỉnh.",
                "Vì sao vậy?",
                "Giá tăng 3.5 phần trăm.",
                "Nhưng ánh sáng từ màn hình điện thoại có thể làm tín hiệu ấy đến muộn hơn",
                "khi ta nằm đọc tin tức mãi.",
                "Ông nói: \"Chúng tôi không lùi.\"",
                "Rồi ông đi – không ai kịp hỏi thêm câu nào nữa cả.",
            ]
        );
        assert_eq!(pieces[3].0, 1);
        let words =
            |text: &str| -> Vec<String> { text.split_whitespace().map(str::to_owned).collect() };
        assert_eq!(words(&told.join(" ")), words(text));
    }

    #[test]
    fn a_narration_is_cut_at_its_sentences() {
        let script = "Đó là năm 1962. Cả thế giới nín thở chờ xem chuyện gì sẽ xảy ra tiếp theo ở vùng biển này.\n\n\
            Giá dầu tăng 3.5 phần trăm chỉ trong một đêm, các tàu chở dầu quay đầu, những hãng bảo hiểm từ chối ký hợp đồng mới, còn các nước nhập khẩu thì cuống cuồng đi tìm nguồn hàng khác thay thế.";
        let found = passages(script);
        let texts: Vec<&str> = found.iter().map(|passage| passage.text.as_str()).collect();
        assert_eq!(texts.len(), 3, "{texts:#?}");
        assert!(texts[0].starts_with("Đó là") && texts[0].ends_with("này."));
        assert!(texts[1].starts_with("Giá dầu tăng 3.5"));
        let back: String = texts.join(" ");
        assert_eq!(count(&back), count(script), "no word is lost");
        assert!(
            found
                .iter()
                .all(|passage| (1.5..12.0).contains(&passage.seconds))
        );
    }

    #[test]
    fn a_vietnamese_passage_is_looked_for_by_its_own_phrases() {
        for (text, words) in [
            (
                "Tàu sân bay Mỹ tiến vào Biển Đỏ.",
                "tàu sân bay Mỹ, Biển Đỏ",
            ),
            (
                "Nga phóng tên lửa siêu thanh từ một chiếc tàu ngầm.",
                "Nga, tên lửa siêu thanh, tàu ngầm",
            ),
            (
                "Khi ấy ông Napoléon Bonaparte còn trẻ.",
                "Napoléon Bonaparte",
            ),
            (
                "Ờ thì con mèo hoang nằm ngủ trên mái nhà cũ.",
                "con mèo hoang nằm, mái nhà cũ",
            ),
            ("The old lighthouse stood against heavy waves", ""),
        ] {
            assert_eq!(phrases(text), words, "{text}");
        }
    }

    #[test]
    fn passages_are_timed_by_the_recording() {
        let texts = [
            "Tàu sân bay Mỹ tiến vào Biển Đỏ hôm 12 tháng 3.",
            "Houthi nói đã phóng tên lửa ra khơi.",
            "Giá dầu tăng vọt chỉ sau một đêm.",
        ];
        // Read with a pause after the first, a number said out and a name
        // misheard.
        let said = [
            (0.0, "Tàu sân bay Mỹ tiến vào Biển Đỏ hôm mười hai tháng ba"),
            (20.0, "Hu thi nói đã phóng tên lửa ra khơi"),
            (26.0, "Giá dầu tăng vọt chỉ sau một đêm"),
        ];
        let words: Vec<(f64, String)> = (said.iter())
            .flat_map(|(at, text)| {
                (text.split(' ').enumerate())
                    .map(move |(nth, word)| (at + nth as f64 * 0.3, word.to_owned()))
            })
            .collect();
        let starts = timed(&texts, &words).expect("is this narration");
        assert_eq!(starts[0], 0.0);
        assert!(starts[1] >= 20.0 && starts[1] < 20.7, "{starts:?}");
        assert!((starts[2] - 26.0).abs() < 0.01, "{starts:?}");
        assert_eq!(
            timed(
                &["Một bài hoàn toàn khác về mèo hoang trên mái nhà"],
                &words
            ),
            None
        );
    }

    #[test]
    fn a_long_sentence_is_cut_fine_and_loses_nothing() {
        let script = "Đại tướng Phan Văn Giang sang Nhật hội đàm với Bộ trưởng Bộ Quốc phòng Nhật Bản \
            Koizumi Shinjiro; hai bên khi đó đã nhất trí bắt đầu trao đổi hướng tới hợp tác cụ thể, trong \
            đó có khả năng cùng nghiên cứu, phát triển và sản xuất xuồng đổ bộ cao tốc.";
        let units = scenes(script);
        let back: Vec<&str> = (units.iter())
            .flat_map(|unit| unit.text.split_whitespace())
            .collect();
        assert_eq!(back, script.split_whitespace().collect::<Vec<_>>());
        assert!(units.len() >= 2);
        assert!(
            units
                .iter()
                .all(|unit| (SCENE.0..=SCENE.1).contains(&count(&unit.text))),
            "{units:?}"
        );
        assert!(units[0].text.ends_with("Shinjiro;"), "{units:?}");
    }

    #[test]
    fn an_assistants_lines_are_read_back() {
        let read = |script: &str| -> Vec<(String, String, String)> {
            (passages(script).into_iter())
                .map(|passage| (passage.text, passage.vi, passage.words))
                .collect()
        };
        let is = |text: &str, vi: &str, en: &str| (text.to_owned(), vi.to_owned(), en.to_owned());
        // Both words, with a table's head and without, and the two swapped.
        assert_eq!(
            read(
                "| Lời | Việt | Anh |\n|---|---|---|\n1. Tàu rời cảng. | tàu hàng rời cảng | cargo ship leaving port\n\
                 - Trời đổ mưa | \"heavy rain\" | \"mưa lớn, phố ngập\"\nKhông có từ khóa ở dòng về cá mập"
            ),
            [
                is(
                    "Tàu rời cảng.",
                    "tàu hàng rời cảng",
                    "cargo ship leaving port"
                ),
                is("Trời đổ mưa", "mưa lớn, phố ngập", "heavy rain"),
                is(
                    "Không có từ khóa ở dòng về cá mập",
                    "cá mập",
                    "shark underwater"
                ),
            ]
        );
        // The pattern before this one had one word, in English.
        assert_eq!(
            read(
                "lời của đoạn | từ khóa tiếng Anh\nCá mập bơi. | great white shark\nCá mập bơi. | cá mập trắng"
            ),
            [
                is("Cá mập bơi.", "cá mập", "great white shark"),
                is("Cá mập bơi.", "cá mập trắng", "shark underwater"),
            ]
        );
        assert!(request(" a ").ends_with("KỊCH BẢN:\na"));
        // What an earlier build kept.
        let old: Passage =
            serde_json::from_str(r#"{"text":"a","words":"b","seconds":2.0}"#).expect("reads");
        assert_eq!((old.words.as_str(), old.vi.as_str()), ("b", ""));
    }

    #[test]
    fn a_picture_is_up_for_some_seconds_and_no_word_is_lost() {
        let script = "Mắt xích thứ hai nằm ngay ở dòng vốn đầu tư chất lượng cao chảy vào đất Việt. \
            Tính lũy kế đến cuối tháng mười một năm hai nghìn không trăm hai mươi sáu, Nhật Bản \
            hiện có gần sáu nghìn dự án đầu tư trực tiếp nước ngoài còn hiệu lực tại Việt Nam với \
            tổng vốn đăng ký trên tám mươi mốt tỷ đô la Mỹ, đứng thứ ba trong tổng số một trăm năm \
            mươi tư quốc gia và vùng lãnh thổ đầu tư vào nước ta.\nThế thôi.";
        let scenes = scenes(script);
        let all: Vec<&str> = (scenes.iter())
            .flat_map(|unit| unit.text.split_whitespace())
            .collect();
        assert_eq!(all, script.split_whitespace().collect::<Vec<_>>());
        let long: Vec<usize> = scenes.iter().map(|unit| count(&unit.text)).collect();
        assert!(long.iter().all(|words| *words <= SCENE.1), "{long:?}");
        assert_eq!(long.last(), Some(&2), "a line of its own stays one");
        assert_eq!(long.len(), 5, "{scenes:?}");
        for scene in &scenes {
            assert!(scene.text.ends_with([',', ';', '.']), "{scene:?}");
        }
    }

    #[test]
    fn a_short_sentence_opens_the_next() {
        let script = "Lớp thứ hai rất hay. Ngay trong buổi chiều cùng ngày hai nước còn tổ chức một \
            cuộc đối thoại khác ở cấp thứ trưởng. Thế là đủ.";
        let scenes = scenes(script);
        assert_eq!(scenes.len(), 1, "{scenes:?}");
        assert_eq!(scenes[0].text, script);
    }

    fn piece(of: usize, words: usize, who: &str) -> (usize, Passage) {
        let text = vec![format!("t{of}"); words].join(" ");
        let mut passage = passage(&text, &format!("tìm {of}"), "");
        passage.see = format!("hình {of}");
        passage.who = who.into();
        (of, passage)
    }

    #[test]
    fn sentences_of_one_thing_are_one_story() {
        let pieces = vec![
            piece(1, 20, "Nhật"),
            piece(1, 20, ""),
            // An aside does not break it, somebody named does.
            piece(2, 15, ""),
            piece(1, 20, ""),
            piece(3, 20, "Tô Lâm"),
            piece(1, 20, ""),
            piece(4, 6, ""),
        ];
        let all: usize = pieces.iter().map(|(_, one)| count(&one.text)).sum();
        let blocks = blocks(pieces);
        let long: Vec<usize> = blocks.iter().map(|one| count(&one.text)).collect();
        assert_eq!(long.iter().sum::<usize>(), all, "no word is lost");
        assert_eq!(long, [40, 35, 20, 26]);
        assert_eq!(blocks[0].vi, "tìm 1");
        assert_eq!(blocks[0].see, "hình 1");
        assert_eq!(blocks[2].who, "Tô Lâm");
        // A long one is several, none a stub.
        let long: Vec<usize> = super::blocks((0..14).map(|_| piece(1, 20, "")).collect())
            .iter()
            .map(|one| count(&one.text))
            .collect();
        assert_eq!(long.iter().sum::<usize>(), 280);
        assert!(
            long.iter().all(|words| (20..=54).contains(words)),
            "{long:?}"
        );
    }

    #[test]
    fn a_visit_is_told_by_the_other_country() {
        let need = "Nhật Bản, Việt Nam";
        assert!(of_nation(need, "Nhật Bản và Việt Nam", ""));
        assert!(
            !of_nation(need, "Việt Nam, Mỹ", "Nhật Bản"),
            "someone else's"
        );
        assert!(!of_nation(need, "Trung Quốc", ""));
        assert!(of_nation(
            need,
            "không rõ",
            "Bộ trưởng Nhật Bản thăm Việt Nam"
        ));
        assert!(!of_nation(need, "Việt Nam", "tin trong nước"));
        assert!(of_nation("Việt Nam", "Việt Nam", ""));
        assert!(!of_nation("Việt Nam", "Mỹ", ""));
        assert!(of_nation("", "Mỹ", ""));
        assert_eq!(nations("Hoa Kỳ và Nhật"), ["nhật bản", "mỹ"]);
    }
}
