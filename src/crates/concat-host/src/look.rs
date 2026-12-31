// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! A video looked at without being fetched: the small pictures YouTube
//! keeps along it.
//!
//! Two things are had from them. A sheet of numbered pictures, for someone
//! to say which shows what a passage speaks of ([`Sheet`]). And where the
//! edge of the picture has something that never changes while the picture
//! does - a channel's mark, a running line, black bars - and the framing
//! that leaves it out ([`framing`]).

use concat_core::frame::Frame;

use crate::AppDirs;
use crate::footage::{Board, Crop};

/// How many pictures a sheet has, across and down, and how large each is.
const ACROSS: usize = 5;
const DOWN: usize = 5;
const CELL: (u32, u32) = (256, 144);

/// Numbered pictures of a video, and when in it each is.
#[derive(Clone, Debug)]
pub struct Sheet {
    /// All of them in one.
    pub jpeg: Vec<u8>,
    /// The moment of picture 1, of picture 2, and so on.
    pub moments: Vec<f64>,
}

/// The moments a sheet shows of a video `length` long: `wanted` first, and
/// the rest of it evenly, less its opening and its end, which are titles.
fn moments(length: f64, step: f64, wanted: &[f64]) -> Vec<f64> {
    let most = ACROSS * DOWN;
    let (from, to) = (length * 0.03, length * 0.95);
    let mut held: Vec<f64> = Vec::new();
    let add = |at: f64, held: &mut Vec<f64>| {
        let apart = step.max(1.0) * 0.9;
        if held.len() < most
            && (0.0..length).contains(&at)
            && held.iter().all(|one| (one - at).abs() >= apart)
        {
            held.push(at);
        }
    };
    for at in wanted.iter().take(most * 3 / 5) {
        add(*at, &mut held);
    }
    let left = most - held.len();
    for nth in 0..left {
        add(from + (to - from) * nth as f64 / left as f64, &mut held);
    }
    held.sort_by(f64::total_cmp);
    held
}

/// The pictures of `board` at `moments`, those that came.
pub fn pictures(dirs: &AppDirs, board: &Board, moments: &[f64]) -> Vec<(f64, Frame)> {
    // By the sheet they are on: each is read once.
    let mut whole: Option<(usize, Frame)> = None;
    let mut found = Vec::new();
    for at in moments {
        let (sheet, column, row) = board.place(*at);
        if whole.as_ref().is_none_or(|(held, _)| *held != sheet) {
            whole = board.whole(dirs, sheet).ok().map(|frame| (sheet, frame));
        }
        let cut = whole
            .as_ref()
            .and_then(|(_, frame)| board.cut(frame, column, row));
        if let Some(frame) = cut {
            // The moment the picture is really of.
            found.push((board.moment(*at), frame));
        }
    }
    found.dedup_by(|a, b| a.0 == b.0);
    found
}

/// The pictures of a video for a sheet of it: about `wanted`, and along it.
pub fn along(dirs: &AppDirs, board: &Board, length: f64, wanted: &[f64]) -> Vec<(f64, Frame)> {
    pictures(dirs, board, &moments(length, board.step(), wanted))
}

/// `pictures` on one sheet, each with its number in its corner.
pub fn sheet(pictures: &[(f64, Frame)]) -> Option<Sheet> {
    let pictures = &pictures[..pictures.len().min(ACROSS * DOWN)];
    if pictures.is_empty() {
        return None;
    }
    let down = pictures.len().div_ceil(ACROSS) as u32;
    let across = pictures.len().min(ACROSS) as u32;
    let mut whole = Frame::black(CELL.0 * across, CELL.1 * down);
    for (nth, (_, picture)) in pictures.iter().enumerate() {
        let small = fitted(picture, CELL.0, CELL.1)?;
        let (x, y) = (
            (nth % ACROSS) as u32 * CELL.0,
            (nth / ACROSS) as u32 * CELL.1,
        );
        whole.blit(&small, x, y);
        whole.blit(&number(nth + 1)?, x, y);
    }
    Some(Sheet {
        jpeg: concat_media::jpeg(&whole, 5).ok()?,
        moments: pictures.iter().map(|(at, _)| *at).collect(),
    })
}

/// A few `pictures` of one scene, three in a row, larger than on a sheet of a
/// whole video: for someone to say whether it is what it was taken for.
pub fn strip(pictures: &[(f64, Frame)]) -> Option<Sheet> {
    const EACH: (u32, u32) = (512, 288);
    if pictures.is_empty() {
        return None;
    }
    let across = pictures.len().min(3);
    let down = pictures.len().div_ceil(3);
    let mut whole = Frame::black(EACH.0 * across as u32, EACH.1 * down as u32);
    for (nth, (_, picture)) in pictures.iter().enumerate() {
        let (x, y) = ((nth % 3) as u32 * EACH.0, (nth / 3) as u32 * EACH.1);
        whole.blit(&fitted(picture, EACH.0, EACH.1)?, x, y);
    }
    Some(Sheet {
        jpeg: concat_media::jpeg(&whole, 5).ok()?,
        moments: pictures.iter().map(|(at, _)| *at).collect(),
    })
}

/// One place on a sheet of a narration: which passage it is, which of its
/// scenes where it has several, and that scene near its beginning and its end.
pub struct Place {
    /// The passage's number, from 1.
    pub passage: usize,
    /// Which scene of it, from 0; none where it has but one.
    pub scene: Option<usize>,
    /// Two pictures; none where there is nothing to show.
    pub pictures: Vec<Frame>,
}

/// `places` on one sheet no longer on a side than 1568, two or three in a row,
/// as large as they can be: 14 large, or 30.
pub fn grid(places: &[Place]) -> Option<Vec<u8>> {
    if places.is_empty() || places.len() > 30 {
        return None;
    }
    let (across, each) = if places.len() <= 14 {
        (2, (384, 216))
    } else {
        (3, (256, 144))
    };
    let down = places.len().div_ceil(across) as u32;
    let across = places.len().min(across);
    let mut whole = Frame::black(each.0 * 2 * across as u32, each.1 * down);
    for (nth, place) in places.iter().enumerate() {
        let (x, y) = (
            (nth % across) as u32 * each.0 * 2,
            (nth / across) as u32 * each.1,
        );
        for (nth, picture) in place.pictures.iter().take(2).enumerate() {
            // A hair less, for a line between one passage and the next.
            let small = fitted(picture, each.0 - 4, each.1 - 4)?;
            whole.blit(&small, x + nth as u32 * each.0 + 2, y + 2);
        }
        whole.blit(&number(place.passage)?, x, y);
        if let Some(scene) = place.scene {
            // 5.1, 5.2: under the passage's own number.
            whole.blit(&number(scene + 1)?, x, y + 40);
        }
    }
    concat_media::jpeg(&whole, 4).ok()
}

/// One photograph as it is, its own shape kept and nothing put around it: with
/// black on either side it was taken for a narrow picture, and turned down.
pub fn as_it_is(picture: &Frame) -> Option<Sheet> {
    const LONG: f64 = 640.0;
    let (wide, high) = (f64::from(picture.width()), f64::from(picture.height()));
    let scale = LONG / wide.max(high);
    let even = |side: f64| ((side * scale / 2.0).round() as u32 * 2).max(2);
    let small = fitted(picture, even(wide), even(high))?;
    Some(Sheet {
        jpeg: concat_media::jpeg(&small, 5).ok()?,
        moments: vec![0.0],
    })
}

/// `frame` at another size, its shape kept, on black: each pixel the mean
/// of those it stands for.
fn fitted(frame: &Frame, width: u32, height: u32) -> Option<Frame> {
    let scale = (f64::from(width) / f64::from(frame.width()))
        .min(f64::from(height) / f64::from(frame.height()));
    let (w, h) = (
        ((f64::from(frame.width()) * scale) as u32).clamp(1, width),
        ((f64::from(frame.height()) * scale) as u32).clamp(1, height),
    );
    let (from, across) = (frame.pixels(), frame.width() as usize);
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    let span = |at: u32, of: u32, all: u32| {
        let start = (u64::from(at) * u64::from(all) / u64::from(of)) as usize;
        let end = (u64::from(at + 1) * u64::from(all) / u64::from(of)) as usize;
        start..end.max(start + 1)
    };
    for y in 0..h {
        for x in 0..w {
            let (mut sum, mut count) = ([0_u32; 3], 0);
            for row in span(y, h, frame.height()) {
                for column in span(x, w, frame.width()) {
                    let at = (row * across + column) * 4;
                    for (sum, value) in sum.iter_mut().zip(&from[at..at + 3]) {
                        *sum += u32::from(*value);
                    }
                    count += 1;
                }
            }
            pixels.extend(sum.map(|sum| (sum / count) as u8));
            pixels.push(255);
        }
    }
    let small = Frame::from_rgba(w, h, pixels)?;
    let mut whole = Frame::black(width, height);
    whole.blit(&small, (width - w) / 2, (height - h) / 2);
    Some(whole)
}

/// The figures, three dots across and five down, a row an octal digit.
const FIGURES: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 7, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 2, 2, 2],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
];

/// A number, yellow on black.
fn number(value: usize) -> Option<Frame> {
    const DOT: usize = 5;
    let figures: Vec<usize> = value
        .to_string()
        .bytes()
        .map(|figure| usize::from(figure - b'0'))
        .collect();
    let (width, height) = ((figures.len() * 4 + 1) * DOT, 7 * DOT);
    let mut pixels = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let (row, column) = ((y / DOT).wrapping_sub(1), (x / DOT).wrapping_sub(1));
            let on = figures
                .get(column / 4)
                .filter(|_| column % 4 < 3)
                .and_then(|figure| FIGURES[*figure].get(row))
                .is_some_and(|dots| dots >> (2 - column % 4) & 1 == 1);
            pixels.extend(if on {
                [255, 230, 0, 255]
            } else {
                [0, 0, 0, 255]
            });
        }
    }
    Frame::from_rgba(width as u32, height as u32, pixels)
}

/// Fewer pictures than this say nothing of what never changes.
const ENOUGH: usize = 8;
/// The least of the picture a framing keeps, a side.
const LEAST: f32 = 0.74;

/// Where `pictures`, taken along a video, have the same edges in every one
/// while the rest changes: a pixel each, true where it is so. Looked for
/// near the sides alone: a room filmed all along has edges that stay too.
fn still(pictures: &[&Frame]) -> Option<(usize, usize, Vec<bool>)> {
    let first = pictures.first()?;
    let (width, height) = (first.width() as usize, first.height() as usize);
    let pictures: Vec<&&Frame> = (pictures.iter())
        .filter(|one| (one.width() as usize, one.height() as usize) == (width, height))
        .collect();
    if pictures.len() < ENOUGH || width < 16 || height < 16 {
        return None;
    }
    let mut sums = vec![(0_i32, 0_i32, 0_i32); width * height];
    for picture in &pictures {
        let light: Vec<i32> = (picture.pixels().chunks_exact(4))
            .map(|p| (i32::from(p[0]) * 77 + i32::from(p[1]) * 150 + i32::from(p[2]) * 29) >> 8)
            .collect();
        for y in 1..height - 1 {
            for x in 1..width - 1 {
                let at = y * width + x;
                let across = light[at + 1] - light[at - 1];
                let down = light[at + width] - light[at - width];
                let sum = &mut sums[at];
                sum.0 += across;
                sum.1 += down;
                sum.2 += across.abs() + down.abs();
            }
        }
    }
    let count = pictures.len() as i32;
    let marks: Vec<bool> = (sums.iter().enumerate())
        .map(|(at, (across, down, all))| {
            let (x, y) = (at % width, at / width);
            let near = x * 10 < width * 3
                || x * 10 > width * 7
                || y * 10 < height * 2
                || y * 10 > height * 7;
            // Strong in every one, and the same way in every one.
            near && *all > count * 26 && (across.abs() + down.abs()) * 100 > all * 78
        })
        .collect();
    // One dot alone is chance.
    let kept = (0..marks.len())
        .map(|at| {
            let (x, y) = (at % width, at / width);
            marks[at]
                && x > 0
                && y > 0
                && x + 1 < width
                && y + 1 < height
                && [
                    at - 1,
                    at + 1,
                    at - width,
                    at + width,
                    at - width - 1,
                    at + width + 1,
                ]
                .iter()
                .filter(|at| marks[**at])
                .count()
                    >= 2
        })
        .collect();
    Some((width, height, kept))
}

/// The largest part of the picture, its shape kept, without what never
/// changes in `pictures`; none where there is nothing of the kind, or it
/// cannot be left out without losing too much.
pub fn framing(pictures: &[&Frame]) -> Option<Crop> {
    let (width, height, marks) = still(pictures)?;
    let all = marks.iter().filter(|mark| **mark).count();
    if all * 2500 < width * height {
        return None;
    }
    // How many are above and left of each place, so a part's are a sum.
    let mut sums = vec![0_u32; (width + 1) * (height + 1)];
    for y in 0..height {
        for x in 0..width {
            sums[(y + 1) * (width + 1) + x + 1] = u32::from(marks[y * width + x])
                + sums[y * (width + 1) + x + 1]
                + sums[(y + 1) * (width + 1) + x]
                - sums[y * (width + 1) + x];
        }
    }
    let within = |x: usize, y: usize, w: usize, h: usize| {
        let at = |x: usize, y: usize| sums[y * (width + 1) + x];
        at(x + w, y + h) + at(x, y) - at(x + w, y) - at(x, y + h)
    };
    // The part kept, and the marks still in it: a little less picture for
    // many fewer marks.
    let mut best: Option<(f32, Crop)> = None;
    let mut part = 0.98_f32;
    while part >= LEAST {
        let (w, h) = (
            (width as f32 * part) as usize,
            (height as f32 * part) as usize,
        );
        for step in 0..=10 {
            for side in 0..=10 {
                let (x, y) = ((width - w) * step / 10, (height - h) * side / 10);
                let left = within(x, y, w, h) as f32 / all as f32;
                // From the middle, where all else is alike.
                let aside = (step as f32 - 5.0).abs() + (side as f32 - 5.0).abs();
                let cost = left * 1.5 + (1.0 - part) + aside * 0.0005;
                if left <= 0.35 && best.as_ref().is_none_or(|(held, _)| cost < *held) {
                    let crop = Crop {
                        x: x as f32 / width as f32,
                        y: y as f32 / height as f32,
                        part,
                    };
                    best = Some((cost, crop));
                }
            }
        }
        part -= 0.02;
    }
    best.map(|(_, crop)| crop)
}

/// Whether what is filmed stands upright in the middle, with nothing but black
/// on both sides of it, or is itself higher than wide.
pub fn narrow(pictures: &[&Frame]) -> bool {
    /// How far in from each side it is to be black, and how dark that is.
    const SIDE: usize = 5;
    const BLACK: u8 = 24;
    let one = |frame: &&Frame| {
        let (width, height) = (frame.width() as usize, frame.height() as usize);
        if height > width {
            return true;
        }
        let light = |x: usize, y: usize| {
            let at = (y * width + x) * 4;
            (frame.pixels().get(at..at + 3)).map_or(0, |rgb| rgb.iter().copied().max().unwrap_or(0))
        };
        let part = width / SIDE;
        let black = |mut xs: std::ops::Range<usize>| {
            xs.all(|x| (0..height).step_by(4).all(|y| light(x, y) <= BLACK))
        };
        // A night is dark in the middle too.
        let middle = (part * 2..part * 3).step_by(4);
        let lit = middle
            .flat_map(|x| (0..height).step_by(4).map(move |y| (x, y)))
            .filter(|(x, y)| light(*x, *y) > BLACK * 2)
            .count();
        let all = part.div_ceil(4) * height.div_ceil(4);
        black(0..part) && black(width - part..width) && lit * 4 > all
    };
    let count = pictures.iter().filter(|frame| one(frame)).count();
    count > 0 && count * 2 >= pictures.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A photograph is shown as it is: a frame of 16:9 put black at the sides
    /// of an upright one, and it was turned down for that.
    #[test]
    fn a_photograph_is_seen_with_nothing_put_around_it() {
        for (wide, high, shape) in [
            (300, 400, 0.75),
            (400, 300, 4.0 / 3.0),
            (1600, 900, 16.0 / 9.0),
        ] {
            let pixels = [200, 180, 160, 255].repeat((wide * high) as usize);
            let picture = Frame::from_rgba(wide, high, pixels).expect("a picture");
            let sheet = as_it_is(&picture).expect("a sheet");
            // Its size as the file has it, behind the mark a frame begins by.
            let at = (sheet.jpeg.windows(2))
                .position(|two| matches!(two, [0xff, 0xc0..=0xc2]))
                .expect("a frame");
            let side =
                |at: usize| f64::from(u16::from_be_bytes([sheet.jpeg[at], sheet.jpeg[at + 1]]));
            let of = side(at + 7) / side(at + 5);
            assert!((of - shape).abs() < 0.02, "{wide} x {high} came as {of}");
        }
    }

    #[test]
    fn an_upright_picture_between_black_is_told() {
        let told = |draw: fn(usize, usize) -> Option<u8>| {
            let film = film(draw);
            narrow(&film.iter().collect::<Vec<_>>())
        };
        assert!(told(|x, _| (!(55..105).contains(&x)).then_some(3)));
        assert!(!told(|_, _| None), "all of it");
        assert!(!told(|x, _| (x < 55).then_some(3)), "one side alone");
        assert!(!told(|_, _| Some(6)), "a night");
        assert!(
            !told(|_, y| (!(12..78).contains(&y)).then_some(0)),
            "a film's own rims"
        );
        assert!(!narrow(&[]));
    }

    /// Pictures of moving noise, with `draw` over each.
    fn film(draw: impl Fn(usize, usize) -> Option<u8>) -> Vec<Frame> {
        (0..16_usize)
            .map(|nth| {
                let mut pixels = Vec::new();
                for y in 0..90_usize {
                    for x in 0..160_usize {
                        let block = (x / 9 + nth * 7) * 31 + (y / 9 + nth * 3) * 17 + nth * 53;
                        let light = draw(x, y).unwrap_or(((block * block) % 200) as u8 + 20);
                        pixels.extend([light, light, light, 255]);
                    }
                }
                Frame::from_rgba(160, 90, pixels).expect("a picture")
            })
            .collect()
    }

    fn framed(film: &[Frame]) -> Option<Crop> {
        framing(&film.iter().collect::<Vec<_>>())
    }

    #[test]
    fn a_mark_in_a_corner_is_left_out() {
        let film = film(|x, y| {
            ((132..152).contains(&x) && (6..16).contains(&y))
                .then(|| if (x / 3 + y / 3) % 2 == 0 { 250 } else { 5 })
        });
        let crop = framed(&film).expect("framed");
        let right = (crop.x + crop.part) * 160.0;
        let top = crop.y * 90.0;
        assert!(right <= 136.0 || top >= 13.0, "{crop:?}");
        assert!(crop.part >= LEAST);
    }

    #[test]
    fn a_line_along_the_bottom_is_left_out() {
        let film =
            film(|x, y| ((78..88).contains(&y)).then(|| if (x / 2) % 3 == 0 { 255 } else { 0 }));
        let crop = framed(&film).expect("framed");
        assert!((crop.y + crop.part) * 90.0 <= 81.0, "{crop:?}");
    }

    #[test]
    fn a_clean_picture_is_left_whole() {
        assert_eq!(framed(&film(|_, _| None)), None);
        // Too few to tell.
        assert_eq!(framed(&film(|x, _| (x > 140).then_some(0))[..4]), None);
    }

    #[test]
    fn a_sheet_is_numbered_and_knows_its_moments() {
        let film = film(|_, _| None);
        let pictures: Vec<(f64, Frame)> = (film.into_iter().enumerate())
            .map(|(nth, frame)| (nth as f64 * 5.0, frame))
            .collect();
        let sheet = sheet(&pictures).expect("a sheet");
        assert_eq!(sheet.moments.len(), 16);
        assert_eq!(sheet.moments[2], 10.0);
        assert_eq!(&sheet.jpeg[..2], [0xFF, 0xD8]);
        let at = moments(600.0, 2.0, &[300.0, 301.0, 700.0]);
        assert_eq!(at.len(), 25);
        assert!(at.contains(&300.0) && !at.contains(&301.0) && at[0] >= 18.0);
    }
}
