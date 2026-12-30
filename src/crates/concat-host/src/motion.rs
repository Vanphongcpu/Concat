// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Cards that move, laid out as a page and photographed frame by frame by the
//! browser that photographs the papers.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, PoisonError};

use serde_json::{Value, json};

/// How many frames a second, how many on one picture, and how many browsers
/// at once.
const RATE: u32 = 30;
const EACH: u32 = 8;
const HANDS: usize = 4;
/// How large each frame is.
pub const WIDE: u32 = 1920;
/// The same, from top to bottom.
pub const HIGH: u32 = 1080;

const PAGE: &str = include_str!("motion/tam-chu.html");
const SHEET: &str = include_str!("motion/to-khung.html");
const FONTS: [(&str, &[u8]); 3] = [
    (
        "Anton-Regular.ttf",
        include_bytes!("../../concat-text/fonts/Anton-Regular.ttf"),
    ),
    (
        "BeVietnamPro-ExtraBold.ttf",
        include_bytes!("../../concat-text/fonts/BeVietnamPro-ExtraBold.ttf"),
    ),
    (
        "BeVietnamPro-Medium.ttf",
        include_bytes!("../../concat-text/fonts/BeVietnamPro-Medium.ttf"),
    ),
];

/// What is written, by how it is laid out.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Moving {
    /// 5: a photograph seen through the name of a place.
    Place {
        /// What it is called.
        word: String,
        /// What is there.
        under: String,
        /// The part of that which stands out.
        mark: String,
    },
    /// 6: somebody, who they are, and what they said, as on television.
    Speaker {
        /// Who.
        name: String,
        /// What they are.
        role: String,
        /// What they say.
        says: String,
        /// When, before the news at the foot.
        day: String,
        /// What runs along the foot; none for no foot.
        news: Vec<String>,
    },
    /// 7: two against each other: a name and what it holds, twice.
    Sides {
        /// One of them, and what it holds.
        left: (String, String),
        /// The other.
        right: (String, String),
    },
    /// 9: a few things, one blow after another: what leads to it, and itself.
    Beats {
        /// What leads to each, and itself.
        beats: Vec<(String, String)>,
    },
    /// 11: words really said, lit as they are read.
    Quote {
        /// What they say.
        says: String,
        /// The part of that which stands out.
        mark: String,
        /// Who said it.
        by: String,
        /// Where, and when.
        source: String,
    },
}

impl Moving {
    /// Which of the ways it is.
    pub fn kind(&self) -> &'static str {
        match self {
            Moving::Place { .. } => "place",
            Moving::Speaker { .. } => "speaker",
            Moving::Sides { .. } => "sides",
            Moving::Beats { .. } => "beats",
            Moving::Quote { .. } => "quote",
        }
    }

    /// The least photographs it can be shown over.
    pub fn least(&self) -> usize {
        match self {
            Moving::Sides { .. } => 2,
            _ => 1,
        }
    }

    /// The most it has room for.
    pub fn most(&self) -> usize {
        match self {
            Moving::Sides { .. } => 2,
            Moving::Beats { beats } => beats.len().max(1),
            _ => 1,
        }
    }

    /// Everything written on it.
    pub fn told(&self) -> String {
        match self {
            Moving::Place { word, under, .. } => format!("{word} {under}"),
            Moving::Speaker {
                name,
                role,
                says,
                day,
                news,
            } => {
                format!("{name} {role} {says} {day} {}", news.join(" "))
            }
            Moving::Sides { left, right } => {
                format!("{} {}. {} {}", left.0, left.1, right.0, right.1)
            }
            Moving::Beats { beats } => (beats.iter())
                .map(|(lead, main)| format!("{lead} {main}. "))
                .collect(),
            Moving::Quote {
                says, by, source, ..
            } => format!("{says} {by} {source}"),
        }
    }

    /// What is said, and by whom, for when it cannot be made to move: what
    /// somebody is and where it was said do not read as one line.
    pub fn plain(&self) -> String {
        match self {
            Moving::Speaker { name, says, .. } | Moving::Quote { by: name, says, .. } => {
                format!("{name}: {says}")
            }
            other => other.told(),
        }
    }

    /// What has to be read of it: the line that runs along the foot has not.
    pub fn read(&self) -> String {
        match self {
            Moving::Speaker { name, says, .. } => format!("{name} {says}"),
            Moving::Quote { says, .. } => says.clone(),
            other => other.told(),
        }
    }

    /// Whether it has all it needs, no longer than there is room for. What is
    /// too long is not cut: half a sentence is what looked bad before.
    pub fn whole(&self) -> bool {
        let good = |text: &str, most: usize| {
            let count = text.trim().chars().count();
            count > 0 && count <= most
        };
        match self {
            Moving::Place { word, under, .. } => good(word, 14) && good(under, 60),
            Moving::Speaker {
                name, role, says, ..
            } => good(name, 30) && role.chars().count() <= 40 && good(says, 80),
            Moving::Sides { left, right } => [left, right]
                .iter()
                .all(|side| good(&side.0, 14) && good(&side.1, 44)),
            Moving::Beats { beats } => {
                (2..=4).contains(&beats.len())
                    && (beats.iter())
                        .all(|(lead, main)| lead.chars().count() <= 18 && good(main, 22))
            }
            Moving::Quote { says, by, .. } => good(says, 130) && good(by, 50),
        }
    }

    /// As the page reads it.
    fn data(&self, seconds: f64, photos: &[String]) -> Value {
        let mut told = match self {
            Moving::Place { word, under, mark } => {
                json!({"kieu": 5, "chu": word, "duoi": under, "nhan": mark})
            }
            Moving::Speaker {
                name,
                role,
                says,
                day,
                news,
            } => {
                json!({"kieu": 6, "ten": name, "chuc": role, "cau": says, "ngay": day, "tin": news})
            }
            Moving::Sides { left, right } => json!({
                "kieu": 7,
                "trai": {"ten": left.0, "cau": left.1},
                "phai": {"ten": right.0, "cau": right.1},
            }),
            Moving::Beats { beats } => {
                let beats: Vec<Value> = (beats.iter())
                    .map(|(lead, main)| json!({"truoc": lead, "y": main}))
                    .collect();
                json!({"kieu": 9, "nhip": beats})
            }
            Moving::Quote {
                says,
                mark,
                by,
                source,
            } => {
                json!({"kieu": 11, "cau": says, "nhan": mark, "ai": by, "nguon": source})
            }
        };
        told["dai"] = json!(seconds);
        told["anh"] = json!(photos);
        told
    }
}

/// One of the browsers that may be open: each takes some three hundred
/// megabytes, and six scenes are cut at a time.
struct Turn;

static OPEN: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

impl Turn {
    /// Waits for one to be free.
    fn taken() -> Turn {
        let open = OPEN.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut open = (OPEN.1)
            .wait_while(open, |open| *open >= HANDS)
            .unwrap_or_else(PoisonError::into_inner);
        *open += 1;
        Turn
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        *OPEN.0.lock().unwrap_or_else(PoisonError::into_inner) -= 1;
        OPEN.1.notify_one();
    }
}

/// Photographs every frame of it in `folder`. Gives what ffmpeg is to read,
/// and the graph from that to `[out]`.
pub fn film(
    folder: &Path,
    browser: &Path,
    card: &Moving,
    photos: &[PathBuf],
    seconds: f64,
    lines: u32,
    stop: &AtomicBool,
) -> Result<(Vec<OsString>, String), String> {
    if photos.len() < card.least() {
        return Err("there are too few photographs for it".to_owned());
    }
    let told = |error: std::io::Error| error.to_string();
    for (name, font) in FONTS {
        std::fs::write(folder.join(name), font).map_err(told)?;
    }
    let mut names = Vec::new();
    for (nth, photo) in photos.iter().enumerate() {
        // The browser looks at what is in it, not at what it is called.
        let name = format!("a{nth}.jpg");
        std::fs::copy(photo, folder.join(&name)).map_err(told)?;
        names.push(name);
    }
    // Nothing in it can end the script it stands in.
    let data = card
        .data(seconds, &names)
        .to_string()
        .replace('<', "\\u003c");
    std::fs::write(
        folder.join("tam-chu-ve.html"),
        PAGE.replacen("__DU_LIEU__", &data, 1),
    )
    .map_err(told)?;
    let sheet = folder.join("to-khung.html");
    std::fs::write(&sheet, SHEET).map_err(told)?;

    let frames = (seconds * f64::from(RATE)).ceil().max(1.0) as u32;
    let count = frames.div_ceil(EACH) as usize;
    let next = AtomicUsize::new(0);
    let failed = AtomicBool::new(false);
    let one = |nth: usize| {
        let to = folder.join(format!("to{nth:03}.jpg"));
        let part = format!("#tu={}&so={EACH}&nhip={RATE}", nth as u32 * EACH);
        let _turn = Turn::taken();
        crate::drawn::photographed_at(browser, &sheet, &part, (WIDE, HIGH * EACH), 1, &to, stop)
    };
    std::thread::scope(|scope| {
        let hands: Vec<_> = (0..HANDS.min(count))
            .map(|_| {
                scope.spawn(|| {
                    loop {
                        let nth = next.fetch_add(1, Ordering::Relaxed);
                        if nth >= count || failed.load(Ordering::Relaxed) {
                            return Ok(());
                        }
                        // Once more where the browser did not come up.
                        if let Err(why) = one(nth).or_else(|_| one(nth)) {
                            failed.store(true, Ordering::Relaxed);
                            return Err(why);
                        }
                    }
                })
            })
            .collect();
        hands
            .into_iter()
            .map(|hand| {
                hand.join()
                    .unwrap_or_else(|_| Err("a browser's thread died".to_owned()))
            })
            .collect::<Result<Vec<()>, String>>()
    })?;

    let inputs = vec![
        "-framerate".into(),
        format!("{RATE}/{EACH}").into(),
        "-i".into(),
        folder.join("to%03d.jpg").into(),
    ];
    let filter = format!(
        "[0]untile=1x{EACH},scale=-2:{}:out_color_matrix=bt709:out_range=tv,format=yuv420p[out]",
        lines / 2 * 2
    );
    Ok((inputs, filter))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_too_long_is_not_cut() {
        let quote = |says: &str| Moving::Quote {
            says: says.into(),
            mark: String::new(),
            by: "A".into(),
            source: String::new(),
        };
        assert!(quote("một câu ngắn").whole());
        assert!(!quote(&"dài ".repeat(60)).whole());
    }

    #[test]
    fn two_sides_need_two_photographs() {
        let side = |name: &str| (name.to_owned(), "một câu".to_owned());
        let card = Moving::Sides {
            left: side("A"),
            right: side("B"),
        };
        assert_eq!((card.least(), card.most()), (2, 2));
        let none = AtomicBool::new(false);
        let one = [PathBuf::from("a.jpg")];
        assert!(
            film(
                Path::new("."),
                Path::new("."),
                &card,
                &one,
                4.0,
                1080,
                &none
            )
            .is_err()
        );
    }

    #[test]
    fn the_page_has_one_place_for_what_is_told() {
        assert_eq!(PAGE.matches("__DU_LIEU__").count(), 1);
    }

    #[test]
    fn what_will_not_move_is_said_by_whom_and_no_more() {
        let speaker = Moving::Speaker {
            name: "Lan".into(),
            role: "Bộ trưởng".into(),
            says: "sẽ xong trong năm nay".into(),
            day: "23/12".into(),
            news: vec!["tin khác".into()],
        };
        assert_eq!(speaker.plain(), "Lan: sẽ xong trong năm nay");
        // However many are drawn at a time, no more browsers than so many.
        let most = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..HANDS * 3 {
                scope.spawn(|| {
                    let _turn = Turn::taken();
                    let open = *OPEN.0.lock().expect("not poisoned");
                    most.fetch_max(open, Ordering::Relaxed);
                    std::thread::sleep(std::time::Duration::from_millis(5));
                });
            }
        });
        assert!((1..=HANDS).contains(&most.load(Ordering::Relaxed)));
    }
}
