// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! An extension's file: comments at its head, a line for each thing said
//! of it, and the script under them.
//!
//! ```text
//! // @id      my-extension
//! // @name    My extension
//! // @version 1.2
//! // @about   What it does, in a sentence.
//! // @ask     seconds | number | How long | 0.5 | 0.1..5
//! // @ask     all     | switch | Every clip | on
//! // @ask     side    | choice | Which side | left | left = The left; right = The right
//! // @ask     look    | transition | Which one | concat.dissolve
//! ```

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The largest file taken for an extension.
pub const LARGEST: u64 = 1 << 20;
/// What the choice of a transition is when it is to be a different one
/// each time.
pub const ANY: &str = "*";

/// An answer to what an extension asks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    /// A switch.
    Switch(bool),
    /// A number.
    Number(f64),
    /// One of a list, by its key.
    Choice(String),
}

/// The answers to all of it, by name.
pub type Answers = BTreeMap<String, Value>;

/// One thing an extension asks before it runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    /// The name the script knows it by.
    pub name: String,
    /// What the user reads.
    pub label: String,
    /// What it is until the user answers.
    pub start: Value,
    /// What may be answered.
    pub kind: AskKind,
}

/// What may be answered.
#[derive(Clone, Debug, PartialEq)]
pub enum AskKind {
    /// A number from the first to the second.
    Number(f64, f64),
    /// Yes or no.
    Switch,
    /// One of these: the key and what the user reads.
    Choice(Vec<(String, String)>),
    /// One of the transitions Concat has, or [`ANY`].
    Transition,
}

impl Ask {
    /// `value` if it is an answer to this; what it starts as if not, as
    /// when a newer extension asks something else by the same name.
    pub fn answer(&self, value: Option<&Value>) -> Value {
        match (&self.kind, value) {
            (AskKind::Number(least, most), Some(Value::Number(number))) if number.is_finite() => {
                Value::Number(number.clamp(*least, *most))
            }
            (AskKind::Switch, Some(Value::Switch(on))) => Value::Switch(*on),
            (AskKind::Choice(list), Some(Value::Choice(key)))
                if list.iter().any(|(held, _)| held == key) =>
            {
                Value::Choice(key.clone())
            }
            (AskKind::Transition, Some(Value::Choice(key))) => Value::Choice(key.clone()),
            _ => self.start.clone(),
        }
    }
}

/// What a file says of itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Head {
    /// Its name among extensions: a file with the same one replaces it.
    pub id: String,
    /// What the user knows it by.
    pub name: String,
    /// Numbers and dots.
    pub version: String,
    /// What it does.
    pub about: String,
    /// What it asks before it runs.
    pub asks: Vec<Ask>,
}

/// Why a file is not taken for an extension.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// It has no head: some other file.
    NotOne,
    /// A line of it does not read.
    Line(String),
    /// It wants something no extension is given.
    Wants(String),
    /// Its script does not read.
    Script(String),
    /// It could not be read or kept.
    Disk(String),
    /// It is not the extension it was to replace.
    Another(String),
}

impl Head {
    /// The head of an extension's file.
    pub fn read(text: &str) -> Result<Head, Refused> {
        let mut said: BTreeMap<&str, &str> = BTreeMap::new();
        let mut asks: Vec<Ask> = Vec::new();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let Some(line) = line.strip_prefix("//") else {
                break;
            };
            let Some(line) = line.trim().strip_prefix('@') else {
                continue;
            };
            let (key, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            let rest = rest.trim();
            match key {
                "ask" => {
                    let ask = ask(rest).ok_or_else(|| Refused::Line(rest.to_owned()))?;
                    if asks.iter().any(|held| held.name == ask.name) {
                        return Err(Refused::Line(rest.to_owned()));
                    }
                    asks.push(ask);
                }
                // Nothing is given beyond the project, so one that would
                // not work without is not taken in to fail later.
                "needs" => return Err(Refused::Wants(rest.to_owned())),
                key => {
                    said.insert(key, rest);
                }
            }
        }
        let id = said.get("id").copied().unwrap_or_default();
        let name = said.get("name").copied().unwrap_or_default();
        if id.is_empty() || name.is_empty() {
            return Err(Refused::NotOne);
        }
        // It becomes a file's name.
        let fits = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
        if id.len() > 64 || !id.chars().all(fits) {
            return Err(Refused::Line(format!("@id {id}")));
        }
        let version = said.get("version").copied().unwrap_or("1");
        if parts(version).is_none() {
            return Err(Refused::Line(format!("@version {version}")));
        }
        Ok(Head {
            id: id.to_owned(),
            name: name.chars().take(80).collect(),
            version: version.to_owned(),
            about: (said.get("about").copied().unwrap_or_default().chars())
                .take(400)
                .collect(),
            asks,
        })
    }
}

fn parts(version: &str) -> Option<Vec<u32>> {
    (version.split('.')).map(|part| part.parse().ok()).collect()
}

/// Whether version `a` came after `b`.
pub fn newer(a: &str, b: &str) -> bool {
    let read = |version: &str| {
        let mut parts = parts(version).unwrap_or_default();
        while parts.last() == Some(&0) {
            parts.pop();
        }
        parts
    };
    read(a) > read(b)
}

fn ask(line: &str) -> Option<Ask> {
    let parts: Vec<&str> = line.split('|').map(str::trim).collect();
    let (name, kind, label, start) = (
        *parts.first()?,
        *parts.get(1)?,
        *parts.get(2)?,
        *parts.get(3)?,
    );
    let more = parts.get(4).copied().unwrap_or_default();
    if name.is_empty() || label.is_empty() {
        return None;
    }
    let (kind, start) = match kind {
        "number" => {
            let (least, most) = more.split_once("..")?;
            let (least, most): (f64, f64) = (least.trim().parse().ok()?, most.trim().parse().ok()?);
            let start: f64 = start.parse().ok()?;
            (least <= start && start <= most).then_some(())?;
            (AskKind::Number(least, most), Value::Number(start))
        }
        "switch" => (AskKind::Switch, Value::Switch(start == "on")),
        "choice" => {
            let list: Vec<(String, String)> = (more.split(';'))
                .filter_map(|one| one.split_once('='))
                .map(|(key, label)| (key.trim().to_owned(), label.trim().to_owned()))
                .collect();
            (list.iter().any(|(key, _)| key == start)).then_some(())?;
            (AskKind::Choice(list), Value::Choice(start.to_owned()))
        }
        "transition" => (AskKind::Transition, Value::Choice(start.to_owned())),
        _ => return None,
    };
    Some(Ask {
        name: name.to_owned(),
        label: label.to_owned(),
        start,
        kind,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "\u{feff}// @id a-b\r\n// @name  Tên\r\n// a remark\r\n\r\n// @version 1.10\r\n\
        // @ask n | number | Bao lâu | 0.5 | 0.1..3\r\n// @ask s | switch | Bật | on\r\n\
        // @ask c | choice | Bên | l | l = Trái; r = Phải\r\n// @ask t | transition | Kiểu | *\r\n\
        let x = 1;\r\n// @name Khác\r\n";

    #[test]
    fn a_head_says_what_it_is_and_what_it_asks() {
        let head = Head::read(HEAD).expect("reads");
        assert_eq!((head.id.as_str(), head.name.as_str()), ("a-b", "Tên"));
        assert_eq!(head.version, "1.10");
        assert_eq!(head.asks.len(), 4);
        let number = &head.asks[0];
        assert_eq!(number.answer(None), Value::Number(0.5));
        assert_eq!(number.answer(Some(&Value::Number(9.0))), Value::Number(3.0));
        assert_eq!(
            number.answer(Some(&Value::Switch(true))),
            Value::Number(0.5)
        );
        let choice = &head.asks[2];
        assert_eq!(
            choice.answer(Some(&Value::Choice("r".into()))),
            Value::Choice("r".into())
        );
        assert_eq!(
            choice.answer(Some(&Value::Choice("gone".into()))),
            Value::Choice("l".into())
        );
    }

    #[test]
    fn what_is_no_extension_is_refused() {
        assert_eq!(Head::read("{\"a\": 1}"), Err(Refused::NotOne));
        assert_eq!(Head::read("// @id a\nlet x = 1;"), Err(Refused::NotOne));
        for bad in [
            "// @id ../a\n// @name A",
            "// @id a\n// @name A\n// @version x",
            "// @id a\n// @name A\n// @ask n | number | N | 5 | 0..1",
            "// @id a\n// @name A\n// @ask n | what | N | 5",
            "// @id a\n// @name A\n// @ask n | switch | N | on\n// @ask n | switch | N | on",
        ] {
            assert!(matches!(Head::read(bad), Err(Refused::Line(_))), "{bad}");
        }
        assert_eq!(
            Head::read("// @id a\n// @name A\n// @needs network"),
            Err(Refused::Wants("network".into()))
        );
    }

    #[test]
    fn versions_go_by_their_numbers() {
        assert!(newer("1.10", "1.9"));
        assert!(newer("2", "1.9"));
        assert!(!newer("1.0", "1"));
    }
}
