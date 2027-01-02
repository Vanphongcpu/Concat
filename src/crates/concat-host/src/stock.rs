// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Free footage and photographs, searched and fetched without leaving the
//! editor: the Library's Footage page.
//!
//! Five shelves. Pexels and Pixabay answer with a key, which is free and is
//! the user's own - each shelf says where to get one. Wikimedia Commons,
//! NASA and Openverse answer anyone. What they share is an [`Item`]: a
//! picture to show, the files it can be had as, and who made it under what
//! terms, which goes into the project beside the file (see [`credit`]).
//!
//! Everything here blocks, and is a worker's. A key is never in an error or
//! in the log: Pixabay takes its in the address.

#![allow(missing_docs, reason = "each field is what its name says")]

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use concat_core::Halt;
use concat_core::frame::Frame;
use serde_json::Value;

use crate::AppDirs;

/// What a page of results asks for.
const PER_PAGE: usize = 24;

/// Where a search looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Source {
    Pexels,
    Pixabay,
    Commons,
    Nasa,
    Openverse,
    /// The newspapers' photographs, by GDELT's list of what they print. No
    /// shelf of the page: what is there is not free for anyone to use.
    Press,
}

impl Source {
    /// Those free to use, in the order the page lists them.
    pub const ALL: [Source; 5] = [
        Source::Pexels,
        Source::Pixabay,
        Source::Commons,
        Source::Nasa,
        Source::Openverse,
    ];

    /// Its name, the same in every language.
    pub fn name(self) -> &'static str {
        match self {
            Source::Pexels => "Pexels",
            Source::Pixabay => "Pixabay",
            Source::Commons => "Wikimedia",
            Source::Nasa => "NASA",
            Source::Openverse => "Openverse",
            Source::Press => "Báo chí",
        }
    }

    /// Where a key is had, for one that wants one.
    pub fn key_page(self) -> Option<&'static str> {
        match self {
            Source::Pexels => Some("https://www.pexels.com/api/key/"),
            Source::Pixabay => Some("https://pixabay.com/api/docs/#api_search_images"),
            _ => None,
        }
    }

    /// Whether it has moving pictures.
    pub fn has_video(self) -> bool {
        !matches!(self, Source::Openverse | Source::Press)
    }
}

/// Moving pictures or still ones.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Kind {
    #[default]
    Video,
    Photo,
}

/// The way up a picture is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    #[default]
    Any,
    Landscape,
    Portrait,
}

impl Shape {
    /// Whether a picture this size is it; one of no known size is.
    fn takes(self, width: u32, height: u32) -> bool {
        match self {
            _ if width == 0 || height == 0 => true,
            Shape::Any => true,
            Shape::Landscape => width >= height,
            Shape::Portrait => height > width,
        }
    }
}

/// One search.
#[derive(Clone, Debug)]
pub struct Query {
    pub source: Source,
    pub kind: Kind,
    pub words: String,
    pub shape: Shape,
    /// From 1.
    pub page: usize,
    /// The shelf's key, for one that wants one.
    pub key: String,
}

/// One size a thing can be had in.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct File {
    /// The shorter side, in pixels: 1080 for 1920x1080 and 1080x1920 both.
    pub lines: u32,
    pub url: String,
}

/// One result.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Item {
    /// Its shelf and its number there: `pexels-v-12345`.
    pub id: String,
    pub source: Source,
    pub kind: Kind,
    pub title: String,
    pub author: String,
    pub license: String,
    /// Its own page, to look at and to credit.
    pub page: String,
    /// Seconds; nought for a still and where the shelf does not say.
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    /// A small picture of it.
    pub thumb: String,
    /// The files it can be had as, smallest first.
    pub files: Vec<File>,
    /// Where the list of its files is, on a shelf that gives that apart.
    pub listing: String,
}

impl Item {
    /// The file for a picture of at most `lines`: the largest that is not
    /// past it, or the smallest there is.
    pub fn file(&self, lines: u32) -> Option<&File> {
        self.files
            .iter()
            .rev()
            .find(|file| file.lines <= lines)
            .or_else(|| self.files.first())
    }
}

/// Why a search or a fetch came to nothing, as the page tells it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The shelf wants a key, or refused this one.
    Key,
    /// Too many asked too soon; it answers again after a while.
    Busy,
    /// Nothing answered.
    Offline(String),
    Other(String),
}

/// `text` as it goes into an address.
pub fn encoded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// One GET of `url`, whole, at most `most` bytes of it. `key` goes in the
/// `Authorization` header. The address stays out of what goes wrong.
pub(crate) fn get(url: &str, key: Option<&str>, most: u64) -> Result<Vec<u8>, Trouble> {
    let agent = concat!(
        "Concat/",
        env!("CARGO_PKG_VERSION"),
        " (https://github.com/Vanphongcpu/Concat)"
    );
    let response = crate::net::get(
        url,
        Duration::from_secs(15),
        Duration::from_secs(30),
        crate::net::Trust::System,
        &|request| {
            let request = request.set("User-Agent", agent);
            match key {
                Some(key) => request.set("Authorization", key),
                None => request,
            }
        },
    )
    .map_err(|failure| match &failure.error {
        ureq::Error::Status(401 | 403, _) => Trouble::Key,
        // Pixabay says a wrong key so.
        ureq::Error::Status(400, _) if url.contains("pixabay.com/api") => Trouble::Key,
        ureq::Error::Status(429, _) => Trouble::Busy,
        ureq::Error::Status(code, _) => Trouble::Other(format!("HTTP {code}")),
        ureq::Error::Transport(_) => Trouble::Offline(failure.cause.describe()),
    })?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(most)
        .read_to_end(&mut bytes)
        .map_err(|error| Trouble::Offline(error.to_string()))?;
    Ok(bytes)
}

fn json(url: &str, key: Option<&str>) -> Result<Value, Trouble> {
    let bytes = get(url, key, 16 << 20)?;
    serde_json::from_slice(&bytes).map_err(|error| Trouble::Other(error.to_string()))
}

/// Asks `query`'s shelf: the page's items, and whether there is another.
pub fn search(query: &Query) -> Result<(Vec<Item>, bool), Trouble> {
    let needs_key = query.source.key_page().is_some();
    if needs_key && query.key.trim().is_empty() {
        return Err(Trouble::Key);
    }
    let key = (query.source == Source::Pexels).then(|| query.key.trim());
    let answer = json(&address(query), key).map_err(|trouble| match trouble {
        // One that takes no key and refuses is only refusing.
        Trouble::Key if !needs_key => Trouble::Other("HTTP 403".into()),
        other => other,
    })?;
    match refused(&answer) {
        Some(trouble) => Err(trouble),
        None => Ok(read(query, &answer)),
    }
}

/// [`search`] with the first of `keys` that opens the shelf.
pub fn search_by(query: &Query, keys: &[String]) -> Result<(Vec<Item>, bool), Trouble> {
    if query.source.key_page().is_none() {
        return search(query);
    }
    crate::keys::each(
        keys,
        |trouble| *trouble == Trouble::Key,
        |key| {
            let key = key.to_owned();
            search(&Query {
                key,
                ..query.clone()
            })
        },
    )
    .unwrap_or(Err(Trouble::Key))
}

/// Commons says no in an answer that is otherwise well: one too busy to
/// search would read as nothing found.
fn refused(answer: &Value) -> Option<Trouble> {
    let error = answer["error"].as_object()?;
    let word = |key: &str| error.get(key).and_then(Value::as_str).unwrap_or_default();
    let code = word("code");
    Some(
        if ["busy", "ratelimited", "maxlag"]
            .iter()
            .any(|sign| code.contains(sign))
        {
            Trouble::Busy
        } else {
            Trouble::Other(word("info").to_owned())
        },
    )
}

/// Who stands in for the papers and for the libraries in a test, on this machine
/// and nowhere else.
pub(crate) fn on_test() -> Option<String> {
    std::env::var("CONCAT_PRESS_TEST_SERVER")
        .ok()
        .filter(|server| server.starts_with("http://127.0.0.1:"))
}

/// Where a library is asked: at `own`, but in a test. Theirs is not to be asked
/// by one: it is turned away after a few, and then the test comes out one way
/// or the other.
fn library(own: &str) -> String {
    on_test().unwrap_or_else(|| own.to_owned())
}

/// Who lists what the papers print.
fn papers() -> String {
    on_test().unwrap_or_else(|| "https://api.gdeltproject.org".to_owned())
}

/// The address `query` asks.
fn address(query: &Query) -> String {
    // A hundred letters is the most Pixabay takes, and refuses past it.
    let words: String = query.words.trim().chars().take(100).collect();
    let words = encoded(&words);
    let page = query.page.max(1);
    let video = query.kind == Kind::Video;
    match query.source {
        Source::Pexels => {
            let shape = match query.shape {
                Shape::Any => "",
                Shape::Landscape => "&orientation=landscape",
                Shape::Portrait => "&orientation=portrait",
            };
            // Words with Vietnamese letters are looked up as Vietnamese.
            let locale = if query.words.is_ascii() {
                ""
            } else {
                "&locale=vi-VN"
            };
            format!(
                "https://api.pexels.com/{}/search?query={words}&per_page={PER_PAGE}&page={page}{shape}{locale}",
                if video { "videos" } else { "v1" }
            )
        }
        Source::Pixabay => {
            let shape = match (video, query.shape) {
                // Its films cannot be asked for by shape; see `read`.
                (true, _) | (_, Shape::Any) => "",
                (_, Shape::Landscape) => "&orientation=horizontal",
                (_, Shape::Portrait) => "&orientation=vertical",
            };
            let lang = if query.words.is_ascii() { "en" } else { "vi" };
            // What was filmed or photographed, and nothing drawn.
            let made = if video {
                "&video_type=film"
            } else {
                "&image_type=photo"
            };
            format!(
                "{}/api/{}?key={}&q={words}&lang={lang}&per_page={PER_PAGE}&page={page}&safesearch=true{shape}{made}",
                on_test().unwrap_or_else(|| "https://pixabay.com".to_owned()),
                if video { "videos/" } else { "" },
                encoded(query.key.trim())
            )
        }
        Source::Commons => {
            let kind = if video { "video" } else { "bitmap" };
            format!(
                "{}/w/api.php?action=query&format=json&formatversion=2\
                 &generator=search&gsrnamespace=6&gsrlimit={PER_PAGE}&gsroffset={}\
                 &gsrsearch={words}%20filetype%3A{kind}&prop=videoinfo\
                 &viprop=url%7Csize%7Cmime%7Cextmetadata%7Cderivatives&viurlwidth=400\
                 &viextmetadatafilter=LicenseShortName%7CArtist",
                library("https://commons.wikimedia.org"),
                (page - 1) * PER_PAGE
            )
        }
        Source::Nasa => format!(
            "{}/search?q={words}&media_type={}&page_size={PER_PAGE}&page={page}",
            library("https://images-api.nasa.gov"),
            if video { "video" } else { "image" }
        ),
        Source::Openverse => {
            let shape = match query.shape {
                Shape::Any => "",
                Shape::Landscape => "&aspect_ratio=wide",
                Shape::Portrait => "&aspect_ratio=tall",
            };
            // Twenty is the most it gives one who has not registered.
            format!(
                "{}/v1/images/?q={words}&page_size=20&page={page}&license_type=commercial,modification{shape}",
                library("https://api.openverse.org")
            )
        }
        // English finds what is written in any language it knows.
        Source::Press => format!(
            "{}/api/v2/doc/doc?query={words}&mode=artlist&format=json&maxrecords=40&sort=hybridrel&timespan=3m",
            papers()
        ),
    }
}

fn text(value: &Value, key: &str) -> String {
    match &value[key] {
        Value::String(text) => text.trim().to_owned(),
        Value::Number(number) => number.to_string(),
        _ => String::new(),
    }
}

fn number(value: &Value, key: &str) -> u32 {
    value[key].as_f64().unwrap_or(0.0).max(0.0) as u32
}

fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map_or(&[], Vec::as_slice)
}

/// Words out of HTML: Commons names an author by a link to them.
fn plain(html: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' => inside = false,
            c if !inside => out.push(c),
            _ => {}
        }
    }
    let out = (out.replace("&amp;", "&").replace("&quot;", "\"")).replace("&#039;", "'");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The files, smallest first, without those of no address.
fn sorted(mut files: Vec<File>) -> Vec<File> {
    files.retain(|file| file.url.starts_with("http"));
    files.sort_by_key(|file| file.lines);
    files.dedup_by(|a, b| a.url == b.url);
    files
}

/// The items in `answer`, and whether there are more past them.
fn read(query: &Query, answer: &Value) -> (Vec<Item>, bool) {
    let (source, kind) = (query.source, query.kind);
    let video = kind == Kind::Video;
    let id = |number: &str| {
        let kind = if video { "v" } else { "p" };
        format!("{}-{kind}-{number}", source.name().to_ascii_lowercase())
    };
    let blank = || Item {
        id: String::new(),
        source,
        kind,
        title: String::new(),
        author: String::new(),
        license: String::new(),
        page: String::new(),
        duration: 0.0,
        width: 0,
        height: 0,
        thumb: String::new(),
        files: Vec::new(),
        listing: String::new(),
    };
    let (items, more): (Vec<Item>, bool) = match source {
        Source::Pexels => {
            let items = list(answer, if video { "videos" } else { "photos" })
                .iter()
                .map(|entry| {
                    let page = text(entry, "url");
                    let (width, height) = (number(entry, "width"), number(entry, "height"));
                    let small = |url: String| {
                        let base = url.split('?').next().unwrap_or_default().to_owned();
                        format!("{base}?auto=compress&cs=tinysrgb&w=320")
                    };
                    let (author, thumb, files) = if video {
                        let files = list(entry, "video_files")
                            .iter()
                            .filter(|file| text(file, "file_type") == "video/mp4")
                            .map(|file| File {
                                lines: number(file, "width").min(number(file, "height")),
                                url: text(file, "link"),
                            })
                            .collect();
                        let author = text(&entry["user"], "name");
                        (author, small(text(entry, "image")), files)
                    } else {
                        let src = &entry["src"];
                        let files = vec![
                            File {
                                lines: 650,
                                url: text(src, "large"),
                            },
                            File {
                                lines: 1080,
                                url: format!(
                                    "{}?auto=compress&cs=tinysrgb&fit=max&w=2560&h=2560",
                                    text(src, "original")
                                ),
                            },
                            File {
                                lines: width.min(height).max(1081),
                                url: text(src, "original"),
                            },
                        ];
                        let author = text(entry, "photographer");
                        (author, small(text(src, "original")), files)
                    };
                    let title = match text(entry, "alt") {
                        // A film has no name but what its address says.
                        alt if alt.is_empty() => from_address(&page),
                        alt => alt,
                    };
                    Item {
                        id: id(&text(entry, "id")),
                        title,
                        author,
                        license: "Pexels License".into(),
                        page,
                        duration: entry["duration"].as_f64().unwrap_or(0.0),
                        width,
                        height,
                        thumb,
                        files,
                        ..blank()
                    }
                })
                .collect();
            (items, answer["next_page"].is_string())
        }
        Source::Pixabay => {
            let hits = list(answer, "hits");
            let items = hits
                .iter()
                .map(|entry| {
                    let (thumb, width, height, files) = if video {
                        let sizes = &entry["videos"];
                        let files = (["tiny", "small", "medium", "large"].iter())
                            .map(|size| File {
                                lines: number(&sizes[size], "width")
                                    .min(number(&sizes[size], "height")),
                                url: text(&sizes[size], "url"),
                            })
                            .collect();
                        let medium = &sizes["medium"];
                        (
                            text(&sizes["tiny"], "thumbnail"),
                            number(medium, "width"),
                            number(medium, "height"),
                            files,
                        )
                    } else {
                        let files = vec![
                            File {
                                lines: 426,
                                url: text(entry, "webformatURL"),
                            },
                            File {
                                lines: 720,
                                url: text(entry, "largeImageURL"),
                            },
                        ];
                        (
                            text(entry, "webformatURL"),
                            number(entry, "imageWidth"),
                            number(entry, "imageHeight"),
                            files,
                        )
                    };
                    Item {
                        id: id(&text(entry, "id")),
                        title: text(entry, "tags"),
                        author: text(entry, "user"),
                        license: "Pixabay Content License".into(),
                        page: text(entry, "pageURL"),
                        duration: entry["duration"].as_f64().unwrap_or(0.0),
                        width,
                        height,
                        thumb,
                        files,
                        ..blank()
                    }
                })
                .collect();
            let total = answer["totalHits"].as_u64().unwrap_or(0) as usize;
            (items, query.page.max(1) * PER_PAGE < total)
        }
        Source::Commons => {
            let mut pages: Vec<&Value> = list(&answer["query"], "pages").iter().collect();
            // They come by number; this is their place in the search.
            pages.sort_by_key(|page| page["index"].as_i64().unwrap_or(i64::MAX));
            let items = pages
                .iter()
                .filter_map(|page| {
                    let info = list(page, "videoinfo").first()?;
                    let about = &info["extmetadata"];
                    let (width, height) = (number(info, "width"), number(info, "height"));
                    let mut files: Vec<File> = list(info, "derivatives")
                        .iter()
                        .filter(|file| number(file, "width") > 0)
                        .map(|file| File {
                            lines: number(file, "width").min(number(file, "height")),
                            url: text(file, "src"),
                        })
                        .collect();
                    if files.is_empty() {
                        files.push(File {
                            lines: width.min(height),
                            url: text(info, "url"),
                        });
                    }
                    let title = text(page, "title");
                    let title = title
                        .split_once(':')
                        .map_or(title.as_str(), |(_, name)| name);
                    let title = title.rsplit_once('.').map_or(title, |(name, _)| name);
                    Some(Item {
                        id: id(&text(page, "pageid")),
                        title: title.to_owned(),
                        author: plain(&text(&about["Artist"], "value")),
                        license: text(&about["LicenseShortName"], "value"),
                        page: text(info, "descriptionurl"),
                        duration: info["duration"].as_f64().unwrap_or(0.0),
                        width,
                        height,
                        thumb: text(info, "thumburl"),
                        files,
                        ..blank()
                    })
                })
                .collect();
            (items, answer["continue"].is_object())
        }
        Source::Nasa => {
            let collection = &answer["collection"];
            let items = list(collection, "items")
                .iter()
                .filter_map(|entry| {
                    let about = list(entry, "data").first()?;
                    let pictures: Vec<&Value> = (list(entry, "links").iter())
                        .filter(|link| text(link, "render") == "image")
                        .collect();
                    let largest = pictures.iter().max_by_key(|link| number(link, "width"));
                    let thumb = pictures
                        .iter()
                        .find(|link| text(link, "rel") == "preview")
                        .or(pictures.first())?;
                    let files = if video {
                        Vec::new()
                    } else {
                        (pictures.iter())
                            .map(|link| File {
                                lines: number(link, "width").min(number(link, "height")),
                                url: safe(&text(link, "href")),
                            })
                            .collect()
                    };
                    let nasa_id = text(about, "nasa_id");
                    let author = match text(about, "photographer") {
                        name if name.is_empty() => "NASA".to_owned(),
                        name => format!("NASA/{name}"),
                    };
                    Some(Item {
                        id: id(&nasa_id),
                        title: text(about, "title"),
                        author,
                        license: "NASA Media Usage Guidelines".into(),
                        page: format!("https://images.nasa.gov/details/{}", encoded(&nasa_id)),
                        // A film's own size is not said; its picture's shape is.
                        width: largest.map_or(0, |link| number(link, "width")),
                        height: largest.map_or(0, |link| number(link, "height")),
                        thumb: safe(&text(thumb, "href")),
                        files,
                        listing: if video {
                            safe(&text(entry, "href"))
                        } else {
                            String::new()
                        },
                        ..blank()
                    })
                })
                .collect();
            let more = (list(collection, "links").iter()).any(|link| text(link, "rel") == "next");
            (items, more)
        }
        Source::Openverse => {
            let items = list(answer, "results")
                .iter()
                .map(|entry| {
                    let (width, height) = (number(entry, "width"), number(entry, "height"));
                    let license = text(entry, "license").to_ascii_uppercase();
                    let version = text(entry, "license_version");
                    let license = match license.as_str() {
                        "CC0" | "PDM" => license,
                        _ => format!("CC {license} {version}"),
                    };
                    Item {
                        id: id(&text(entry, "id")),
                        title: text(entry, "title"),
                        author: text(entry, "creator"),
                        license: license.trim().to_owned(),
                        page: text(entry, "foreign_landing_url"),
                        width,
                        height,
                        thumb: text(entry, "thumbnail"),
                        files: vec![File {
                            lines: width.min(height),
                            url: text(entry, "url"),
                        }],
                        ..blank()
                    }
                })
                .collect();
            let pages = answer["page_count"].as_u64().unwrap_or(0) as usize;
            (items, query.page.max(1) < pages)
        }
        Source::Press => {
            let mut held = std::collections::HashSet::new();
            let items = list(answer, "articles")
                .iter()
                .filter_map(|entry| {
                    let url = text(entry, "socialimage");
                    let bare = url.to_ascii_lowercase();
                    // A paper's own sign, where the piece has no picture.
                    let sign = ["logo", "default", "placeholder", "icon", ".svg", ".gif"]
                        .iter()
                        .any(|sign| bare.contains(sign));
                    let good = url.starts_with("http") && !sign && held.insert(url.clone());
                    good.then(|| Item {
                        id: id(&format!("{:x}", crate::media::fnv1a(url.as_bytes()))),
                        title: text(entry, "title")
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" "),
                        author: text(entry, "domain"),
                        license: "Ảnh báo chí, có bản quyền".into(),
                        page: text(entry, "url"),
                        thumb: url.clone(),
                        files: vec![File { lines: 0, url }],
                        ..blank()
                    })
                })
                .collect();
            (items, false)
        }
    };
    let items = items
        .into_iter()
        .map(|item| Item {
            files: sorted(item.files),
            ..item
        })
        .filter(|item| !item.files.is_empty() || !item.listing.is_empty())
        .filter(|item| query.shape.takes(item.width, item.height))
        .collect();
    (items, more)
}

/// NASA writes `http` and leaves spaces in its addresses.
fn safe(url: &str) -> String {
    let url = url
        .strip_prefix("http://")
        .map_or_else(|| url.to_owned(), |rest| format!("https://{rest}"));
    url.replace(' ', "%20")
}

/// `https://…/video/waves-on-a-beach-1234/` as `waves on a beach`.
fn from_address(page: &str) -> String {
    let last = page.trim_end_matches('/').rsplit('/').next();
    (last.unwrap_or_default().split('-'))
        .filter(|word| !word.is_empty() && !word.bytes().all(|byte| byte.is_ascii_digit()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Where the user would have it kept.
static PLACE: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// Keeps it all in `place` from here on; none for the app's own folder.
pub fn keep_in(place: Option<PathBuf>) {
    *PLACE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = place;
}

/// The folder it all goes into: the user's, or the app's own where that is
/// not there, being on a disk that was taken out.
pub fn folder(dirs: &AppDirs) -> PathBuf {
    let place = PLACE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    (place.clone())
        .filter(|place| place.is_dir())
        .unwrap_or_else(|| dirs.data.join("footage"))
}

/// Takes all of it from where it is into `to`, which it is kept in from here
/// on. What would not go is left where it was, and fetched anew if it is
/// wanted.
pub fn move_to(dirs: &AppDirs, to: &Path) -> Result<(), String> {
    let from = folder(dirs);
    if to == from {
        return Ok(());
    }
    if to.starts_with(&from) {
        return Err(to.display().to_string());
    }
    let said = |error: std::io::Error| error.to_string();
    std::fs::create_dir_all(to).map_err(said)?;
    // Whether anything can be written there is best known now.
    let probe = to.join(".concat");
    std::fs::write(&probe, b"").map_err(said)?;
    let _ = std::fs::remove_file(probe);
    for name in ["files", "youtube", "looks", "thumbs", "watched"] {
        let Ok(entries) = std::fs::read_dir(from.join(name)) else {
            continue;
        };
        std::fs::create_dir_all(to.join(name)).map_err(said)?;
        for entry in entries.flatten() {
            let (old, new) = (entry.path(), to.join(name).join(entry.file_name()));
            // Another disk takes a copy.
            if std::fs::rename(&old, &new).is_err() {
                match std::fs::copy(&old, &new) {
                    Ok(_) => drop(std::fs::remove_file(&old)),
                    Err(error) => {
                        let _ = std::fs::remove_file(&new);
                        return Err(error.to_string());
                    }
                }
            }
        }
    }
    keep_in(Some(to.to_owned()));
    Ok(())
}

/// Every file of it, with how large each is and when it came. What was seen
/// in videos watched is left out: it is small, and dear to have again.
fn all_held(dirs: &AppDirs) -> Vec<(std::time::SystemTime, u64, PathBuf)> {
    (["files", "youtube", "looks", "thumbs"].iter())
        .filter_map(|name| std::fs::read_dir(folder(dirs).join(name)).ok())
        .flat_map(Iterator::flatten)
        .filter_map(|entry| {
            let about = entry.metadata().ok().filter(std::fs::Metadata::is_file)?;
            Some((about.modified().ok()?, about.len(), entry.path()))
        })
        .collect()
}

/// How much room it all takes, in bytes.
pub fn weight(dirs: &AppDirs) -> u64 {
    all_held(dirs).iter().map(|(_, size, _)| size).sum()
}

/// Where it takes more than `most` bytes, the oldest of it gone until it
/// takes three quarters of that. What came within `fresh` stays: it may be
/// on its way to a timeline. How many bytes went. A project keeps its own,
/// so nothing goes from one.
pub fn clear_to(dirs: &AppDirs, most: u64, fresh: Duration) -> u64 {
    let mut held = all_held(dirs);
    let mut whole: u64 = held.iter().map(|(_, size, _)| size).sum();
    if whole <= most {
        return 0;
    }
    held.sort_by_key(|(at, _, _)| *at);
    let mut gone = 0;
    for (at, size, path) in held {
        if whole <= most / 4 * 3 {
            break;
        }
        let young = at.elapsed().is_ok_and(|age| age < fresh);
        if !young && std::fs::remove_file(&path).is_ok() {
            whole -= size;
            gone += size;
        }
    }
    gone
}

/// `name` as a file's, on any system, and no longer than a path has room
/// for.
pub fn file_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '#' | '%' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = clean.chars().take(60).collect();
    let short = short.trim_matches([' ', '.']);
    if short.is_empty() { "footage" } else { short }.to_owned()
}

/// Where `item` is, or will be, for pictures of at most `lines`; `small`
/// for the light copy that is only looked at.
pub fn path_of(dirs: &AppDirs, item: &Item, lines: u32, small: bool) -> PathBuf {
    let folder = folder(dirs).join(if small { "looks" } else { "files" });
    let extension = (item.file(lines))
        .and_then(|file| {
            let path = file.url.split(['?', '#']).next()?;
            let (_, extension) = path.rsplit('/').next()?.rsplit_once('.')?;
            let extension = extension.to_ascii_lowercase();
            (extension.len() <= 4 && extension.bytes().all(|byte| byte.is_ascii_alphanumeric()))
                .then_some(extension)
        })
        .unwrap_or_else(|| match item.kind {
            Kind::Video => "mp4".to_owned(),
            Kind::Photo => "jpg".to_owned(),
        });
    // The mark keeps two of one name, and two sizes of one thing, apart.
    let mark = crate::media::fnv1a(format!("{}|{lines}", item.id).as_bytes()) as u32;
    folder.join(format!(
        "{} - {} {mark:08x}.{extension}",
        file_name(&item.title),
        item.source.name()
    ))
}

/// Fetches `item` to where [`path_of`] says, if it is not there.
pub fn fetch(
    dirs: &AppDirs,
    item: &Item,
    lines: u32,
    small: bool,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<PathBuf, Halt> {
    let path = path_of(dirs, item, lines, small);
    if path.is_file() {
        return Ok(path);
    }
    let mut item = item.clone();
    if item.files.is_empty() {
        item.files = listed(&item.listing).map_err(|trouble| Halt::Failed(said(&trouble)))?;
    }
    let file = (item.file(lines))
        .ok_or_else(|| Halt::Failed(format!("{} has no file to fetch", item.title)))?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|error| Halt::Failed(format!("{}: {error}", folder.display())))?;
    }
    let partial = path.with_extension("part");
    crate::models::download(&file.url, &partial, 0, cancel, progress)?;
    std::fs::rename(&partial, &path)
        .map_err(|error| Halt::Failed(format!("{}: {error}", path.display())))?;
    Ok(path)
}

/// `trouble` in plain words, where the page has none of its own for it.
fn said(trouble: &Trouble) -> String {
    match trouble {
        Trouble::Key => "HTTP 403".into(),
        Trouble::Busy => "HTTP 429".into(),
        Trouble::Offline(why) | Trouble::Other(why) => why.clone(),
    }
}

/// The films of a NASA item: its listing is addresses alone, and a size is
/// a word at the end of a name.
fn listed(listing: &str) -> Result<Vec<File>, Trouble> {
    let answer = json(&listing.replace(' ', "%20"), None)?;
    let files = (answer.as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .filter_map(nasa_film)
        .collect();
    Ok(sorted(files))
}

fn nasa_film(url: &str) -> Option<File> {
    let size = url.rsplit_once('~')?.1;
    let lines = match size {
        "mobile.mp4" => 240,
        "small.mp4" | "preview.mp4" => 480,
        "medium.mp4" => 720,
        "large.mp4" => 1080,
        // As it came: often 4K, and gigabytes.
        "orig.mp4" | "orig.mov" => 2160,
        _ => return None,
    };
    Some(File {
        lines,
        url: safe(url),
    })
}

/// The picture at `url`, kept, `width` across.
pub fn picture(dirs: &AppDirs, url: &str, width: u32) -> Result<Frame, String> {
    crate::media::still_at(&kept(dirs, url)?.to_string_lossy(), 0.0, width)
}

impl Item {
    /// Where a photograph is had large enough for the camera to go over it,
    /// and no larger than that takes.
    pub fn large(&self) -> Option<String> {
        const WIDE: u32 = 3840;
        // Commons makes any picture smaller by its address.
        if self.source == Source::Commons
            && self.width > WIDE
            && let Some((folder, name)) = self.thumb.rsplit_once('/')
            && let Some((size, name)) = name.split_once("px-")
            && size.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Some(format!("{folder}/{WIDE}px-{name}"));
        }
        let enough = |file: &&File| file.lines >= 1440;
        (self.files.iter().find(enough))
            .or(self.files.last())
            .map(|file| file.url.clone())
    }
}

/// How large the picture at `path` is; none where it is none.
pub fn size_of(path: &Path) -> Option<(u32, u32)> {
    let about = concat_media::probe(path).ok()?;
    let picture = about.require_video().ok()?;
    Some((picture.width, picture.height))
}

/// How large the picture at `url` is, fetched and kept.
pub fn size_at(dirs: &AppDirs, url: &str) -> Result<(u32, u32), String> {
    size_of(&kept(dirs, url)?).ok_or_else(|| "no picture".to_owned())
}

/// When the newspapers were asked last; held by whoever waits to ask.
static LAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

/// Whether somebody waits to ask the newspapers already: behind them it is
/// six seconds more for each.
pub fn press_queues() -> bool {
    matches!(LAST.try_lock(), Err(std::sync::TryLockError::WouldBlock))
}

/// The newspapers' photographs for `words`, in English. Its keeper asks for
/// one question in five seconds and no more, whoever asks.
pub fn press(words: &str, stop: &AtomicBool) -> Result<Vec<Item>, Trouble> {
    const APART: Duration = Duration::from_millis(5600);
    let mut last = LAST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    while last.is_some_and(|last| last.elapsed() < APART) {
        if stop.load(std::sync::atomic::Ordering::Relaxed) {
            return Ok(Vec::new());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let query = Query {
        source: Source::Press,
        kind: Kind::Photo,
        // It turns away a word of one letter or two.
        words: (words.split(|c: char| !c.is_alphanumeric()))
            .filter(|word| word.len() > 2)
            .take(6)
            .collect::<Vec<_>>()
            .join(" "),
        shape: Shape::Any,
        page: 1,
        key: String::new(),
    };
    if query.words.is_empty() {
        return Ok(Vec::new());
    }
    let answer = search(&query);
    *last = Some(std::time::Instant::now());
    answer.map(|(items, _)| items)
}

/// The file at `url`, kept among the small pictures.
pub(crate) fn kept(dirs: &AppDirs, url: &str) -> Result<PathBuf, String> {
    let folder = folder(dirs).join("thumbs");
    let path = folder.join(format!("{:016x}.img", crate::media::fnv1a(url.as_bytes())));
    if !path.is_file() {
        let bytes = get(url, None, 48 << 20).map_err(|trouble| said(&trouble))?;
        std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        let partial = path.with_extension(format!("{:?}.part", std::thread::current().id()));
        let moved = std::fs::write(&partial, bytes).and_then(|()| std::fs::rename(&partial, &path));
        if let Err(error) = moved {
            let _ = std::fs::remove_file(&partial);
            // Windows lets nobody replace what someone is reading: another
            // was here first with the same picture, and that will do.
            if !path.is_file() {
                return Err(error.to_string());
            }
        }
    }
    Ok(path)
}

/// What `frame` is out of focus and dark, kept among the small pictures, to
/// stand behind words: the address it goes by there. `name` tells it from
/// others. Nothing of it can be read or recognized, and there is light and
/// colour behind the words all the same.
pub fn ground(dirs: &AppDirs, name: &str, frame: &Frame) -> Result<String, String> {
    const SIZE: (u32, u32) = (480, 270);
    const REACH: usize = 13;
    const LEFT: f32 = 0.6;
    let url = format!("ground:{name}");
    let folder = folder(dirs).join("thumbs");
    let path = folder.join(format!("{:016x}.img", crate::media::fnv1a(url.as_bytes())));
    if path.is_file() {
        return Ok(url);
    }
    let (wide, high) = (frame.width() as usize, frame.height() as usize);
    let pixels = frame.pixels();
    if wide == 0 || high == 0 || pixels.len() < wide * high * 4 {
        return Err("no picture".to_owned());
    }
    let (across, down) = (SIZE.0 as usize, SIZE.1 as usize);
    let mut all: Vec<[f32; 3]> = (0..across * down)
        .map(|at| {
            let (x, y) = (at % across * wide / across, at / across * high / down);
            let from = (y * wide + x) * 4;
            [0, 1, 2].map(|nth| f32::from(pixels[from + nth]))
        })
        .collect();
    // Three times each way is as good as round.
    for _ in 0..3 {
        for (lines, long, step, next) in [(down, across, 1, across), (across, down, across, 1)] {
            for line in 0..lines {
                let row: Vec<[f32; 3]> = (0..long).map(|at| all[line * next + at * step]).collect();
                for at in 0..long {
                    let near = &row[at.saturating_sub(REACH)..(at + REACH + 1).min(long)];
                    all[line * next + at * step] = [0, 1, 2].map(|nth| {
                        near.iter().map(|one| one[nth]).sum::<f32>() / near.len() as f32
                    });
                }
            }
        }
    }
    let rgba: Vec<u8> = (all.iter())
        .flat_map(|one| {
            let [r, g, b] = one.map(|one| (one * LEFT).round() as u8);
            [r, g, b, 255]
        })
        .collect();
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let partial = path.with_extension(format!("{:?}.part", std::thread::current().id()));
    crate::drawn::kept(&partial, &rgba, SIZE)?;
    std::fs::rename(&partial, &path).map_err(|error| error.to_string())?;
    Ok(url)
}

/// `frame` as it is, kept among the small pictures to stand behind words: the
/// address it goes by there. `name` tells it from others.
pub fn clear(dirs: &AppDirs, name: &str, frame: &Frame) -> Result<String, String> {
    let url = format!("ground:clear {name}");
    let folder = folder(dirs).join("thumbs");
    let path = folder.join(format!("{:016x}.img", crate::media::fnv1a(url.as_bytes())));
    if path.is_file() {
        return Ok(url);
    }
    let size = (frame.width(), frame.height());
    let rgba = frame.pixels();
    if size.0 == 0 || size.1 == 0 || rgba.len() != (size.0 * size.1 * 4) as usize {
        return Err("no picture".to_owned());
    }
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let partial = path.with_extension(format!("{:?}.part", std::thread::current().id()));
    crate::drawn::kept(&partial, rgba, size)?;
    std::fs::rename(&partial, &path).map_err(|error| error.to_string())?;
    Ok(url)
}

/// Deletes the small pictures and light copies no one has looked at for a
/// fortnight, and downloads left half done. What was fetched to be used
/// stays: it is on the shelf.
pub fn tidy(dirs: &AppDirs) {
    let old = Duration::from_secs(14 * 24 * 60 * 60);
    for name in ["thumbs", "looks"] {
        let Ok(entries) = std::fs::read_dir(folder(dirs).join(name)) else {
            continue;
        };
        for entry in entries.flatten() {
            let age = (entry.metadata())
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|at| at.elapsed().ok());
            if age.is_some_and(|age| age > old) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

/// The list of where a project's footage is from, in the project's folder.
pub const CREDITS: &str = "Nguon tu lieu.txt";

/// Writes who made a file, and under what terms, at the end of `project`'s
/// list: once a file. Several shelves ask for it to be said, and a year on
/// it cannot be found out from the file.
pub fn credit(
    project: &Path,
    file: &str,
    author: &str,
    license: &str,
    page: &str,
) -> std::io::Result<()> {
    use std::io::Write;
    // Several scenes are done at a time, and each writes some lines.
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let path = project.join(CREDITS);
    let held = std::fs::read_to_string(&path).unwrap_or_default();
    if held.lines().any(|line| line == file) {
        return Ok(());
    }
    let mut out = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    if held.is_empty() {
        writeln!(out, "\u{feff}NGUỒN TƯ LIỆU")?;
    }
    writeln!(out, "\n{file}")?;
    for (what, value) in [
        ("Tác giả", author),
        ("Giấy phép", license),
        ("Trang gốc", page),
    ] {
        if !value.is_empty() {
            writeln!(out, "  {what}: {value}")?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credits_written_at_once_do_not_run_into_one_another() {
        let project = std::env::temp_dir().join(format!("concat-credit-{}", std::process::id()));
        std::fs::create_dir_all(&project).expect("a folder");
        std::thread::scope(|scope| {
            for nth in 0..12 {
                let project = &project;
                scope.spawn(move || {
                    let (file, author) = (format!("tệp {nth}"), format!("người {nth}"));
                    credit(project, &file, &author, "CC", "https://a.b").expect("written");
                });
            }
        });
        let told = std::fs::read_to_string(project.join(CREDITS)).expect("a list");
        let _ = std::fs::remove_dir_all(&project);
        assert_eq!(told.matches("NGUỒN TƯ LIỆU").count(), 1);
        for nth in 0..12 {
            let whole = format!(
                "\ntệp {nth}\n  Tác giả: người {nth}\n  Giấy phép: CC\n  Trang gốc: https://a.b\n"
            );
            assert!(told.contains(&whole), "{told}");
        }
    }

    #[test]
    fn the_oldest_goes_where_there_is_too_much() {
        let root = std::env::temp_dir().join(format!("concat-tidy-{}", std::process::id()));
        let dirs = AppDirs::under(&root);
        let at = |name: &str| folder(&dirs).join(name);
        for name in ["youtube", "watched"] {
            std::fs::create_dir_all(at(name)).expect("a folder");
        }
        for (nth, name) in ["youtube/a", "youtube/b", "youtube/c", "youtube/d"]
            .iter()
            .enumerate()
        {
            std::fs::write(at(name), [0; 100]).expect("written");
            let when = std::time::SystemTime::now() - Duration::from_secs(4000 - nth as u64 * 500);
            let file = std::fs::File::options().write(true).open(at(name));
            file.expect("open").set_modified(when).expect("dated");
        }
        std::fs::write(at("watched/x"), [0; 900]).expect("written");
        assert_eq!(weight(&dirs), 400);
        let none = Duration::ZERO;
        assert_eq!(clear_to(&dirs, 400, none), 0, "room enough");
        assert_eq!(
            clear_to(&dirs, 300, Duration::from_secs(9000)),
            0,
            "all new"
        );
        assert_eq!(clear_to(&dirs, 300, none), 200);
        assert!(!at("youtube/b").exists() && at("youtube/c").exists());
        assert_eq!(clear_to(&dirs, 0, none), 200);
        assert!(at("watched/x").exists());
        // All of it to another place, and the app's own where that is gone.
        std::fs::write(at("youtube/e"), [0; 100]).expect("written");
        let (own, there) = (folder(&dirs), root.join("elsewhere"));
        assert!(move_to(&dirs, &own.join("within")).is_err());
        move_to(&dirs, &there).expect("moved");
        assert_eq!(folder(&dirs), there);
        assert!(there.join("youtube/e").exists() && there.join("watched/x").exists());
        assert!(!own.join("youtube/e").exists());
        std::fs::remove_dir_all(&there).expect("taken out");
        assert_eq!(folder(&dirs), own);
        keep_in(None);
        let _ = std::fs::remove_dir_all(root);
    }

    fn query(source: Source, kind: Kind) -> Query {
        Query {
            source,
            kind,
            words: "biển xanh".into(),
            shape: Shape::Any,
            page: 1,
            key: "k&y".into(),
        }
    }

    fn items(source: Source, kind: Kind, answer: &str) -> (Vec<Item>, bool) {
        read(
            &query(source, kind),
            &serde_json::from_str(answer).expect("JSON"),
        )
    }

    #[test]
    fn an_address_carries_the_words_and_the_shape() {
        let mut asked = query(Source::Pexels, Kind::Video);
        asked.shape = Shape::Portrait;
        let url = address(&asked);
        assert!(url.starts_with("https://api.pexels.com/videos/search?query=bi%E1%BB%83n%20xanh"));
        assert!(url.contains("&orientation=portrait") && url.contains("locale=vi-VN"));
        assert!(
            !url.contains("k&y") && !url.contains("k%26y"),
            "the key goes in a header"
        );
        let url = address(&query(Source::Pixabay, Kind::Photo));
        assert!(
            url.starts_with("https://pixabay.com/api/?key=k%26y&q=bi"),
            "{url}"
        );
        for source in Source::ALL {
            assert!(!address(&query(source, Kind::Photo)).contains(' '));
        }
    }

    #[test]
    fn a_shelf_that_wants_a_key_is_not_asked_without_one() {
        let mut asked = query(Source::Pexels, Kind::Video);
        asked.key = "  ".into();
        assert_eq!(search(&asked), Err(Trouble::Key));
    }

    #[test]
    fn pexels_films_and_photographs() {
        let (films, more) = items(
            Source::Pexels,
            Kind::Video,
            r#"{"page":1,"next_page":"x","videos":[
            {"id":1448735,"width":4096,"height":2160,"duration":32,"url":"https://www.pexels.com/video/waves-on-a-beach-1448735/",
             "image":"https://images.pexels.com/videos/1448735/free-video-1448735.jpg?fit=crop&w=1200",
             "user":{"name":"Ruvim","url":"u"},"video_files":[
              {"id":1,"quality":"hd","file_type":"video/mp4","width":1920,"height":1080,"link":"https://v/hd.mp4"},
              {"id":2,"quality":"sd","file_type":"video/mp4","width":640,"height":360,"link":"https://v/sd.mp4"},
              {"id":3,"quality":"hls","file_type":"video/mp4","width":null,"height":null,"link":""},
              {"id":4,"quality":"uhd","file_type":"video/mp4","width":4096,"height":2160,"link":"https://v/uhd.mp4"}]}]}"#,
        );
        assert!(more);
        let film = &films[0];
        assert_eq!(
            (film.id.as_str(), film.title.as_str()),
            ("pexels-v-1448735", "waves on a beach")
        );
        assert_eq!(film.author, "Ruvim");
        assert_eq!(
            film.file(1080).map(|file| file.url.as_str()),
            Some("https://v/hd.mp4")
        );
        assert_eq!(
            film.file(2160).map(|file| file.url.as_str()),
            Some("https://v/uhd.mp4")
        );
        assert_eq!(
            film.file(100).map(|file| file.url.as_str()),
            Some("https://v/sd.mp4")
        );
        assert!(
            film.thumb
                .ends_with("free-video-1448735.jpg?auto=compress&cs=tinysrgb&w=320")
        );

        let (photos, more) = items(
            Source::Pexels,
            Kind::Photo,
            r#"{"photos":[
            {"id":2014422,"width":3024,"height":3024,"url":"https://p/photo/x-2014422/","photographer":"Joey","alt":"Brown Rocks",
             "src":{"original":"https://i/a.jpeg","large":"https://i/a.jpeg?h=650"}}]}"#,
        );
        assert!(!more);
        assert_eq!(photos[0].title, "Brown Rocks");
        assert_eq!(
            photos[0].file(2160).map(|file| file.url.as_str()),
            Some("https://i/a.jpeg?auto=compress&cs=tinysrgb&fit=max&w=2560&h=2560")
        );
    }

    #[test]
    fn pixabay_films_keep_to_the_shape_asked() {
        let answer = r#"{"totalHits":500,"hits":[
            {"id":125,"pageURL":"https://pixabay.com/videos/id-125/","tags":"flowers, yellow","duration":12,"user":"Coverr",
             "videos":{"large":{"url":"","width":0,"height":0},"medium":{"url":"https://c/m.mp4","width":1920,"height":1080,"thumbnail":"https://c/m.jpg"},
                       "small":{"url":"https://c/s.mp4","width":1280,"height":720},"tiny":{"url":"https://c/t.mp4","width":960,"height":540,"thumbnail":"https://c/t.jpg"}}}]}"#;
        let (films, more) = items(Source::Pixabay, Kind::Video, answer);
        assert!(more);
        assert_eq!(films[0].files.len(), 3, "a size with no address is none");
        assert_eq!(films[0].file(1080).map(|file| file.lines), Some(1080));
        let mut upright = query(Source::Pixabay, Kind::Video);
        upright.shape = Shape::Portrait;
        assert!(
            read(&upright, &serde_json::from_str(answer).expect("JSON"))
                .0
                .is_empty()
        );
    }

    #[test]
    fn commons_in_the_searchs_order_with_the_author_in_words() {
        let (films, more) = items(
            Source::Commons,
            Kind::Video,
            r#"{"continue":{"gsroffset":24},"query":{"pages":[
            {"pageid":9,"title":"File:Second.webm","index":2,"videoinfo":[{"width":640,"height":360,"url":"https://u/s.webm","derivatives":[]}]},
            {"pageid":7,"title":"File:Ocean waves.webm","index":1,"videoinfo":[{"width":1920,"height":1080,"duration":11.5,"url":"https://u/o.webm",
              "descriptionurl":"https://commons/File:Ocean","thumburl":"https://u/t.jpg",
              "extmetadata":{"LicenseShortName":{"value":"CC BY-SA 4.0"},"Artist":{"value":"<a href=\"x\">Jane &amp; Co</a>"}},
              "derivatives":[{"src":"https://u/o.webm","width":1920,"height":1080},{"src":"https://u/o.480p.webm","width":854,"height":480}]}]}]}}"#,
        );
        assert!(more);
        assert_eq!(films[0].title, "Ocean waves");
        assert_eq!(films[0].author, "Jane & Co");
        assert_eq!(films[0].license, "CC BY-SA 4.0");
        assert_eq!(films[0].file(720).map(|file| file.lines), Some(480));
        assert_eq!(films[1].title, "Second");
    }

    #[test]
    fn nasa_and_openverse() {
        let (films, _) = items(
            Source::Nasa,
            Kind::Video,
            r#"{"collection":{"items":[{"href":"https://a/video/My Rocket/collection.json",
            "data":[{"nasa_id":"My Rocket","title":"Launch","photographer":"Bill"}],
            "links":[{"href":"https://a/My Rocket~large.jpg","rel":"alternate","render":"image","width":800,"height":450},
                     {"href":"https://a/My Rocket~thumb.jpg","rel":"preview","render":"image","width":300,"height":168},
                     {"href":"https://a/x.vtt","rel":"captions"}]}],"links":[{"rel":"next"}]}}"#,
        );
        assert_eq!(
            films[0].listing,
            "https://a/video/My%20Rocket/collection.json"
        );
        assert_eq!(films[0].thumb, "https://a/My%20Rocket~thumb.jpg");
        assert_eq!(films[0].author, "NASA/Bill");
        let film = nasa_film("http://images-assets.nasa.gov/video/My Rocket/My Rocket~large.mp4");
        assert_eq!(
            film,
            Some(File {
                lines: 1080,
                url: "https://images-assets.nasa.gov/video/My%20Rocket/My%20Rocket~large.mp4"
                    .into()
            })
        );
        assert_eq!(nasa_film("http://a/x.vtt"), None);

        let (photos, more) = items(
            Source::Openverse,
            Kind::Photo,
            r#"{"page_count":2,"results":[
            {"id":"ab","title":"Sea","creator":"Ann","license":"by","license_version":"2.0","url":"https://f/s.jpg","thumbnail":"https://o/t/","foreign_landing_url":"https://f/","width":2000,"height":1500}]}"#,
        );
        assert!(more);
        assert_eq!(photos[0].license, "CC BY 2.0");
    }

    #[test]
    fn a_large_photograph_is_asked_for_smaller() {
        let mut item = Item {
            id: "wikimedia-p-1".into(),
            source: Source::Commons,
            kind: Kind::Photo,
            title: String::new(),
            author: String::new(),
            license: String::new(),
            page: String::new(),
            duration: 0.0,
            width: 9000,
            height: 6000,
            thumb: "https://up/thumb/a/ab/Tau.jpg/500px-Tau.jpg".into(),
            files: vec![File {
                lines: 6000,
                url: "https://up/a/ab/Tau.jpg".into(),
            }],
            listing: String::new(),
        };
        let at = |item: &Item| item.large().expect("a file");
        assert_eq!(at(&item), "https://up/thumb/a/ab/Tau.jpg/3840px-Tau.jpg");
        item.width = 3000;
        assert_eq!(at(&item), "https://up/a/ab/Tau.jpg");
    }

    #[test]
    fn a_papers_photograph_is_had_with_its_page() {
        let answer = r#"{"articles": [
            {"url": "https://bao.vn/a", "title": "Bộ trưởng  thăm Hà Nội", "seendate": "20261104T000000Z",
             "socialimage": "https://bao.vn/a.jpg", "domain": "bao.vn", "language": "Vietnamese"},
            {"url": "https://bao.vn/b", "title": "Again", "socialimage": "https://bao.vn/a.jpg", "domain": "bao.vn"},
            {"url": "https://bao.vn/c", "title": "None", "socialimage": "", "domain": "bao.vn"},
            {"url": "https://bao.vn/d", "title": "Sign", "socialimage": "https://bao.vn/logo.png", "domain": "bao.vn"}
        ]}"#;
        let (items, _) = items(Source::Press, Kind::Photo, answer);
        assert_eq!(items.len(), 1);
        assert_eq!(
            (
                items[0].title.as_str(),
                items[0].page.as_str(),
                items[0].author.as_str()
            ),
            ("Bộ trưởng thăm Hà Nội", "https://bao.vn/a", "bao.vn")
        );
        assert!(!Source::ALL.contains(&Source::Press));
    }

    #[test]
    fn a_file_name_is_one_on_any_system() {
        assert_eq!(file_name("  Biển: \"xanh\" / 50% ... "), "Biển xanh 50");
        assert_eq!(file_name("??"), "footage");
        assert_eq!(file_name(&"a".repeat(200)).len(), 60);
    }

    #[test]
    fn a_shelf_too_busy_is_not_an_empty_one() {
        let said = |text: &str| refused(&serde_json::from_str(text).expect("json"));
        assert_eq!(
            said(
                r#"{"error":{"code":"cirrussearch-too-busy-error","info":"Search is currently too busy."}}"#
            ),
            Some(Trouble::Busy)
        );
        assert_eq!(
            said(r#"{"error":{"code":"badvalue","info":"Unrecognized value"}}"#),
            Some(Trouble::Other("Unrecognized value".into()))
        );
        assert_eq!(said(r#"{"query":{"pages":[]}}"#), None);
    }

    #[test]
    fn a_credit_is_written_once() {
        let folder = std::env::temp_dir().join(format!("concat-credits-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        for _ in 0..2 {
            credit(&folder, "a.mp4", "Ann", "CC BY 4.0", "https://p").expect("writes");
        }
        credit(&folder, "b.mp4", "", "", "https://q").expect("writes");
        let text = std::fs::read_to_string(folder.join(CREDITS)).expect("reads");
        assert_eq!(text.matches("a.mp4").count(), 1);
        assert!(text.contains("Giấy phép: CC BY 4.0") && text.contains("https://q"));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The shelves that take no key, really asked and one thing fetched.
    #[test]
    #[ignore = "asks the network"]
    fn the_open_shelves_answer() {
        let root = std::env::temp_dir().join(format!("concat-stock-{}", std::process::id()));
        let dirs = AppDirs::under(&root);
        for (source, kind) in [
            (Source::Nasa, Kind::Video),
            (Source::Nasa, Kind::Photo),
            (Source::Commons, Kind::Video),
            (Source::Commons, Kind::Photo),
            (Source::Openverse, Kind::Photo),
        ] {
            let mut asked = query(source, kind);
            asked.words = "ocean".into();
            let found = search(&asked);
            let Ok((items, more)) = found else {
                eprintln!("{source:?} {kind:?}: {found:?}");
                continue;
            };
            let item = &items[0];
            eprintln!(
                "{source:?} {kind:?}: {} items, more {more}; {item:?}",
                items.len()
            );
            let small = picture(&dirs, &item.thumb, 240).expect("a picture");
            assert_eq!(small.width(), 240);
            let path = fetch(
                &dirs,
                item,
                480,
                false,
                &AtomicBool::new(false),
                &mut |_, _| {},
            )
            .expect("fetches");
            let summary = crate::media::probe(&path.to_string_lossy()).expect("probes");
            eprintln!("  {} · {:?}", path.display(), summary.duration);
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
