// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The frames with nothing to draw, sent straight to the encoder.
//!
//! Most of a cut is one shot filling the frame: no title on it, no effect,
//! nothing moved. Drawing such a frame made RGB of the decoder's YUV,
//! uploaded it to the card, drew it as it was, made YUV of it again and
//! copied that back - and on a laptop with an RTX 3050 that round trip was
//! nine tenths of the export of a plain 1080p file. Here the decoder's own
//! YUV goes to the encoder, and the card is left out of it.
//!
//! It is asked frame by frame, so a title over ten seconds of an hour is
//! drawn for those ten seconds alone. Anything not certain to come out the
//! same is drawn, as it always was.

use std::collections::HashSet;
use std::sync::Arc;

use concat_core::frame::YuvLayout;
use concat_core::time::{FrameRate, Rational};
use concat_core::timeline::Blend;
use concat_core::timeline::{ClipId, Timeline};
use concat_render::{FramePlan, Geometry, PlannedLayer, plan_frame};

/// `0` in the environment draws every frame: for telling whether this is
/// what went wrong.
const VARIABLE: &str = "CONCAT_EXPORT_STRAIGHT";

#[cfg(test)]
thread_local! {
    /// Set by a test on its own thread: every frame is drawn.
    pub(crate) static OFF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// How many frames the last export on this thread sent undrawn.
    pub(crate) static SENT: std::cell::Cell<i64> = const { std::cell::Cell::new(0) };
}

/// What tells a frame that needs no drawing, kept apart from the export's
/// own thread: each clip's reader asks it which way to hand a frame over.
pub(crate) struct Straight {
    pub(crate) timeline: Arc<Timeline>,
    pub(crate) rate: FrameRate,
    /// The encoder's own YUV.
    pub(crate) layout: YuvLayout,
    /// The clips decoded at the frame's own size, with no effect, crop,
    /// flip, cutout, correction or transition of their own.
    pub(crate) plain: HashSet<ClipId>,
    /// The spans something is drawn over the whole stack: a layer's
    /// treatment, a transition.
    pub(crate) drawn: Vec<(Rational, Rational)>,
}

impl Straight {
    /// Whether the environment leaves it on.
    pub(crate) fn allowed() -> bool {
        #[cfg(test)]
        if OFF.with(std::cell::Cell::get) {
            return false;
        }
        std::env::var(VARIABLE).as_deref() != Ok("0")
    }

    /// The clip whose picture is the whole of the frame `plan` describes:
    /// the topmost, when it hides everything beneath it and is placed
    /// pixel for pixel.
    pub(crate) fn clip(&self, plan: &FramePlan) -> Option<ClipId> {
        let top = plan.layers.last()?;
        (self.plain.contains(&top.clip)
            && whole(top, plan.width, plan.height)
            && !self
                .drawn
                .iter()
                .any(|(start, end)| *start <= plan.time && plan.time < *end))
        .then_some(top.clip)
    }

    /// Whether `clip`'s picture at output frame `index` is handed over as
    /// the encoder takes it.
    pub(crate) fn takes(&self, clip: ClipId, index: i64) -> bool {
        self.plain.contains(&clip)
            && self.clip(&plan_frame(&self.timeline, self.rate.time_of_frame(index))) == Some(clip)
    }
}

/// Whether `layer`, its picture the frame's own size, is drawn over the
/// whole frame as it is.
fn whole(layer: &PlannedLayer, width: u32, height: u32) -> bool {
    if !layer.paced
        || layer.weight() < 1.0
        || !layer.effects.is_empty()
        || layer.mask.is_some()
        || layer.masks.cuts()
        || !layer.transitions.is_empty()
        || layer.blend != Blend::Normal
        || layer.flip_h
        || layer.flip_v
    {
        return false;
    }
    let geometry = Geometry::of(layer, width, height, width, height);
    geometry.fits_source()
        && geometry.scale == (1.0, 1.0)
        && geometry.rotation == 0.0
        && geometry.centre == (width as f32 / 2.0, height as f32 / 2.0)
}
