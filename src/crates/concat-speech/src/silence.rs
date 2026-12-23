// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Where nobody speaks in a recording.
//!
//! By level alone: a voice against its own room. The quiet is measured
//! against the recording's own loud parts and its own floor, not a fixed
//! number, so a whisper into a good microphone and a shout beside a fan are
//! both read right. A recording with no quiet to speak of - music, a street
//! - has none, rather than being cut at its softer notes.

use std::path::Path;
use std::sync::atomic::AtomicBool;

use concat_core::Halt;

/// The rate the sound is read at.
const RATE: u32 = crate::beats::RATE;
/// The seconds one level covers.
pub const STEP: f64 = 0.01;
/// How far under the voice the quiet starts, in decibels.
const UNDER: f32 = 30.0;
/// How far over the room's own floor it may reach.
const OVER: f32 = 6.0;
/// The least the voice stands over the floor in a recording of speech.
const SPREAD: f32 = 15.0;
/// A sound shorter than this inside a quiet - a click, a lip - is quiet.
const CLICK: f64 = 0.06;

/// A recording's level every [`STEP`], in decibels under full scale.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Levels(Vec<f32>);

/// Listens to `path`'s sound, or to its stream `stream`.
pub fn levels(path: &Path, stream: Option<usize>, cancel: &AtomicBool) -> Result<Levels, Halt> {
    Ok(measured(&crate::beats::decode(path, stream, cancel)?))
}

fn measured(samples: &[f32]) -> Levels {
    let hop = (f64::from(RATE) * STEP) as usize;
    Levels(
        samples
            .chunks(hop)
            .map(|part| {
                let power = part.iter().map(|s| s * s).sum::<f32>() / part.len() as f32;
                10.0 * power.max(1e-10).log10()
            })
            .collect(),
    )
}

impl Levels {
    /// Whether each [`STEP`] is quiet; empty for a recording that has no
    /// quiet of its own.
    pub fn quiet(&self) -> Vec<bool> {
        // A stretch of digital nothing says nothing of the room.
        let mut heard: Vec<f32> = self.0.iter().copied().filter(|db| *db > -90.0).collect();
        if heard.is_empty() {
            return vec![true; self.0.len()];
        }
        heard.sort_by(f32::total_cmp);
        let at = |part: f64| heard[((heard.len() - 1) as f64 * part) as usize];
        let (floor, voice) = (at(0.05), at(0.9));
        let all_digital = heard.len() * 20 < self.0.len() * 19;
        if voice - floor < SPREAD && !all_digital {
            return Vec::new();
        }
        let line = if voice - floor < SPREAD {
            floor - OVER
        } else {
            (voice - UNDER).max(floor + OVER).min(voice - SPREAD * 0.6)
        };
        let mut quiet: Vec<bool> = self.0.iter().map(|db| *db < line).collect();
        // A click in a pause does not make two pauses of it.
        let most = (CLICK / STEP) as usize;
        for (start, end) in runs(&quiet, false) {
            if end - start <= most && start > 0 && end < quiet.len() {
                quiet[start..end].fill(true);
            }
        }
        quiet
    }
}

/// The runs of `wanted` in `flags`, as `[start, end)`.
pub fn runs(flags: &[bool], wanted: bool) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut start = None;
    for (at, flag) in flags.iter().chain([&!wanted]).enumerate() {
        match (start, *flag == wanted) {
            (None, true) => start = Some(at),
            (Some(from), false) => {
                found.push((from, at));
                start = None;
            }
            _ => {}
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(parts: &[(f64, f32)]) -> Vec<f32> {
        let mut seed = 1u32;
        parts
            .iter()
            .flat_map(|(seconds, loud)| {
                std::iter::repeat_n(*loud, (seconds * f64::from(RATE)) as usize)
            })
            .map(|loud| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                loud * ((seed >> 16) as f32 / 32_768.0 - 1.0)
            })
            .collect()
    }

    fn quiets(parts: &[(f64, f32)]) -> Vec<(f64, f64)> {
        runs(&measured(&sound(parts)).quiet(), true)
            .into_iter()
            .map(|(a, b)| {
                let round = |at: usize| (at as f64 * STEP * 10.0).round() / 10.0;
                (round(a), round(b))
            })
            .collect()
    }

    #[test]
    fn a_pause_is_found_against_the_rooms_own_noise() {
        let room = 0.004;
        assert_eq!(
            quiets(&[(2.0, 0.5), (1.0, room), (2.0, 0.4), (0.5, room), (1.0, 0.5)]),
            [(2.0, 3.0), (5.0, 5.5)]
        );
        // The same voice half as loud again over true silence.
        assert_eq!(
            quiets(&[(2.0, 0.05), (1.0, 0.0), (2.0, 0.05)]),
            [(2.0, 3.0)]
        );
    }

    #[test]
    fn a_click_does_not_break_a_pause() {
        assert_eq!(
            quiets(&[
                (2.0, 0.5),
                (0.5, 0.003),
                (0.03, 0.4),
                (0.5, 0.003),
                (2.0, 0.5)
            ]),
            [(2.0, 3.0)]
        );
    }

    #[test]
    fn music_has_no_pauses() {
        assert_eq!(quiets(&[(2.0, 0.5), (1.0, 0.2), (2.0, 0.4)]), []);
    }
}
