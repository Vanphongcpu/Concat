// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! What each sentence of a narration must be shown by, and what may stand for
//! that, written down before anything is looked for.
//!
//! The narration is cut into stories as [`super::story`] cuts it, and those
//! into sentences. Whoever reads them says of each what kind it is, whom or
//! what it cannot do without, and two to four steps down from the very thing.
//! None of that is taken on trust: [`held_to`] puts right what can be told
//! from the words alone. Nothing is chosen by it yet: it is a table for the
//! user to read ([`Table::page`]).

use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::atomic::AtomicBool;

use super::story::{self, Cut, Event, PACE};
use super::{
    ABOUT, Key, Mind, PARTS, SCENES, SCENES_PAID, Trouble, Weight, answered, line, listed,
    no_scene, server, spoken_of, told,
};
use crate::footage::heard;
use crate::script::{self, nations};

const ASKED: &str = include_str!("cau-can-gi.txt");
/// A sentence shorter than so many words, some two seconds, goes with the one
/// after it.
const SHORT: usize = 8;
/// The most steps one sentence has.
const STEPS: usize = 4;

/// What a sentence cannot do without.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Need {
    /// Someone says or does something: that very person.
    Person,
    /// It happened: that very event. Also where nobody said what it is.
    #[default]
    Event,
    /// A number, an order, a decision.
    Figures,
    /// A thing or a place called by its name.
    Thing,
    /// Whatever goes with the story, of the right country.
    Free,
}

impl Need {
    const NAMED: [(&str, Need, &str); 5] = [
        ("nguoi", Need::Person, "Đúng người"),
        ("su_kien", Need::Event, "Đúng sự kiện"),
        ("so_lieu", Need::Figures, "Số liệu, quyết định"),
        ("vat_noi", Need::Thing, "Đúng vật, đúng nơi"),
        ("tu_do", Need::Free, "Tự do"),
    ];

    fn named(word: &str) -> Option<Need> {
        let found = Need::NAMED.iter().find(|(name, ..)| *name == word.trim());
        found.map(|(_, need, _)| *need)
    }

    fn told(self) -> &'static str {
        let found = Need::NAMED.iter().find(|(_, need, _)| *need == self);
        found.map_or("", |(.., told)| told)
    }
}

/// How a step is nearer or farther from the very thing, nearest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Way {
    /// That, that time.
    Exact,
    /// The same one, another day.
    Day,
    /// The same person, elsewhere.
    Spot,
    /// What that very event left behind.
    After,
    /// A paper that tells of it.
    Page,
    /// Who did it, or had it done.
    Doer,
    /// Another scene of the same story.
    Story,
    /// Streets, flags and buildings of the right country.
    Air,
}

impl Way {
    const NAMED: [(&str, Way, &str); 8] = [
        ("dung", Way::Exact, "Đúng hình"),
        ("khac_ngay", Way::Day, "Ngày khác"),
        ("khac_noi", Way::Spot, "Nơi khác"),
        ("hau_qua", Way::After, "Hậu quả đúng vụ"),
        ("trang_bao", Way::Page, "Trang báo"),
        ("ra_tay", Way::Doer, "Bên ra tay, ra lệnh"),
        ("cung_chuyen", Way::Story, "Cùng chuyện"),
        ("khong_khi", Way::Air, "Không khí đúng nước"),
    ];

    fn named(word: &str) -> Option<Way> {
        let found = Way::NAMED.iter().find(|(name, ..)| *name == word.trim());
        found.map(|(_, way, _)| *way)
    }

    fn told(self) -> &'static str {
        let found = Way::NAMED.iter().find(|(_, way, _)| *way == self);
        found.map_or("", |(.., told)| told)
    }

    /// Whether a sentence of this need may come down to it: who it is, which
    /// country and which event never change, and the day only where it may.
    fn is_for(self, need: Need, day_held: bool) -> bool {
        match self {
            Way::Exact => true,
            Way::Day => !day_held && matches!(need, Need::Person | Need::Thing),
            Way::Spot => !day_held && need == Need::Person,
            Way::After => need == Need::Event,
            Way::Page => need != Need::Free,
            Way::Doer => matches!(need, Need::Event | Need::Figures),
            Way::Story | Way::Air => need == Need::Free,
        }
    }
}

/// One of the pictures that would do, and what to look for it by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub way: Way,
    pub see: String,
    pub vi: String,
    pub en: String,
}

/// A sentence and what it needs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    /// Which of the stories it is of.
    pub story: usize,
    pub text: String,
    pub seconds: f64,
    pub need: Need,
    pub who: String,
    pub land: String,
    pub event: String,
    pub thing: String,
    pub when: String,
    /// A picture of another day would be untrue.
    pub day_held: bool,
    pub why: String,
    pub steps: Vec<Step>,
    /// What was put right here, in words for the user.
    pub mended: Vec<String>,
}

/// One story of the narration, and what its videos are looked for by.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Story {
    pub name: String,
    pub vi: String,
    pub en: String,
}

/// All of a narration told so.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub stories: Vec<Story>,
    pub said: Vec<Said>,
}

/// What each sentence of `script` needs.
pub fn needs(keys: &[Key], script: &str, stop: &AtomicBool) -> Result<Table, Trouble> {
    needs_at(&server(), keys, script, stop)
}

pub(super) fn needs_at(
    server: &str,
    keys: &[Key],
    script: &str,
    stop: &AtomicBool,
) -> Result<Table, Trouble> {
    let pieces = script::pieces(script);
    let (events, cuts) = story::stories(server, keys, &pieces, stop)?;
    let (stories, mut said) = sentences(&events, &cuts, &pieces);
    let about: String = script.chars().take(ABOUT).collect();
    let mut head = format!("{ASKED}BỐI CẢNH CẢ BÀI:\n{about}\n\nCÁC CHUYỆN:\n");
    for (nth, story) in stories.iter().enumerate() {
        head.push_str(&format!("{}. {}\n", nth + 1, story.name));
    }
    head.push_str("\nCÁC CÂU CẦN XẾP LOẠI:\n");
    let paid = keys.iter().any(|key| key.is_paid() || key.is_relayed());
    let (most, lanes) = if paid {
        (SCENES_PAID, PARTS)
    } else {
        (SCENES, 1)
    };
    let texts: Vec<(usize, String)> = (said.iter())
        .map(|one| (one.story, one.text.clone()))
        .collect();
    let answers = story::in_parts(&texts, most, lanes, |part| {
        ask(server, keys, &head, part, stop)
    })?;
    for (one, answer) in said.iter_mut().zip(answers) {
        *one = Said {
            story: one.story,
            text: std::mem::take(&mut one.text),
            seconds: one.seconds,
            ..answer
        };
    }
    held_to(&mut said, script);
    for (nth, one) in said.iter().enumerate() {
        let steps: Vec<String> = (one.steps.iter())
            .map(|step| format!("{:?} {:?}", step.way, step.see))
            .collect();
        log::info!(
            "gemini: sentence {} of story {} needs {:?} (who {:?}, land {:?}, event {:?}, thing {:?}{}): {}; {:?}; for {:?}",
            nth + 1,
            one.story + 1,
            one.need,
            one.who,
            one.land,
            one.event,
            one.thing,
            if one.day_held { ", that day" } else { "" },
            steps.join(", "),
            one.mended,
            one.text.chars().take(80).collect::<String>()
        );
    }
    Ok(Table { stories, said })
}

/// The stories in the order they are first told, and the sentences of each
/// run of pieces that is of one thing: none goes over where that changes.
fn sentences(
    events: &[Event],
    cuts: &[Cut],
    pieces: &[(usize, String)],
) -> (Vec<Story>, Vec<Said>) {
    let mut order: Vec<u64> = Vec::new();
    let mut said: Vec<Said> = Vec::new();
    for cut in cuts {
        let story = (order.iter().position(|id| *id == cut.event)).unwrap_or_else(|| {
            order.push(cut.event);
            order.len() - 1
        });
        let mut open = String::new();
        let mut of_cut: Vec<String> = Vec::new();
        for (_, piece) in &pieces[cut.from - 1..cut.to] {
            if !open.is_empty() {
                open.push(' ');
            }
            open.push_str(piece);
            let ended = piece
                .trim_end_matches(['"', '”', '’'])
                .ends_with(['.', '!', '?', '…']);
            if ended && script::count(&open) >= SHORT {
                of_cut.push(std::mem::take(&mut open));
            }
        }
        if !open.is_empty() {
            // A stub goes with what is before it.
            match of_cut.last_mut() {
                Some(last) if script::count(&open) < SHORT => {
                    last.push(' ');
                    last.push_str(&open);
                }
                _ => of_cut.push(open),
            }
        }
        said.extend(of_cut.into_iter().map(|text| Said {
            story,
            seconds: script::count(&text) as f64 / PACE,
            text,
            ..Said::default()
        }));
    }
    let stories = (order.iter())
        .map(|id| {
            let event = events.iter().find(|event| event.id == *id);
            event.map_or_else(Story::default, |event| Story {
                name: event.name.clone(),
                vi: event.vi.clone(),
                en: event.en.clone(),
            })
        })
        .collect();
    (stories, said)
}

fn ask(
    server: &str,
    keys: &[Key],
    head: &str,
    part: &[(usize, String)],
    stop: &AtomicBool,
) -> Result<Vec<Said>, Trouble> {
    let mut question = head.to_owned();
    for (nth, (story, text)) in part.iter().enumerate() {
        question.push_str(&format!("[{}] (chuyện {}) {text}\n", nth + 1, story + 1));
    }
    let words = |keys: &[&str]| -> serde_json::Map<String, Value> {
        (keys.iter())
            .map(|key| ((*key).to_owned(), json!({"type": "string"})))
            .collect()
    };
    let steps = ["kieu", "see", "vi", "en"];
    let strings = ["loai", "who", "land", "event", "thing", "when", "vi_sao"];
    let mut fields = words(&strings);
    fields.insert("n".into(), json!({"type": "integer"}));
    fields.insert("giu_ngay".into(), json!({"type": "boolean"}));
    fields.insert(
        "bac".into(),
        json!({"type": "array", "items": {"type": "object", "properties": words(&steps), "required": steps}}),
    );
    let required: Vec<&str> = (strings.iter().copied())
        .chain(["n", "giu_ngay", "bac"])
        .collect();
    let piece = json!({"type": "object", "properties": fields, "required": required});
    let mut mind = Mind::of(Weight::Deep);
    let read = |answer: &str| read(answer, part.len());
    answered(
        server,
        keys,
        &told(&question),
        &piece,
        &mut mind,
        stop,
        read,
    )
}

/// What an answer says of each of `count` sentences; none where it leaves out
/// more than a few.
fn read(answer: &str, count: usize) -> Option<Vec<Said>> {
    let mut found: Vec<Option<Said>> = vec![None; count];
    for entry in &listed(answer)? {
        let nth = (entry["n"].as_u64()).and_then(|n| (n as usize).checked_sub(1));
        let Some(held) = nth.and_then(|nth| found.get_mut(nth)) else {
            continue;
        };
        let need = entry["loai"].as_str().and_then(Need::named);
        let steps = entry["bac"].as_array().into_iter().flatten();
        *held = Some(Said {
            need: need.unwrap_or_default(),
            who: line(entry, "who", 120),
            land: line(entry, "land", 120),
            event: line(entry, "event", 200),
            thing: line(entry, "thing", 160),
            when: line(entry, "when", 80),
            day_held: entry["giu_ngay"].as_bool().unwrap_or(false),
            why: line(entry, "vi_sao", 160),
            steps: steps
                .filter_map(|step| {
                    let en = line(step, "en", 160);
                    Some(Step {
                        way: step["kieu"].as_str().and_then(Way::named)?,
                        see: line(step, "see", 240),
                        vi: line(step, "vi", 160),
                        en: if script::vietnamese(&en) {
                            String::new()
                        } else {
                            en
                        },
                    })
                })
                .filter(|step| !step.see.is_empty())
                .collect(),
            mended: if need.is_none() {
                vec!["AI không nói loại, tạm coi là sự kiện".to_owned()]
            } else {
                Vec::new()
            },
            ..Said::default()
        });
    }
    let missing = found.iter().filter(|one| one.is_none()).count();
    let left_out = || Said {
        mended: vec!["AI bỏ sót câu này, tạm coi là sự kiện".to_owned()],
        ..Said::default()
    };
    (missing * 10 <= count).then(|| {
        (found.into_iter())
            .map(|one| one.unwrap_or_else(left_out))
            .collect()
    })
}

/// Whether `text` has a number that tells how much, and not which day.
fn counts(text: &str) -> bool {
    let words = heard(text);
    let number = |word: &String| word.chars().all(|c| c.is_ascii_digit());
    let mut dated = false;
    for (nth, word) in words.iter().enumerate() {
        let after = words.get(nth + 1).map_or("", String::as_str);
        if number(word) {
            let before = nth.checked_sub(1).map_or("", |nth| words[nth].as_str());
            // `28 tháng 12 năm 2026`, `28/12/2026`.
            let day = matches!(before, "ngày" | "tháng" | "năm" | "kỷ" | "quý")
                || matches!(after, "tháng" | "giờ")
                || dated && nth > 0 && number(&words[nth - 1]);
            dated = day;
            if !day {
                return true;
            }
            continue;
        }
        dated = false;
        let of_many = matches!(after, "đô" | "đồng" | "usd" | "euro" | "người" | "tấn");
        if word == "phần" && after == "trăm" || word == "triệu" || word == "tỷ" && of_many {
            return true;
        }
    }
    false
}

/// Whether `words` speak of the one named `who`: by the name gone by last, or
/// by two of them, as `Díaz-Canel` is Miguel Díaz-Canel Bermúdez.
fn speaks_of(words: &[String], who: &str) -> bool {
    let name = heard(who);
    let there = name.iter().filter(|word| words.contains(word)).count();
    there > 1 || name.last().is_some_and(|last| words.contains(last))
}

/// The countries `text` names as names: `pháp luật` is not of France.
fn lands_of(text: &str) -> Vec<&'static str> {
    let names: Vec<&str> = (text.split_whitespace())
        .filter(|word| {
            let first = word.chars().find(|c| c.is_alphanumeric());
            first.is_some_and(char::is_uppercase)
        })
        .collect();
    nations(&names.join(" "))
}

/// Whether it is somebody's name all through, and not `người dân`.
fn is_name(who: &str) -> bool {
    let capital = |word: &str| word.chars().next().is_some_and(char::is_uppercase);
    !who.is_empty() && who.split_whitespace().all(capital)
}

/// Puts right what the words alone tell: a sentence is free only where it
/// speaks of nobody and counts nothing, nobody is needed of whom the narration
/// does not speak, and no step goes to someone else, to another country or to
/// a day that will not do.
fn held_to(said: &mut [Said], script: &str) {
    let words = heard(script);
    let lands: HashSet<&str> = lands_of(script).into_iter().collect();
    for one in said.iter_mut() {
        // One person: the first told is who does it.
        let who = one.who.split([',', ';']).next().unwrap_or_default();
        one.who = spoken_of(who, &words);
    }
    // Everyone anybody told of, to be found in a sentence told to be free.
    let mut people: Vec<String> = Vec::new();
    for one in said.iter() {
        if is_name(&one.who) && lands_of(&one.who).is_empty() && !people.contains(&one.who) {
            people.push(one.who.clone());
        }
    }
    for one in said {
        if one.need == Need::Free {
            let here = heard(&one.text);
            let named = || people.iter().find(|who| speaks_of(&here, who));
            let (need, why) = if let Some(who) = named() {
                if one.who.is_empty() {
                    one.who.clone_from(who);
                }
                (Need::Person, format!("câu có tên {who}"))
            } else if counts(&one.text) {
                (Need::Figures, "câu có con số".to_owned())
            } else {
                (Need::Free, String::new())
            };
            if need != Need::Free {
                one.need = need;
                one.mended.push(format!("đổi từ Tự do: {why}"));
            }
        }
        // Nobody to be seen in it after all: what it tells of is.
        if one.need == Need::Person && one.who.is_empty() {
            one.need = Need::Event;
            one.mended
                .push("không rõ phải thấy ai, tạm coi là sự kiện".to_owned());
        }
        let (need, held) = (one.need, one.day_held);
        let who = one.who.clone();
        let mut left_out: Vec<String> = Vec::new();
        one.steps.retain(|step| {
            let seen = lands_of(&step.see);
            let why = if !step.way.is_for(need, held) {
                "không được dùng cho loại câu này"
            } else if step.way != Way::Page && no_scene(&step.see) {
                "không phải cảnh quay"
            } else if need == Need::Person
                && step.way != Way::Page
                && !speaks_of(&heard(&step.see), &who)
            {
                "không có đúng người"
            } else if seen.iter().any(|land| !lands.contains(land)) {
                "nước bài không nhắc tới"
            } else {
                return true;
            };
            left_out.push(format!("bỏ bậc \"{}\": {why}", step.see));
            false
        });
        one.mended.extend(left_out);
        let step = |way: Way, see: String, words: &str| Step {
            way,
            see,
            vi: words.to_owned(),
            en: if script::vietnamese(words) {
                String::new()
            } else {
                words.to_owned()
            },
        };
        if need == Need::Person && !one.steps.iter().any(|step| step.way != Way::Page) {
            let way = if held { Way::Exact } else { Way::Day };
            one.steps.push(step(way, one.who.clone(), &one.who));
        }
        // Where nobody filmed it, a paper still tells of it.
        if need != Need::Free && !one.steps.iter().any(|step| step.way == Way::Page) {
            let of = [&one.event, &one.thing, &one.who];
            let of = of.into_iter().find(|of| !of.is_empty());
            let of = of.map_or_else(
                || {
                    one.text
                        .split_whitespace()
                        .take(12)
                        .collect::<Vec<_>>()
                        .join(" ")
                },
                Clone::clone,
            );
            one.steps
                .push(step(Way::Page, format!("trang báo về: {of}"), &of));
        }
        one.steps.sort_by_key(|step| step.way);
        one.steps.dedup_by_key(|step| step.way);
        one.steps.truncate(STEPS);
    }
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

impl Table {
    /// How many sentences cannot do without something, how many are free, and
    /// of how many something was put right here.
    pub fn counted(&self) -> (usize, usize, usize) {
        let free = self
            .said
            .iter()
            .filter(|one| one.need == Need::Free)
            .count();
        let mended = self.said.iter().filter(|one| !one.mended.is_empty());
        (self.said.len() - free, free, mended.count())
    }

    /// The table as a page any browser opens, with nothing fetched for it.
    pub fn page(&self) -> String {
        let (core, free, mended) = self.counted();
        let mut page = String::from(
            "<!DOCTYPE html>\n<html lang=\"vi\"><head><meta charset=\"utf-8\"><title>Bảng hình cần tìm</title><style>\
            body{font:15px/1.5 system-ui,sans-serif;margin:24px auto;max-width:1200px;padding:0 16px;color:#222;background:#fff}\
            table{border-collapse:collapse;table-layout:fixed;width:100%;margin-bottom:28px}td,th{border:1px solid #ccc;padding:8px;vertical-align:top;text-align:left}\
            th{background:#f2f2f2}.tu_do{background:#f3f8f3}ol{margin:0;padding-left:20px}small{color:#666}.sua{color:#a33}\
            h2{font-size:18px;margin-bottom:4px}\
            th:nth-child(1){width:52px}th:nth-child(3){width:140px}th:nth-child(4){width:190px}th:nth-child(5){width:38%}</style></head><body>\n<h1>Bảng hình cần tìm</h1>\n",
        );
        page.push_str(&format!(
            "<p>{} câu, {} chuyện. {core} câu phải đúng hình, {free} câu tự do. Máy sửa lại {mended} câu (chữ đỏ).</p>\n\
            <p>Xem giúp: câu nào xếp sai loại, câu nào sai người, bậc nào không chấp nhận được. Ghi lại số câu là đủ.</p>\n",
            self.said.len(),
            self.stories.len(),
        ));
        let mut before = None;
        for (nth, one) in self.said.iter().enumerate() {
            if before != Some(one.story) {
                if before.is_some() {
                    page.push_str("</table>\n");
                }
                before = Some(one.story);
                let story = self.stories.get(one.story).cloned().unwrap_or_default();
                page.push_str(&format!(
                    "<h2>Chuyện {}: {}</h2><p><small>Tìm video: {} / {}</small></p>\n<table><tr><th>Câu</th><th>Lời đọc</th><th>Loại</th><th>Bắt buộc</th><th>Các bậc hình</th></tr>\n",
                    one.story + 1,
                    escaped(&story.name),
                    escaped(&story.vi),
                    escaped(&story.en)
                ));
            }
            let must: Vec<String> = [
                ("Người", &one.who),
                ("Nước", &one.land),
                ("Việc", &one.event),
                ("Vật, nơi", &one.thing),
                ("Khi nào", &one.when),
            ]
            .iter()
            .filter(|(_, what)| !what.is_empty())
            .map(|(name, what)| format!("{name}: {}", escaped(what)))
            .chain(
                one.day_held
                    .then(|| "<b>Không được lấy ngày khác</b>".to_owned()),
            )
            .collect();
            let steps: String = (one.steps.iter())
                .map(|step| {
                    format!(
                        "<li><b>{}</b>: {}<br><small>{} / {}</small></li>",
                        step.way.told(),
                        escaped(&step.see),
                        escaped(&step.vi),
                        escaped(&step.en)
                    )
                })
                .collect();
            let mended: String = (one.mended.iter())
                .map(|what| format!("<br><small class=\"sua\">{}</small>", escaped(what)))
                .collect();
            page.push_str(&format!(
                "<tr{}><td>{}<br><small>{:.0} giây</small></td><td>{}</td><td><b>{}</b><br><small>{}</small>{mended}</td><td>{}</td><td><ol>{steps}</ol></td></tr>\n",
                if one.need == Need::Free { " class=\"tu_do\"" } else { "" },
                nth + 1,
                one.seconds,
                escaped(&one.text),
                one.need.told(),
                escaped(&one.why),
                must.join("<br>")
            ));
        }
        if before.is_some() {
            page.push_str("</table>\n");
        }
        page.push_str("</body></html>\n");
        page
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: &str = "Tổng thống John Mercer tuyên bố đánh thuế hàng từ Nhật Bản. Ông nói đây là bước đi cần thiết cho nước Mỹ. \
        Mỹ ném bom một căn cứ ở Iran vào ngày 28 tháng 12 năm 2026. Chuyện này khiến nhiều người lo lắng và chưa ai biết sẽ đi tới đâu.";

    fn step(way: Way, see: &str) -> Step {
        Step {
            way,
            see: see.into(),
            vi: see.into(),
            en: String::new(),
        }
    }

    fn one(need: Need, text: &str, who: &str, steps: Vec<Step>) -> Said {
        Said {
            need,
            text: text.into(),
            who: who.into(),
            steps,
            ..Said::default()
        }
    }

    fn ways(one: &Said) -> Vec<Way> {
        one.steps.iter().map(|step| step.way).collect()
    }

    #[test]
    fn a_number_is_no_day() {
        for text in [
            "giá tăng 18 phần trăm",
            "hai mươi phần trăm dân số",
            "3 triệu thùng dầu",
            "mất 5 tỷ đô la",
            "46 người chết trong ngày 28 tháng 12",
        ] {
            assert!(counts(text), "{text}");
        }
        for text in [
            "ngày 28 tháng 12 năm 2026",
            "ngày 28/12/2026, mọi thứ đổi khác",
            "năm 1962 ai cũng lo",
            "tỷ lệ này còn cao",
            "chưa ai biết sẽ ra sao",
        ] {
            assert!(!counts(text), "{text}");
        }
    }

    #[test]
    fn a_name_is_known_by_a_part_of_it_and_a_country_by_its_capital() {
        let who = "Miguel Díaz-Canel Bermúdez";
        let of = |text: &str| speaks_of(&heard(text), who);
        assert!(of("ông Díaz-Canel phát biểu") && of("Bermúdez lên tiếng"));
        assert!(!of("Miguel Torres phát biểu"));
        assert!(is_name(who) && is_name("Mercer") && !is_name("Người dân") && !is_name(""));
        assert!(lands_of("đồng ý với pháp luật và đạo đức").is_empty());
        assert_eq!(lands_of("cờ Pháp và Trung Quốc"), ["trung quốc", "pháp"]);
    }

    #[test]
    fn what_speaks_of_somebody_or_counts_is_not_free() {
        let mut said = vec![
            one(
                Need::Person,
                "Tổng thống John Mercer tuyên bố đánh thuế.",
                "John Mercer",
                vec![step(Way::Exact, "John Mercer công bố thuế")],
            ),
            one(
                Need::Free,
                "Ông Mercer vẫn im lặng về việc này.",
                "",
                vec![step(Way::Air, "phố Mỹ")],
            ),
            one(Need::Free, "Giá tăng 18 phần trăm.", "", vec![]),
            one(
                Need::Free,
                "Chưa ai biết sẽ đi tới đâu.",
                "",
                vec![step(Way::Air, "phố Mỹ")],
            ),
        ];
        held_to(&mut said, SCRIPT);
        let needs: Vec<Need> = said.iter().map(|one| one.need).collect();
        assert_eq!(
            needs,
            [Need::Person, Need::Person, Need::Figures, Need::Free]
        );
        assert_eq!(said[1].who, "John Mercer");
        assert_eq!(
            ways(&said[1]),
            [Way::Day, Way::Page],
            "the street will not do"
        );
        assert!(!said[1].mended.is_empty() && said[3].mended.is_empty());
        assert_eq!(ways(&said[3]), [Way::Air], "no paper for what is free");
    }

    #[test]
    fn a_step_never_goes_to_someone_else_or_to_another_country() {
        let speaks = vec![
            step(Way::Spot, "John Mercer nói ở nơi khác"),
            step(Way::Day, "John Mercer họp báo hôm khác"),
            step(Way::Exact, "Bộ trưởng Tài chính nói về thuế"),
        ];
        let bombs = vec![
            step(Way::Exact, "khói bốc lên ở căn cứ Iran"),
            step(Way::Day, "một trận ném bom khác ở Iran"),
            step(Way::After, "ném bom ở Việt Nam năm xưa"),
            step(Way::Doer, "máy bay ném bom Mỹ cất cánh"),
        ];
        let mut said = vec![
            one(
                Need::Person,
                "John Mercer nói.",
                "John Mercer, Ken Ito",
                speaks.clone(),
            ),
            one(Need::Event, "Mỹ ném bom Iran.", "", bombs),
            Said {
                day_held: true,
                ..one(
                    Need::Person,
                    "John Mercer lần đầu nói.",
                    "John Mercer",
                    speaks,
                )
            },
            one(Need::Person, "Ai đó nói.", "Peter Nowhere", vec![]),
        ];
        held_to(&mut said, SCRIPT);
        assert_eq!(said[0].who, "John Mercer");
        assert_eq!(ways(&said[0]), [Way::Day, Way::Spot, Way::Page]);
        assert_eq!(ways(&said[1]), [Way::Exact, Way::Page, Way::Doer]);
        assert_eq!(said[1].mended.len(), 2, "{:?}", said[1].mended);
        assert_eq!(
            ways(&said[2]),
            [Way::Exact, Way::Page],
            "that day and no other"
        );
        assert_eq!(said[3].need, Need::Event, "nobody speaks of him");
    }

    #[test]
    fn an_answer_is_read_and_what_it_leaves_out_is_not_free() {
        let entry = |n: usize| json!({"n": n, "loai": "tu_do", "giu_ngay": false, "bac": [{"kieu": "khong_khi", "see": "phố Mỹ", "vi": "phố Mỹ", "en": "phố"}, {"kieu": "gì đó", "see": "x"}]});
        let all: Vec<Value> = (1..10).map(entry).collect();
        let found = read(&json!({"passages": all}).to_string(), 10).expect("one is missing");
        assert_eq!((found[0].need, found[0].steps.len()), (Need::Free, 1));
        assert!(found[0].steps[0].en.is_empty(), "not English");
        assert_eq!(found[9].need, Need::Event);
        assert!(!found[9].mended.is_empty());
        assert!(read(&json!({"passages": [entry(1)]}).to_string(), 10).is_none());
    }

    #[test]
    fn the_page_shows_every_sentence_and_runs_nothing_of_it() {
        let table = Table {
            stories: vec![Story {
                name: "Đánh thuế".into(),
                ..Story::default()
            }],
            said: vec![
                one(
                    Need::Person,
                    "<script>x</script> nói.",
                    "John",
                    vec![step(Way::Day, "a < b")],
                ),
                one(Need::Free, "Chưa rõ.", "", vec![]),
            ],
        };
        let page = table.page();
        assert!(page.contains("&lt;script&gt;x") && !page.contains("<script"));
        assert!(page.contains("Chưa rõ.") && page.contains("a &lt; b"));
        assert_eq!(table.counted(), (1, 1, 0));
        assert_eq!(
            page.matches("<table>").count(),
            page.matches("</table>").count()
        );
    }
}
