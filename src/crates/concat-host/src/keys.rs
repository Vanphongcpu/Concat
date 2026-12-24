// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Several of the user's own keys to one service: the next is taken when
//! one no longer opens it - taken back, or mistyped.
//!
//! One whose allowance is used up is not passed over for the next: that is
//! a limit the service set, and going round it by the other keys is what
//! their terms end a user's access for. Who asks waits, or asks elsewhere.

use std::collections::HashSet;
use std::sync::{Mutex, PoisonError};

/// Those refused since Concat was started.
static REFUSED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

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
pub fn each<T, E>(
    keys: &[String],
    wrong: impl Fn(&E) -> bool,
    mut ask: impl FnMut(&str) -> Result<T, E>,
) -> Option<Result<T, E>> {
    let fresh: Vec<&String> = keys.iter().filter(|key| !refused(key)).collect();
    let turn = if fresh.is_empty() {
        keys.iter().collect()
    } else {
        fresh
    };
    let mut last = None;
    for key in turn {
        let answer = ask(key);
        match &answer {
            Err(why) if wrong(why) => {
                log::warn!("keys: one was turned away; the next is asked, if there is one");
                refuse(key);
                last = Some(answer);
            }
            _ => return Some(answer),
        }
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
        assert_eq!(each(&[], wrong, |_| Ok(())), None);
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
