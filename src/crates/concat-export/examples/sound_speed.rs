// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! How long the sound alone takes: `sound_speed FILE SECONDS CLIPS CHAIN OUT`
//! cuts the file's first seconds into that many clips, each under the chain
//! ("" for none), and writes OUT (.mp3, .m4a or .wav).

use std::sync::atomic::AtomicBool;

use concat_export::{ClipKind, ExportClip, ExportRequest, Reporter, render_audio};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [file, seconds, cuts, chain, out] = &args[..] else {
        panic!("FILE SECONDS CLIPS CHAIN OUT");
    };
    let (seconds, cuts): (f64, u32) = (seconds.parse().unwrap(), cuts.parse().unwrap());
    let length = seconds / f64::from(cuts);
    let clips = (0..cuts)
        .map(|nth| {
            let start = f64::from(nth) * length;
            let mut clip = ExportClip::blank(ClipKind::Audio, start, length, 0);
            clip.path.clone_from(file);
            clip.source_start = start;
            clip.has_audio = Some(true);
            clip.filter_chain.clone_from(chain);
            clip
        })
        .collect();
    let request: ExportRequest = ExportRequest {
        canvas: [0, 0, 0, 255],
        output: out.clone(),
        width: 64,
        height: 64,
        rate_num: 30,
        rate_den: 1,
        crf: 20,
        preset: "veryfast".into(),
        codec: concat_media::VideoCodec::H264,
        ten_bit: false,
        rate_mode: concat_media::RateMode::Vbr,
        bitrate_kbps: 192,
        color_range: concat_media::ColorRange::Limited,
        color_space: concat_export::ColorSpace::Sdr,
        hdr: false,
        effect_time_offset: 0.0,
        clips,
        resume: None,
    };
    let begun = std::time::Instant::now();
    render_audio(
        &request,
        Reporter {
            progress: &mut |_, _, _| {},
            cancel: &AtomicBool::new(false),
        },
    )
    .unwrap();
    println!("{:.2} s", begun.elapsed().as_secs_f64());
}
