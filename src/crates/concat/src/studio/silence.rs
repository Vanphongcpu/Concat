// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The pauses cut out of a recording: the selected clip is listened to,
//! and every stretch in it where nobody speaks for longer than was asked is
//! taken out, the lane closing behind it - one step to undo.

use std::sync::atomic::AtomicBool;

use concat_doc::commands::{Edge, MIN_LEN};
use concat_doc::{Rate, Snap};
use concat_speech::silence::{self, STEP};

use super::*;

/// What is left of a pause after what was said, and before what is said
/// next: a word's tail and its first breath are quieter than the word.
const AFTER: f64 = 0.15;
const BEFORE: f64 = 0.10;

/// The pauses offered to be cut, by how long they last: gentle, middle,
/// tight.
const LONGEST: [f64; 3] = [1.0, 0.6, 0.35];

impl Studio {
    /// Whether Cut pauses has a clip to speak of.
    pub(crate) fn pauses_shown(&self) -> bool {
        self.pauses_clip().is_some()
    }

    fn pauses_clip(&self) -> Option<(ItemId, &Item)> {
        let id = self.sole_selection()?;
        let clip = self.clip(&id)?;
        let sounds = matches!(self.kind(clip), Kind::Audio | Kind::Video)
            && doc_view::has_sound(self.doc(), clip);
        Some((doc_view::parse(&id)?, clip)).filter(|_| sounds)
    }

    /// Cuts the pauses out of the selected clip. `choice` is a place in
    /// [`LONGEST`].
    pub(crate) fn cut_pauses(&mut self, choice: i32) {
        if self.cutting_pauses {
            return;
        }
        let longest = LONGEST[(choice.max(0) as usize).min(LONGEST.len() - 1)];
        let Some((id, clip)) = self.pauses_clip() else {
            return;
        };
        if self.lane_locked(clip.lane) {
            self.notify(&t("pauses.locked"), true);
            return;
        }
        let Some(path) = doc_view::media_of(self.doc(), clip).map(|media| media.path.clone())
        else {
            return;
        };
        let stream = match &clip.content {
            Content::Media(cut) => cut.stream.map(|stream| stream as usize),
            _ => None,
        };
        let before = clip.clone();
        self.cutting_pauses = true;
        crate::host::spawn_long_in_project(
            move || {
                silence::levels(std::path::Path::new(&path), stream, &AtomicBool::new(false))
                    .map(|levels| levels.quiet())
            },
            move |studio, _, _, quiet| {
                studio.cutting_pauses = false;
                match quiet {
                    Ok(quiet) => studio.pauses_heard(id, &before, &quiet, longest),
                    Err(concat_core::Halt::Failed(why)) => {
                        studio.notify(&tf("pauses.failed", &[&why]), true);
                    }
                    Err(concat_core::Halt::Cancelled) => {}
                }
            },
        );
    }

    fn pauses_heard(&mut self, id: ItemId, before: &Item, quiet: &[bool], longest: f64) {
        // Moved, trimmed or gone while it was being listened to.
        if doc_view::item(self.doc(), id) != Some(before) {
            self.notify(&t("pauses.changed"), true);
            return;
        }
        let rate = doc_view::frame_rate(self.doc());
        let (commands, gone) = taking_out(id, before, quiet, longest, rate);
        let count = commands
            .iter()
            .filter(|command| matches!(command, Command::TrimClip { .. }))
            .count();
        if count == 0 {
            self.notify(&t("pauses.none"), false);
            return;
        }
        self.flush_commit();
        self.apply(Command::Batch { commands });
        self.notify(&tf("pauses.done", &[&count, &format!("{gone:.1}")]), false);
    }
}

/// The commands that take the pauses over `longest` seconds out of `clip`,
/// and the seconds they take. The last first: a split keeps the clip's id
/// on its head, so each finds the clip still under it.
fn taking_out(
    id: ItemId,
    clip: &Item,
    quiet: &[bool],
    longest: f64,
    rate: Rate,
) -> (Vec<Command>, f64) {
    let (start, length) = (doc_view::start_s(clip), doc_view::len_s(clip));
    let steps = (length / STEP) as usize;
    // Asked in the clip's own time, a step at a time, so a clip sped up,
    // ramped or played backwards is read as it is heard.
    let silent: Vec<bool> = (0..steps)
        .map(|step| {
            let at = doc_view::source_second(clip, start + (step as f64 + 0.5) * STEP);
            quiet.get((at / STEP) as usize).copied().unwrap_or(false)
        })
        .collect();
    let snapped = |seconds: f64| {
        let at = doc_view::tick(start + seconds);
        rate.snap(at, Snap::Nearest).unwrap_or(at)
    };
    let (first, last) = (clip.start, doc_view::end(clip));
    let mut commands = Vec::new();
    let mut gone = 0.0;
    for (from, to) in silence::runs(&silent, true).into_iter().rev() {
        if (to - from) as f64 * STEP < longest {
            continue;
        }
        let head = from == 0;
        let tail = to == steps;
        if head && tail {
            // Nothing is said at all: the whole clip is not a pause.
            return (Vec::new(), 0.0);
        }
        let from = if head {
            first
        } else {
            snapped(from as f64 * STEP + AFTER)
        };
        let to = if tail {
            last
        } else {
            snapped(to as f64 * STEP - BEFORE)
        };
        if to < from + MIN_LEN + MIN_LEN {
            continue;
        }
        gone += doc_view::dur_secs(to - from);
        if head {
            commands.push(Command::TrimClip {
                item: id,
                edge: Edge::Head,
                delta: to - from,
                ripple: true,
            });
            continue;
        }
        if !tail {
            commands.push(Command::SplitClips {
                items: vec![id],
                at: to,
            });
        }
        commands.push(Command::TrimClip {
            item: id,
            edge: Edge::Tail,
            delta: from - to,
            ripple: true,
        });
    }
    (commands, gone)
}

#[cfg(test)]
mod tests {
    use concat_doc::model::MediaKind;

    use super::*;
    use crate::doc_view::bench::Bench;

    /// Ten seconds of a recording at 5 s, quiet from 0 to 1, from 3 to 5
    /// and for its last half second, with a pause of 0.4 s that is let be:
    /// what is said is left, end to end, and what follows closes up.
    #[test]
    fn the_pauses_go_and_the_lane_closes() {
        let mut bench = Bench::new();
        let media = bench.add_media("voice.mp3", MediaKind::Audio, 10.0);
        let after = bench.add_media("after.mp3", MediaKind::Audio, 2.0);
        let lane = bench.main_lane();
        let clip = bench.add_clip(media, lane, 5.0);
        let next = bench.add_clip(after, lane, 15.0);
        let mut quiet = vec![false; 1000];
        for (from, to) in [(0, 100), (300, 500), (700, 740), (950, 1000)] {
            quiet[from..to].fill(true);
        }
        let item = doc_view::item(bench.doc(), clip).expect("there").clone();
        let rate = Rate::FPS_30;
        let (commands, gone) = taking_out(clip, &item, &quiet, 0.45, rate);
        bench.apply(&Command::Batch { commands });

        let mut said: Vec<(f64, f64, f64)> = (doc_view::items(bench.doc()).into_iter())
            .filter(|(id, _)| *id != next)
            .map(|(_, item)| {
                (
                    doc_view::start_s(item),
                    doc_view::len_s(item),
                    doc_view::in_point_s(item),
                )
            })
            .collect();
        said.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(said.len(), 2, "{said:?}");
        let near = |a: f64, b: f64| assert!((a - b).abs() < 0.02, "{a} is not {b}");
        // From just before the first word to just after the last.
        near(said[0].0, 5.0);
        near(said[0].2, 0.9);
        near(said[0].0 + said[0].1, said[1].0);
        near(said[0].1, 3.15 - 0.9);
        near(said[1].2, 4.9);
        near(said[1].1, 9.65 - 4.9);
        let next = doc_view::item(bench.doc(), next).expect("there");
        near(doc_view::start_s(next), 15.0 - gone);
        near(doc_view::start_s(next), said[1].0 + said[1].1);
    }

    /// A clip nobody speaks in is not one long pause.
    #[test]
    fn a_silent_clip_is_left() {
        let mut bench = Bench::new();
        let media = bench.add_media("room.mp3", MediaKind::Audio, 4.0);
        let clip = bench.add_clip(media, bench.main_lane(), 0.0);
        let item = doc_view::item(bench.doc(), clip).expect("there").clone();
        let (commands, _) = taking_out(clip, &item, &[true; 400], 0.5, Rate::FPS_30);
        assert!(commands.is_empty());
    }
}
