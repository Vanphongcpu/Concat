// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Several of the user's own keys to one service: the next is taken when
//! one no longer opens it - taken back, or mistyped.
//!
//! One whose free allowance is used up is not passed over for the next: that
//! is a limit the service set, and going round it by the other keys is what
//! their terms end a user's access for. Who asks waits, or asks elsewhere.
//! One that is paid for and has come to the end of what was paid is: the
//! next is asked, and it again after an hour.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Those refused since Concat was started.
static REFUSED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Those paid for and used up, and since when.
static DRAINED: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);
const REST: Duration = Duration::from_secs(60 * 60);

/// What an answer says of the key it was asked with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    /// Nothing: the answer is the answer.
    Stands,
    /// It no longer opens the service.
    Broken,
    /// It is paid for, and what was paid is used up.
    Drained,
}

/// Whether what was paid for `key` was used up a little while ago.
pub fn drained(key: &str) -> bool {
    let held = DRAINED.lock().unwrap_or_else(PoisonError::into_inner);
    (held.as_ref().and_then(|held| held.get(key))).is_some_and(|since| since.elapsed() < REST)
}

fn drain(key: &str) {
    let mut held = DRAINED.lock().unwrap_or_else(PoisonError::into_inner);
    held.get_or_insert_default()
        .insert(key.to_owned(), Instant::now());
}

/// The keys in what was pasted: one, or several with anything between them
/// a key cannot have. None where part of it is no key.
pub fn parted(text: &str) -> Option<Vec<String>> {
    let keys: Vec<String> = text
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';'))
        .filter(|key| !key.is_empty())
        .map(str::to_owned)
        .collect();
    // What a header cannot carry is no key.
    let fits = |key: &String| key.chars().all(|c| c.is_ascii_graphic());
    (!keys.is_empty() && keys.iter().all(fits)).then_some(keys)
}

/// Whether `key` was turned away.
pub fn refused(key: &str) -> bool {
    let held = REFUSED.lock().unwrap_or_else(PoisonError::into_inner);
    held.as_ref().is_some_and(|held| held.contains(key))
}

fn refuse(key: &str) {
    let mut held = REFUSED.lock().unwrap_or_else(PoisonError::into_inner);
    held.get_or_insert_default().insert(key.to_owned());
}

/// `ask` with the first of `keys` that is not turned away, as `wrong` tells
/// an answer; those turned away before are only asked when all were. None
/// without a key.
pub fn each<K: AsRef<str>, T, E>(
    keys: &[K],
    wrong: impl Fn(&E) -> bool,
    mut ask: impl FnMut(&str) -> Result<T, E>,
) -> Option<Result<T, E>> {
    let told = |why: &E| {
        if wrong(why) {
            Told::Broken
        } else {
            Told::Stands
        }
    };
    each_told(keys, told, |key| ask(key.as_ref()))
}

/// [`each`] for a service that tells a key used up from one that is broken.
pub fn each_told<K: AsRef<str>, T, E>(
    keys: &[K],
    told: impl Fn(&E) -> Told,
    mut ask: impl FnMut(&K) -> Result<T, E>,
) -> Option<Result<T, E>> {
    let fresh: Vec<&K> = (keys.iter())
        .filter(|key| !refused((*key).as_ref()) && !drained((*key).as_ref()))
        .collect();
    let turn = if fresh.is_empty() {
        keys.iter().collect()
    } else {
        fresh
    };
    let mut last = None;
    for key in turn {
        let answer = ask(key);
        match answer.as_ref().err().map(&told) {
            Some(Told::Broken) => {
                log::warn!("keys: one was turned away; the next is asked, if there is one");
                refuse(key.as_ref());
            }
            Some(Told::Drained) => {
                log::warn!("keys: what was paid for one is used up; the next is asked");
                drain(key.as_ref());
            }
            _ => return Some(answer),
        }
        last = Some(answer);
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_key_gives_way_and_a_spent_one_does_not() {
        let keys = ["k-broken", "k-spent", "k-good"].map(str::to_owned);
        let mut asked = Vec::new();
        let mut ask = |key: &str| {
            asked.push(key.to_owned());
            match key {
                "k-broken" => Err("wrong"),
                "k-spent" => Err("spent"),
                _ => Ok(()),
            }
        };
        let wrong = |why: &&str| *why == "wrong";
        assert_eq!(each(&keys, wrong, &mut ask), Some(Err("spent")));
        assert_eq!(each(&keys, wrong, &mut ask), Some(Err("spent")));
        assert_eq!(asked, ["k-broken", "k-spent", "k-spent"]);
        assert!(refused("k-broken") && !refused("k-spent"));
        // All broken: asked once more, and said so.
        let one = ["k-broken".to_owned()];
        assert_eq!(
            each(&one, wrong, |_| Err::<(), _>("wrong")),
            Some(Err("wrong"))
        );
        assert_eq!(each(&[] as &[String], wrong, |_| Ok(())), None);
    }

    #[test]
    fn one_paid_for_and_used_up_gives_way_and_is_not_broken() {
        let keys = ["p-one", "p-two", "p-free"].map(str::to_owned);
        let told = |why: &&str| match *why {
            "drained" => Told::Drained,
            _ => Told::Stands,
        };
        let mut asked = Vec::new();
        let mut ask = |key: &String| {
            asked.push(key.clone());
            match key.as_str() {
                "p-one" => Err("drained"),
                "p-two" => Ok(()),
                _ => Err("spent"),
            }
        };
        assert_eq!(each_told(&keys, told, &mut ask), Some(Ok(())));
        assert_eq!(each_told(&keys, told, &mut ask), Some(Ok(())));
        assert_eq!(asked, ["p-one", "p-two", "p-two"], "rested meanwhile");
        assert!(drained("p-one") && !refused("p-one"));
    }

    #[test]
    fn several_are_pasted_at_once() {
        assert_eq!(
            parted(" a1, b2\n c3;"),
            Some(vec!["a1".into(), "b2".into(), "c3".into()])
        );
        assert_eq!(parted("khóa của tôi"), None);
        assert_eq!(parted(" ,"), None);
    }
}
