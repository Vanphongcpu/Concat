// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! A long export's picture drawn in two runs side by side.
//!
//! One run draws a frame, reads it back and hands it to its encoder, each
//! step waiting on the one before: on a laptop with sixteen threads and a
//! card of its own, a 1080p frame took some four milliseconds to draw and
//! read back and as long to encode, with the processor and the card both
//! mostly waiting. A long export is written in parts already (see `parts`),
//! each beginning at a keyframe and joined without being encoded again, so
//! its second half can be written while its first is.
//!
//! Nothing depends on it. Where the machine is not one it helps, or a run
//! fails for any reason but Cancel, the picture is drawn in one run, as it
//! always was.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::Duration;

use concat_core::time::FrameRate;
use concat_render::WgpuCompositor;

use crate::{
    ExportClip, ExportRequest, Halt, Reporter, Spent, TransitionSpan, best_compositor, parts,
    render_picture,
};

/// The threads a machine must have for two runs: each decodes its own
/// footage.
const THREADS: usize = 8;

/// The parts there must be: a run of one part gains less than a second
/// device and a second encoder cost to open.
const PARTS: usize = 4;

/// How often what the runs have drawn is told, and Cancel looked at.
const WATCH: Duration = Duration::from_millis(50);

/// `1` in the environment is one run, always: for a machine that two are too
/// much for, and for telling whether they are what went wrong.
const VARIABLE: &str = "CONCAT_EXPORT_LANES";

/// The parts each run writes, for a picture of `parts` parts.
fn halves(parts: usize) -> [parts::Lane; 2] {
    let half = parts.div_ceil(2);
    [
        parts::Lane {
            number: 0,
            parts: 0..half,
        },
        parts::Lane {
            number: 1,
            parts: half..parts,
        },
    ]
}

/// Whether the picture `plan` describes is drawn in two runs on `gpu`.
fn wanted(request: &ExportRequest, plan: &parts::Plan, gpu: &WgpuCompositor) -> bool {
    if plan.stop_after.is_some() || plan.ranges.len() < 2 {
        return false;
    }
    if plan.side_by_side {
        return true;
    }
    if std::env::var(VARIABLE).as_deref() == Ok("1") {
        return false;
    }
    // Two of everything at 4K is more memory than a small card has.
    let small = u64::from(request.width) * u64::from(request.height) <= 2560 * 1440;
    small
        && plan.ranges.len() >= PARTS
        && !request.codec.keeps_alpha()
        && gpu.adapter_info().device_type == concat_render::wgpu::DeviceType::DiscreteGpu
        && std::thread::available_parallelism().is_ok_and(|threads| threads.get() >= THREADS)
}

/// The picture of `request`, in as many runs as suit it; see
/// [`render_picture`], which draws each.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render(
    request: &ExportRequest,
    compositor: Option<WgpuCompositor>,
    rate: FrameRate,
    total_frames: i64,
    visible: &[&ExportClip],
    transitions: Vec<TransitionSpan>,
    destination: &Path,
    plan: Option<&parts::Plan>,
    reporter: &mut Reporter<'_>,
    spent: &mut Spent,
) -> Result<(), Halt> {
    let lent = compositor.is_some();
    let mut gpu = match compositor {
        Some(lent) => lent,
        None => best_compositor()?,
    };
    if let Some(plan) = plan
        && !lent
        && wanted(request, plan, &gpu)
        && let Some(second) = WgpuCompositor::new()
    {
        match side_by_side(
            request,
            [gpu, second],
            rate,
            total_frames,
            visible,
            &transitions,
            destination,
            plan,
            reporter,
            spent,
        ) {
            // Asked for by a test, which is told what went wrong.
            Err(Halt::Failed(why)) if !plan.side_by_side => {
                log::warn!("export: drawn again in one run, two side by side having failed: {why}");
                // What the runs wrote may be what would not join.
                let _ = std::fs::remove_dir_all(&plan.folder);
                gpu = best_compositor()?;
            }
            done => return done,
        }
    }
    render_picture(
        request,
        gpu,
        lent,
        rate,
        total_frames,
        visible,
        transitions,
        destination,
        plan,
        None,
        reporter,
        spent,
    )
}

#[allow(clippy::too_many_arguments)]
fn side_by_side(
    request: &ExportRequest,
    devices: [WgpuCompositor; 2],
    rate: FrameRate,
    total_frames: i64,
    visible: &[&ExportClip],
    transitions: &[TransitionSpan],
    destination: &Path,
    plan: &parts::Plan,
    reporter: &mut Reporter<'_>,
    spent: &mut Spent,
) -> Result<(), Halt> {
    plan.ready_for_lanes()
        .map_err(|error| Halt::Failed(format!("could not make the parts folder: {error}")))?;
    let lanes = halves(plan.ranges.len());
    let starts = [0, 1].map(|lane: usize| plan.ranges[lanes[lane].parts.start].start);
    // How far each run is, as the frame it is at.
    let reached = starts.map(AtomicI64::new);
    // Set by Cancel, and by a run that failed for the other to stop.
    let stop = AtomicBool::new(false);
    let ended = [AtomicBool::new(false), AtomicBool::new(false)];

    let results = std::thread::scope(|scope| {
        let mut threads = Vec::with_capacity(2);
        for ((lane, gpu), (reached, ended)) in
            lanes.iter().zip(devices).zip(reached.iter().zip(&ended))
        {
            let stop = &stop;
            let transitions = transitions.to_vec();
            let mut own = Spent {
                total: total_frames,
                size: spent.size,
                fps: spent.fps,
                // One tally for both: it is shared, not copied.
                decoding: spent.decoding.clone(),
                ..Spent::default()
            };
            let spawned = std::thread::Builder::new()
                .name(format!("export run {}", lane.number + 1))
                .spawn_scoped(scope, move || {
                    let _ended = Ended(ended);
                    let mut progress = |frame: i64, _: i64, _: &'static str| {
                        reached.fetch_max(frame, Ordering::Relaxed);
                    };
                    let result = render_picture(
                        request,
                        gpu,
                        false,
                        rate,
                        total_frames,
                        visible,
                        transitions,
                        destination,
                        Some(plan),
                        Some(lane),
                        &mut Reporter {
                            progress: &mut progress,
                            cancel: stop,
                        },
                        &mut own,
                    );
                    if result.is_err() {
                        stop.store(true, Ordering::Relaxed);
                    }
                    (result, own)
                });
            if spawned.is_err() {
                stop.store(true, Ordering::Relaxed);
            }
            threads.push(spawned);
        }

        // The progress is this thread's to tell, and Cancel its to pass on.
        let mut told = -1;
        while threads
            .iter()
            .zip(&ended)
            .any(|(thread, ended)| thread.is_ok() && !ended.load(Ordering::Acquire))
        {
            if reporter.cancelled().is_err() {
                stop.store(true, Ordering::Relaxed);
            }
            let drawn: i64 = reached
                .iter()
                .zip(starts)
                .map(|(reached, start)| reached.load(Ordering::Relaxed) - start)
                .sum();
            if drawn > told {
                reporter.emit(drawn, total_frames, "rendering");
                told = drawn;
            }
            std::thread::sleep(WATCH);
        }
        threads
            .into_iter()
            .map(|thread| match thread {
                Ok(thread) => thread.join().unwrap_or_else(|_| {
                    (
                        Err(Halt::Failed("a run of the picture panicked".to_owned())),
                        Spent::default(),
                    )
                }),
                Err(error) => (
                    Err(Halt::Failed(format!("could not start a run: {error}"))),
                    Spent::default(),
                ),
            })
            .collect::<Vec<_>>()
    });
    reporter.cancelled()?;

    let mut runs = Vec::with_capacity(2);
    let mut failed = None;
    for (result, own) in results {
        match result {
            Ok(()) => runs.push(own),
            // The other run was stopped for it: its is the reason.
            Err(Halt::Cancelled) => {}
            Err(halt) => failed = failed.or(Some(halt)),
        }
    }
    if let Some(halt) = failed {
        return Err(halt);
    }
    if runs.len() != 2 {
        return Err(Halt::Failed("a run of the picture was stopped".to_owned()));
    }
    // A card with one encoder session to give hands the second run another
    // encoder, whose parts are another stream.
    if !runs[0].encoder.is_empty()
        && !runs[1].encoder.is_empty()
        && runs[0].encoder != runs[1].encoder
    {
        return Err(Halt::Failed(format!(
            "one run was encoded with {} and the other with {}",
            runs[0].encoder, runs[1].encoder
        )));
    }
    plan.join(destination, rate)
        .map_err(|error| Halt::Failed(error.to_string()))?;
    spent.add(runs);
    Ok(())
}

/// Says a run has ended however it did, a panic's way out included.
struct Ended<'a>(&'a AtomicBool);

impl Drop for Ended<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

impl Spent {
    /// What `runs` spent side by side, as one export's.
    fn add(&mut self, runs: Vec<Spent>) {
        self.lanes = runs.len();
        self.passes = 1;
        for run in runs {
            self.frames += run.drawn();
            self.adapter = run.adapter;
            self.encoder = run.encoder;
            self.losses += run.losses;
            self.on_cpu |= run.on_cpu;
            self.cpu_frames += run.cpu_frames;
            self.straight += run.straight;
            self.picture = self.picture.max(run.picture);
            self.reading += run.reading;
            self.footage += run.footage;
            self.seeking += run.seeking;
            self.sought += run.sought;
            self.sought_decoded += run.sought_decoded;
            self.sought_ways.extend(run.sought_ways);
            self.drawing += run.drawing;
            self.encoding += run.encoding;
            self.waiting += run.waiting;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_runs_write_every_part_once() {
        for parts in 2..9 {
            let [first, second] = halves(parts);
            assert_eq!(first.parts.start, 0);
            assert_eq!(first.parts.end, second.parts.start);
            assert_eq!(second.parts.end, parts);
            assert!(!first.parts.is_empty() && !second.parts.is_empty());
        }
    }
}
