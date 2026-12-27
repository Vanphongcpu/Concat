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
    /// A number, with what it is of over it.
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

const GROUND: &str = "#14202b";
const WORDS: &str = "#f4f1ea";
const QUIET: &str = "#c9d3da";
const BRIGHT: &str = "#ffd34d";
const LAST: &str = "#ff8a7f";

/// How long `text` takes to be read.
fn read(text: &str) -> f64 {
    FIND + text.split_whitespace().count() as f64 / READ
}

impl Card {
    /// The same with no more on it than can be read in `seconds`; none where
    /// that is nothing.
    pub fn fitted(&self, seconds: f64) -> Option<Card> {
        /// The longest a line of large letters can be.
        const LONG: usize = 30;
        let short = |text: &str, most: usize| {
            let text = text.trim();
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
            Card::Figure { over, figure } => {
                let figure = short(figure, 16)?;
                let over = short(over, 44).unwrap_or_default();
                let spare = !over.is_empty() && read(&figure) + read(&over) <= seconds + 0.6;
                let over = if spare { over } else { String::new() };
                (read(&figure) <= seconds).then_some(Card::Figure { over, figure })
            }
            Card::Lines { head, lines } => {
                let head = short(head, 24).unwrap_or_default();
                let mut left = seconds - if head.is_empty() { 0.3 } else { read(&head) };
                let mut kept = Vec::new();
                for line in lines.iter().take(4) {
                    let line = short(line, LONG)?;
                    left -= read(&line);
                    if left < 0.0 {
                        break;
                    }
                    kept.push(line);
                }
                // Of a list with parts missing one would ask where they are.
                let whole = kept.len() == lines.len();
                match (whole, head.is_empty(), kept.is_empty()) {
                    (true, _, false) => Some(Card::Lines { head, lines: kept }),
                    (_, false, _) if read(&head) <= seconds => Some(Card::Lines {
                        head,
                        lines: Vec::new(),
                    }),
                    _ => None,
                }
            }
            Card::Dates { points } => {
                let each = |(day, what): &(String, String)| {
                    Some((short(day, 12)?, short(what, LONG).unwrap_or_default()))
                };
                let mut points: Vec<_> = points.iter().filter_map(each).collect();
                // The last is what they lead to: those before it go first.
                while !points.is_empty() {
                    let longest = (points.iter())
                        .map(|(day, what)| read(&format!("{day} {what}")))
                        .fold(0.0, f64::max);
                    if longest * points.len() as f64 <= seconds + 0.4 {
                        return Some(Card::Dates { points });
                    }
                    points.remove(0);
                }
                None
            }
        }
    }

    /// Everything written on it, to be held against what it was made from.
    pub fn told(&self) -> String {
        match self {
            Card::Page { quote, .. } => quote.clone(),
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
fn figures(text: &str) -> Vec<String> {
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

/// Draws `card` for a film `seconds` long and `lines` high.
pub fn film(
    dirs: &AppDirs,
    card: &Card,
    seconds: f64,
    lines: u32,
    stop: &AtomicBool,
) -> Result<Film, String> {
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
        _ => carded(&mut film, card, seconds, lines)?,
    }
    Ok(film)
}

/// Puts `layers` over the first of the inputs, which are `seconds` long.
fn layered(film: &mut Film, ground: &Path, layers: &[Layer], seconds: f64) -> String {
    let input = |file: &Path| -> Vec<OsString> {
        let mut args: Vec<OsString> = ["-loop", "1", "-framerate", &RATE.to_string(), "-t"]
            .map(Into::into)
            .to_vec();
        args.extend([format!("{seconds:.3}").into(), "-i".into(), file.into()]);
        args
    };
    film.inputs = input(ground);
    let mut filter = "[0]format=yuv444p[b0]".to_owned();
    for (nth, layer) in layers.iter().enumerate() {
        film.inputs.extend(input(&layer.file));
        let (n, from) = (nth + 1, layer.from);
        let gone = (layer.until)
            .map(|until| format!(",fade=t=out:st={:.3}:d=0.2:alpha=1", until - 0.2))
            .unwrap_or_default();
        let (x, y, rise) = (layer.at.0, layer.at.1, layer.rise);
        filter.push_str(&format!(
            ";[{n}]format=rgba,fade=t=in:st={from:.3}:d=0.3:alpha=1{gone}[l{n}];\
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
        font_family: "Inter".into(),
        font_size: size,
        font_weight: weight,
        color: color.into(),
        align: Align::Left,
        line_height: 1.2,
        ..concat_text_style()
    };
    let drawn = concat_text::render_frame(fonts, &style, high * 32 / 9, high)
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
        color: WORDS.into(),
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
fn kept(file: &Path, rgba: &[u8], (width, height): (u32, u32)) -> Result<(), String> {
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

fn plain(file: &Path, color: &str, size: (u32, u32)) -> Result<(), String> {
    kept(file, &rgba(color).repeat((size.0 * size.1) as usize), size)
}

/// Where words go across the picture.
#[derive(Clone, Copy)]
enum Across {
    Left(f64),
    Middle,
}

fn carded(film: &mut Film, card: &Card, seconds: f64, lines: u32) -> Result<(), String> {
    let (high, wide) = (lines / 2 * 2, lines * 16 / 9 / 2 * 2);
    let fonts = Fonts::bundled();
    let folder = film.folder.clone();
    let mut layers: Vec<Layer> = Vec::new();
    let part = |of: f64| (of * f64::from(high)).round() as i32;
    let mut put = |text: &str,
                   look: (f64, f64),
                   color: &str,
                   (across, y): (Across, f64),
                   (from, until): (f64, Option<f64>)|
     -> Result<i32, String> {
        let mut look = look;
        let room = f64::from(wide) * 0.86;
        let mut drawn = words(&fonts, text, look, color, high)?;
        if f64::from(drawn.size.0) > room {
            look.0 *= room / f64::from(drawn.size.0);
            drawn = words(&fonts, text, look, color, high)?;
        }
        let file = folder.join(format!("{}.png", layers.len()));
        kept(&file, &drawn.rgba, drawn.size)?;
        let x = match across {
            Across::Left(x) => part(x),
            Across::Middle => (wide as i32 - drawn.size.0 as i32) / 2,
        };
        layers.push(Layer {
            file,
            at: (x, part(y) + drawn.over),
            from,
            until,
            rise: part(0.03),
        });
        Ok(x + drawn.size.0 as i32)
    };
    // Everything is up in good time before the end.
    match card {
        Card::Figure { over, figure } => {
            if !over.is_empty() {
                put(
                    over,
                    (0.062, 600.0),
                    QUIET,
                    (Across::Middle, 0.3),
                    (0.1, None),
                )?;
            }
            put(
                figure,
                (0.26, 900.0),
                BRIGHT,
                (Across::Middle, 0.53),
                (0.3, None),
            )?;
        }
        Card::Lines { head, lines } => {
            let alone = lines.is_empty();
            if !head.is_empty() {
                let (look, place) = if alone {
                    ((0.17, 900.0), (Across::Middle, 0.5))
                } else {
                    ((0.12, 900.0), (Across::Left(0.14), 0.18))
                };
                put(head, look, BRIGHT, place, (0.1, None))?;
            }
            let mut from = if head.is_empty() { 0.1 } else { read(head) };
            let whole: f64 = lines.iter().map(|line| read(line)).sum();
            // As they are said, where there is time for it.
            let slack = ((seconds - from - whole) / lines.len().max(1) as f64 * 0.7).max(0.0);
            let step = 0.62 / lines.len().max(3) as f64;
            for (nth, line) in lines.iter().enumerate() {
                let y = 0.38 + step * nth as f64;
                put(
                    line,
                    (0.085, 700.0),
                    WORDS,
                    (Across::Left(0.14), y),
                    (from, None),
                )?;
                from += read(line) + slack;
            }
        }
        Card::Dates { points } => {
            let each = seconds / points.len().max(1) as f64;
            for (nth, (day, what)) in points.iter().enumerate() {
                let last = nth + 1 == points.len();
                let from = each * nth as f64;
                let until = (!last).then_some(from + each);
                let color = if last { LAST } else { BRIGHT };
                put(
                    day,
                    (0.23, 900.0),
                    color,
                    (Across::Middle, 0.4),
                    (from + 0.05, until),
                )?;
                if !what.is_empty() {
                    let place = (Across::Middle, 0.63);
                    put(what, (0.09, 700.0), WORDS, place, (from + 0.25, until))?;
                }
            }
        }
        Card::Page { .. } => {}
    }
    let ground = film.folder.join("ground.png");
    plain(&ground, GROUND, (wide, high))?;
    film.filter = layered(film, &ground, &layers, seconds);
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
    let quote: String = quote.chars().filter(|c| !c.is_whitespace()).collect();
    // Only what is written here runs, whatever the page has left.
    let head = format!(
        "<meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'nonce-concat'; frame-src 'none'\">\
         <base href=\"{}\"><style>html{{scroll-behavior:auto!important}}\
         *{{animation:none!important;transition:none!important}}\
         mark.concat{{background:#ffe14a!important;color:inherit!important}}</style>",
        link.replace(['"', '<', '>'], "")
    );
    let tail = format!(
        "<script nonce=\"concat\">addEventListener('DOMContentLoaded',()=>{{const quote={},marked={marked};\
         for(const e of document.querySelectorAll('body *')){{const p=getComputedStyle(e).position;\
         if(p=='fixed')e.style.setProperty('display','none','important');\
         else if(p=='sticky')e.style.setProperty('position','static','important')}}\
         for(const i of document.images){{const d=i.dataset.src||i.dataset.original;if(d&&d.startsWith('http'))i.src=d}}\
         const w=document.createTreeWalker(document.body,4),n=[];let t='';\
         while(w.nextNode()){{const x=w.currentNode;if(!x.parentElement.closest('h1,h2,p')||!x.parentElement.offsetParent)continue;\
         for(let k=0;k<x.data.length;k++)if(!/\\s/.test(x.data[k])){{t+=x.data[k];n.push([x,k])}}}}\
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
    args.push(format!("--force-device-scale-factor={DENSE}").into());
    args.push(format!("--window-size={},{}", PAGE.0, PAGE.1).into());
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
        told.ends_with(&[b'I', b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82])
            .then_some(())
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

fn paged(
    dirs: &AppDirs,
    film: &mut Film,
    (link, quote): (&str, &str),
    seconds: f64,
    lines: u32,
    stop: &AtomicBool,
) -> Result<(), String> {
    let (plain, marked) = shots(dirs, link, quote, stop)?;
    let (plain, marked) = (opened(&plain)?, opened(&marked)?);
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
    let left = boxes.iter().map(|line| line.0).min().unwrap_or(0);
    let right = boxes.iter().map(|line| line.2).max().unwrap_or(plain.width);
    let wide = plain.width as f64;
    let zoom = (wide / ((right - left) as f64 * 1.12 + 40.0)).clamp(1.0, 2.1);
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
    let mark = crate::media::fnv1a(format!("{link}\n{quote}").as_bytes());
    let place = |kind: &str| folder.join(format!("{mark:016x}.{kind}.png"));
    let (plain, marked) = (place("page"), place("mark"));
    if plain.is_file() && marked.is_file() {
        return Ok((plain, marked));
    }
    let with = browser().ok_or("there is no browser here")?;
    let page = crate::stock::get(link, None, 6 << 20).map_err(|trouble| format!("{trouble:?}"))?;
    let page = String::from_utf8_lossy(&page);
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

/// Whether the words can be marked on the page: the page is photographed for
/// it, which is what takes time, and kept.
pub fn can_be_shown(dirs: &AppDirs, link: &str, quote: &str, stop: &AtomicBool) -> bool {
    let told = shots(dirs, link, quote, stop)
        .and_then(|(plain, marked)| Ok(marks(&opened(&plain)?, &opened(&marked)?)));
    match told {
        // Not more than there is room for: see [`paged`].
        Ok(lines) if (lines.first().zip(lines.last())).is_some_and(|(a, b)| b.3 - a.1 < 900) => {
            true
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
        // All of a list or its name alone.
        assert!(matches!(list.fitted(4.0), Some(Card::Lines { lines, .. }) if lines.is_empty()));
        let page = Card::Page {
            link: "https://a.vn".into(),
            quote: "kim ngạch đạt 945 tỷ".into(),
        };
        assert!(page.fitted(3.0).is_none() && page.fitted(7.0).is_some());
    }

    #[test]
    fn nothing_of_a_page_runs() {
        let page = "<html><head><title>a</title><SCRIPT src=x>bad()</script></head><body><p>Đạt 9 tỷ</p>\
                    <iframe src=y></iframe></body></html>";
        let sober = sober(page, "https://a.vn/b", "Đạt 9 tỷ", true);
        assert!(!sober.contains("bad()") && !sober.contains("<iframe"));
        assert!(sober.contains("<base href=\"https://a.vn/b\">") && sober.contains("\"Đạt9tỷ\""));
    }
}
