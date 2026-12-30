// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use super::*;

/// The Vietnamese pack: what every test here is of.
const VI: &Pack = &PACKS[0];

#[test]
fn names_are_runs_of_capitals_that_begin_no_sentence() {
    let text = "Cuối tuần qua, cố vấn Mike Waltz gặp ông Trump tại Washington. Hội đồng họp. \
                Phía Đỗ Hùng Việt nói với Marco Rubio, Nhà Trắng và Đại sứ: Tây Bán Cầu của Mỹ.";
    assert_eq!(
        names(text, "vi"),
        [
            "Mike Waltz",
            "Trump",
            "Washington",
            "Đỗ Hùng Việt",
            "Marco Rubio",
            "Nhà Trắng",
            "Bán Cầu",
        ]
    );
    assert_eq!(names("Kruger mở cửa. Mọi người vui.", "vi"), ["Kruger"]);
    assert!(names("", "vi").is_empty() && names("... — \"\"", "vi").is_empty());
}

#[test]
fn a_syllable_of_vietnamese_is_told_from_a_foreign_word() {
    for word in [
        "Hội", "Đại", "Mọi", "nghiêng", "quốc", "gì", "khuya", "Uyên", "yêu", "thuở",
    ] {
        assert!(is_syllable(word), "{word}");
    }
    for word in [
        "Trump", "Rubio", "Mike", "Waltz", "Moscow", "Biden", "Israel",
    ] {
        assert!(!is_syllable(word), "{word}");
    }
}

#[test]
fn an_id_names_the_version_in_use_or_one_of_them() {
    let of = |id| asked(id).map(|(pack, mark)| (pack.id, mark));
    assert_eq!(of("tinyasr-vi"), Some(("tinyasr-vi", None)));
    assert_eq!(of("tinyasr-vi@00ff"), Some(("tinyasr-vi", Some("00ff"))));
    assert_eq!(of("tinyasr-vie"), None);
    assert_eq!(of("small"), None);
}

/// What a row added to the table must have right.
#[test]
fn every_pack_is_whole() {
    let mut ids = std::collections::HashSet::new();
    for pack in PACKS {
        assert!(ids.insert(pack.id) && pack.id.starts_with("tinyasr-"));
        assert!(!pack.id.contains('@'));
        assert_eq!(pack.model.id, format!("tinyasr-{}", pack.file));
        assert_eq!(pack.commit().len(), 40, "{}: pinned to a commit", pack.id);
        assert!(pack.model.upstream.ends_with(pack.file));
        assert_eq!(pack.model.sha256.len(), 64);
        assert!(!pack.languages.is_empty() && !pack.covers("xx"));
        for language in pack.languages {
            let known = crate::transcribe::LANGUAGES;
            assert!(known.iter().any(|(code, _)| code == language), "{language}");
        }
        let said: Vec<(f64, String)> = serde_json::from_str(pack.said).expect("its words");
        assert!(said.len() >= 5 && !pack.sample.is_empty());
    }
}

/// In another language one capital is enough, but for a sentence's first.
#[test]
fn names_in_another_language_go_by_the_capital_alone() {
    let text = "Yesterday Mike Waltz met Lee in Seoul. Then he left.";
    assert_eq!(names(text, "en"), ["Mike Waltz", "Lee", "Seoul"]);
}

#[test]
fn the_sample_said_right_has_no_mark_against_it() {
    let said: Vec<(f64, String)> = serde_json::from_str(VI.said).expect("the sample's words");
    let words = heard(&said, 0.0, 0);
    let right = marks(VI, &words);
    assert_eq!(right.wrong, 0);
    assert!(right.out < 0.01, "{right:?}");
    let late = marks(VI, &heard(&said, 0.3, 4));
    assert_eq!(late.wrong, 4);
    assert!((late.out - 0.3).abs() < 0.01, "{late:?}");
    assert_eq!(marks(VI, &[]).out, f64::MAX);
}

/// The sample as heard `late` seconds late, `wrong` words of it wrong.
fn heard(said: &[(f64, String)], late: f64, wrong: usize) -> Vec<Word> {
    let mut words = Vec::new();
    for (at, text) in said {
        for (nth, word) in text.split_whitespace().enumerate() {
            let start = at + late + nth as f64 * 0.1;
            words.push(Word {
                start,
                end: start + 0.1,
                text: word.to_owned(),
                confidence: 1.0,
                keyword: false,
            });
        }
    }
    let step = words.len() / wrong.max(1);
    for nth in 0..wrong {
        words[nth * step + 3].text = "sai".into();
    }
    words
}

fn packed(inside: &[u8]) -> Vec<u8> {
    let mut to = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    to.write_all(inside).expect("packed");
    to.finish().expect("packed")
}

fn digest(bytes: &[u8]) -> String {
    let at = std::env::temp_dir().join(format!(
        "concat-tinyasr-digest-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::write(&at, bytes).expect("written");
    // The digest is told by the refusal of a wrong one.
    let why = concat_host::models::verify(&at, "0").expect_err("not it");
    let _ = std::fs::remove_file(&at);
    why.rsplit(' ').next().expect("a digest").to_owned()
}

/// A server that has `file` as the newest version, saying it is `sha256`.
/// What was asked of it is kept.
fn serves(file: Vec<u8>, sha256: String) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let home = format!("http://{}", listener.local_addr().expect("an address"));
    let asked = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&asked);
    std::thread::spawn(move || {
        for talk in listener.incoming() {
            let Ok(mut talk) = talk else { return };
            let mut head = Vec::new();
            let mut byte = [0];
            while !head.ends_with(b"\r\n\r\n") && talk.read(&mut byte).is_ok_and(|read| read == 1) {
                head.push(byte[0]);
            }
            let head = String::from_utf8_lossy(&head).into_owned();
            let line = head.lines().next().unwrap_or_default().to_owned();
            let is_head = line.starts_with("HEAD");
            kept.lock().expect("held").push(line);
            let answer = if is_head {
                format!(
                    "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/x\r\nx-repo-commit: {}\r\n\
                     x-linked-etag: \"{sha256}\"\r\nx-linked-size: {}\r\nContent-Length: 0\r\n\
                     Connection: close\r\n\r\n",
                    "ab".repeat(20),
                    file.len()
                )
            } else {
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    file.len()
                )
            };
            let _ = talk.write_all(answer.as_bytes());
            if !is_head {
                let _ = talk.write_all(&file);
            }
        }
    });
    (home, asked)
}

/// A folder with a version in use, as a download would leave it.
struct Place {
    dirs: AppDirs,
    at: PathBuf,
}

impl Place {
    fn new(tag: &str) -> Place {
        let at = std::env::temp_dir().join(format!(
            "concat-tinyasr-{tag}-{}-thư mục",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&at);
        let dirs = AppDirs::under(&at);
        std::fs::create_dir_all(folder(&dirs, VI)).expect("a folder");
        std::fs::write(vad(&dirs), b"vad").expect("written");
        let file = packed(b"TZF7 the first");
        let gz = folder(&dirs, VI).join("first.part");
        std::fs::write(&gz, &file).expect("written");
        let version = unpacked(&dirs, VI, &gz, &"cd".repeat(20), &digest(&file)).expect("unpacked");
        let state = State {
            now: Some(version),
            ..State::default()
        };
        state.keep(&dirs, VI).expect("kept");
        assert!(installed(&dirs, VI));
        Place { dirs, at }
    }

    /// Asked after a newer version, the one in use hearing the sample with
    /// `now` words wrong and the newer as `new` says.
    fn look(&self, home: &str, now: usize, new: Result<(usize, f64), &str>) -> Result<News, Halt> {
        let said: Vec<(f64, String)> = serde_json::from_str(VI.said).expect("the sample's words");
        let in_use = VI.id_of(&State::read(&self.dirs, VI).now.expect("one in use"));
        let mut hear = |id: &str, sample: &Path| {
            assert!(sample.is_file());
            if id == in_use {
                return Ok(heard(&said, 0.1, now));
            }
            let (wrong, late) = new.map_err(|why| Halt::Failed(why.to_owned()))?;
            Ok(heard(&said, late, wrong))
        };
        look(&self.dirs, VI, home, &mut hear, &AtomicBool::new(false))
    }

    fn versions(&self) -> usize {
        std::fs::read_dir(folder(&self.dirs, VI))
            .expect("a folder")
            .filter(|entry| entry.as_ref().is_ok_and(|entry| entry.path().is_dir()))
            .count()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.at);
    }
}

#[test]
fn the_version_in_use_is_not_fetched_again() {
    let place = Place::new("same");
    let file = packed(b"TZF7 the first");
    let (home, asked) = serves(file.clone(), digest(&file));
    assert_eq!(place.look(&home, 5, Ok((5, 0.1))), Ok(News::None));
    let asked = asked.lock().expect("held").clone();
    assert_eq!(asked.len(), 1);
    assert!(asked[0].starts_with("HEAD "), "{asked:?}");
    let state = State::read(&place.dirs, VI);
    assert_eq!(state.looked, Some(concat_host::shop::today()));
}

#[test]
fn a_better_version_waits_for_a_yes_and_can_be_gone_back_from() {
    let place = Place::new("better");
    let first = State::read(&place.dirs, VI).now;
    let file = packed(b"TZF7 the second");
    let (home, asked) = serves(file.clone(), digest(&file));
    let news = place.look(&home, 6, Ok((4, 0.1)));
    let Ok(News::Better(offer)) = news else {
        panic!("{news:?}")
    };
    assert_eq!((offer.now.wrong, offer.new.wrong), (6, 4));
    // Nothing changes by itself, and asking again fetches nothing again.
    assert_eq!(State::read(&place.dirs, VI).now, first);
    assert!(matches!(
        place.look(&home, 6, Ok((4, 0.1))),
        Ok(News::Better(_))
    ));
    let fetched = |asked: &Mutex<Vec<String>>| {
        let asked = asked.lock().expect("held");
        asked.iter().filter(|line| line.starts_with("GET")).count()
    };
    assert_eq!(fetched(&asked), 1);

    accept(&place.dirs, VI).expect("taken");
    let state = State::read(&place.dirs, VI);
    assert_eq!(state.now, Some(offer.version));
    assert_eq!(state.before, first);
    assert!(installed(&place.dirs, VI));

    assert_eq!(back(&place.dirs, VI), Ok(true));
    let state = State::read(&place.dirs, VI);
    assert_eq!((state.now, state.before), (first, None));
    assert!(installed(&place.dirs, VI));
    assert_eq!(place.versions(), 1);
    // The one left is not offered again, and there is none further back.
    assert_eq!(place.look(&home, 6, Ok((4, 0.1))), Ok(News::None));
    assert_eq!(back(&place.dirs, VI), Ok(false));
}

#[test]
fn a_version_put_off_is_not_asked_about_again() {
    let place = Place::new("later");
    let file = packed(b"TZF7 the second");
    let (home, _) = serves(file.clone(), digest(&file));
    assert!(matches!(
        place.look(&home, 6, Ok((6, 0.1))),
        Ok(News::Better(_))
    ));
    put_off(&place.dirs, VI).expect("put off");
    assert_eq!(place.look(&home, 6, Ok((6, 0.1))), Ok(News::None));
    assert_eq!(place.versions(), 1);
}

#[test]
fn a_version_that_hears_worse_or_cannot_be_read_is_left_alone() {
    for (tag, new, news) in [
        ("words", Ok((7, 0.1)), News::Worse),
        ("late", Ok((3, 0.4)), News::Worse),
        ("shape", Err("tzf: bad magic"), News::Unreadable),
    ] {
        let place = Place::new(tag);
        let first = State::read(&place.dirs, VI).now;
        let file = packed(b"TZF9 the second");
        let (home, _) = serves(file.clone(), digest(&file));
        assert_eq!(place.look(&home, 6, new), Ok(news));
        assert_eq!(State::read(&place.dirs, VI).now, first);
        assert_eq!(place.versions(), 1);
        // Said once.
        assert_eq!(place.look(&home, 6, new), Ok(News::None));
    }
}

#[test]
fn a_torn_file_and_a_dead_line_change_nothing() {
    let place = Place::new("torn");
    let before = State::read(&place.dirs, VI);
    let (home, _) = serves(packed(b"TZF7 other bytes"), "0f".repeat(32));
    assert!(matches!(
        place.look(&home, 6, Ok((1, 0.0))),
        Err(Halt::Failed(_))
    ));
    let after = State::read(&place.dirs, VI);
    assert_eq!((&after.now, &after.offer), (&before.now, &before.offer));
    assert!(after.refused.is_empty(), "it is tried again another day");
    assert_eq!(place.versions(), 1);
    assert!(place.look("http://127.0.0.1:1", 6, Ok((1, 0.0))).is_err());
    assert!(installed(&place.dirs, VI));
}

#[test]
fn packed_anew_and_the_same_inside_is_not_asked_about() {
    let place = Place::new("again");
    let mut file = packed(b"TZF7 the first");
    // An empty member after the first: another digest, the same weights.
    file.extend(packed(b""));
    let (home, _) = serves(file.clone(), digest(&file));
    assert_eq!(place.look(&home, 6, Ok((1, 0.0))), Ok(News::None));
    assert_eq!(place.versions(), 1);
}

#[test]
fn a_version_that_fails_at_work_goes_back_to_the_one_before() {
    let place = Place::new("fails");
    assert!(!failed(&place.dirs, VI));
    let first = State::read(&place.dirs, VI).now;
    let file = packed(b"TZF7 the second");
    let (home, _) = serves(file.clone(), digest(&file));
    assert!(matches!(
        place.look(&home, 6, Ok((4, 0.1))),
        Ok(News::Better(_))
    ));
    accept(&place.dirs, VI).expect("taken");
    assert!(failed(&place.dirs, VI));
    assert_eq!(State::read(&place.dirs, VI).now, first);
    assert!(told_back(&place.dirs, VI));
    assert!(!told_back(&place.dirs, VI), "said once");
}

#[test]
fn a_model_cut_short_is_not_installed_and_says_so() {
    let place = Place::new("cut");
    let now = State::read(&place.dirs, VI).now.expect("one in use");
    std::fs::write(weights(&place.dirs, VI, &now), b"TZF7").expect("written");
    assert!(!installed(&place.dirs, VI));
    let why = TinyAsr::open(&place.dirs, VI, None, None, 1)
        .err()
        .expect("refused");
    assert!(why.starts_with(FAILED));
    delete(&place.dirs, VI).expect("removed");
    assert!(!installed(&place.dirs, VI));
}

/// The real model on the five long readings `docs/tinyasr` measures by.
/// CONCAT_TINY_HOME is a folder with `vi.tzf.gz` and `silero_vad.onnx.gz`,
/// and `dai/bai*.wav` beside their `.json`; what is heard goes to `kq/`.
#[test]
#[ignore = "needs the model and the readings"]
fn the_readings_are_heard() {
    use crate::transcribe::{TranscribeRequest, Transcriber};
    let home = PathBuf::from(std::env::var("CONCAT_TINY_HOME").expect("a folder"));
    let tag = std::env::var("CONCAT_TINY_TAG").unwrap_or_else(|_| "tiny".into());
    let dirs = AppDirs::under(&home.join("nhà"));
    let dir = folder(&dirs, VI);
    std::fs::create_dir_all(&dir).expect("a folder");
    unpack(&home.join("silero_vad.onnx.gz"), &vad(&dirs)).expect("unpacked");
    let version = unpacked(
        &dirs,
        VI,
        &home.join("vi.tzf.gz"),
        VI.commit(),
        VI.model.sha256,
    )
    .expect("unpacked");
    let state = State {
        now: Some(version),
        ..State::default()
    };
    state.keep(&dirs, VI).expect("kept");
    let transcriber = Transcriber::new();
    let hear = |path: &Path, seconds: f64, hints: Vec<String>| {
        let request = TranscribeRequest {
            path: path.to_string_lossy().into_owned(),
            audio_stream: None,
            source_start: 0.0,
            window: seconds,
            model_id: VI.id.into(),
            language: Some("vi".into()),
            hints,
        };
        let heard = transcriber
            .transcribe(&dirs, &request, |_| {})
            .expect("heard");
        heard
            .into_iter()
            .flat_map(|one| one.words)
            .collect::<Vec<Word>>()
    };
    let sample = home.join("mau.mp3");
    std::fs::write(&sample, VI.sample).expect("written");
    println!("sample: {:?}", marks(VI, &hear(&sample, 80.0, Vec::new())));
    for nth in 0..5 {
        let wav = home.join(format!("dai/bai{nth}.wav"));
        let said = std::fs::read(wav.with_extension("json")).expect("its words");
        let said: serde_json::Value = serde_json::from_slice(&said).expect("its words");
        let texts: Vec<&str> = (said["cau"].as_array().expect("sentences").iter())
            .map(|one| one["raw"].as_str().expect("words"))
            .collect();
        let hints = match std::env::var_os("CONCAT_TINY_NAMES") {
            Some(_) => names(&texts.join(" "), "vi"),
            None => Vec::new(),
        };
        let started = std::time::Instant::now();
        let words = hear(&wav, said["dai"].as_f64().expect("a length"), hints);
        let took = started.elapsed().as_secs_f64();
        let words: Vec<(f64, String)> =
            words.into_iter().map(|one| (one.start, one.text)).collect();
        let at = concat_host::script::timed(&texts, &words);
        let told = serde_json::json!({"giay": took, "tu": words, "gio": at});
        std::fs::write(
            home.join(format!("kq/{tag}-bai{nth}.json")),
            told.to_string(),
        )
        .expect("written");
        println!("bai{nth}: {took:.1} s, {} words", words.len());
    }
}
