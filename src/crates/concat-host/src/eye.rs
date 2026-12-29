// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! How like some words a picture is, told on this machine.
//!
//! SigLIP 2 puts a picture and a line of English in one space; how near they
//! are says whether the one is of the other. It tells a harbour from a
//! kitchen and no minister from another, so it leaves out what is plainly
//! something else before anybody is asked, and stands in where nobody
//! answers. It is fetched once, some four hundred megabytes, while the rest
//! goes on; nothing waits for it, and all works without it.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use concat_core::Frame;
use concat_core::Halt;
use concat_infer::ort;
use concat_infer::{Options, Shared};
use tokenizers::Tokenizer;

use crate::dirs::AppDirs;

/// As near as a right picture is nineteen times in twenty, and a wrong one
/// is one time in seven.
pub const LIKE: f32 = 0.05;
/// So far that hardly a right one is.
pub const UNLIKE: f32 = 0.02;

/// So alike that two pictures are of one scene: the same room, the same people
/// at the same desk, the same place from beside. Measured on 234 photographs
/// of papers and archives; what was as alike and was not it were faces of men
/// in suits before a flag, who are told apart by their names.
pub const ONE_SCENE: f32 = 0.62;
/// So alike that they are one picture, though others are said to be in it.
pub const ONE_PICTURE: f32 = 0.75;

/// What every picture has in common to it, taken away before two are held
/// against each other: the mean of those photographs.
const MEAN: &[u8] = include_bytes!("../assets/look-mean.f32");

/// What some pictures of one scene came to.
#[derive(Clone, Debug, Default)]
pub struct Look(Vec<Vec<f32>>);

impl Look {
    /// How alike the two are: how near the middling one of these pictures is
    /// to whichever of the other's is the nearest. One moment in common does
    /// not make two scenes one.
    pub fn alike(&self, other: &Look) -> f32 {
        let mut near: Vec<f32> = (self.0.iter())
            .filter_map(|one| {
                (other.0.iter())
                    .map(|two| one.iter().zip(two).map(|(a, b)| a * b).sum::<f32>())
                    .max_by(f32::total_cmp)
            })
            .collect();
        near.sort_by(f32::total_cmp);
        near.get(near.len() / 2).copied().unwrap_or(0.0)
    }
}

/// How wide and high a picture is to it, and how many tokens a line is.
const SIDE: usize = 224;
const TOKENS: usize = 64;

struct Part {
    file: &'static str,
    upstream: &'static str,
    bytes: u64,
    sha256: &'static str,
}

/// SigLIP 2, base, 224: Google's, under Apache-2.0.
const PARTS: [Part; 3] = [
    Part {
        file: "siglip2-base-224-vision.int8.onnx",
        upstream: "https://huggingface.co/onnx-community/siglip2-base-patch16-224-ONNX/resolve/dedd1e35000301332db9d8d769b3c0f9d5af72ad/onnx/vision_model_int8.onnx",
        bytes: 94_553_333,
        sha256: "0dd31785a2713f1113ef2272472165c69d580473dae38d7b47568ac587795e70",
    },
    Part {
        file: "siglip2-base-224-text.int8.onnx",
        upstream: "https://huggingface.co/onnx-community/siglip2-base-patch16-224-ONNX/resolve/dedd1e35000301332db9d8d769b3c0f9d5af72ad/onnx/text_model_int8.onnx",
        bytes: 283_438_275,
        sha256: "3a0603d3a00c05a80a6ded4743c16aaac7b1e62cdcc7e362e7ce418659b96400",
    },
    Part {
        file: "siglip2-base-224-tokenizer.json",
        upstream: "https://huggingface.co/onnx-community/siglip2-base-patch16-224-ONNX/resolve/dedd1e35000301332db9d8d769b3c0f9d5af72ad/tokenizer.json",
        bytes: 34_363_039,
        sha256: "cb9140fae3ac5122c972d37adf83e1248471a38147ad76f8215c8872c6fd8322",
    },
];

fn place(dirs: &AppDirs, part: &Part) -> PathBuf {
    dirs.data.join("look-models").join(part.file)
}

/// Fetches what is not here yet; what was left half is gone on with.
pub fn fetch(dirs: &AppDirs, stop: &AtomicBool) -> Result<(), Halt> {
    // A test on this machine fetches nothing.
    if crate::stock::on_test().is_some() {
        return Ok(());
    }
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    for part in &PARTS {
        let path = place(dirs, part);
        if path.is_file() {
            continue;
        }
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)
                .map_err(|error| Halt::Failed(format!("{}: {error}", folder.display())))?;
        }
        let partial = path.with_extension("part");
        crate::models::fetch(
            part.file,
            part.upstream,
            &partial,
            part.bytes,
            part.sha256,
            stop,
            &mut |_, _| {},
        )?;
        std::fs::rename(&partial, &path)
            .map_err(|error| Halt::Failed(format!("{}: {error}", path.display())))?;
    }
    Ok(())
}

/// The model, open.
pub struct Eye {
    vision: Shared,
    text: Shared,
    tokens: Tokenizer,
    /// What lines came to.
    lines: Mutex<HashMap<String, Vec<f32>>>,
}

/// The model, where it is here and opens; it is opened once.
pub fn open(dirs: &AppDirs) -> Option<Arc<Eye>> {
    static OPEN: Mutex<Option<Arc<Eye>>> = Mutex::new(None);
    static BROKEN: OnceLock<()> = OnceLock::new();
    if BROKEN.get().is_some() || PARTS.iter().any(|part| !place(dirs, part).is_file()) {
        return None;
    }
    let mut held = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
    if held.is_none() {
        match load(dirs) {
            Ok(eye) => *held = Some(Arc::new(eye)),
            Err(why) => {
                log::warn!("eye: it would not open, and is done without: {why}");
                let _ = BROKEN.set(());
            }
        }
    }
    held.clone()
}

fn load(dirs: &AppDirs) -> Result<Eye, String> {
    let options = Options::cpu((concat_infer::threads() / 2).max(1));
    let model = |part: &Part| concat_infer::cached(&place(dirs, part), options, &mut || {});
    Ok(Eye {
        vision: model(&PARTS[0])?,
        text: model(&PARTS[1])?,
        tokens: Tokenizer::from_file(place(dirs, &PARTS[2])).map_err(|error| error.to_string())?,
        lines: Mutex::default(),
    })
}

impl Eye {
    /// How like `words` the likest of `pictures` is. None where it cannot
    /// say: it knows English far better than anything else.
    pub fn likeness(&self, pictures: &[&Frame], words: &str) -> Option<f32> {
        let words = words.trim().to_lowercase();
        if words.is_empty() || !words.is_ascii() {
            return None;
        }
        let line = self.line(&words)?;
        (pictures.iter())
            .filter_map(|picture| self.picture(picture))
            .map(|picture| picture.iter().zip(&line).map(|(a, b)| a * b).sum())
            .max_by(f32::total_cmp)
    }

    /// What `pictures` of one scene look like, to be held against others: the
    /// first, the last and the one between.
    pub fn look(&self, pictures: &[&Frame]) -> Look {
        let last = pictures.len().saturating_sub(1);
        let mut places = vec![0, last / 2, last];
        places.dedup();
        Look(
            (places.into_iter())
                .filter_map(|at| self.picture(pictures.get(at)?))
                .filter_map(own)
                .collect(),
        )
    }

    fn line(&self, words: &str) -> Option<Vec<f32>> {
        let held = || self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(line) = held().get(words) {
            return Some(line.clone());
        }
        let told = self.tokens.encode(words, true).ok()?;
        let ids = laid(told.get_ids());
        let input = ort::value::Tensor::from_array((vec![1, TOKENS], ids)).ok()?;
        let line = pooled(&self.text, "input_ids", input.into_dyn())?;
        held().insert(words.to_owned(), line.clone());
        Some(line)
    }

    fn picture(&self, frame: &Frame) -> Option<Vec<f32>> {
        let input = small(frame)?;
        let input = ort::value::Tensor::from_array((vec![1, 3, SIDE, SIDE], input)).ok()?;
        pooled(&self.vision, "pixel_values", input.into_dyn())
    }
}

/// A picture less what all have in common.
fn own(mut picture: Vec<f32>) -> Option<Vec<f32>> {
    let mean = (MEAN.chunks_exact(4)).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    if picture.len() * 4 != MEAN.len() {
        return None;
    }
    (picture.iter_mut().zip(mean)).for_each(|(one, mean)| *one -= mean);
    let length = picture.iter().map(|one| one * one).sum::<f32>().sqrt();
    (length > 0.0).then(|| {
        picture.iter_mut().for_each(|one| *one /= length);
        picture
    })
}

/// Tokens as the model was taught on them: an end, and nought after it.
fn laid(ids: &[u32]) -> Vec<i64> {
    const END: i64 = 1;
    let mut laid: Vec<i64> = (ids.iter().map(|id| i64::from(*id)))
        .take_while(|id| *id != 0 && *id != END)
        .take(TOKENS - 1)
        .collect();
    laid.push(END);
    laid.resize(TOKENS, 0);
    laid
}

fn pooled(model: &Shared, name: &str, input: ort::value::DynValue) -> Option<Vec<f32>> {
    let mut model = model.lock().unwrap_or_else(PoisonError::into_inner);
    let ran = model.run(|session| {
        let fail = |error: ort::Error| error.to_string();
        let outputs = session.run(ort::inputs![name => &input]).map_err(fail)?;
        let pooled = outputs
            .get("pooler_output")
            .ok_or_else(|| "no pooler_output".to_owned())?;
        let (_, data) = pooled.try_extract_tensor::<f32>().map_err(fail)?;
        Ok(data.to_vec())
    });
    let mut found = match ran {
        Ok(found) => found,
        Err(why) => {
            log::warn!("eye: it told nothing: {why}");
            return None;
        }
    };
    let length = found.iter().map(|one| one * one).sum::<f32>().sqrt();
    if length <= 0.0 || !length.is_finite() {
        return None;
    }
    found.iter_mut().for_each(|one| *one /= length);
    Some(found)
}

/// A picture brought to the size, one colour after another, `-1..=1`.
fn small(frame: &Frame) -> Option<Vec<f32>> {
    let (wide, high) = (frame.width() as usize, frame.height() as usize);
    let pixels = frame.pixels();
    if wide == 0 || high == 0 || pixels.len() != wide * high * 4 {
        return None;
    }
    let (across, down) = (shares(wide), shares(high));
    // Along the rows first, and then those down.
    let mut rows = vec![0f32; high * SIDE * 3];
    for y in 0..high {
        for (x, (from, parts)) in across.iter().enumerate() {
            for (nth, part) in parts.iter().enumerate() {
                let at = (y * wide + from + nth) * 4;
                for colour in 0..3 {
                    rows[(y * SIDE + x) * 3 + colour] += f32::from(pixels[at + colour]) * part;
                }
            }
        }
    }
    let mut out = vec![0f32; 3 * SIDE * SIDE];
    for (y, (from, parts)) in down.iter().enumerate() {
        for x in 0..SIDE {
            for colour in 0..3 {
                let sum: f32 = (parts.iter().enumerate())
                    .map(|(nth, part)| rows[((from + nth) * SIDE + x) * 3 + colour] * part)
                    .sum();
                out[(colour * SIDE + y) * SIDE + x] = sum / 127.5 - 1.0;
            }
        }
    }
    Some(out)
}

/// For each place of the small one, where in `long` it is made from and how
/// much each there counts.
fn shares(long: usize) -> Vec<(usize, Vec<f32>)> {
    let step = long as f32 / SIDE as f32;
    let reach = step.max(1.0);
    (0..SIDE)
        .map(|nth| {
            let middle = (nth as f32 + 0.5) * step;
            let from = (middle - reach).floor().max(0.0) as usize;
            let to = ((middle + reach).ceil() as usize).min(long);
            let mut parts: Vec<f32> = (from..to)
                .map(|at| (1.0 - (at as f32 + 0.5 - middle).abs() / reach).max(0.0))
                .collect();
            let all: f32 = parts.iter().sum();
            parts.iter_mut().for_each(|part| *part /= all.max(1e-6));
            (from, parts)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_ends_once_and_is_filled_up() {
        let line = laid(&[5, 6, 1, 0, 0]);
        assert_eq!(&line[..4], [5, 6, 1, 0]);
        assert_eq!(line.len(), TOKENS);
        let long = laid(&[7; 200]);
        assert_eq!((long.len(), long[TOKENS - 1]), (TOKENS, 1));
    }

    #[test]
    fn a_picture_of_one_colour_stays_it() {
        for (wide, high) in [(480, 270), (100, 60)] {
            let pixels: Vec<u8> = (0..wide * high).flat_map(|_| [255, 0, 0, 255]).collect();
            let small =
                small(&Frame::from_rgba(wide, high, pixels).expect("a frame")).expect("a picture");
            let (red, rest) = small.split_at(SIDE * SIDE);
            assert!(red.iter().all(|one| (one - 1.0).abs() < 1e-3));
            assert!(rest.iter().all(|one| (one + 1.0).abs() < 1e-3));
        }
    }

    #[test]
    fn one_moment_in_common_does_not_make_two_scenes_one() {
        let (a, b) = (vec![1.0, 0.0], vec![0.0, 1.0]);
        let room = Look(vec![a.clone(), a.clone(), a.clone()]);
        assert!(room.alike(&Look(vec![a.clone(), a.clone(), b.clone()])) > 0.99);
        assert!(Look(vec![b.clone(), b.clone(), a.clone()]).alike(&room) < 0.01);
        assert_eq!(Look::default().alike(&room), 0.0);
    }

    /// With the model itself, where `CONCAT_EYE` is a folder with `data`'s
    /// `look-models` and a `cat.jpg`.
    #[test]
    fn a_cat_is_a_cat() {
        let Ok(root) = std::env::var("CONCAT_EYE") else {
            return;
        };
        let root = PathBuf::from(root);
        let dirs = AppDirs::under(&root);
        let eye = open(&dirs).expect("the model");
        let cat = crate::media::still_at(&root.join("cat.jpg").to_string_lossy(), 0.0, 480)
            .expect("the picture");
        let like = |words: &str| eye.likeness(&[&cat], words).expect("an answer");
        println!(
            "{} {} {}",
            like("a cat"),
            like("a cargo ship"),
            like("a bowl of rice")
        );
        assert!(like("a cat") > LIKE);
        assert!(like("a cargo ship") < UNLIKE);
        assert_eq!(eye.likeness(&[&cat], "con mèo"), None);
    }

    /// The same, where `CONCAT_EYE` has two photographs of one room taken by
    /// two papers, `room-1.jpg` and `room-2.jpg`, and two of other places.
    #[test]
    fn one_room_is_one_scene_whoever_took_it() {
        let Ok(root) = std::env::var("CONCAT_EYE") else {
            return;
        };
        let root = PathBuf::from(root);
        let eye = open(&AppDirs::under(&root)).expect("the model");
        let look = |name: &str| {
            let at = root.join(name);
            let one = crate::media::still_at(&at.to_string_lossy(), 0.0, 480).expect("a picture");
            eye.look(&[&one])
        };
        let (room, again) = (look("room-1.jpg"), look("room-2.jpg"));
        let others = ["other-1.jpg", "other-2.jpg", "cat.jpg"].map(look);
        let far: Vec<f32> = others.iter().map(|one| room.alike(one)).collect();
        println!("{} {far:?}", room.alike(&again));
        assert!(room.alike(&again) >= ONE_SCENE);
        assert!(far.iter().all(|far| *far < ONE_SCENE));
    }
}
