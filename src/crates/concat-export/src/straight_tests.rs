// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The frames sent undrawn are the frames that would have been drawn.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use concat_core::frame::Frame;
use concat_core::time::FrameRate;
use concat_media::{
    DecodeOptions, Decoder, EncodeOptions, Encoder, FrameSink, FrameSource, RateMode, VideoCodec,
};

use crate::{ClipKind, ColorSpace, ExportClip, ExportRequest, Reporter, parts, render, straight};

const SIZE: (u32, u32) = (640, 360);

/// Footage every frame of which is told from the next: bands of colour that
/// move eight pixels a frame.
fn footage(path: &Path, frames: u32, tint: u8) {
    let options = EncodeOptions {
        crf: 4,
        rate_mode: RateMode::Average,
        bitrate_kbps: 20_000,
        ..EncodeOptions::default()
    };
    let mut encoder =
        Encoder::create(path, SIZE.0, SIZE.1, FrameRate::THIRTY, &options).expect("an encoder");
    for index in 0..frames {
        let mut pixels = Vec::with_capacity((SIZE.0 * SIZE.1 * 4) as usize);
        for y in 0..SIZE.1 {
            for x in 0..SIZE.0 {
                let band = ((x + index * 8) / 64 % 4) as u8;
                let level = (y * 200 / SIZE.1) as u8;
                pixels.extend_from_slice(&[40 + band * 60, 20 + level, tint, 255]);
            }
        }
        encoder
            .write_frame(&Frame::from_rgba(SIZE.0, SIZE.1, pixels).expect("a frame"))
            .expect("writes");
    }
    encoder.finish().expect("finishes");
}

fn shot(path: &Path, track: usize, start: f64, duration: f64, source_start: f64) -> ExportClip {
    let mut clip = ExportClip::blank(ClipKind::Video, start, duration, track);
    clip.path = path.to_string_lossy().into_owned();
    clip.source_start = source_start;
    clip.media_width = Some(SIZE.0);
    clip.media_height = Some(SIZE.1);
    clip.has_audio = Some(false);
    clip
}

fn frames_of(path: &str) -> Vec<Frame> {
    let mut decoder = Decoder::open(path, &DecodeOptions::default()).expect("opens");
    let mut frames = Vec::new();
    while let Some(frame) = decoder.next_frame().expect("decodes") {
        frames.push(frame);
    }
    frames
}

/// The mean difference a channel, over every other pixel.
fn apart(a: &Frame, b: &Frame) -> f64 {
    let (a, b) = (a.pixels(), b.pixels());
    let sum: u64 = (a.iter().zip(b).step_by(2))
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum();
    sum as f64 / (a.len() / 2) as f64
}

/// `clips` exported, every frame drawn or not, and how many were not.
fn exported(
    dir: &Path,
    clips: &[ExportClip],
    drawn: bool,
    range: concat_media::ColorRange,
    resume: Option<parts::Resume>,
) -> (Vec<Frame>, i64) {
    let output: PathBuf = dir.join(if drawn { "drawn.mp4" } else { "straight.mp4" });
    let request = ExportRequest {
        canvas: [0, 0, 0, 255],
        output: output.to_string_lossy().into_owned(),
        width: SIZE.0,
        height: SIZE.1,
        rate_num: 30,
        rate_den: 1,
        crf: 4,
        preset: "ultrafast".into(),
        codec: VideoCodec::H264,
        ten_bit: false,
        rate_mode: RateMode::Average,
        bitrate_kbps: 30_000,
        color_range: range,
        color_space: ColorSpace::Sdr,
        hdr: false,
        effect_time_offset: 0.0,
        clips: clips.to_vec(),
        resume,
    };
    straight::OFF.with(|off| off.set(drawn));
    let cancel = AtomicBool::new(false);
    let mut progress = |_: i64, _: i64, _: &'static str| {};
    let written = render(
        &request,
        Reporter {
            progress: &mut progress,
            cancel: &cancel,
        },
    )
    .expect("exports");
    straight::OFF.with(|off| off.set(false));
    (
        frames_of(&written),
        straight::SENT.with(std::cell::Cell::get),
    )
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("concat-straight-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    dir
}

/// The two exports hold the same pictures at the same places.
fn same(straight: &[Frame], drawn: &[Frame]) {
    assert_eq!(straight.len(), drawn.len(), "as many frames");
    for (index, (one, other)) in straight.iter().zip(drawn).enumerate() {
        let apart = apart(one, other);
        assert!(apart < 2.5, "frame {index} is {apart:.2} apart");
        // The colour is the same but for the way through RGB, which comes
        // out about a level darker than the footage.
        for channel in 0..3 {
            let lean = lean(one, other, channel);
            assert!(
                lean.abs() < 3.0,
                "frame {index}'s channel {channel} leans {lean:.2}"
            );
        }
    }
}

/// How much brighter `a` is than `b` in one channel, on the whole.
fn lean(a: &Frame, b: &Frame, channel: usize) -> f64 {
    let sum = |frame: &Frame| -> f64 {
        (frame.pixels().chunks_exact(4))
            .map(|pixel| f64::from(pixel[channel]))
            .sum()
    };
    (sum(a) - sum(b)) / f64::from(SIZE.0 * SIZE.1)
}

/// An edit of every kind of frame: whole shots, a shot with a smaller one
/// over it, one hidden by another, one zoomed, one half see-through before it
/// is whole, and one whose
/// file runs out before it ends.
#[test]
fn undrawn_frames_are_the_drawn_ones() {
    let dir = folder("edit");
    let (one, two) = (dir.join("one.mp4"), dir.join("two.mp4"));
    footage(&one, 120, 40);
    footage(&two, 60, 200);

    // Frames 0-59, whole; 20-29 with a small shot over them, 40-49 hidden.
    let mut small = shot(&two, 1, 20.0 / 30.0, 10.0 / 30.0, 0.0);
    small.scale = 0.4;
    // 60-79 zoomed, 80-89 half see-through, 90-99 whole, 100-129 read past the file's end.
    let mut zoomed = shot(&one, 0, 2.0, 20.0 / 30.0, 1.0);
    zoomed.scale = 1.3;
    let mut faint = shot(&one, 0, 80.0 / 30.0, 10.0 / 30.0, 0.5);
    faint.opacity = 0.5;
    let clips = [
        shot(&one, 0, 0.0, 2.0, 0.5),
        small,
        shot(&two, 1, 40.0 / 30.0, 10.0 / 30.0, 1.0),
        zoomed,
        faint,
        shot(&one, 0, 3.0, 10.0 / 30.0, 0.5),
        shot(&two, 0, 100.0 / 30.0, 1.0, 40.0 / 30.0),
    ];
    for range in [
        concat_media::ColorRange::Limited,
        concat_media::ColorRange::Full,
    ] {
        let (drawn, none) = exported(&dir, &clips, true, range, None);
        let (straight, sent) = exported(&dir, &clips, false, range, None);
        assert_eq!(none, 0, "the switch draws every frame");
        // 0-19, 30-59, 90-99, and the last shot's own 20.
        assert!(sent == 80, "{sent} frames were sent undrawn");
        assert_eq!(drawn.len(), 130);
        same(&straight, &drawn);
        // And nearer the footage than the drawn ones: frame 0 is its 15th.
        let source = frames_of(&one.to_string_lossy());
        for index in 0..20 {
            let (sent, drew) = (
                apart(&straight[index], &source[index + 15]),
                apart(&drawn[index], &source[index + 15]),
            );
            assert!(
                sent <= drew + 0.1,
                "frame {index}: {sent:.2} against {drew:.2}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two runs side by side, their parts joined, are the whole all the same.
#[test]
fn undrawn_frames_join_across_lanes() {
    let dir = folder("lanes");
    let one = dir.join("one.mp4");
    footage(&one, 150, 90);
    let clips = [shot(&one, 0, 0.0, 5.0, 0.0)];
    let resume = || {
        Some(parts::Resume {
            key: "lanes".into(),
            part_frames: Some(40),
            side_by_side: true,
            ..parts::Resume::default()
        })
    };
    let limited = concat_media::ColorRange::Limited;
    let (drawn, _) = exported(&dir, &clips, true, limited, None);
    let (straight, sent) = exported(&dir, &clips, false, limited, resume());
    assert_eq!(sent, 150, "each frame is counted once");
    same(&straight, &drawn);
    let _ = std::fs::remove_dir_all(&dir);
}
