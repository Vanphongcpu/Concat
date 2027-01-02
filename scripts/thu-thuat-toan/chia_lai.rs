// SPDX-License-Identifier: AGPL-3.0-or-later
//! Deals cases out again by any of the ways in `cach.rs`, without the app, the
//! network or a model. `thu.py` builds and calls it:
//!
//! rustc --edition 2024 -O chia_lai.rs -o chia_lai && ./chia_lai WAY < cases
//!
//! A line for each thing, its fields a tab apart: `B often photo-seconds` begins
//! a case, `U video from to` is taken already, `D id seconds same moves` is a
//! passage and `C video from to worth kind title` what there is for the last of
//! them. Told back: `case id nth:from nth:from ...`, the places counted from 0.
#[path = "cach.rs"]
mod cach;
#[path = "../../src/crates/concat/src/panes/footage/auto/dealing.rs"]
#[allow(dead_code)]
mod dealing;
#[allow(dead_code)]
mod gpt45;

use std::io::Read;

use cach::{Case, Stretch, Wanted};
use dealing::{Held, Kind};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let way = std::env::args().nth(1).ok_or("no way given")?;
    if way == "--cac-cach" {
        println!("{}", cach::ALL.join(" "));
        return Ok(());
    }
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text)?;
    let mut cases: Vec<Case> = Vec::new();
    for line in text.lines().filter(|line| !line.is_empty()) {
        let all: Vec<&str> = line.split('\t').collect();
        let number = |nth: usize| -> Result<f64, Box<dyn std::error::Error>> {
            Ok(all
                .get(nth)
                .ok_or_else(|| format!("short line: {line}"))?
                .parse()?)
        };
        if all[0] == "B" {
            cases.push(Case {
                wanted: Vec::new(),
                used: Held::new(),
                left: number(2)?,
                often: number(1)? as usize,
            });
            continue;
        }
        let case = cases.last_mut().ok_or("no case begun")?;
        match all[0] {
            "U" => (case.used.entry(all[1].to_owned()).or_default()).push((number(2)?, number(3)?)),
            "D" => case.wanted.push(Wanted {
                id: number(1)? as i32,
                seconds: number(2)?,
                same: number(3)? != 0.0,
                moves: number(4)? != 0.0,
                all: Vec::new(),
            }),
            "C" => case
                .wanted
                .last_mut()
                .ok_or("no passage begun")?
                .all
                .push(Stretch {
                    id: all[1].to_owned(),
                    from: number(2)?,
                    to: number(3)?,
                    worth: number(4)? as i32,
                    kind: match all.get(5).copied() {
                        Some("video") => Kind::Video,
                        Some("anh") => Kind::Still,
                        Some("kho") => Kind::Film,
                        other => return Err(format!("no such kind: {other:?}").into()),
                    },
                    title: all.get(6).copied().unwrap_or_default().to_owned(),
                }),
            other => return Err(format!("no such line: {other}").into()),
        }
    }
    let mut told = String::new();
    for (nth, case) in cases.iter().enumerate() {
        let given = cach::deal(&way, case).ok_or("no such way")?;
        for (one, given) in case.wanted.iter().zip(given) {
            let given: Vec<String> = given
                .iter()
                .map(|(at, from)| format!("{at}:{from:.3}"))
                .collect();
            told.push_str(&format!("{nth}\t{}\t{}\n", one.id, given.join(" ")));
        }
    }
    print!("{told}");
    Ok(())
}
