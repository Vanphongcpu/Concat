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

use crate::error::{Error, Result};
use crate::ffi;

/// The frames a stage may be ahead of the one that reads it.
const AHEAD: usize = 32;

/// The most stages one clip's chain is cut into.
const STAGES: usize = 4;

/// The most clips of one mix that get threads of their own; a mix of more
/// runs its chains in its own graph, as every mix once did.
pub(super) const CLIPS: usize = 8;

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

/// `chain` cut before each heavy filter but the first, so that every part
/// has at most one until there are [`STAGES`]. The parts joined by commas
/// are the chain.
pub(super) fn split(chain: &str) -> Vec<String> {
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

    let mut parts: Vec<String> = Vec::new();
    let mut holds_heavy = false;
    for one in filters {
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
    /// `source` stamped already.
    pub(super) fn start(
        path: &Path,
        source: impl FnMut() -> Result<Option<Audio>> + Send + 'static,
        specs: Vec<String>,
        origin: f64,
    ) -> Result<Self> {
        let mut threads = Vec::with_capacity(specs.len());
        let mut before: Option<Receiver<Result<Audio>>> = None;
        let mut source = Some(source);
        for spec in specs {
            let (sender, receiver) = sync_channel(AHEAD);
            let path = path.to_path_buf();
            let builder = std::thread::Builder::new().name("audio stage".to_owned());
            let thread = match before.take() {
                None => {
                    let mut source = source.take().expect("only the first stage has none before");
                    builder.spawn(move || run(&path, &spec, &mut source, &sender))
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
                    builder.spawn(move || run(&path, &spec, &mut read, &sender))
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
    spec: &str,
    source: &mut dyn FnMut() -> Result<Option<Audio>>,
    sender: &SyncSender<Result<Audio>>,
) {
    if let Err(error) = pump(path, spec, source, sender) {
        let _ = sender.send(Err(error));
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
