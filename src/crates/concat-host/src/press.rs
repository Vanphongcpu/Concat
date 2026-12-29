// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Newspapers' photographs of what a passage is about.
//!
//! Three ways to them, none of which wants a key: the lists of new pieces
//! papers give out for programs to read, a paper's own search where its
//! robots.txt lets one in, and GDELT's list of what the world's papers print
//! ([`crate::stock::press`]). One that does not answer is no reason to leave
//! the others. From each piece come the picture it is shown by and those
//! within it, with what is written under them: that says who is in them.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::stock::{File, Item, Kind, Source, Trouble, encoded, get};

/// What papers give out of their new pieces: some days' worth each.
const FEEDS: [&str; 22] = [
    "https://vnexpress.net/rss/thoi-su.rss",
    "https://vnexpress.net/rss/the-gioi.rss",
    "https://vnexpress.net/rss/kinh-doanh.rss",
    "https://tuoitre.vn/rss/thoi-su.rss",
    "https://tuoitre.vn/rss/the-gioi.rss",
    "https://tuoitre.vn/rss/kinh-doanh.rss",
    "https://thanhnien.vn/rss/thoi-su.rss",
    "https://thanhnien.vn/rss/the-gioi.rss",
    "https://thanhnien.vn/rss/kinh-te.rss",
    "https://vietnamnet.vn/thoi-su.rss",
    "https://vietnamnet.vn/the-gioi.rss",
    "https://vietnamnet.vn/kinh-doanh.rss",
    "https://dantri.com.vn/rss/thoi-su.rss",
    "https://dantri.com.vn/rss/the-gioi.rss",
    "https://dantri.com.vn/rss/kinh-doanh.rss",
    "https://baochinhphu.vn/chinh-tri.rss",
    "https://baochinhphu.vn/kinh-te.rss",
    "https://baoquocte.vn/rss_feed/thoi-su",
    "https://www.qdnd.vn/rss/cate/quoc-phong-an-ninh.rss",
    "https://vov.vn/rss/chinh-tri.rss",
    "https://vtv.vn/rss/chinh-tri.rss",
    "https://vneconomy.vn/tin-moi.rss",
];
/// How long what they gave is good for.
const FRESH: Duration = Duration::from_secs(1200);
/// How many pieces are opened for one search, and how many pictures are
/// taken from within one.
const OPENED: usize = 6;
const WITHIN: usize = 3;
/// How much of what is looked for a title is to have.
const NEAR: f64 = 0.5;

/// A piece in a paper.
#[derive(Clone, Debug, PartialEq)]
struct Story {
    title: String,
    link: String,
}

/// Pieces the papers have on `words`, in Vietnamese, of the countries in
/// `nation` where that names any, the nearest first. None is no trouble; that
/// nobody answered is.
fn stories(words: &str, nation: &str, stop: &AtomicBool) -> Result<Vec<Story>, Trouble> {
    let mut found: Vec<(f64, Story)> = Vec::new();
    let mut why = None;
    // At home everything is of Vietnam: it tells nothing apart.
    let mut abroad = crate::script::nations(&format!("{nation}, {words}"));
    abroad.retain(|nation| *nation != "việt nam");
    for phrase in words.split(',').map(str::trim).take(2) {
        if phrase.is_empty() || stop.load(Ordering::Relaxed) {
            continue;
        }
        let mut add = |stories: Vec<Story>, least: f64| {
            for story in stories {
                let near = nearness(phrase, &story.title);
                if near >= least && found.iter().all(|(_, held)| held.link != story.link) {
                    found.push((near, story));
                }
            }
        };
        add(fed(stop), NEAR);
        let mut hits = 0;
        match searched(phrase, stop) {
            // It gives its newest where it has nothing.
            Ok(stories) => {
                hits = (stories.iter())
                    .filter(|story| nearness(phrase, &story.title) >= NEAR)
                    .count();
                add(stories, NEAR * 0.7);
            }
            Err(trouble) => why = Some(trouble),
        }
        // Nothing is called by all of a long phrase: whoever is named in it,
        // one after another.
        if hits < 3 {
            let named = names(phrase);
            // Of nobody by name, and nothing is called so: with less of it.
            if let Some(less) = shorter(phrase).filter(|_| hits == 0 && named.is_empty()) {
                match searched(&less, stop) {
                    Ok(stories) => add(stories, NEAR * 0.7),
                    Err(trouble) => why = Some(trouble),
                }
            }
            for name in named.into_iter().take(2) {
                if name == phrase || stop.load(Ordering::Relaxed) {
                    continue;
                }
                // With the other country where there is one: they meet many.
                let words = (abroad.first())
                    .map_or_else(|| name.clone(), |nation| format!("{name} {nation}"));
                match searched(&words, stop) {
                    Ok(stories) => found_by(&mut found, phrase, &name, stories),
                    Err(trouble) => why = Some(trouble),
                }
            }
        }
    }
    found.retain_mut(|(near, story)| {
        let of = crate::script::nations(&story.title);
        let ours = of.iter().any(|nation| abroad.contains(nation));
        if ours {
            *near += 0.5;
        }
        // The right people with somebody else are another event.
        ours || abroad.is_empty() || of.iter().all(|nation| *nation == "việt nam")
    });
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found.truncate(OPENED);
    if found.is_empty() {
        return why.map_or(Ok(Vec::new()), Err);
    }
    Ok(found.into_iter().map(|(_, story)| story).collect())
}

/// A piece in a paper, to be read.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// Its headline.
    pub title: String,
    /// Its address.
    pub link: String,
    /// Whose it is, as its site is called.
    pub paper: String,
    /// When it was printed, as it says.
    pub day: String,
    /// What it says under its first picture, which is on the page as shown;
    /// empty where it says nothing.
    pub picture: String,
    /// Its paragraphs, the first of them.
    pub told: Vec<String>,
}

/// A headline on something, not opened yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Head {
    /// As the paper has it.
    pub title: String,
    /// Where the piece is.
    pub link: String,
    /// The day in its address, where there is one.
    pub day: String,
}

/// The headlines the papers have on any of `phrases`, a comma between two:
/// whoever reads them says which are of it. The nearest first, and of two as
/// near the newer.
pub fn heads(phrases: &str, stop: &AtomicBool) -> Result<Vec<Head>, Trouble> {
    const MOST: usize = 24;
    // A headline shares more than a syllable with what it is about.
    const LEAST: f64 = 0.34;
    let phrases: Vec<&str> = (phrases.split(',').map(str::trim))
        .filter(|phrase| !phrase.is_empty())
        .take(2)
        .collect();
    let new = fed(stop);
    let mut why = None;
    let mut found: Vec<(f64, Head)> = Vec::new();
    let mut add = |stories: Vec<Story>, least: f64| {
        for story in stories {
            let near = (phrases.iter())
                .map(|phrase| shared(phrase, &story.title))
                .fold(0.0, f64::max);
            if near >= least && found.iter().all(|(_, held)| held.link != story.link) {
                let day = day_of(&story.link);
                found.push((
                    near,
                    Head {
                        title: story.title,
                        link: story.link,
                        day,
                    },
                ));
            }
        }
    };
    add(new, 0.6);
    for phrase in &phrases {
        if stop.load(Ordering::Relaxed) {
            return Err(Trouble::Other("stopped".into()));
        }
        let mut asked = vec![(*phrase).to_owned()];
        // It gives whatever is newest where it is asked too much at once.
        asked.extend(shorter(phrase).filter(|_| phrase.split_whitespace().count() > 5));
        for words in asked {
            match searched(&words, stop) {
                Ok(stories) => add(stories, LEAST),
                Err(trouble) => why = Some(trouble),
            }
        }
    }
    found.sort_by(|a, b| {
        let near = |one: &(f64, Head)| (one.0 * 5.0).round();
        near(b)
            .total_cmp(&near(a))
            .then_with(|| b.1.day.cmp(&a.1.day))
    });
    found.truncate(MOST);
    match why {
        Some(why) if found.is_empty() => Err(why),
        _ => Ok(found.into_iter().map(|(_, head)| head).collect()),
    }
}

/// How many of the syllables of `words` are in `title`, of one: in whatever
/// order, which is another in every headline.
fn shared(words: &str, title: &str) -> f64 {
    const SMALL: [&str; 12] = [
        "của", "và", "ở", "tại", "cho", "với", "vào", "các", "là", "từ", "đến", "trong",
    ];
    let mut words = crate::footage::heard(words);
    words.retain(|word| !SMALL.contains(&word.as_str()));
    let title = crate::footage::heard(title);
    let there = words.iter().filter(|word| title.contains(word)).count();
    // One of two is anything.
    if words.is_empty() || there < 2.min(words.len()) {
        return 0.0;
    }
    there as f64 / words.len() as f64
}

/// The day in a piece's address, as several papers have it there.
fn day_of(link: &str) -> String {
    (link.split(|c: char| !c.is_ascii_digit()))
        .filter(|run| run.len() >= 8)
        .find_map(|run| {
            let day = run.get(..8)?;
            let (year, month, date) = (&day[..4], &day[4..6], &day[6..]);
            let fits = ("2000".."2100").contains(&year)
                && ("01"..="12").contains(&month)
                && ("01"..="31").contains(&date);
            fits.then(|| format!("{year}-{month}-{date}"))
        })
        .unwrap_or_default()
}

/// Those of `heads` that open, as they are printed.
pub fn read_all(heads: &[Head], stop: &AtomicBool) -> Vec<Piece> {
    std::thread::scope(|scope| {
        let hands: Vec<_> = (heads.iter())
            .map(|head| {
                scope.spawn(move || {
                    let story = Story {
                        title: head.title.clone(),
                        link: head.link.clone(),
                    };
                    match page(&head.link, stop) {
                        Ok(page) => read(&page, &story),
                        Err(trouble) => {
                            log::info!("footage: a piece would not open: {trouble:?}");
                            None
                        }
                    }
                })
            })
            .collect();
        (hands.into_iter())
            .filter_map(|hand| hand.join().ok().flatten())
            .collect()
    })
}

fn paper_of(link: &str) -> String {
    (link.split("://").nth(1))
        .and_then(|rest| rest.split('/').next())
        .unwrap_or_default()
        .trim_start_matches("www.")
        .to_owned()
}

/// The words of a piece; none where there are none to speak of.
fn read(page: &str, story: &Story) -> Option<Piece> {
    const PARTS: usize = 14;
    let day = (page.split("<time").nth(1))
        .and_then(|time| field(time.split('>').next()?, "datetime"))
        .or_else(|| {
            let meta = page
                .split("<meta")
                .find(|meta| meta.contains("article:published_time"))?;
            field(meta.split('>').next()?, "content")
        })
        .or_else(|| {
            let told = page.split("\"datePublished\"").nth(1)?;
            Some(told.split('"').nth(1)?.to_owned())
        })
        .unwrap_or_default();
    let mut told: Vec<String> = Vec::new();
    // The headline above them, however long the list of what else there is.
    let body = page.split_once("<h1").map_or(page, |(_, rest)| rest);
    for (tag, end) in [("<h2", "</h2>"), ("<p", "</p>")] {
        for one in body.split(tag).skip(1) {
            // Not another whose name begins so.
            let Some(inside) = one
                .strip_prefix(['>', ' ', '\n', '\t'])
                .and_then(|_| one.split_once('>'))
                .and_then(|(_, rest)| rest.split_once(end))
            else {
                continue;
            };
            let words = plain(inside.0);
            let long = words.chars().count();
            if (50..1200).contains(&long) && told.len() < PARTS && !told.contains(&words) {
                told.push(words);
            }
            if tag == "<h2" {
                break;
            }
        }
    }
    let picture = (body.split("<figure").nth(1))
        .and_then(|rest| rest.split("</figure>").next())
        .and_then(|figure| figure.split_once("<figcaption"))
        .and_then(|(_, rest)| rest.split_once('>'))
        .map(|(_, rest)| plain(rest).chars().take(200).collect())
        .unwrap_or_default();
    (!told.is_empty()).then(|| Piece {
        picture,
        title: story.title.clone(),
        link: story.link.clone(),
        paper: paper_of(&story.link),
        day: day.chars().take(16).collect(),
        told,
    })
}

/// Photographs the papers have for `words`: see [`stories`].
pub fn photographs(words: &str, nation: &str, stop: &AtomicBool) -> Result<Vec<Item>, Trouble> {
    let found = stories(words, nation, stop)?;
    let pages: Vec<Vec<Item>> = std::thread::scope(|scope| {
        let hands: Vec<_> = (found.iter())
            .map(|story| scope.spawn(move || opened(story, stop)))
            .collect();
        (hands.into_iter())
            .map(|hand| hand.join().unwrap_or_default())
            .collect()
    });
    // One of each piece in turn.
    let most = pages.iter().map(Vec::len).max().unwrap_or(0);
    Ok((0..most)
        .flat_map(|nth| {
            pages
                .iter()
                .filter_map(move |items| items.get(nth).cloned())
        })
        .collect())
}

/// Adds pieces that have the whole of `name` in their titles: first those that
/// have more of `phrase` as well.
fn found_by(found: &mut Vec<(f64, Story)>, phrase: &str, name: &str, stories: Vec<Story>) {
    for story in stories {
        if nearness(name, &story.title) > 0.99
            && found.iter().all(|(_, held)| held.link != story.link)
        {
            found.push((0.3 + 0.6 * nearness(phrase, &story.title), story));
        }
    }
}

/// A phrase without the country everything is of here, or without its last
/// words where it does not name that; none where too little is left.
fn shorter(phrase: &str) -> Option<String> {
    let mut words: Vec<&str> = phrase.split_whitespace().collect();
    let at = (words.windows(2)).position(|two| two[0] == "Việt" && two[1] == "Nam");
    match at {
        Some(at) => {
            words.drain(at..at + 2);
            if at > 0 && ["tại", "ở", "của", "vào", "với", "đến"].contains(&words[at - 1])
            {
                words.remove(at - 1);
            }
        }
        None => words.truncate(words.len().saturating_sub(2)),
    }
    (words.len() >= 3).then(|| words.join(" "))
}

/// The names in a phrase: words with capitals beside one another, and one
/// tongue's apart from another's, less the countries.
fn names(phrase: &str) -> Vec<String> {
    let mut found: Vec<Vec<&str>> = Vec::new();
    let mut before = None;
    for word in phrase.split_whitespace() {
        let capital = word.chars().next().is_some_and(char::is_uppercase);
        let kind = capital.then(|| foreign(word));
        match (kind, found.last_mut()) {
            (Some(_), Some(name)) if kind == before => name.push(word),
            (Some(_), _) => found.push(vec![word]),
            (None, _) => {}
        }
        before = kind;
    }
    (found.into_iter())
        .filter(|name| name.len() > 1)
        .map(|name| name.join(" "))
        .filter(|name| crate::script::nations(name).is_empty())
        .collect()
}

/// Whether a word is none of Vietnamese's, which have one syllable each.
fn foreign(word: &str) -> bool {
    let vowel = |c: char| "aeiouy".contains(c.to_ascii_lowercase());
    let mut groups = 0;
    let mut inside = false;
    for c in word.chars() {
        groups += usize::from(vowel(c) && !inside);
        inside = vowel(c);
    }
    word.is_ascii() && groups > 1
}

/// How much of `words` is in `title`, pairs of syllables counted: a
/// Vietnamese word is most often two of them, and one alone is in anything.
fn nearness(words: &str, title: &str) -> f64 {
    let (words, title) = (crate::footage::heard(words), crate::footage::heard(title));
    let has = |part: &[String]| title.windows(part.len()).any(|there| there == part);
    if words.len() < 2 {
        return f64::from(u8::from(!words.is_empty() && has(&words)));
    }
    let pairs = words.windows(2);
    let count = pairs.len() as f64;
    pairs.filter(|pair| has(pair)).count() as f64 / count
}

/// The new pieces of all the papers, asked for once in a while.
fn fed(stop: &AtomicBool) -> Vec<Story> {
    static HELD: Mutex<Option<(Instant, Vec<Story>)>> = Mutex::new(None);
    // A test on this machine asks nobody else.
    if crate::stock::on_test().is_some() {
        return Vec::new();
    }
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((at, stories)) = &*held
        && at.elapsed() < FRESH
    {
        return stories.clone();
    }
    let mut all: Vec<Story> = Vec::new();
    for few in FEEDS.chunks(8) {
        if stop.load(Ordering::Relaxed) {
            return all;
        }
        let lists: Vec<_> = std::thread::scope(|scope| {
            let hands: Vec<_> = (few.iter())
                .map(|url| scope.spawn(move || get(url, None, 8 << 20)))
                .collect();
            hands.into_iter().map(|hand| hand.join()).collect()
        });
        for (url, list) in few.iter().zip(lists) {
            match list {
                Ok(Ok(bytes)) => all.extend(listed(&String::from_utf8_lossy(&bytes))),
                Ok(Err(trouble)) => log::info!("footage: {url} gave nothing: {trouble:?}"),
                Err(_) => {}
            }
        }
    }
    log::info!("footage: {} new pieces in the papers' lists", all.len());
    *held = Some((Instant::now(), all.clone()));
    all
}

/// The pieces in a paper's list.
fn listed(list: &str) -> Vec<Story> {
    (list.split("<item>").skip(1))
        .filter_map(|item| {
            let title = plain(between(item, "<title>", "</title>")?);
            let link = plain(between(item, "<link>", "</link>")?);
            (link.starts_with("https://") && !title.is_empty()).then_some(Story { title, link })
        })
        .collect()
}

/// How long one paper is left alone between two askings: a person reading
/// turns pages no faster, and one asked too fast answers nobody.
const APART: Duration = Duration::from_millis(1000);
/// The same before it searches, which is more work to it.
const SEARCH: Duration = Duration::from_millis(2200);
/// How long it is waited for once it says it is asked too much, and how long
/// nothing is asked of it where that was not enough.
const BREATH: Duration = Duration::from_secs(20);
const REST: Duration = Duration::from_secs(150);
/// How many pages are kept to be asked after again.
const KEPT: usize = 160;

/// One paper, and when it may be asked again.
type Turn = std::sync::Arc<Mutex<(Option<Instant>, Option<Instant>)>>;

/// Waits `long` or until it is to stop; whether it may go on.
fn waited(long: Duration, stop: &AtomicBool) -> bool {
    let begun = Instant::now();
    while begun.elapsed() < long {
        if stop.load(Ordering::Relaxed) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50).min(long));
    }
    !stop.load(Ordering::Relaxed)
}

/// A page of a paper's: from what is kept, or asked for one at a time of each
/// paper and never in haste. A paper that has had enough is waited for once
/// and then left alone for a while.
pub(crate) fn page(url: &str, stop: &AtomicBool) -> Result<String, Trouble> {
    static HELD: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
    static TURNS: Mutex<Vec<(String, Turn)>> = Mutex::new(Vec::new());
    // The tests have a server each, and it is in no hurry.
    let on_test = crate::stock::on_test().is_some();
    let kept = || {
        let held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
        let found = held.iter().find(|(of, _)| of == url && !on_test);
        found.map(|(_, page)| page.clone())
    };
    let turn = {
        let paper = paper_of(url);
        let mut turns = TURNS.lock().unwrap_or_else(PoisonError::into_inner);
        match turns.iter().find(|(of, _)| *of == paper) {
            Some((_, turn)) => Turn::clone(turn),
            None => {
                let turn = Turn::default();
                turns.push((paper, Turn::clone(&turn)));
                turn
            }
        }
    };
    if let Some(page) = kept() {
        return Ok(page);
    }
    let mut turn = turn.lock().unwrap_or_else(PoisonError::into_inner);
    // Another may have had it while this one waited.
    if let Some(page) = kept() {
        return Ok(page);
    }
    if turn.1.is_some_and(|until| Instant::now() < until) {
        return Err(Trouble::Busy);
    }
    for last in [false, true] {
        let apart = if url.contains("/tim-kiem/") {
            SEARCH
        } else {
            APART
        };
        let since = turn.0.map_or(apart, |at| at.elapsed());
        if !on_test && !waited(apart.saturating_sub(since), stop) || stop.load(Ordering::Relaxed) {
            return Err(Trouble::Busy);
        }
        let got = get(url, None, 8 << 20);
        turn.0 = Some(Instant::now());
        match got {
            Ok(bytes) => {
                let page = String::from_utf8_lossy(&bytes).into_owned();
                let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
                if held.len() >= KEPT {
                    held.remove(0);
                }
                held.push((url.to_owned(), page.clone()));
                return Ok(page);
            }
            Err(trouble @ (Trouble::Busy | Trouble::Offline(_))) => {
                if last || on_test {
                    log::info!(
                        "footage: {} is left alone a while: {trouble:?}",
                        paper_of(url)
                    );
                    turn.1 = (!on_test).then(|| Instant::now() + REST);
                    return Err(trouble);
                }
                if !waited(BREATH, stop) {
                    return Err(trouble);
                }
            }
            Err(trouble) => return Err(trouble),
        }
    }
    Err(Trouble::Busy)
}

/// What a paper's own search finds. Dân trí's: others' robots.txt keep
/// programs out of theirs.
fn searched(words: &str, stop: &AtomicBool) -> Result<Vec<Story>, Trouble> {
    let at = crate::stock::on_test().unwrap_or_else(|| "https://dantri.com.vn".to_owned());
    let page = page(&format!("{at}/tim-kiem/{}.htm", encoded(words)), stop)?;
    Ok(results(&page, &at))
}

fn results(page: &str, at: &str) -> Vec<Story> {
    let mut found: Vec<Story> = Vec::new();
    for one in page.split("<article").skip(1).take(20) {
        let one = one.split("</article>").next().unwrap_or(one);
        let (Some(title), Some(link)) = (field(one, "alt"), field(one, "href")) else {
            continue;
        };
        let link = if link.starts_with('/') {
            format!("{at}{link}")
        } else {
            link
        };
        if link.starts_with("http") && found.iter().all(|held| held.link != link) {
            found.push(Story { title, link });
        }
    }
    found
}

/// The pictures of a piece.
fn opened(story: &Story, stop: &AtomicBool) -> Vec<Item> {
    match page(&story.link, stop) {
        Ok(page) => pictures(&page, story),
        Err(trouble) => {
            log::info!("footage: a piece would not open: {trouble:?}");
            Vec::new()
        }
    }
}

fn pictures(page: &str, story: &Story) -> Vec<Item> {
    let mut found: Vec<Item> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let paper = paper_of(&story.link);
    let mut add = |url: String, under: &str| {
        let bare = url.to_lowercase();
        let sign = ["logo", "default", "placeholder", "icon", ".svg", ".gif"]
            .iter()
            .any(|sign| bare.contains(sign));
        // The same picture is had in several sizes, by one name.
        let name = (bare.split('?').next().unwrap_or(&bare))
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_owned();
        if !url.starts_with("http") || sign || names.contains(&name) {
            return;
        }
        names.push(name);
        let title = if under.is_empty() || story.title.contains(under) {
            story.title.clone()
        } else {
            format!("{under} — {}", story.title)
        };
        found.push(Item {
            id: format!("press-p-{:x}", crate::media::fnv1a(url.as_bytes())),
            source: Source::Press,
            kind: Kind::Photo,
            title: title.chars().take(260).collect(),
            author: paper.clone(),
            license: "Ảnh báo chí, có bản quyền".into(),
            page: story.link.clone(),
            duration: 0.0,
            width: 0,
            height: 0,
            thumb: url.clone(),
            files: vec![File { lines: 0, url }],
            listing: String::new(),
        });
    };
    // Those within have their words under them, and are whole.
    for figure in page.split("<figure").skip(1).take(WITHIN) {
        let figure = figure.split("</figure>").next().unwrap_or(figure);
        let url = ["data-original", "data-src", "content", "src"]
            .iter()
            .filter_map(|name| field(figure, name))
            .find(|url| url.starts_with("http"));
        let under = (figure.split("<figcaption").nth(1))
            .and_then(|rest| rest.split_once('>'))
            .map(|(_, rest)| plain(rest))
            .unwrap_or_default();
        if let Some(url) = url {
            add(url, &under);
        }
    }
    let shown = (page.split("<meta"))
        .find(|meta| {
            meta.split('>')
                .next()
                .unwrap_or("")
                .contains("\"og:image\"")
        })
        .and_then(|meta| field(meta.split('>').next().unwrap_or(""), "content"));
    if let Some(url) = shown {
        add(url, "");
    }
    found
}

fn between<'a>(text: &'a str, from: &str, to: &str) -> Option<&'a str> {
    text.split_once(from)?
        .1
        .split_once(to)
        .map(|(inside, _)| inside)
}

/// What a tag's `name="…"` says; the first of them.
fn field(text: &str, name: &str) -> Option<String> {
    let mut from = 0;
    while let Some(at) = text[from..].find(name) {
        let at = from + at;
        from = at + name.len();
        // Not the end of a longer name.
        if !text[..at].ends_with(|c: char| c.is_whitespace()) {
            continue;
        }
        let rest = text[from..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let rest = rest.trim_start();
        let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''));
        let Some(quote) = quote else { continue };
        let value = rest[1..].split(quote).next().unwrap_or_default();
        return Some(plain(value));
    }
    None
}

/// Words out of a page's: no tags, and its signs as the letters they are.
fn plain(text: &str) -> String {
    let text = text.replace("<![CDATA[", "").replace("]]>", "");
    let mut bare = String::with_capacity(text.len());
    let mut inside = false;
    for c in text.chars() {
        match c {
            '<' => inside = true,
            '>' if inside => {
                inside = false;
                bare.push(' ');
            }
            _ if !inside => bare.push(c),
            _ => {}
        }
    }
    let mut out = String::with_capacity(bare.len());
    let mut rest = bare.as_str();
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let sign = (rest.find(';').filter(|end| *end <= 10))
            .and_then(|end| Some((letter(&rest[1..end])?, end)));
        match sign {
            Some((c, end)) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The letter a page's sign stands for: by its number, or a letter with a
/// mark over it by both their names, as Vietnamese ones are written.
fn letter(sign: &str) -> Option<char> {
    if let Some(number) = sign.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => number.parse().ok()?,
        };
        return char::from_u32(code);
    }
    match sign {
        "amp" => return Some('&'),
        "quot" | "ldquo" | "rdquo" => return Some('"'),
        "apos" | "lsquo" | "rsquo" => return Some('\''),
        "lt" => return Some('<'),
        "gt" => return Some('>'),
        "nbsp" => return Some(' '),
        "ndash" | "mdash" => return Some('–'),
        "hellip" => return Some('…'),
        _ => {}
    }
    let first = sign.chars().next().filter(char::is_ascii_alphabetic)?;
    let mark = match &sign[1..] {
        "grave" => '\u{300}',
        "acute" => '\u{301}',
        "circ" => '\u{302}',
        "tilde" => '\u{303}',
        _ => return None,
    };
    unicode_normalization::char::compose(first, mark)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_is_read() {
        let long = "Kim ngạch xuất khẩu của cả nước đạt 463,7 tỷ USD, tăng 25,9% so với cùng kỳ năm trước.";
        let page = format!(
            "<p>{long} Ở đầu trang.</p><h1>Tít</h1><time datetime=\"2026-10-28 13:19\">x</time>\
             <figure class=x><img src=a><figcaption class=c><p>Cảng <b>Hải Phòng</b></p></figcaption></figure>\
             <h2 class=a>{long} Tóm tắt.</h2><path d=1><p>Ngắn.</p><p class=b>{long}</p>"
        );
        let story = Story {
            title: "Tít".into(),
            link: "https://www.a.vn/1.htm".into(),
        };
        let piece = read(&page, &story).expect("read");
        assert_eq!(piece.paper, "a.vn");
        assert_eq!(piece.day, "2026-10-28 13:19");
        assert_eq!(piece.picture, "Cảng Hải Phòng");
        assert_eq!(piece.told, [format!("{long} Tóm tắt."), long.to_owned()]);
    }

    #[test]
    fn a_list_is_read_however_it_is_written() {
        let list = "<rss><item><title><![CDATA[Vỉa h&egrave; &amp; đường]]></title>\
            <link>https://a.vn/1.htm</link></item>\
            <item><title>Hai\n đoàn</title><link><![CDATA[https://b.vn/2.htm]]></link></item>\
            <item><title>Không có đường dẫn</title></item></rss>";
        let found = listed(list);
        let told: Vec<(&str, &str)> = (found.iter())
            .map(|one| (one.title.as_str(), one.link.as_str()))
            .collect();
        assert_eq!(
            told,
            [
                ("Vỉa hè & đường", "https://a.vn/1.htm"),
                ("Hai đoàn", "https://b.vn/2.htm")
            ]
        );
    }

    #[test]
    fn a_title_is_near_by_its_words_in_pairs() {
        let near = |title: &str| nearness("Phan Văn Giang", title);
        assert!(near("Đại tướng Phan Văn Giang tiếp khách") > 0.99);
        assert!(near("Văn phòng ở Hà Giang") < 0.01);
        assert!(nearness("AEON", "AEON Mall Huế") > 0.99);
        assert!(nearness("", "gì cũng được") < 0.01);
    }

    #[test]
    fn who_is_named_is_told_apart() {
        assert_eq!(
            names("Phan Văn Giang Koizumi Shinjiro"),
            ["Phan Văn Giang", "Koizumi Shinjiro"]
        );
        assert_eq!(names("Tô Lâm thăm Nhật Bản"), ["Tô Lâm"]);
        assert_eq!(
            names("Tô Lâm Takaichi Sanae hội đàm"),
            ["Tô Lâm", "Takaichi Sanae"]
        );
        assert!(names("công nhân nhà máy may").is_empty());
    }

    #[test]
    fn a_piece_gives_its_pictures_with_what_is_under_them() {
        let story = Story {
            title: "Hai nước hội đàm".into(),
            link: "https://www.bao.vn/bai.htm".into(),
        };
        let page = r#"<meta property="og:image" content="https://cdn/zoom/to.jpg?w=1200&amp;h=0" />
            <figure class="x"><img src="data:image/svg+xml,a" data-original="https://cdn/a.webp" title="t">
            <figcaption class="c"><p>Hai bộ trưởng bắt tay</p></figcaption></figure>
            <figure><img src="https://cdn/thumb/to.jpg"></figure>
            <figure><img src="https://cdn/logo.png"></figure>"#;
        let found = pictures(page, &story);
        let told: Vec<(&str, &str)> = (found.iter())
            .map(|one| (one.title.as_str(), one.thumb.as_str()))
            .collect();
        assert_eq!(
            told,
            [
                (
                    "Hai bộ trưởng bắt tay — Hai nước hội đàm",
                    "https://cdn/a.webp"
                ),
                ("Hai nước hội đàm", "https://cdn/thumb/to.jpg"),
            ]
        );
        assert_eq!(found[0].author, "bao.vn");
        assert_eq!(found[0].source, Source::Press);
    }

    /// The papers themselves: `cargo test … papers_answer -- --ignored`.
    #[test]
    fn less_of_a_phrase_is_asked_for() {
        let less = |phrase| shorter(phrase).unwrap_or_default();
        assert_eq!(
            less("vốn đầu tư Nhật Bản tại Việt Nam"),
            "vốn đầu tư Nhật Bản"
        );
        assert_eq!(
            less("tàu tuần tra Nhật Bản Cảnh sát biển"),
            "tàu tuần tra Nhật Bản Cảnh"
        );
        assert_eq!(less("gạo Việt Nam"), "");
    }

    /// A whole narration's worth, as fast as the app asks for it.
    #[test]
    #[ignore = "asks the papers over the network, for some minutes"]
    fn the_papers_go_on_answering() {
        let stop = AtomicBool::new(false);
        let begun = Instant::now();
        let all = [
            "đầu tư Nhật Bản vào Việt Nam",
            "đối thoại quốc phòng Việt Nam Nhật Bản",
            "bộ trưởng quốc phòng Nhật Bản thăm Việt Nam",
            "vốn đầu tư Nhật Bản tại Việt Nam",
            "kim ngạch xuất nhập khẩu kỷ lục",
            "APEC 2027 Phú Quốc",
            "Việt Nam xuất khẩu gạo",
            "đường sắt tốc độ cao Bắc Nam",
            "sân bay Long Thành",
            "nhà máy điện hạt nhân Ninh Thuận",
            "lao động Việt Nam tại Nhật Bản",
            "tàu tuần tra Nhật Bản Cảnh sát biển",
            "GDP Việt Nam năm 2026",
            "chuỗi cung ứng bán dẫn Việt Nam",
            "đất hiếm Việt Nam",
            "chính sách quốc phòng bốn không",
            "gìn giữ hòa bình Liên Hợp Quốc",
            "cảng Cam Ranh tàu hải quân thăm",
            "ODA Nhật Bản metro Bến Thành",
            "du khách Nhật Bản đến Việt Nam",
            "xếp hạng kinh tế Việt Nam",
        ];
        // Or only some, a bar between two.
        let own = std::env::var("CONCAT_WORDS").unwrap_or_default();
        let own: Vec<&str> = own.split('|').filter(|words| !words.is_empty()).collect();
        let all = if own.is_empty() { all.to_vec() } else { own };
        let mut had = 0;
        for words in all.iter().copied() {
            let found = found_and_read(words, &stop);
            println!(
                "{:.0} s | {words}: {:?}",
                begun.elapsed().as_secs_f64(),
                found.as_ref().map(|found| {
                    (found.iter())
                        .map(|one| format!("{} {}", one.day, one.title))
                        .collect::<Vec<_>>()
                })
            );
            had += usize::from(found.is_ok_and(|found| !found.is_empty()));
        }
        assert!(had * 10 >= all.len() * 8, "{had} of {}", all.len());
    }

    fn found_and_read(words: &str, stop: &AtomicBool) -> Result<Vec<Piece>, Trouble> {
        let mut found = heads(words, stop)?;
        found.truncate(3);
        Ok(read_all(&found, stop))
    }

    #[test]
    fn a_headline_is_near_by_its_syllables() {
        assert!(
            shared(
                "vốn đầu tư Nhật Bản",
                "Vốn FDI từ Nhật: thêm 2 tỷ USD đầu tư"
            ) >= 0.6
        );
        assert!(shared("kiều hối", "Kiều hối về TP.HCM tăng") > 0.9);
        assert_eq!(shared("kiều hối", "Hối hả trước Tết"), 0.0);
        assert_eq!(
            day_of("https://dantri.com.vn/a-20260705123456789.htm"),
            "2026-07-05"
        );
        assert_eq!(day_of("https://a.vn/b-99990000123.htm"), "");
    }

    #[test]
    #[ignore = "asks the papers over the network"]
    fn the_papers_answer() {
        let stop = AtomicBool::new(false);
        for (words, nation) in [
            ("Phan Văn Giang Koizumi Shinjiro", "nhật bản"),
            ("cảng Cát Lái", "việt nam"),
            ("Tô Lâm Takaichi Sanae hội đàm", "nhật bản, việt nam"),
        ] {
            let found = photographs(words, nation, &stop).expect("an answer");
            println!("== {words}: {}", found.len());
            for item in &found {
                println!("{} | {} | {}", item.author, item.title, item.thumb);
            }
            assert!(!found.is_empty());
        }
        for words in [
            "APEC 2027 Phú Quốc",
            "kim ngạch xuất nhập khẩu",
            "Tô Lâm thăm Nhật Bản",
        ] {
            let found = found_and_read(words, &stop).expect("an answer");
            println!("== {words}: {}", found.len());
            for one in &found {
                println!(
                    "{} | {} | {} | {:?}",
                    one.paper,
                    one.day,
                    one.title,
                    one.told.first()
                );
            }
            assert!(!found.is_empty());
        }
    }

    #[test]
    fn what_a_search_found_is_read() {
        let page = r#"<article class="a"><a href="/bai-1.htm"><img alt="Bài &quot;một&quot;" data-src="x"></a></article>
            <article><a href="https://x.vn/2.htm"><img data-alt="không" alt="Bài hai"></a></article><article>rỗng</article>"#;
        let found = results(page, "https://x.vn");
        assert_eq!(found.len(), 2);
        assert_eq!(
            (found[0].title.as_str(), found[0].link.as_str()),
            ("Bài \"một\"", "https://x.vn/bai-1.htm")
        );
        assert_eq!(found[1].title, "Bài hai");
    }
}
