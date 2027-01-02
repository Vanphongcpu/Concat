// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Where the time goes while scenes are looked for by a narration.
//!
//! Every piece of work that takes long is written down with when it began and
//! ended, for which passages, in which lot and at which stage. It changes
//! nothing of what is done, and holds nothing of what is said: names of
//! models, numbers and times alone.
//!
//! What a thread is at goes with it: [`carried`] hands it to another.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

/// Which build it is that was timed, beside its version: logs of two are held
/// against each other.
pub const EDITION: &str = "bản 44";

/// What a piece of work is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// Stood in line for a place among those cut or searched for at once.
    Queue,
    /// Held back for so many questions a minute, or before asking again.
    Paced,
    /// A model was asked.
    Model,
    /// YouTube was searched.
    Search,
    /// The page of a video was read.
    Page,
    /// A piece of a video was fetched.
    Fetch,
    /// The changes of shot in it were looked for.
    Changes,
    /// It was encoded.
    Encode,
}

impl Kind {
    const ALL: [Kind; 8] = [
        Kind::Model,
        Kind::Page,
        Kind::Search,
        Kind::Fetch,
        Kind::Encode,
        Kind::Changes,
        Kind::Queue,
        Kind::Paced,
    ];

    /// For whoever reads the log, who is the user.
    fn told(self) -> &'static str {
        match self {
            Kind::Queue => "chờ đến lượt cắt hay tìm",
            Kind::Paced => "chờ hạn mức của AI",
            Kind::Model => "chờ AI trả lời",
            Kind::Search => "tìm YouTube",
            Kind::Page => "mở trang video",
            Kind::Fetch => "tải mẩu video",
            Kind::Changes => "dò chỗ chuyển cảnh",
            Kind::Encode => "ffmpeg mã hóa (có khi vừa tải vừa cắt)",
        }
    }
}

/// Why a cut was not kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    /// It does not show what is told.
    Wrong,
    /// It is up already.
    Double,
    /// Words over it, a narrow picture, or it would not be cut.
    Spoilt,
}

impl Why {
    /// As the log has it.
    pub fn told(self) -> &'static str {
        match self {
            Why::Wrong => "sai nội dung",
            Why::Double => "trùng hình",
            Why::Spoilt => "lỗi kỹ thuật",
        }
    }
}

/// What a thread is at.
#[derive(Clone, Debug, Default)]
struct At {
    /// Which run; none where nothing is written down.
    run: u64,
    passages: Arc<[i32]>,
    lot: u32,
    stage: &'static str,
    turn: usize,
}

thread_local! {
    static AT: RefCell<At> = RefCell::default();
}

fn here() -> At {
    AT.with_borrow(At::clone)
}

/// What a thread was at before, and is at again once this is dropped.
#[must_use]
pub struct Within(Option<At>);

impl Drop for Within {
    fn drop(&mut self) {
        if let Some(before) = self.0.take() {
            AT.set(before);
        }
    }
}

fn within(at: At) -> Within {
    Within(Some(AT.replace(at)))
}

/// What a thread was at, to be gone on with by another.
#[derive(Clone, Debug, Default)]
pub struct Held(At);

/// What this thread is at.
pub fn held() -> Held {
    Held(here())
}

impl Held {
    /// This thread is at the same, until what is given back is dropped.
    pub fn go_on(&self) -> Within {
        within(self.0.clone())
    }
}

/// `work`, to be done by another thread as what this one is at.
pub fn carried<T>(work: impl FnOnce() -> T) -> impl FnOnce() -> T {
    let held = held();
    move || {
        let _at = held.go_on();
        work()
    }
}

/// What follows is for these passages.
pub fn passages(ids: impl IntoIterator<Item = i32>) -> Within {
    within(At {
        passages: ids.into_iter().collect(),
        ..here()
    })
}

/// What follows is of this stage.
pub fn stage(name: &'static str) -> Within {
    within(At {
        stage: name,
        ..here()
    })
}

/// What follows is of a lot of its own.
pub fn lot() -> Within {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    within(At {
        lot: NEXT.fetch_add(1, Ordering::Relaxed),
        ..here()
    })
}

/// What follows is of this turn of a lot, the first being one.
pub fn turn(nth: usize) -> Within {
    within(At {
        turn: nth,
        ..here()
    })
}

/// A piece of work that is over.
#[derive(Clone, Debug)]
struct Row {
    kind: Kind,
    from: f64,
    to: f64,
    ok: bool,
    stage: &'static str,
    /// Which model, and how much hung on it.
    note: String,
    tokens: u64,
}

/// What became of one passage.
#[derive(Clone, Copy, Debug, Default)]
struct Passage {
    asked: usize,
    cut: usize,
    judged: usize,
    sought: Option<f64>,
    shown: Option<(f64, &'static str)>,
}

#[derive(Default)]
struct Book {
    run: u64,
    begun: Option<Instant>,
    rows: Vec<Row>,
    passages: BTreeMap<i32, Passage>,
    /// How many of the first, the second and the third to be tried were kept
    /// and turned down.
    tried: BTreeMap<usize, [usize; 2]>,
    /// How many were turned down for what, and what cutting them took.
    turned: BTreeMap<Why, (usize, f64)>,
    /// Each channel scenes were tried of: whether it is a favourite, how many
    /// are shown, and how many were turned down for what.
    channels: BTreeMap<String, (bool, usize, BTreeMap<Why, usize>)>,
    /// Those right and cut once more all the same.
    again: usize,
    /// How long the lots waited for the last of their cuts, once all the
    /// others were there; and how many lots.
    last: (f64, usize),
    known: BTreeSet<String>,
    /// How long yt-dlp takes to begin.
    opens: Option<f64>,
}

static BOOK: Mutex<Option<Book>> = Mutex::new(None);

fn book() -> MutexGuard<'static, Option<Book>> {
    BOOK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Does `work` with the book, where this thread is of the run it is of.
fn noted(work: impl FnOnce(&mut Book, &At)) {
    let at = here();
    if at.run == 0 {
        return;
    }
    if let Some(book) = book().as_mut().filter(|book| book.run == at.run) {
        work(book, &at);
    }
}

impl Book {
    fn now(&self) -> f64 {
        self.begun
            .map_or(0.0, |begun| begun.elapsed().as_secs_f64())
    }
}

/// Everything done for one narration. What was found of it is written down
/// once this is dropped, however it ended.
pub struct Run {
    run: u64,
    _at: Within,
}

/// Begins a book for a narration.
pub fn begin() -> Run {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let run = NEXT.fetch_add(1, Ordering::Relaxed);
    *book() = Some(Book {
        run,
        begun: Some(Instant::now()),
        ..Book::default()
    });
    Run {
        run,
        _at: within(At {
            run,
            ..At::default()
        }),
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        // A run begun meanwhile has a book of its own.
        let own = {
            let mut held = book();
            match held.as_ref() {
                Some(book) if book.run == self.run => held.take(),
                _ => None,
            }
        };
        if let Some(book) = own {
            for line in book.told() {
                log::info!("clock: {line}");
            }
        }
    }
}

/// A piece of work being done: over when this is dropped.
#[must_use]
pub struct Span {
    kind: Kind,
    begun: Instant,
    ok: bool,
    note: String,
    tokens: u64,
}

/// A piece of work begun now.
pub fn span(kind: Kind) -> Span {
    Span {
        kind,
        begun: Instant::now(),
        ok: true,
        note: String::new(),
        tokens: 0,
    }
}

impl Span {
    /// Which model it is that is asked.
    pub fn of(mut self, note: impl Into<String>) -> Span {
        self.note = note.into();
        self
    }

    /// How many tokens the answer took.
    pub fn took(&mut self, tokens: u64) {
        self.tokens = tokens;
    }

    /// Over, and whether anything came of it.
    pub fn over(mut self, ok: bool) {
        self.ok = ok;
    }
}

impl Drop for Span {
    fn drop(&mut self) {
        /// Less than this is not told of by itself: it was no wait.
        const LEAST: f64 = 0.2;
        let took = self.begun.elapsed().as_secs_f64();
        // Its turn came at once.
        if matches!(self.kind, Kind::Queue | Kind::Paced) && took < 0.01 {
            return;
        }
        noted(|book, at| {
            let to = book.now();
            let from = (to - took).max(0.0);
            for id in at.passages.iter() {
                let one = book.passages.entry(*id).or_default();
                one.sought = Some(one.sought.map_or(from, |held| held.min(from)));
                if self.kind == Kind::Model && one.shown.is_none() {
                    one.asked += 1;
                }
            }
            if took >= LEAST {
                log::info!(
                    "clock: {:?}{}{} from {from:.1} to {to:.1} s, {took:.1} s{}, {} turn {} lot {} passages {:?}",
                    self.kind,
                    if self.note.is_empty() { "" } else { " " },
                    self.note,
                    if self.ok { "" } else { ", nothing" },
                    if at.stage.is_empty() { "-" } else { at.stage },
                    at.turn,
                    at.lot,
                    at.passages,
                );
            }
            book.rows.push(Row {
                kind: self.kind,
                from,
                to,
                ok: self.ok,
                stage: at.stage,
                note: std::mem::take(&mut self.note),
                tokens: self.tokens,
            });
        });
    }
}

/// A scene was cut for these passages, one for each time it was.
pub fn cut(ids: impl IntoIterator<Item = i32>) {
    noted(|book, _| {
        for id in ids {
            book.passages.entry(id).or_default().cut += 1;
        }
    });
}

/// Cuts of these passages were looked at.
pub fn judged(ids: impl IntoIterator<Item = i32>) {
    noted(|book, _| {
        for id in ids {
            book.passages.entry(id).or_default().judged += 1;
        }
    });
}

/// What became of the `nth` that was tried for a passage, the first being
/// one: kept, or why not; and how long it took to cut.
pub fn tried(nth: usize, turned: Option<Why>, seconds: f64) {
    noted(|book, _| {
        book.tried.entry(nth).or_default()[usize::from(turned.is_some())] += 1;
        if let Some(why) = turned {
            let held = book.turned.entry(why).or_default();
            held.0 += 1;
            held.1 += seconds;
        }
    });
}

/// A scene of `channel`, a `favourite` one or not, is shown, or was turned
/// down for what.
pub fn of_channel(channel: &str, favourite: bool, turned: Option<Why>) {
    let channel = match channel.trim() {
        "" => "không rõ kênh",
        name => name,
    };
    noted(|book, _| {
        let held = book.channels.entry(channel.to_owned()).or_default();
        held.0 |= favourite;
        match turned {
            Some(why) => *held.2.entry(why).or_default() += 1,
            None => held.1 += 1,
        }
    });
}

/// One that was right is cut once more, for how it is framed or how long it
/// is.
pub fn again() {
    noted(|book, _| book.again += 1);
}

/// How long each cut of a lot took: they were begun together.
pub fn together(took: &[f64]) {
    let mut took = took.to_vec();
    took.sort_by(f64::total_cmp);
    let wait = match took[..] {
        [.., before, last] => last - before,
        _ => 0.0,
    };
    noted(|book, _| {
        book.last.0 += wait;
        book.last.1 += 1;
    });
}

/// A passage has its scene.
pub fn shown(id: i32) {
    noted(|book, at| {
        let now = book.now();
        let one = book.passages.entry(id).or_default();
        one.shown.get_or_insert((now, at.stage));
    });
}

/// What was seen in this video another time was gone by.
pub fn known(video: &str) {
    noted(|book, _| {
        book.known.insert(video.to_owned());
    });
}

/// How long yt-dlp takes to begin, on this machine.
pub fn opens(seconds: f64) {
    noted(|book, _| book.opens = Some(seconds));
}

// ── what it comes to ─────────────────────────────────────────────────────────

/// How long at least one of `spans` was at it.
fn whole(spans: impl IntoIterator<Item = (f64, f64)>) -> f64 {
    let mut spans: Vec<(f64, f64)> = spans.into_iter().collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut sum, mut end) = (0.0, f64::MIN);
    for (from, to) in spans {
        sum += (to - from.max(end)).max(0.0);
        end = end.max(to);
    }
    sum
}

/// What the end was waiting for, back to the beginning: what was over last,
/// what was over last when that began, and so on. None for the time in which
/// nothing that is written down was done. It is told by the times alone, and
/// is near to what a run would be shorter by, not all of it.
fn waited_for(rows: &[Row], until: f64) -> BTreeMap<Option<Kind>, f64> {
    /// Less than this is no wait.
    const HAIR: f64 = 0.001;
    let mut found: BTreeMap<Option<Kind>, f64> = BTreeMap::new();
    let mut at = until;
    while at > HAIR {
        let last = (rows.iter())
            .filter(|row| row.from < at - HAIR)
            .max_by(|a, b| {
                let end = |row: &Row| row.to.min(at);
                (end(a).total_cmp(&end(b))).then(b.from.total_cmp(&a.from))
            });
        let Some(row) = last else {
            *found.entry(None).or_default() += at;
            break;
        };
        let end = row.to.min(at);
        *found.entry(None).or_default() += at - end;
        *found.entry(Some(row.kind)).or_default() += end - row.from;
        at = row.from;
    }
    found
}

/// What a channel is called, by whether it is a favourite.
pub fn whose(favourite: bool) -> &'static str {
    if favourite {
        "yêu thích"
    } else {
        "kênh ngoài"
    }
}

fn percent(part: usize, of: usize) -> usize {
    (part * 100).checked_div(of).unwrap_or(0)
}

impl Book {
    /// What it comes to, for the user to read.
    fn told(&self) -> Vec<String> {
        let until = self.now();
        let mut lines = vec![format!(
            "TỔNG KẾT GIỜ ({EDITION}): cả bài {:.0} giây ({:.1} phút)",
            until,
            until / 60.0
        )];
        let waited = waited_for(&self.rows, until);
        for kind in Kind::ALL {
            let of: Vec<&Row> = self.rows.iter().filter(|row| row.kind == kind).collect();
            if of.is_empty() {
                continue;
            }
            let sum: f64 = of.iter().map(|row| row.to - row.from).sum();
            lines.push(format!(
                "{}: {} lần, hỏng {}; giờ thật {:.0} giây, cộng dồn {sum:.0}; quyết định giờ xong bài khoảng {:.0} giây",
                kind.told(),
                of.len(),
                of.iter().filter(|row| !row.ok).count(),
                whole(of.iter().map(|row| (row.from, row.to))),
                waited.get(&Some(kind)).copied().unwrap_or(0.0),
            ));
        }
        lines.push(format!(
            "việc khác trên máy, không đo riêng: quyết định khoảng {:.0} giây",
            waited.get(&None).copied().unwrap_or(0.0)
        ));
        if let Some((Some(kind), seconds)) = (waited.iter())
            .filter(|(kind, _)| kind.is_some())
            .max_by(|a, b| a.1.total_cmp(b.1))
        {
            lines.push(format!(
                "KHÂU LÀM BÀI LÂU NHẤT: {}, khoảng {seconds:.0} giây (ước theo giờ bắt đầu và kết thúc)",
                kind.told()
            ));
        }
        lines.extend(self.models());
        lines.push(format!(
            "đợi cảnh cắt chậm nhất của {} lượt cắt: {:.0} giây cộng dồn, tính từ khi cảnh áp chót xong",
            self.last.1, self.last.0
        ));
        if let Some(opens) = self.opens {
            let runs = (self.rows.iter())
                .filter(|row| matches!(row.kind, Kind::Search | Kind::Page))
                .count();
            lines.push(format!(
                "yt-dlp khởi động mất {opens:.2} giây mỗi lần, đã gọi {runs} lần: khoảng {:.0} giây cộng dồn",
                opens * runs as f64
            ));
        }
        for (nth, [kept, turned]) in &self.tried {
            lines.push(format!(
                "ứng viên thứ {nth}: đạt {kept} trên {} ({} %)",
                kept + turned,
                percent(*kept, kept + turned)
            ));
        }
        for (why, (count, seconds)) in &self.turned {
            lines.push(format!(
                "bị loại vì {}: {count} cảnh, đã tốn {seconds:.0} giây cắt cộng dồn",
                why.told()
            ));
        }
        lines.push(format!(
            "đạt rồi mà cắt lại để chỉnh khung hay độ dài: {} cảnh",
            self.again
        ));
        lines.extend(self.by_channel());
        lines.extend(self.stages());
        lines.push(format!(
            "video dùng lại điều đã nhớ từ lần trước: {}",
            self.known.len()
        ));
        for (id, one) in &self.passages {
            let took = match (one.sought, one.shown) {
                (Some(from), Some((at, stage))) => {
                    format!("có hình sau {:.0} giây, ở vòng {stage}", at - from)
                }
                (None, Some((_, stage))) => format!("có hình ở vòng {stage}"),
                _ => "chưa có hình".to_owned(),
            };
            lines.push(format!(
                "đoạn {id}: hỏi AI {} lần, cắt {}, soát {}; {took}",
                one.asked, one.cut, one.judged
            ));
        }
        lines
    }

    /// What the favourite channels gave and what the others did, and those
    /// most was turned down of.
    fn by_channel(&self) -> Vec<String> {
        const MOST: usize = 10;
        if self.channels.is_empty() {
            return Vec::new();
        }
        let count = |favourite: bool| {
            let of = || self.channels.values().filter(move |one| one.0 == favourite);
            let shown: usize = of().map(|one| one.1).sum();
            let turned: usize = of().flat_map(|one| one.2.values()).sum();
            format!("dùng {shown} cảnh, loại {turned}")
        };
        let mut lines = vec![format!(
            "kênh yêu thích: {}; kênh ngoài: {}",
            count(true),
            count(false)
        )];
        let mut worst: Vec<_> = (self.channels.iter())
            .map(|(name, one)| (one.2.values().sum::<usize>(), name, one))
            .filter(|(turned, ..)| *turned > 0)
            .collect();
        worst.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
        if !worst.is_empty() {
            lines.push("KÊNH BỊ LOẠI NHIỀU NHẤT:".to_owned());
        }
        for (turned, name, (favourite, shown, by)) in worst.into_iter().take(MOST) {
            let by: Vec<String> = (by.iter())
                .map(|(why, count)| format!("{} {count}", why.told()))
                .collect();
            lines.push(format!(
                "kênh {name} ({}): loại {turned} ({}), dùng {shown}",
                whose(*favourite),
                by.join(", ")
            ));
        }
        lines
    }

    /// Each model by how much hung on what it was asked.
    fn models(&self) -> Vec<String> {
        let mut by: BTreeMap<(&str, bool), (usize, f64, u64)> = BTreeMap::new();
        for row in self.rows.iter().filter(|row| row.kind == Kind::Model) {
            let held = by.entry((&row.note, row.ok)).or_default();
            held.0 += 1;
            held.1 += row.to - row.from;
            held.2 += row.tokens;
        }
        (by.into_iter())
            .map(|((note, ok), (count, seconds, tokens))| {
                let what = if ok {
                    "trả lời"
                } else {
                    "không trả lời"
                };
                format!("{note} {what} {count} lần, {seconds:.0} giây, {tokens} token")
            })
            .collect()
    }

    /// What each stage took, and how many passages it gave a scene.
    fn stages(&self) -> Vec<String> {
        let mut order: Vec<&'static str> = Vec::new();
        for row in &self.rows {
            if !row.stage.is_empty() && !order.contains(&row.stage) {
                order.push(row.stage);
            }
        }
        (order.into_iter())
            .map(|stage| {
                let of = self.rows.iter().filter(|row| row.stage == stage);
                let shown = (self.passages.values())
                    .filter(|one| one.shown.is_some_and(|(_, at)| at == stage))
                    .count();
                format!(
                    "vòng {stage}: {:.0} giây có việc, thêm hình cho {shown} đoạn",
                    whole(of.map(|row| (row.from, row.to)))
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(kind: Kind, from: f64, to: f64) -> Row {
        Row {
            kind,
            from,
            to,
            ok: true,
            stage: "Same",
            note: String::new(),
            tokens: 0,
        }
    }

    #[test]
    fn what_goes_on_together_is_counted_once() {
        assert_eq!(whole([(0.0, 4.0), (2.0, 5.0), (7.0, 8.0), (7.2, 7.5)]), 6.0);
        assert_eq!(whole([]), 0.0);
    }

    #[test]
    fn what_the_end_waited_for_is_what_was_over_last() {
        let rows = [
            row(Kind::Search, 0.0, 3.0),
            // Over while something else was waited for.
            row(Kind::Page, 1.0, 4.0),
            row(Kind::Model, 3.0, 10.0),
            row(Kind::Encode, 12.0, 15.0),
        ];
        let found = waited_for(&rows, 16.0);
        assert_eq!(found[&Some(Kind::Encode)], 3.0);
        assert_eq!(found[&Some(Kind::Model)], 7.0);
        // The page went on beside it, and was begun later.
        assert_eq!(found[&Some(Kind::Search)], 3.0);
        assert!(!found.contains_key(&Some(Kind::Page)));
        assert_eq!(found[&None], 3.0);
        assert!((found.values().sum::<f64>() - 16.0).abs() < 1e-9);
        assert_eq!(waited_for(&[], 5.0)[&None], 5.0);
    }

    /// One book is held at a time: all that needs it is in one test.
    #[test]
    fn a_run_is_written_down_by_all_who_work_for_it_and_nobody_else() {
        // Nobody asked for it.
        span(Kind::Model).over(true);
        let run = begin();
        {
            let _stage = stage("Same");
            let _of = passages([3, 4]);
            std::thread::scope(|scope| {
                scope.spawn(carried(|| span(Kind::Model).of("m").over(false)));
                // Not told what it is for.
                scope.spawn(|| span(Kind::Page).over(true));
            });
            cut([3, 3]);
            judged([3]);
            tried(1, Some(Why::Wrong), 2.0);
            tried(2, None, 1.0);
            together(&[1.0, 5.0, 2.0]);
            shown(3);
            of_channel("FOX6", false, Some(Why::Wrong));
            of_channel("FOX6", false, Some(Why::Double));
            of_channel("VOV", true, Some(Why::Wrong));
            of_channel("VOV", true, None);
            of_channel(" ", false, None);
        }
        assert!(here().passages.is_empty() && here().stage.is_empty());
        let held = book();
        let kept = held.as_ref().expect("a book");
        assert_eq!(kept.rows.len(), 1);
        assert!(!kept.rows[0].ok && kept.rows[0].stage == "Same");
        let one = kept.passages[&3];
        assert_eq!((one.asked, one.cut, one.judged), (1, 2, 1));
        assert!(one.shown.is_some() && kept.passages[&4].shown.is_none());
        assert_eq!(kept.last, (3.0, 1));
        let told = kept.told().join("\n");
        assert!(told.contains("ứng viên thứ 1: đạt 0 trên 1"));
        assert!(told.contains("ứng viên thứ 2: đạt 1 trên 1 (100 %)"));
        assert!(told.contains("sai nội dung: 1 cảnh"));
        assert!(
            told.contains("kênh yêu thích: dùng 1 cảnh, loại 1; kênh ngoài: dùng 1 cảnh, loại 2")
        );
        let worst =
            told.find("kênh FOX6 (kênh ngoài): loại 2 (sai nội dung 1, trùng hình 1), dùng 0");
        let next = told.find("kênh VOV (yêu thích): loại 1 (sai nội dung 1), dùng 1");
        assert!(worst.is_some() && worst < next, "{told}");
        assert!(told.contains("vòng Same") && told.contains("thêm hình cho 1 đoạn"));
        drop(held);
        drop(run);
        assert!(book().is_none() && here().run == 0);
    }
}
