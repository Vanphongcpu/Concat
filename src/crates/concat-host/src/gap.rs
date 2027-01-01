// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! A network that is gone for a while is waited for, where there is work that
//! takes an hour and nobody at it.
//!
//! Of a real narration the home router stopped answering what a name's number
//! is, now and then, for a minute or two. The model, YouTube, the papers and
//! the cutter each took it for a failure of its own: 35 scenes were thrown
//! away and the run ended. All of them wait here now, for the one thing.
//! Who stands by and waits for an answer is told at once, as before: only
//! while somebody is [`patient`].

use std::cell::Cell;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Between two looks at whether it is back.
const APART: Duration = Duration::from_secs(5);
/// The question itself is asked again this often, whatever the looks say: the
/// app is left alone for hours, and goes on by itself whenever it can.
const ANYWAY: Duration = Duration::from_secs(60);
/// A name not found while others are: asked for again after each of these.
const AGAIN: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(10),
];
/// Where every name there could be is found. One never asked for before is not
/// known from the last time, as those of YouTube are to Windows for a while
/// after the network has gone.
const ANY: [&str; 3] = ["github.io", "blogspot.com", "wordpress.com"];

/// What a failure says of the network.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gap {
    /// Nothing: it is the answer.
    Not,
    /// The connection failed: for want of a network, if there is none.
    Lost,
    /// A name was not found.
    Name,
}

type Stops = Vec<(u64, Arc<AtomicBool>)>;
static PATIENT: Mutex<Stops> = Mutex::new(Vec::new());
/// How many wait just now.
static WAITING: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static WAITED: Cell<f64> = const { Cell::new(0.0) };
}

fn held<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// For as long as this is held the network is waited for.
pub struct Patient(u64);

impl Drop for Patient {
    fn drop(&mut self) {
        held(&PATIENT).retain(|(id, _)| *id != self.0);
    }
}

/// Has every question wait for the network, until `stop`.
pub fn patient(stop: &Arc<AtomicBool>) -> Patient {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    held(&PATIENT).push((id, Arc::clone(stop)));
    Patient(id)
}

/// Whether something waits for the network just now.
pub fn waiting() -> bool {
    WAITING.load(Ordering::Relaxed) > 0
}

/// How long this thread has waited since it was last asked, in seconds.
pub fn waited() -> f64 {
    WAITED.replace(0.0)
}

/// Whether there is no network: not one of the places that are always there is
/// found and answers. Many ask at once and one looks.
pub fn is_out() -> bool {
    // A trial's: there is none while this file is there.
    if let Some(sign) = std::env::var_os("CONCAT_NETWORK_TEST_FILE") {
        return std::path::Path::new(&sign).exists();
    }
    // Names are the proxy's to find, and may be unknown here.
    if crate::route::for_url("https://www.youtube.com/").is_some() {
        return false;
    }
    static LAST: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let mut last = held(&LAST);
    if let Some((at, out)) = *last
        && at.elapsed() < APART
    {
        return out;
    }
    let (tell, told) = std::sync::mpsc::channel();
    let new = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_micros());
    for place in ANY {
        let tell = tell.clone();
        std::thread::spawn(move || {
            let found = (format!("n{new}.{place}"), 443).to_socket_addrs();
            let answers = found.is_ok_and(|mut found| {
                found.any(|at| TcpStream::connect_timeout(&at, Duration::from_secs(3)).is_ok())
            });
            let _ = tell.send(answers);
        });
    }
    drop(tell);
    let until = Instant::now() + Duration::from_secs(8);
    let mut out = true;
    while let Ok(answers) = told.recv_timeout(until.saturating_duration_since(Instant::now())) {
        if answers {
            out = false;
            break;
        }
    }
    *last = Some((Instant::now(), out));
    out
}

/// `ask`, and again once the network is back where `gap` says that it failed
/// for want of one.
pub fn over<T, E>(gap: impl Fn(&E) -> Gap, ask: impl FnMut() -> Result<T, E>) -> Result<T, E> {
    let stop = held(&PATIENT).last().map(|(_, stop)| Arc::clone(stop));
    let Some(stop) = stop else {
        return { ask }();
    };
    waited_for(&stop, &is_out, (APART, ANYWAY), &AGAIN, gap, ask)
}

fn waited_for<T, E>(
    stop: &AtomicBool,
    is_out: &dyn Fn() -> bool,
    (apart, anyway): (Duration, Duration),
    again: &[Duration],
    gap: impl Fn(&E) -> Gap,
    mut ask: impl FnMut() -> Result<T, E>,
) -> Result<T, E> {
    let stopped = || stop.load(Ordering::Relaxed);
    let rest = |long: Duration| {
        let since = Instant::now();
        while since.elapsed() < long && !stopped() {
            std::thread::sleep(Duration::from_millis(100).min(long));
        }
        WAITED.set(WAITED.get() + since.elapsed().as_secs_f64());
    };
    let mut again = again.iter();
    loop {
        let answer = ask();
        let Err(why) = &answer else {
            return answer;
        };
        let gap = gap(why);
        if gap == Gap::Not || stopped() {
            return answer;
        }
        if is_out() {
            /// Told of however this ends.
            struct Waits;
            impl Drop for Waits {
                fn drop(&mut self) {
                    WAITING.fetch_sub(1, Ordering::Relaxed);
                }
            }
            if WAITING.fetch_add(1, Ordering::Relaxed) == 0 {
                log::warn!("network: there is none, and it is waited for");
            }
            let _waits = Waits;
            let since = Instant::now();
            while since.elapsed() < anyway {
                rest(apart);
                if stopped() {
                    return answer;
                }
                if !is_out() {
                    log::info!(
                        "network: it is back after {:.0} s",
                        since.elapsed().as_secs_f64()
                    );
                    break;
                }
            }
            continue;
        }
        match again.next() {
            Some(long) if gap == Gap::Name => rest(*long),
            _ => return answer,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUICK: (Duration, Duration) = (Duration::from_millis(1), Duration::from_secs(20));
    const SOON: [Duration; 3] = [Duration::from_millis(1); 3];

    /// Asks with a network that is out for the first `out` looks at it: what
    /// came of it, and how often it was asked.
    fn asked(out: usize, gap: Gap, fails: usize) -> (Result<(), ()>, usize) {
        let (looks, times) = (AtomicUsize::new(0), Cell::new(0));
        let answer = waited_for(
            &AtomicBool::new(false),
            &|| looks.fetch_add(1, Ordering::Relaxed) < out,
            QUICK,
            &SOON,
            |()| gap,
            || {
                times.set(times.get() + 1);
                if times.get() <= fails {
                    Err(())
                } else {
                    Ok(())
                }
            },
        );
        (answer, times.get())
    }

    #[test]
    fn a_network_that_comes_back_is_waited_for() {
        // Gone for a while: asked once more when it is back, and not meanwhile.
        assert_eq!(asked(5, Gap::Lost, 1), (Ok(()), 2));
        assert_eq!(asked(5, Gap::Name, 1), (Ok(()), 2));
        // There all the time: a name is asked for again, and no more than so
        // often; a connection that is turned down is the answer.
        assert_eq!(asked(0, Gap::Name, 2), (Ok(()), 3));
        assert_eq!(asked(0, Gap::Name, 99), (Err(()), 4));
        assert_eq!(asked(0, Gap::Lost, 1), (Err(()), 1));
        // What is no matter of the network is never waited for.
        assert_eq!(asked(5, Gap::Not, 1), (Err(()), 1));
    }

    #[test]
    fn it_is_tried_again_by_itself_until_it_is_stopped() {
        let (go, times) = (AtomicBool::new(false), Cell::new(0));
        // By the looks it never comes back; asked all the same, again and
        // again, and there is no end to it.
        let often = (Duration::from_millis(1), Duration::from_millis(3));
        let ask = || {
            times.set(times.get() + 1);
            if times.get() < 30 { Err(()) } else { Ok(()) }
        };
        let name = |(): &()| Gap::Name;
        assert!(waited_for(&go, &|| true, often, &SOON, name, ask).is_ok());
        assert_eq!(times.get(), 30);
        // Stopped by the user it ends at once.
        let (stop, times) = (AtomicBool::new(false), Cell::new(0));
        let ask = || {
            times.set(times.get() + 1);
            stop.store(times.get() == 3, Ordering::Relaxed);
            Err::<(), ()>(())
        };
        assert!(waited_for(&stop, &|| true, often, &SOON, name, ask).is_err());
        assert_eq!(times.get(), 3);
        assert!(!waiting());
    }
}
