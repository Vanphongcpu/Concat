// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! A narration cut where its picture is to change, and not where a sentence
//! ends.
//!
//! The text goes out in small numbered pieces ([`script::pieces`]); whoever
//! reads it says which of them are of one thing to be seen, by their numbers
//! alone, so no word of the user's is lost or changed. What comes back is
//! checked here, asked for once more with what was wrong with it, and mended
//! by hand where it is still wrong. Then each of those blocks is told in
//! three steps how near its picture is to be ([`script::Block`]).

use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use super::{
    ABOUT, Key, Mind, PARTS, SCENES, SCENES_PAID, Split, Trouble, WHOLE, Weight, answered, line,
    listed, no_scene, signs, spoken_of, told,
};
use crate::script::{self, Air, Block, Claim, Kind, Level, Passage, Sort};

/// The two questions, but for what they are asked about.
const CUT: &str = include_str!("chia-khoi.txt");
const SHOW: &str = include_str!("ta-hinh.txt");
/// How many words are said in a second: what the pieces are told to be long.
pub(super) const PACE: f64 = 4.1;
/// More pieces than this are too many for one answer.
const PIECES: usize = 900;
/// A block longer than so many words, some thirty-five seconds, is parted at
/// the end of a sentence, the picture going on.
const LONG: usize = 145;

/// What some of the blocks are looked for by.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Event {
    pub(super) id: u64,
    pub(super) name: String,
    source: String,
    pub(super) vi: String,
    pub(super) en: String,
    wide: String,
    stock: String,
}

/// Some pieces after one another that are of one thing to be seen, by their
/// numbers from one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Cut {
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) event: u64,
    subject: String,
    /// None for a word that is no kind, as with the next.
    kind: Option<Kind>,
    claim: Option<Claim>,
    keep: bool,
}

/// `script` cut and told. An error where nobody answered as they should: it is
/// cut as it was before then.
pub(super) fn split(
    server: &str,
    keys: &[Key],
    script: &str,
    stop: &AtomicBool,
) -> Result<Split, Trouble> {
    let pieces: Vec<(usize, String)> = script::pieces(script);
    let (events, cuts) = stories(server, keys, &pieces, stop)?;
    let cuts = parted(cuts, &pieces);
    let heard = crate::footage::heard(script);
    let shows = shown(server, keys, script, (&pieces, &events, &cuts), stop)?;
    let passages: Vec<Passage> = (cuts.iter().zip(shows))
        .map(|(cut, show)| passage(cut, &show, &pieces, &events, &heard))
        .collect();
    for (nth, passage) in passages.iter().enumerate() {
        let Some(block) = &passage.block else {
            continue;
        };
        log::info!(
            "gemini: block {} ({}, {}{}) of {:?}, {:?}: A {:?}; B {:?}; C {:?}; for {:?}",
            nth + 1,
            block.kind.name(),
            block.claim.name(),
            if block.keep { ", goes on" } else { "" },
            block.event,
            block.subject,
            passage.see,
            block.near,
            block.air,
            passage.text.chars().take(80).collect::<String>()
        );
    }
    Ok(Split {
        read: passages.len(),
        passages,
        short: None,
    })
}

/// What a narration is of, and which of its `pieces` are of which: the blocks
/// cover every one of them, in order.
pub(super) fn stories(
    server: &str,
    keys: &[Key],
    pieces: &[(usize, String)],
    stop: &AtomicBool,
) -> Result<(Vec<Event>, Vec<Cut>), Trouble> {
    if pieces.is_empty() || pieces.len() > PIECES {
        log::info!(
            "gemini: {} pieces are not cut by what is seen",
            pieces.len()
        );
        return Err(Trouble::Wrong);
    }
    cut(server, keys, pieces, stop)
}

fn numbered(pieces: &[(usize, String)]) -> String {
    let mut text = String::new();
    let mut before = 0;
    for (nth, (line, piece)) in pieces.iter().enumerate() {
        if *line != before {
            text.push('\n');
            before = *line;
        }
        let seconds = script::count(piece) as f64 / PACE;
        text.push_str(&format!("[{}] ({seconds:.0}s) {piece}\n", nth + 1));
    }
    text
}

/// What it is of and where it is cut, asked for once more with what was wrong.
fn cut(
    server: &str,
    keys: &[Key],
    pieces: &[(usize, String)],
    stop: &AtomicBool,
) -> Result<(Vec<Event>, Vec<Cut>), Trouble> {
    let text = |key: &[&str]| {
        let fields: serde_json::Map<String, Value> = (key.iter())
            .map(|key| ((*key).to_owned(), json!({"type": "string"})))
            .collect();
        fields
    };
    let mut event = text(&["name", "source", "vi", "en", "wide", "stock"]);
    event.insert("id".into(), json!({"type": "integer"}));
    let mut block = text(&["subject", "kind", "claim", "why"]);
    for key in ["from", "to", "event"] {
        block.insert(key.into(), json!({"type": "integer"}));
    }
    block.insert("keep".into(), json!({"type": "boolean"}));
    let piece = json!({
        "type": "object",
        "properties": {
            "events": {"type": "array", "items": {
                "type": "object", "properties": event,
                "required": ["id", "name", "source", "vi", "en", "wide", "stock"],
            }},
            "blocks": {"type": "array", "items": {
                "type": "object", "properties": block,
                "required": ["from", "to", "event", "subject", "kind", "keep", "claim", "why"],
            }},
        },
        "required": ["events", "blocks"],
    });
    let whole: String = numbered(pieces).chars().take(WHOLE * 2).collect();
    let mut mind = Mind::of(Weight::Deep);
    let asked = format!("{CUT}{whole}");
    let first = answered(server, keys, &told(&asked), &piece, &mut mind, stop, read)?;
    let faults = faults(&first, pieces.len());
    if faults.is_empty() {
        return Ok(first);
    }
    log::info!("gemini: it was cut wrong: {}", faults.join("; "));
    let again = format!(
        "{asked}\n\nLần trước bạn đã trả lời bài này mà còn các lỗi sau. Làm lại đầy đủ từ đầu, sửa đúng các lỗi đó:\n- {}\n",
        faults.join("\n- ")
    );
    let second = match answered(server, keys, &told(&again), &piece, &mut mind, stop, read) {
        Err(Trouble::Cancelled) => return Err(Trouble::Cancelled),
        second => second.ok(),
    };
    let left = |(_, cuts): &(Vec<Event>, Vec<Cut>)| -> usize {
        let mut held = vec![false; pieces.len()];
        for cut in cuts {
            for nth in cut.from.max(1)..=cut.to.min(pieces.len()) {
                held[nth - 1] = true;
            }
        }
        held.iter().filter(|held| !**held).count()
    };
    // Whichever leaves out less.
    let best = match second {
        Some(second) if left(&second) <= left(&first) => second,
        _ => first,
    };
    let missing = left(&best);
    if missing * 4 > pieces.len() {
        log::warn!(
            "gemini: {missing} of {} pieces are in no block",
            pieces.len()
        );
        return Err(Trouble::Wrong);
    }
    let (events, cuts) = best;
    let cuts = mended(&events, cuts, pieces.len());
    log::info!("gemini: mended here: {} blocks", cuts.len());
    Ok((events, cuts))
}

/// An answer's events and blocks, under the name every list goes by or bare.
fn read(answer: &str) -> Option<(Vec<Event>, Vec<Cut>)> {
    let bare = || {
        (answer.match_indices('{')).find_map(|(at, _)| {
            let mut values = serde_json::Deserializer::from_str(&answer[at..]).into_iter::<Value>();
            values.next()?.ok().filter(|one| one["blocks"].is_array())
        })
    };
    let whole = if answer.contains("\"passages\"") {
        let list = listed(answer)?;
        list.into_iter().find(|one| one["blocks"].is_array())?
    } else {
        bare()?
    };
    // A comma would be two searches.
    let words = |entry: &Value, key: &str, most: usize| {
        let words = line(entry, key, most).replace(',', " ");
        words.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let events: Vec<Event> = (whole["events"].as_array()?.iter())
        .filter_map(|entry| {
            let vi = words(entry, "vi", 200);
            let en = words(entry, "en", 160);
            Some(Event {
                id: entry["id"].as_u64()?,
                name: line(entry, "name", 200),
                source: line(entry, "source", 40),
                en: if script::vietnamese(&en) {
                    String::new()
                } else {
                    en
                },
                wide: words(entry, "wide", 160),
                stock: words(entry, "stock", 60).to_lowercase(),
                vi,
            })
        })
        .filter(|event| !event.vi.is_empty() || !event.en.is_empty())
        .collect();
    let number = |value: &Value| value.as_u64().map(|n| n as usize);
    let cuts: Vec<Cut> = (whole["blocks"].as_array()?.iter())
        .filter_map(|entry| {
            Some(Cut {
                from: number(&entry["from"])?,
                to: number(&entry["to"])?,
                event: entry["event"].as_u64().unwrap_or(0),
                subject: line(entry, "subject", 120),
                kind: entry["kind"].as_str().and_then(Kind::named),
                claim: entry["claim"].as_str().and_then(Claim::named),
                keep: entry["keep"].as_bool().unwrap_or(false),
            })
        })
        .collect();
    (!events.is_empty() && !cuts.is_empty()).then_some((events, cuts))
}

/// What is wrong with an answer, in words whoever gave it is told: the first
/// dozen.
fn faults((events, cuts): &(Vec<Event>, Vec<Cut>), count: usize) -> Vec<String> {
    let mut found = Vec::new();
    let mut next = 1;
    for (nth, cut) in cuts.iter().enumerate() {
        let n = nth + 1;
        if cut.from != next || cut.to < cut.from || cut.to > count {
            found.push(format!(
                "khối {n}: mẩu {}-{}, phải bắt đầu từ mẩu {next}, và không quá mẩu {count}",
                cut.from, cut.to
            ));
        }
        next = cut.to.saturating_add(1);
        if !events.iter().any(|event| event.id == cut.event) {
            found.push(format!("khối {n}: không có nhóm nguồn {}", cut.event));
        }
        if cut.kind.is_none() {
            found.push(format!(
                "khối {n}: \"kind\" không phải một trong các loại đã cho"
            ));
        }
        if cut.claim.is_none() {
            found.push(format!(
                "khối {n}: \"claim\" không phải một trong bốn kiểu đã cho"
            ));
        }
    }
    if next != count + 1 {
        found.push(format!(
            "mới tới mẩu {} trên {count}",
            next.saturating_sub(1)
        ));
    }
    found.truncate(12);
    found
}

/// `cuts` over every one of `count` pieces, once: each is with the first that
/// has it, and one nobody has goes with what is before it.
fn mended(events: &[Event], cuts: Vec<Cut>, count: usize) -> Vec<Cut> {
    let mut held: Vec<Option<usize>> = vec![None; count];
    for (nth, cut) in cuts.iter().enumerate() {
        for at in cut.from.max(1)..=cut.to.min(count) {
            held[at - 1].get_or_insert(nth);
        }
    }
    let mut before = held.iter().flatten().next().copied();
    for one in &mut held {
        match one {
            Some(_) => before = *one,
            None => *one = before,
        }
    }
    let mut found: Vec<(usize, Cut)> = Vec::new();
    for (at, nth) in held.iter().enumerate() {
        let Some(nth) = *nth else { continue };
        match found.last_mut() {
            Some((of, cut)) if *of == nth => cut.to = at + 1,
            _ => {
                let mut cut = Cut {
                    from: at + 1,
                    to: at + 1,
                    ..cuts[nth].clone()
                };
                if !events.iter().any(|event| event.id == cut.event) {
                    let last = found.last().map(|(_, before)| before.event);
                    cut.event = last.unwrap_or(events[0].id);
                }
                found.push((nth, cut));
            }
        }
    }
    found.into_iter().map(|(_, cut)| cut).collect()
}

/// `cuts`, those too long for a picture or two parted where a sentence ends;
/// and only what is of the same as before it goes on from it.
fn parted(cuts: Vec<Cut>, pieces: &[(usize, String)]) -> Vec<Cut> {
    let words = |from: usize, to: usize| -> usize {
        let held = &pieces[from - 1..to];
        held.iter().map(|(_, text)| script::count(text)).sum()
    };
    let mut found: Vec<Cut> = Vec::new();
    for mut cut in cuts {
        cut.keep &= (found.last())
            .is_some_and(|last| last.event == cut.event && last.subject == cut.subject);
        loop {
            let all = words(cut.from, cut.to);
            if all <= LONG {
                break;
            }
            let ends = |at: usize| {
                let text = pieces[at - 1].1.trim_end_matches(['"', '”', '’']);
                text.ends_with(['.', '!', '?', '…'])
            };
            // The first part is as long as each is to be.
            let each = all / all.div_ceil(LONG);
            let near = |is: &dyn Fn(usize) -> bool| {
                (cut.from..cut.to)
                    .filter(|at| is(*at))
                    .min_by_key(|at| words(cut.from, *at).abs_diff(each))
            };
            let far = |at: usize| {
                let words = words(cut.from, at);
                words <= LONG && words * 3 >= each
            };
            let Some(at) = near(&|at| ends(at) && far(at)).or_else(|| near(&|_| true)) else {
                break;
            };
            found.push(Cut {
                to: at,
                ..cut.clone()
            });
            cut.from = at + 1;
            cut.keep = true;
        }
        found.push(cut);
    }
    found
}

/// What a block's picture may be.
#[derive(Clone, Debug, Default)]
struct Show {
    see: String,
    near: String,
    air: String,
    when: String,
    who: String,
    land: Option<String>,
    never: String,
    signs: String,
}

/// What each of `cuts` is to be shown by, some at a time.
fn shown(
    server: &str,
    keys: &[Key],
    script: &str,
    (pieces, events, cuts): (&[(usize, String)], &[Event], &[Cut]),
    stop: &AtomicBool,
) -> Result<Vec<Show>, Trouble> {
    let paid = keys.iter().any(|key| key.is_paid() || key.is_relayed());
    let (most, lanes) = if paid {
        (SCENES_PAID, PARTS)
    } else {
        (SCENES, 1)
    };
    let about: String = script.chars().take(ABOUT).collect();
    let mut head = format!("{SHOW}BỐI CẢNH CẢ BÀI:\n{about}\n\nSỰ KIỆN:\n");
    for event in events {
        head.push_str(&format!("{}. {} ({})\n", event.id, event.name, event.vi));
    }
    head.push_str("\nCÁC KHỐI:\n");
    in_parts(cuts, most, lanes, |part| {
        show_part(server, keys, &head, pieces, part, stop)
    })
}

/// What `ask` answers of `items`, some `most` at a time and `lanes` of those at
/// once, in their order; halves of a part that was too much. The first that
/// stays without an answer ends it.
pub(super) fn in_parts<C: Sync, T: Send>(
    items: &[C],
    most: usize,
    lanes: usize,
    ask: impl Fn(&[C]) -> Result<Vec<T>, Trouble> + Sync,
) -> Result<Vec<T>, Trouble> {
    if items.is_empty() {
        return Ok(Vec::new());
    }
    let parts: Vec<&[C]> = items
        .chunks(items.len().div_ceil(items.len().div_ceil(most)))
        .collect();
    let next = AtomicUsize::new(0);
    let answers = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..lanes.min(parts.len()) {
            scope.spawn(crate::clock::carried(|| {
                loop {
                    let nth = next.fetch_add(1, Ordering::Relaxed);
                    let Some(part) = parts.get(nth) else {
                        return;
                    };
                    let mut found = ask(part);
                    // Too much at once for whoever was asked.
                    if matches!(found, Err(Trouble::Busy | Trouble::Wrong)) && part.len() > 6 {
                        let (one, other) = part.split_at(part.len().div_ceil(2));
                        found = ask(one).and_then(|mut found| {
                            found.extend(ask(other)?);
                            Ok(found)
                        });
                    }
                    let mut held = answers
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    let ended = found.is_err();
                    held.push((nth, found));
                    if ended {
                        // Nor is the rest to be asked about.
                        next.store(parts.len(), Ordering::Relaxed);
                        return;
                    }
                }
            }));
        }
    });
    let mut answers = answers
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    answers.sort_by_key(|(nth, _)| *nth);
    let mut all = Vec::new();
    for (_, found) in answers {
        all.extend(found?);
    }
    Ok(all)
}

fn show_part(
    server: &str,
    keys: &[Key],
    head: &str,
    pieces: &[(usize, String)],
    part: &[Cut],
    stop: &AtomicBool,
) -> Result<Vec<Show>, Trouble> {
    let mut question = head.to_owned();
    for (nth, cut) in part.iter().enumerate() {
        question.push_str(&format!(
            "[{}] (kind {}, claim {}, nhóm {}, hình: {}) {}\n",
            nth + 1,
            cut.kind.unwrap_or_default().name(),
            cut.claim.unwrap_or_default().name(),
            cut.event,
            cut.subject,
            said(cut, pieces)
        ));
    }
    let keys_of = ["A", "B", "C", "who", "land", "when", "never", "key"];
    let mut fields: serde_json::Map<String, Value> = (keys_of.iter())
        .map(|key| ((*key).to_owned(), json!({"type": "string"})))
        .collect();
    fields.insert("n".into(), json!({"type": "integer"}));
    let piece = json!({
        "type": "object",
        "properties": fields,
        "required": ["n", "A", "B", "C", "who", "land", "when", "never", "key"],
    });
    let read = |answer: &str| {
        let mut found: Vec<Option<Show>> = vec![None; part.len()];
        for entry in &listed(answer)? {
            let nth = entry["n"]
                .as_u64()
                .and_then(|n| (n as usize).checked_sub(1));
            let Some(held) = nth.and_then(|nth| found.get_mut(nth)) else {
                continue;
            };
            // What nobody films is no way to show it; another may stand beside.
            let real = |key: &str| {
                let all = line(entry, key, 500);
                let kept: Vec<&str> = (all.split(';').map(str::trim))
                    .filter(|one| !one.is_empty() && !no_scene(one))
                    .collect();
                kept.join("; ")
            };
            *held = Some(Show {
                see: real("A"),
                near: real("B"),
                air: real("C"),
                when: line(entry, "when", 80),
                who: script::telling(&line(entry, "who", 200)),
                land: entry["land"].as_str().map(|_| line(entry, "land", 120)),
                never: (line(entry, "never", 300).split([',', ';']).map(str::trim))
                    .filter(|one| !one.is_empty())
                    .take(3)
                    .collect::<Vec<_>>()
                    .join(", "),
                signs: signs(entry),
            });
        }
        let missing = found.iter().filter(|one| one.is_none()).count();
        // One or two left out are shown by what they are of.
        (missing * 10 <= part.len())
            .then(|| found.into_iter().map(Option::unwrap_or_default).collect())
    };
    let mut mind = Mind::of(Weight::Deep);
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

fn said(cut: &Cut, pieces: &[(usize, String)]) -> String {
    let held = &pieces[cut.from - 1..cut.to];
    let held: Vec<&str> = held.iter().map(|(_, text)| text.as_str()).collect();
    held.join(" ")
}

/// A block as the passage it is.
fn passage(
    cut: &Cut,
    show: &Show,
    pieces: &[(usize, String)],
    events: &[Event],
    heard: &[String],
) -> Passage {
    let kind = cut.kind.unwrap_or_default();
    let claim = cut.claim.unwrap_or_default();
    let event = (events.iter().find(|event| event.id == cut.event)).unwrap_or(&events[0]);
    let who = spoken_of(&show.who, heard);
    // Many speak at one meeting: each is looked for by name as well.
    let name = who.split(',').next().unwrap_or_default().trim();
    let of = |words: &str| {
        let there = words.to_lowercase().contains(&name.to_lowercase());
        let own = matches!(kind, Kind::Speech | Kind::Quote) && !name.is_empty() && !there;
        let words = if own {
            format!("{name} {words}")
        } else {
            words.to_owned()
        };
        words.trim().to_owned()
    };
    let (vi, en) = (of(&event.vi), of(&event.en));
    let mut passage = script::passage(&said(cut, pieces), &vi, &en);
    passage.see = if show.see.is_empty() {
        cut.subject.clone()
    } else {
        show.see.clone()
    };
    // Of any of its kind, as the free libraries have it, only where that is
    // all that is asked for.
    passage.common = event.source == "kho" && who.is_empty() && claim == Claim::True;
    passage.sort = if passage.common {
        Sort::Thing
    } else if kind == Kind::Place {
        Sort::Place
    } else {
        Sort::Event
    };
    passage.signs = show.signs.clone();
    if !event.stock.is_empty() && !passage.signs.contains(&event.stock) {
        if !passage.signs.is_empty() {
            passage.signs.push_str(", ");
        }
        passage.signs.push_str(&event.stock);
    }
    passage.who = who;
    passage.nation = show.land.clone().unwrap_or_default();
    passage.never = show.never.clone();
    passage.level = Level::at_least(None, passage.sort, &passage.who, &passage.nation);
    passage.block = Some(Block {
        kind,
        claim,
        subject: cut.subject.clone(),
        near: show.near.clone(),
        // Whatever was answered: some are not to be shown by it.
        air: if kind.air() == Air::Never {
            String::new()
        } else {
            show.air.clone()
        },
        when: show.when.clone(),
        event: event.name.clone(),
        wide: event.wide.clone(),
        keep: cut.keep,
        late: false,
    });
    passage
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut(from: usize, to: usize, event: u64, subject: &str) -> Cut {
        Cut {
            from,
            to,
            event,
            subject: subject.into(),
            kind: Some(Kind::Event),
            claim: Some(Claim::True),
            keep: false,
        }
    }

    fn event(id: u64) -> Event {
        Event {
            id,
            name: format!("việc {id}"),
            vi: "Mỹ không kích Cuba Havana".into(),
            en: "US airstrike Havana".into(),
            ..Event::default()
        }
    }

    #[test]
    fn an_answer_is_read_bare_or_under_its_name() {
        let held = json!({
            "events": [{"id": 1, "name": "a", "source": "kho", "vi": "tàu sân bay, Mỹ ra khơi", "en": "us carrier", "wide": "", "stock": "Ship"}],
            "blocks": [{"from": 1, "to": 2, "event": 1, "subject": "tàu", "kind": "vat_cu_the", "keep": true, "claim": "la", "why": ""}],
        });
        for answer in [held.to_string(), json!({"passages": [held]}).to_string()] {
            let (events, cuts) = read(&format!("Đây ạ:\n```json\n{answer}\n```")).expect("reads");
            assert_eq!(
                events[0].vi, "tàu sân bay Mỹ ra khơi",
                "a comma is two searches"
            );
            assert_eq!((cuts[0].kind, cuts[0].claim), (Some(Kind::Object), None));
        }
        assert!(read("{\"passages\":[]}").is_none());
    }

    #[test]
    fn what_is_wrong_is_told_and_mended() {
        let events = vec![event(1), event(2)];
        let good = vec![cut(1, 3, 1, "a"), cut(4, 6, 2, "b")];
        assert!(faults(&(events.clone(), good.clone()), 6).is_empty());
        // A hole, an overlap, an event nobody told of, and the end left out.
        let bad = vec![cut(2, 3, 1, "a"), cut(3, 5, 9, "b"), cut(7, 8, 2, "c")];
        let told = faults(&(events.clone(), bad.clone()), 9);
        assert!(told.len() >= 4, "{told:?}");
        let done = mended(&events, bad, 9);
        assert!(faults(&(events, done.clone()), 9).is_empty(), "{done:?}");
        assert_eq!(done.len(), 3);
        assert_eq!((done[1].from, done[1].to, done[1].event), (4, 6, 1));
    }

    #[test]
    fn a_long_block_is_parted_at_a_sentence_and_goes_on() {
        let ten = "một hai ba bốn năm sáu bảy tám chín mười";
        let pieces: Vec<(usize, String)> = (0..30)
            .map(|nth| {
                let mark = if nth % 5 == 4 { "." } else { "," };
                (0, format!("{ten}{mark}"))
            })
            .collect();
        let mut second = cut(29, 30, 2, "b");
        // Not of what is before it: it goes on from nothing.
        second.keep = true;
        let done = parted(vec![cut(1, 28, 1, "a"), second], &pieces);
        assert!(done.len() >= 3);
        assert!(done.iter().skip(1).take(done.len() - 2).all(|one| one.keep));
        assert!(!done[0].keep && !done[done.len() - 1].keep);
        assert_eq!(done[0].to % 5, 0, "{done:?}");
        let mut next = 1;
        for one in &done {
            assert_eq!(one.from, next);
            next = one.to + 1;
        }
        assert_eq!(next, 31);
    }

    #[test]
    fn a_speaker_is_looked_for_by_name_and_is_never_only_the_air() {
        let text = "Đại sứ Mike Waltz nói Mỹ có quyền tự vệ.";
        let pieces = script::pieces(text);
        let heard = crate::footage::heard(text);
        let mut one = cut(1, pieces.len(), 1, "Mike Waltz");
        one.kind = Some(Kind::Speech);
        one.claim = Some(Claim::Alleged);
        let show = Show {
            see: "Mike Waltz đang phát biểu".into(),
            near: "Mike Waltz ở dịp khác".into(),
            air: "phòng họp trống".into(),
            who: "Mike Waltz".into(),
            land: Some("Mỹ".into()),
            ..Show::default()
        };
        let made = passage(&one, &show, &pieces, &[event(1)], &heard);
        assert_eq!(made.text, text);
        assert_eq!(made.vi, "Mike Waltz Mỹ không kích Cuba Havana");
        assert_eq!((made.sort, made.common), (Sort::Event, false));
        let block = made.block.expect("told in steps");
        assert!(block.air.is_empty() && block.around().is_empty());
        assert_eq!(block.claim, Claim::Alleged);
    }

    #[test]
    fn what_is_around_it_waits_where_it_is_of_an_event() {
        let mut block = Block {
            air: "phố Havana".into(),
            ..Block::default()
        };
        assert_eq!(block.around(), "");
        block.late = true;
        assert_eq!(block.around(), "phố Havana");
        block = Block {
            kind: Kind::Remark,
            air: "cờ Mỹ".into(),
            ..Block::default()
        };
        assert_eq!(block.around(), "cờ Mỹ");
    }
}
