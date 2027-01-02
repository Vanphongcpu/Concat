// SPDX-License-Identifier: AGPL-3.0-or-later
//! Everything a run had to choose among, written down on this machine while it
//! runs: what was turned down as well, and why. `scripts/thu-thuat-toan` deals
//! it out again by other rules, without the network and without a model.
//!
//! One line of JSON for each thing that happened, in `ban-ghi/` beside the
//! app's other data. Nothing of it is sent anywhere. No key is in it, and no
//! folder of the user's: those asked to send a file are to be able to.

use std::collections::HashSet;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use concat_host::gemini;
use serde_json::{Value, json};

use super::dealing::{Clip, Held, Kind, Scene};
use super::{Near, Offered, Open, Seen, Settled, Source, Spot, Task};

/// How the lines are told apart by who reads them: one more where a field
/// means something else than it did.
const FORM: u32 = 1;
/// How many runs are kept.
const RUNS: usize = 40;

struct Book {
    run: u64,
    begun: Instant,
    spent: u64,
    file: BufWriter<File>,
    /// Whose names were written down.
    known: HashSet<String>,
}

static BOOK: Mutex<Option<Book>> = Mutex::new(None);

fn book() -> MutexGuard<'static, Option<Book>> {
    BOOK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A run that is written down: over when this is dropped.
pub(super) struct Run(u64);

/// Begins to write a run of `tasks` down in `folder`. Where that cannot be it
/// goes without.
pub(super) fn begin(folder: &Path, about: &str, tasks: &[Task], how: Value) -> Run {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let run = NEXT.fetch_add(1, Ordering::Relaxed);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let now = now.map_or(0, |now| now.as_secs());
    let made = std::fs::create_dir_all(folder)
        .and_then(|()| File::create(folder.join(format!("{now}-{run}.jsonl"))));
    match made {
        Ok(file) => {
            *book() = Some(Book {
                run,
                begun: Instant::now(),
                spent: gemini::spent(),
                file: BufWriter::new(file),
                known: HashSet::new(),
            });
            only_the_last(folder);
        }
        Err(why) => log::warn!("footage: the run is not written down: {why}"),
    }
    let passages: Vec<Value> = (tasks.iter())
        .map(|task| {
            json!({
                "doan": task.id, "loi": task.text, "giay": task.sought.seconds,
                "can_thay": task.see, "ai": task.who, "nuoc": task.nation,
                "cam": task.never, "loai": task.sort, "muc": task.level, "khoi": task.block,
                "phut_dau": task.moves, "tim_vi": task.sought.vi, "tim_en": task.sought.en,
                "nguoi_dung_bo": task.not,
            })
        })
        .collect();
    line(|_| {
        json!({
            "viec": "bai", "dang": FORM, "luc": now, "ban": env!("CARGO_PKG_VERSION"),
            "lan_dung": option_env!("CONCAT_BUILD"), "ve": about, "cach": how,
            "cac_doan": passages,
        })
    });
    Run(run)
}

/// Takes away the oldest runs in `folder`, which only holds those.
fn only_the_last(folder: &Path) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let mut held: Vec<(u64, std::path::PathBuf)> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|kind| kind == "jsonl"))
        .filter_map(|path| {
            let name = path.file_stem()?.to_str()?;
            Some((name.split_once('-')?.0.parse().ok()?, path))
        })
        .collect();
    held.sort();
    let over = held.len().saturating_sub(RUNS);
    for (_, path) in held.into_iter().take(over) {
        let _ = std::fs::remove_file(path);
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        let mut held = book();
        // A run begun meanwhile has a book of its own.
        let Some(own) = held.as_ref().filter(|book| book.run == self.0) else {
            return;
        };
        let spent = gemini::spent().saturating_sub(own.spent);
        put(&mut held, |_| json!({"viec": "xong", "token": spent}));
        if let Some(mut book) = held.take() {
            let _ = book.file.flush();
        }
    }
}

pub(super) fn is_on() -> bool {
    book().is_some()
}

fn put(held: &mut Option<Book>, tell: impl FnOnce(&mut HashSet<String>) -> Value) {
    let Some(book) = held else { return };
    let mut told = tell(&mut book.known);
    told["s"] = json!((book.begun.elapsed().as_secs_f64() * 10.0).round() / 10.0);
    // Whole up to where the app was closed, and not only up to some block.
    let done = writeln!(book.file, "{told}").and_then(|()| book.file.flush());
    if let Err(why) = done {
        log::warn!("footage: the run is not written down any more: {why}");
        *held = None;
    }
}

/// Writes one line, where a run is written down.
fn line(tell: impl FnOnce(&mut HashSet<String>) -> Value) {
    put(&mut book(), tell);
}

fn kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Video => "video",
        Kind::Still => "anh",
        Kind::Film => "kho",
    }
}

fn near(near: Near) -> &'static str {
    match near {
        Near::Same => "dung",
        Near::Akin => "gan",
        Near::Kind => "cung-loai",
    }
}

/// What a search brought.
pub(super) fn searched(passages: &[Open], videos: &[super::Video]) {
    line(|_| {
        json!({
            "viec": "tim",
            "doan": passages.iter().map(|one| one.task.id).collect::<Vec<_>>(),
            "cau": passages.first().map(|one| (&one.task.sought.vi, &one.task.sought.en)),
            "ra": (videos.iter())
                .map(|one| json!([one.id, one.title, one.channel, one.duration]))
                .collect::<Vec<_>>(),
        })
    });
}

/// What was shown to a model for which passages: what it does not name after
/// that it let pass.
pub(super) fn shown(passages: &[i32], sources: &[Source]) {
    line(|_| {
        let all: Vec<&str> = (sources.iter())
            .flat_map(|source| match source {
                Source::Tube(seen) => vec![seen.details.video.id.as_str()],
                Source::Films(items) => items.iter().map(|item| item.id.as_str()).collect(),
                Source::Stills(items) => items.iter().map(|(item, _)| item.id.as_str()).collect(),
            })
            .collect();
        json!({"viec": "xem", "doan": passages, "nguon": all})
    });
}

/// The source `at` a place in which a picture is, and when that is.
fn whence(source: &Source, frame: usize, spot: Option<Spot>) -> Option<(Value, String, f64, f64)> {
    let item = |item: &concat_host::stock::Item, kind: &str| {
        let about = json!({
            "viec": "nguon", "id": item.id, "ten": item.title, "cua": item.author,
            "trang": item.page, "giay": item.duration, "loai": kind, "xem": item.thumb,
        });
        (about, item.id.clone(), 0.0, 0.0)
    };
    Some(match source {
        Source::Films(items) => item(items.get(frame)?, "kho"),
        Source::Stills(items) => item(&items.get(frame)?.0, "anh"),
        Source::Tube(seen) => {
            let (at, until) = match spot {
                Some(spot) => (spot.at, spot.until),
                None => (*seen.sheet.as_ref()?.moments.get(frame)?, 0.0),
            };
            (of_video(seen), seen.details.video.id.clone(), at, until)
        }
    })
}

fn of_video(seen: &Seen) -> Value {
    let video = &seen.details.video;
    json!({
        "viec": "nguon", "id": video.id, "ten": video.title, "cua": video.channel,
        "giay": video.duration, "loai": "video", "net": seen.details.lines(),
        "chon": video.chosen, "co_phu_de": !seen.said.is_empty(),
    })
}

/// That a picture was named for a passage, and what it is worth or why it was
/// not let through.
pub(super) fn weighed(
    open: &Open,
    fit: &gemini::Fit,
    source: &Source,
    spot: Option<Spot>,
    came: &Result<Offered, &'static str>,
) {
    line(|known| {
        let (about, id, at, until) =
            whence(source, fit.frame, spot).unwrap_or((Value::Null, String::new(), 0.0, 0.0));
        let mut told = json!({
            "viec": "ung-vien", "doan": open.task.id, "nguon": id, "tu": at, "den": until,
            "gan": near(open.near), "diem": fit.fit, "dung": fit.right, "sach": fit.clean,
            "nuoc": fit.nation, "thay": fit.what,
        });
        // Where it is from is told once.
        if !id.is_empty() && known.insert(id) {
            told["la"] = about;
        }
        match came {
            Ok(one) => {
                told["tu"] = json!(one.place().1);
                told["gia"] = json!(one.worth);
                told["loai"] = json!(kind(one.kind()));
                told["dai"] = json!(one.reach());
            }
            Err(why) => told["bo"] = json!(why),
        }
        told
    });
}

/// How scenes were dealt out: all there is to deal them out again.
pub(super) fn dealt(
    scenes: &[Scene],
    offered: &[Vec<Clip>],
    (used, left): &(Held, f64),
    often: usize,
    given: &[Vec<usize>],
) {
    line(|_| {
        let scenes: Vec<Value> = (scenes.iter().zip(offered).zip(given))
            .map(|((one, offered), given)| {
                json!({
                    "doan": one.id, "giay": one.seconds, "canh": one.shots, "dung": one.same,
                    "dong": one.moves, "duoc": given,
                    "co": (offered.iter())
                        .map(|clip| json!([
                            clip.id, clip.at, clip.reach, clip.worth, kind(clip.kind), clip.title
                        ]))
                        .collect::<Vec<_>>(),
                })
            })
            .collect();
        json!({
            "viec": "chia", "cac_doan": scenes, "da_dung": used, "anh_con": left.min(1e6),
            "moi_video": often,
        })
    });
}

/// That a scene was cut and not looked at by a model, and why it is none.
pub(super) fn dropped(task: &Task, one: &Offered, why: &str) {
    line(|_| {
        let (id, at) = one.place();
        json!({"viec": "soat", "doan": task.id, "nguon": id, "tu": at, "duoc": false, "bo": why})
    });
}

/// What was said of a scene once it was cut.
pub(super) fn judged(
    task: &Task,
    one: &Offered,
    seconds: f64,
    said: &gemini::Verdict,
    why: Option<&str>,
    file: &Path,
) {
    line(|_| {
        let (id, at) = one.place();
        let side = |edge: concat_host::footage::Edge| format!("{edge:?}");
        json!({
            "viec": "soat", "doan": task.id, "nguon": id, "tu": at, "giay": seconds,
            "gia": one.worth, "duoc": said.ok, "diem": said.fit, "thay": said.seen,
            "chu": said.reads, "logo": said.logo.map(side), "cua_ai": said.whose,
            "dai_chu": said.band.map(|(edge, size)| (side(edge), size)),
            "cat_pham": said.cuts, "mat_dau": said.headless, "ngo": said.doubt || said.weak,
            "khac_lan": said.elsewhen, "hong_ca_video": said.spoilt, "cu": said.aged,
            "suyt": said.nearly, "bo": why,
            // By its name alone: the folder is the user's.
            "tep": file.file_name().map(|name| name.to_string_lossy()),
        })
    });
}

/// What a passage came to. Told again where that changes: the last counts.
pub(super) fn settled(task: &Task, settled: &Settled) {
    line(|_| {
        let one = |chosen: &super::Chosen| {
            let video = &chosen.details.video;
            let card = (video.still.as_ref()).and_then(|still| still.card.as_ref());
            json!({
                "nguon": video.id, "ten": video.title, "tu": chosen.at, "den": chosen.until,
                "loai": match (card, &video.still) {
                    (Some(concat_host::drawn::Card::Page { .. }), _) => "bao",
                    (Some(concat_host::drawn::Card::Struck {}), _) => "anh",
                    (Some(_), _) => "chu",
                    (None, Some(_)) => "anh",
                    (None, None) => "video",
                },
                "chac": chosen.sure, "vi": chosen.why,
            })
        };
        let scenes: Vec<Value> = match settled {
            Settled::Found(first, more, _) => {
                (std::iter::once(first).chain(more)).map(one).collect()
            }
            Settled::Free(item, sure) => vec![json!({
                "nguon": item.id, "ten": item.title, "tu": 0.0, "loai": "kho", "chac": sure,
            })],
            Settled::Nothing => Vec::new(),
        };
        json!({"viec": "dat", "doan": task.id, "giay": task.sought.seconds, "canh": scenes})
    });
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn what_was_dealt_is_written_down_with_what_was_not() {
        let folder = std::env::temp_dir().join(format!("concat-ban-ghi-{}", std::process::id()));
        let run = begin(&folder, "Cuba", &[], json!({"chuyen": true}));
        let clip = |id: &str, worth: i32| Clip {
            id: id.into(),
            at: 4.5,
            reach: 9.0,
            worth,
            kind: Kind::Video,
            title: String::new(),
        };
        let scene = Scene {
            id: 7_000_001,
            seconds: 8.0,
            shots: 1,
            same: true,
            moves: false,
        };
        let held = HashMap::from([("x".to_owned(), vec![(1.0, 2.0)])]);
        let offered = [vec![clip("a", 90), clip("b", 60)]];
        dealt(&[scene], &offered, &(held, 12.0), 3, &[vec![0]]);
        let path = std::fs::read_dir(&folder).expect("a folder").next();
        let path = path.expect("a file").expect("to be read").path();
        drop(run);
        // Others run beside this and may be written down here too.
        let all = std::fs::read_to_string(path).expect("lines");
        let all: Vec<Value> = (all.lines())
            .map(|line| serde_json::from_str(line).expect("whole"))
            .collect();
        let of = |what: &str| {
            all.iter()
                .filter(|one| one["viec"] == what)
                .collect::<Vec<_>>()
        };
        assert_eq!(of("bai")[0]["ve"], "Cuba");
        let scene = (of("chia").iter())
            .map(|one| one["cac_doan"][0].clone())
            .find(|one| one["doan"] == 7_000_001)
            .expect("that passage");
        assert_eq!(scene["duoc"], json!([0]));
        assert_eq!(scene["co"][1], json!(["b", 4.5, 9.0, 60, "video", ""]));
        assert_eq!(of("xong").len(), 1);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn only_so_many_runs_are_kept_and_nothing_else_is_touched() {
        let folder = std::env::temp_dir().join(format!("concat-ban-ghi-c-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        for nth in 0..RUNS + 3 {
            std::fs::write(folder.join(format!("{}-1.jsonl", 1000 + nth)), "{}").expect("a file");
        }
        std::fs::write(folder.join("nhan.jsonl"), "{}").expect("a file");
        only_the_last(&folder);
        assert!(!folder.join("1002-1.jsonl").exists() && folder.join("1003-1.jsonl").exists());
        assert!(folder.join("nhan.jsonl").exists());
        let _ = std::fs::remove_dir_all(folder);
    }
}
