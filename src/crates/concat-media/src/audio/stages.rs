// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! A clip's effect chain run ahead of the mix, on threads of its own.
//!
//! A filter graph runs on one core, and an effect can cost more than all
//! the rest of an export: sixteen minutes of a voice through noise
//! reduction, loudness and a clean-up took 38 s on a sixteen-thread laptop
//! with fifteen of them idle. So a chain is cut into stages at its heavy
//! filters, each stage a graph on its own thread that hands its frames to
//! the next, and the mix takes what the last gives. Every sample goes
//! through the same filters in the same order, each with all the sound
//! before it: nothing is cut into pieces and joined, so a compressor or a
//! loudness reading that remembers is not disturbed.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread::JoinHandle;

use ffmpeg_the_third as ffmpeg;
use ffmpeg_the_third::filter;
use ffmpeg_the_third::util::frame::audio::Audio;

use super::loudness::{self, Loudness, Target};
use crate::error::{Error, Result};
use crate::ffi;

/// The frames a stage may be ahead of the one that reads it.
const AHEAD: usize = 32;

/// The most stages one clip's chain is cut into.
const STAGES: usize = 4;

/// The most clips of one mix that get threads of their own; a mix of more
/// runs its chains in its own graph, as every mix once did. A voice cut at
/// every pause is dozens of clips with the same chain, all read from the
/// start of the mix on: most of their threads wait, and as many run as
/// there are cores.
pub(super) const CLIPS: usize = 64;

/// The clips past which each may be only [`AHEAD_CROWDED`] frames ahead, for
/// what the frames of so many hold.
const CROWD: usize = 8;
const AHEAD_CROWDED: usize = 4;

/// The filters worth a thread: what they cost dwarfs handing frames over.
const HEAVY: [&str; 8] = [
    "afftdn",
    "afwtdn",
    "anlmdn",
    "loudnorm",
    "dynaudnorm",
    "firequalizer",
    "superequalizer",
    "adeclick",
];

/// `chain` at its top-level commas: its filters, as they are written.
fn filters(chain: &str) -> Vec<&str> {
    let mut filters = Vec::new();
    let (mut from, mut quoted, mut escaped) = (0, false, false);
    for (at, c) in chain.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if !quoted => escaped = true,
            '\'' => quoted = !quoted,
            ',' if !quoted => {
                filters.push(&chain[from..at]);
                from = at + 1;
            }
            _ => {}
        }
    }
    filters.push(&chain[from..]);
    filters
}

/// What a stage does.
#[derive(Debug, PartialEq)]
enum Work {
    /// A graph of these filters.
    Graph(String),
    /// [`loudness`], on frames of its own rate and doubles.
    Loudness(Target),
}

/// `spec` as the stages it takes: itself, but where it holds a `loudnorm`
/// this has its own of, what is before it, it and what is after.
fn works(spec: String) -> Vec<Work> {
    let filters = filters(&spec);
    let found = (filters.iter().enumerate())
        .find_map(|(at, filter)| Target::parse(filter).map(|target| (at, target)));
    let Some((at, target)) = found else {
        return vec![Work::Graph(spec)];
    };
    // What FFmpeg puts before its own, which takes nothing else.
    let mut before = filters[..at].to_vec();
    let rate = format!("aresample={}", loudness::RATE);
    before.extend([rate.as_str(), "aformat=sample_fmts=dbl"]);
    let mut works = vec![Work::Graph(before.join(",")), Work::Loudness(target)];
    if at + 1 < filters.len() {
        works.extend(self::works(filters[at + 1..].join(",")));
    }
    works
}

/// `chain` cut before each heavy filter but the first, so that every part
/// has at most one until there are [`STAGES`]. The parts joined by commas
/// are the chain.
pub(super) fn split(chain: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut holds_heavy = false;
    for one in filters(chain) {
        let name = one.trim().split(['=', '@']).next().unwrap_or_default();
        let heavy = HEAVY.contains(&name);
        match parts.last_mut() {
            Some(part) if !(heavy && holds_heavy) => {
                part.push(',');
                part.push_str(one);
                holds_heavy |= heavy;
            }
            _ => {
                parts.push(one.to_owned());
                holds_heavy = heavy;
            }
        }
    }
    // Past the most there may be, the rest runs as one.
    if parts.len() > STAGES {
        let rest = parts.split_off(STAGES - 1).join(",");
        parts.push(rest);
    }
    parts
}

/// The sound a chain of stages gives, read a frame at a time.
pub(super) struct Staged {
    /// `None` once dropped, which is what stops the threads.
    frames: Option<Receiver<Result<Audio>>>,
    threads: Vec<JoinHandle<()>>,
}

impl Staged {
    /// Runs `source` through `specs`, one graph and one thread each. The
    /// frames a stage reads are stamped from `origin` seconds on, by the
    /// count of their samples, but for the first stage's, which come from
    /// `source` stamped already. `crowd`: how many clips are run so.
    pub(super) fn start(
        path: &Path,
        source: impl FnMut() -> Result<Option<Audio>> + Send + 'static,
        specs: Vec<String>,
        origin: f64,
        crowd: usize,
    ) -> Result<Self> {
        let ahead = if crowd > CROWD { AHEAD_CROWDED } else { AHEAD };
        let works = specs.into_iter().flat_map(works).collect();
        Self::run_all(path, source, works, origin, ahead)
    }

    /// [`Staged::start`] with its stages decided, each up to `ahead` frames
    /// before the one that reads it.
    fn run_all(
        path: &Path,
        source: impl FnMut() -> Result<Option<Audio>> + Send + 'static,
        works: Vec<Work>,
        origin: f64,
        ahead: usize,
    ) -> Result<Self> {
        let mut threads = Vec::with_capacity(works.len());
        let mut before: Option<Receiver<Result<Audio>>> = None;
        let mut source = Some(source);
        for work in works {
            let (sender, receiver) = sync_channel(ahead);
            let path = path.to_path_buf();
            let builder = std::thread::Builder::new().name("audio stage".to_owned());
            let thread = match before.take() {
                None => {
                    let mut source = source.take().expect("only the first stage has none before");
                    builder.spawn(move || run(&path, &work, &mut source, &sender))
                }
                Some(before) => {
                    let mut sent: Option<i64> = None;
                    let mut read = move || match before.recv() {
                        Ok(Ok(mut frame)) => {
                            let at = sent.unwrap_or_else(|| {
                                (origin * f64::from(frame.rate())).round() as i64
                            });
                            frame.set_pts(Some(at));
                            sent = Some(at + frame.samples() as i64);
                            Ok(Some(frame))
                        }
                        Ok(Err(error)) => Err(error),
                        Err(_) => Ok(None),
                    };
                    builder.spawn(move || run(&path, &work, &mut read, &sender))
                }
            }
            .map_err(|error| Error::Io {
                path: PathBuf::from("audio stage"),
                source: error,
            })?;
            threads.push(thread);
            before = Some(receiver);
        }
        Ok(Self {
            frames: before,
            threads,
        })
    }

    /// The next frame, or `None` at the end of the sound.
    pub(super) fn next(&mut self) -> Result<Option<Audio>> {
        match self.frames.as_ref().map(Receiver::recv) {
            Some(Ok(frame)) => frame.map(Some),
            Some(Err(_)) | None => Ok(None),
        }
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        // With nobody reading, each stage's next send fails and it ends,
        // which ends the one before it: a mix cancelled waits a frame.
        self.frames = None;
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

/// One stage, from its first frame to its last or its first error.
fn run(
    path: &Path,
    work: &Work,
    source: &mut dyn FnMut() -> Result<Option<Audio>>,
    sender: &SyncSender<Result<Audio>>,
) {
    let ran = match work {
        Work::Graph(spec) => pump(path, spec, source, sender),
        Work::Loudness(target) => level(path, *target, source, sender),
    };
    if let Err(error) = ran {
        let _ = sender.send(Err(error));
    }
}

/// [`Loudness`] over a source of doubles, side by side.
fn level(
    path: &Path,
    target: Target,
    source: &mut dyn FnMut() -> Result<Option<Audio>>,
    sender: &SyncSender<Result<Audio>>,
) -> Result<()> {
    let mut running: Option<(Loudness, ffmpeg::ChannelLayout<'static>, usize)> = None;
    let mut given: Vec<f64> = Vec::new();
    loop {
        let frame = source()?;
        match &frame {
            Some(frame) => {
                let channels = frame.ch_layout().channels() as usize;
                let (loudness, ..) = running.get_or_insert_with(|| {
                    let layout = frame.ch_layout().into_owned().into();
                    (Loudness::new(target, channels), layout, channels)
                });
                // The plane may be padded past its samples.
                let bytes = &frame.data(0)[..frame.samples() * channels * 8];
                let samples: Vec<f64> = (bytes.chunks_exact(8))
                    .map(|bytes| f64::from_ne_bytes(bytes.try_into().expect("eight")))
                    .collect();
                loudness.feed(&samples, &mut given);
            }
            None => {
                if let Some((loudness, ..)) = &mut running {
                    loudness.finish(&mut given);
                }
            }
        }
        if let Some((_, layout, channels)) = &running {
            // A tenth of a second a frame, however much came at once.
            for some in given.chunks(loudness::RATE as usize / 10 * channels) {
                let mut out = Audio::empty();
                // SAFETY: an empty frame's own allocation, for the format,
                // size and layout just set on it; asked again below through
                // `data_mut`, which reads what it allocated.
                let allocated = unsafe {
                    out.set_format(ffmpeg::util::format::Sample::F64(
                        ffmpeg::util::format::sample::Type::Packed,
                    ));
                    out.set_samples(some.len() / channels);
                    out.set_ch_layout(layout.clone());
                    out.set_rate(loudness::RATE);
                    ffmpeg::sys::av_frame_get_buffer(out.as_mut_ptr(), 0)
                };
                if allocated < 0 {
                    let error = ffmpeg::Error::from(allocated);
                    return Err(ffi::fail("filter output", path, error));
                }
                for (bytes, sample) in out.data_mut(0).chunks_exact_mut(8).zip(some) {
                    bytes.copy_from_slice(&sample.to_ne_bytes());
                }
                if sender.send(Ok(out)).is_err() {
                    return Ok(());
                }
            }
            given.clear();
        }
        if frame.is_none() {
            return Ok(());
        }
    }
}

fn pump(
    path: &Path,
    spec: &str,
    source: &mut dyn FnMut() -> Result<Option<Audio>>,
    sender: &SyncSender<Result<Audio>>,
) -> Result<()> {
    let Some(first) = source()? else {
        return Ok(());
    };
    ffi::begin();
    let mut graph = graph(path, spec, &first)?;
    let mut next = Some(first);
    loop {
        {
            let mut input = graph.get("in").expect("the stage has an input");
            match &next {
                Some(frame) => match input.source().add(frame) {
                    Ok(()) => {}
                    // A trim that has all it wants takes no more.
                    Err(ffmpeg::Error::Eof) => next = None,
                    Err(error) => return Err(ffi::fail("filter", path, error)),
                },
                None => {
                    let _ = input.source().flush();
                }
            }
        }
        loop {
            let mut frame = Audio::empty();
            let pulled = {
                let mut output = graph.get("out").expect("the stage has an output");
                output.sink().frame(&mut frame)
            };
            match pulled {
                Ok(()) => {
                    if sender.send(Ok(frame)).is_err() {
                        return Ok(());
                    }
                }
                Err(ffmpeg::Error::Eof) => return Ok(()),
                Err(error) if ffi::is_again(&error) => break,
                Err(error) => return Err(ffi::fail("filter output", path, error)),
            }
        }
        // Flushed, drained and still not at its end: it has no more.
        if next.is_none() {
            return Ok(());
        }
        next = source()?;
    }
}

/// `spec` between a source of frames like `first` and a sink that takes
/// whatever comes.
fn graph(path: &Path, spec: &str, first: &Audio) -> Result<filter::Graph> {
    let missing = |name: &str| Error::Missing {
        what: "filter",
        name: name.to_owned(),
    };
    let mut graph = filter::Graph::new();
    // On this thread alone: left to itself each graph makes a pool of a
    // thread a core, for filters that gain nothing by it on two channels.
    // SAFETY: a live graph with no filter in it yet; a plain integer.
    unsafe {
        (*graph.as_mut_ptr()).nb_threads = 1;
    }
    let rate = first.rate();
    let args = format!(
        "time_base=1/{rate}:sample_rate={rate}:sample_fmt={}:channel_layout={}",
        first.format().name(),
        first.ch_layout().description()
    );
    graph
        .add(
            &filter::find("abuffer").ok_or_else(|| missing("abuffer"))?,
            "in",
            &args,
        )
        .map_err(|error| ffi::fail_said("buffer source", path, error))?;
    graph
        .add(
            &filter::find("abuffersink").ok_or_else(|| missing("abuffersink"))?,
            "out",
            "",
        )
        .map_err(|error| ffi::fail_said("buffer sink", path, error))?;
    graph
        .output("in", 0)
        .and_then(|parser| parser.input("out", 0))
        .and_then(|parser| parser.parse(spec))
        .map_err(|error| ffi::fail_said("filter graph", path, error))?;
    graph
        .validate()
        .map_err(|error| ffi::fail_said("filter graph", path, error))?;
    Ok(graph)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ffmpeg_the_third::ChannelLayout;
    use ffmpeg_the_third::util::format::sample::{Sample, Type};

    /// `sound`, interleaved at 48 kHz, through `works`, as doubles.
    fn through(works: Vec<Work>, sound: &[f32], channels: usize) -> Vec<f64> {
        let mut frames: std::collections::VecDeque<Vec<f32>> = (sound.chunks(1021 * channels))
            .map(<[f32]>::to_vec)
            .collect();
        let mut stamp = 0;
        let source = move || {
            let Some(samples) = frames.pop_front() else {
                return Ok(None);
            };
            let layout = if channels == 1 {
                ChannelLayout::MONO
            } else {
                ChannelLayout::STEREO
            };
            let count = samples.len() / channels;
            let mut frame = Audio::new(
                Sample::F32(Type::Packed),
                count,
                layout.mask().expect("a mask"),
            );
            frame.set_ch_layout(layout);
            frame.set_rate(48_000);
            for (bytes, sample) in frame.data_mut(0).chunks_exact_mut(4).zip(&samples) {
                bytes.copy_from_slice(&sample.to_ne_bytes());
            }
            frame.set_pts(Some(stamp));
            stamp += count as i64;
            Ok(Some(frame))
        };
        let mut staged =
            Staged::run_all(Path::new("test"), source, works, 0.0, AHEAD).expect("starts");
        let mut out = Vec::new();
        while let Some(frame) = staged.next().expect("runs") {
            let bytes = &frame.data(0)[..frame.samples() * channels * 8];
            out.extend(
                (bytes.chunks_exact(8)).map(|b| f64::from_ne_bytes(b.try_into().expect("8"))),
            );
        }
        out
    }

    /// Speech, as far as a level goes: phrases of every loudness with
    /// pauses between, some long, and a click now and then over the ceiling.
    fn talk(seconds: f64, channels: usize, silence: f64) -> Vec<f32> {
        let mut seed = 7_u64;
        let mut chance = move || {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 40) as f64 / f64::from(1 << 24)
        };
        let total = (seconds * 48_000.0) as usize;
        let mut out = vec![0.0_f32; total * channels];
        let mut at = (silence * 48_000.0) as usize;
        while at < total {
            let length = ((0.5 + 4.0 * chance()) * 48_000.0) as usize;
            let loud = 10f64.powf((-30.0 + 29.0 * chance()) / 20.0);
            let pitch = 90.0 + 160.0 * chance();
            for n in 0..length.min(total - at) {
                let t = n as f64 / 48_000.0;
                let voice = (1..9)
                    .map(|k| {
                        (std::f64::consts::TAU * pitch * f64::from(k) * t).sin() / f64::from(k)
                    })
                    .sum::<f64>();
                let level = loud * (0.4 + 0.6 * (t * 9.0).sin().abs());
                let click = if chance() > 0.99997 { 0.9 } else { 0.0 };
                for channel in 0..channels {
                    let side = if channel == 0 { 1.0 } else { 0.7 };
                    out[(at + n) * channels + channel] = ((voice * level + click) * side) as f32;
                }
            }
            at += length + (chance() * 48_000.0 * if chance() > 0.8 { 6.0 } else { 0.8 }) as usize;
        }
        out
    }

    /// The loudness stage gives what FFmpeg's filter does, sample for
    /// sample: speech, mono and stereo, a start in silence, a sound too
    /// short to ride and one that ends part way through a step.
    #[test]
    fn the_loudness_stage_is_loudnorm() {
        crate::ffi::init();
        let quiet: Vec<f32> = talk(20.0, 2, 0.0).iter().map(|x| x * 0.01).collect();
        for (name, sound, channels) in [
            ("stereo", talk(47.037, 2, 0.0), 2),
            ("mono", talk(31.5, 1, 0.0), 1),
            ("after silence", talk(30.0, 2, 8.2), 2),
            ("quiet", quiet, 2),
            ("three seconds", talk(3.0, 2, 0.0), 2),
            ("short", talk(1.7, 2, 0.0), 2),
        ] {
            for filter in [
                "loudnorm=I=-14.0:TP=-1.5:LRA=11",
                "loudnorm=I=-23.0:TP=-1.5:LRA=11",
            ] {
                let ours = works(filter.to_owned());
                assert!(matches!(ours[..], [Work::Graph(_), Work::Loudness(_)]));
                let ours = through(ours, &sound, channels);
                let whole = vec![Work::Graph(filter.to_owned())];
                let theirs = through(whole, &sound, channels);
                assert_eq!(ours.len(), theirs.len(), "{name}: as long");
                let worst = (ours.iter().zip(&theirs).enumerate())
                    .map(|(at, (a, b))| ((a - b).abs(), at))
                    .fold(
                        (0.0, 0),
                        |most, now| if now.0 > most.0 { now } else { most },
                    );
                let peak = theirs.iter().fold(0.0_f64, |peak, x| peak.max(x.abs()));
                eprintln!(
                    "{name} {filter}: worst {:.1e} at {}, peak {peak:.3}",
                    worst.0, worst.1
                );
                assert!(worst.0 < 1e-9, "{name}, {filter}: {worst:?}");
            }
        }
    }

    #[test]
    fn only_a_plain_loudnorm_is_taken_over() {
        let graph = |spec: &str| Work::Graph(spec.to_owned());
        let taken = works("highpass=f=80,loudnorm=I=-14:TP=-1.5:LRA=11,aresample=48000".into());
        assert_eq!(taken.len(), 3);
        assert_eq!(
            taken[0],
            graph("highpass=f=80,aresample=192000,aformat=sample_fmts=dbl")
        );
        assert_eq!(taken[2], graph("aresample=48000"));
        for left in [
            "loudnorm",
            "loudnorm=I=-14",
            "loudnorm=I=-14:TP=-1.5:LRA=11:linear=false",
            "loudnorm=I=2:TP=-1.5:LRA=11",
            "afftdn=nf=-35",
        ] {
            assert_eq!(works(left.to_owned()), [graph(left)]);
        }
    }

    #[test]
    fn a_chain_is_cut_at_its_heavy_filters_and_nowhere_else() {
        let chain = "afftdn=nf=-35:nr=21,loudnorm=I=-23,aresample=48000,highpass=f=80,\
                     afftdn=nf=-37,alimiter=limit=0.95";
        let parts = split(chain);
        assert_eq!(parts.len(), 3, "{parts:?}");
        assert_eq!(parts[1], "loudnorm=I=-23,aresample=48000,highpass=f=80");
        assert_eq!(parts.join(","), chain);

        // Light filters are not worth a second thread, and a comma inside
        // quotes, or escaped, is no filter's end.
        for whole in [
            "highpass=f=80,alimiter=limit=0.95",
            "afftdn,volume='if(lt(t,1),1,afftdn)',anull",
            "afftdn,volume=min(1\\,afftdn),anull",
        ] {
            assert_eq!(split(whole), [whole]);
        }
        let many = ["loudnorm"; 7].join(",");
        assert_eq!(split(&many).len(), STAGES);
        assert_eq!(split(&many).join(","), many);
    }
}
