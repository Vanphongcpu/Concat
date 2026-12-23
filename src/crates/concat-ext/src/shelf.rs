// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The extensions the user has: a folder of their files in the config
//! directory, beside the effect packages, and a small file of what was
//! chosen for each. Neither is part of the settings or of the program, so
//! a reset of the one and an update of the other leave them be.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use concat_host::AppDirs;
use serde::{Deserialize, Serialize};

use crate::SUFFIX;
use crate::file::{Answers, Head, LARGEST, Refused, Value, newer};

/// Those that come with Concat, put in the folder the first time.
const SHIPPED: [&str; 1] = [include_str!("../extensions/auto-transitions.concatx")];
const CHOSEN: &str = "extensions.json";

/// One the user has.
#[derive(Clone, Debug)]
pub struct Extension {
    /// What it says of itself.
    pub head: Head,
    /// The file, whole.
    pub script: String,
    /// Whether it is offered to be run.
    pub on: bool,
    /// What was answered the last time.
    pub answers: Answers,
}

/// What adding a file came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Added {
    /// One the user had not, by its name.
    New(String),
    /// Another version in the place of the one there was: its name, the
    /// version before and the one now.
    Instead(String, String, String),
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Chosen {
    off: BTreeSet<String>,
    answers: BTreeMap<String, Answers>,
    /// Those of [`SHIPPED`] put in the folder, and which version: one the
    /// user took out does not come back by itself.
    shipped: BTreeMap<String, String>,
}

/// The extensions the user has.
#[derive(Debug, Default)]
pub struct Shelf {
    folder: PathBuf,
    held: Vec<Extension>,
    chosen: Chosen,
}

impl Shelf {
    /// Those in the folder, with the ones that come with Concat put there
    /// if they never were, or anew when this build's is a newer one.
    pub fn open(dirs: &AppDirs) -> Shelf {
        let mut shelf = Shelf {
            folder: dirs.config.join("extensions"),
            ..Shelf::default()
        };
        if let Ok(bytes) = std::fs::read(shelf.folder.join(CHOSEN)) {
            match serde_json::from_slice(&bytes) {
                Ok(chosen) => shelf.chosen = chosen,
                Err(error) => log::warn!("extensions: what was chosen does not read: {error}"),
            }
        }
        shelf.read();
        for text in SHIPPED {
            let Ok(head) = Head::read(text) else {
                continue;
            };
            let here = shelf.get(&head.id).map(|held| held.head.version.clone());
            let wanted = match (&here, shelf.chosen.shipped.get(&head.id)) {
                (Some(here), _) => newer(&head.version, here),
                (None, before) => before.is_none(),
            };
            if wanted {
                shelf.ship(&head, text);
            }
        }
        shelf
    }

    fn ship(&mut self, head: &Head, text: &str) {
        match self.put(head, text) {
            Ok(()) => {
                (self.chosen.shipped).insert(head.id.clone(), head.version.clone());
                self.keep();
                self.read();
            }
            Err(why) => log::warn!("extensions: {} was not put in: {why:?}", head.id),
        }
    }

    /// The files read again.
    fn read(&mut self) {
        self.held.clear();
        let Ok(entries) = std::fs::read_dir(&self.folder) else {
            return;
        };
        for path in entries.flatten().map(|entry| entry.path()) {
            if path.extension().is_none_or(|suffix| suffix != SUFFIX) {
                continue;
            }
            let read = text_of(&path).and_then(|text| Ok((Head::read(&text)?, text)));
            match read {
                Ok((head, script)) if path == self.path_of(&head.id) => {
                    self.held.push(Extension {
                        on: !self.chosen.off.contains(&head.id),
                        answers: (self.chosen.answers.get(&head.id))
                            .cloned()
                            .unwrap_or_default(),
                        head,
                        script,
                    });
                }
                Ok(_) => log::warn!("extensions: {} is not named for its id", path.display()),
                Err(why) => log::warn!("extensions: {} is not read: {why:?}", path.display()),
            }
        }
        self.held.sort_by_key(|held| held.head.name.to_lowercase());
    }

    fn path_of(&self, id: &str) -> PathBuf {
        self.folder.join(format!("{id}.{SUFFIX}"))
    }

    /// Those the user has, by name.
    pub fn all(&self) -> &[Extension] {
        &self.held
    }

    /// One of them.
    pub fn get(&self, id: &str) -> Option<&Extension> {
        self.held.iter().find(|held| held.head.id == id)
    }

    /// Takes the file at `path` in, in the place of any with its id. With
    /// `instead`, only if it is that one.
    pub fn add(&mut self, path: &Path, instead: Option<&str>) -> Result<Added, Refused> {
        let text = text_of(path)?;
        let head = Head::read(&text)?;
        if instead.is_some_and(|id| id != head.id) {
            return Err(Refused::Another(head.name));
        }
        crate::run::check(&text).map_err(Refused::Script)?;
        let before = self.get(&head.id).map(|held| held.head.version.clone());
        self.put(&head, &text)?;
        // Added is wanted, whatever was so of the one before.
        self.chosen.off.remove(&head.id);
        self.keep();
        self.read();
        log::info!("extensions: {} {} added", head.id, head.version);
        Ok(match before {
            Some(before) => Added::Instead(head.name, before, head.version),
            None => Added::New(head.name),
        })
    }

    fn put(&self, head: &Head, text: &str) -> Result<(), Refused> {
        whole(&self.path_of(&head.id), text.as_bytes()).map_err(Refused::Disk)
    }

    /// Offers it to be run, or no longer.
    pub fn turn(&mut self, id: &str, on: bool) {
        if on {
            self.chosen.off.remove(id);
        } else {
            self.chosen.off.insert(id.to_owned());
        }
        if let Some(held) = self.held.iter_mut().find(|held| held.head.id == id) {
            held.on = on;
        }
        self.keep();
    }

    /// Takes it out, with what was answered for it.
    pub fn remove(&mut self, id: &str) -> Result<(), String> {
        std::fs::remove_file(self.path_of(id)).map_err(|error| error.to_string())?;
        self.chosen.off.remove(id);
        self.chosen.answers.remove(id);
        self.keep();
        self.read();
        log::info!("extensions: {id} taken out");
        Ok(())
    }

    /// Notes an answer to what it asks.
    pub fn answer(&mut self, id: &str, name: &str, value: Value) {
        let Some(held) = self.held.iter_mut().find(|held| held.head.id == id) else {
            return;
        };
        let Some(ask) = held.head.asks.iter().find(|ask| ask.name == name) else {
            return;
        };
        let value = ask.answer(Some(&value));
        held.answers.insert(name.to_owned(), value);
        (self.chosen.answers).insert(id.to_owned(), held.answers.clone());
        self.keep();
    }

    /// Whether one that comes with Concat was taken out.
    pub fn lacks_shipped(&self) -> bool {
        (SHIPPED.iter())
            .filter_map(|text| Head::read(text).ok())
            .any(|head| self.get(&head.id).is_none())
    }

    /// Puts those back.
    pub fn restore_shipped(&mut self) {
        for text in SHIPPED {
            if let Ok(head) = Head::read(text)
                && self.get(&head.id).is_none()
            {
                self.ship(&head, text);
            }
        }
    }

    fn keep(&self) {
        let written = serde_json::to_vec_pretty(&self.chosen)
            .map_err(|error| error.to_string())
            .and_then(|bytes| whole(&self.folder.join(CHOSEN), &bytes));
        if let Err(why) = written {
            log::warn!("extensions: what was chosen is not kept: {why}");
        }
    }
}

fn text_of(path: &Path) -> Result<String, Refused> {
    let disk = |error: std::io::Error| Refused::Disk(error.to_string());
    if std::fs::metadata(path).map_err(disk)?.len() > LARGEST {
        return Err(Refused::NotOne);
    }
    // One that is not text is some other file.
    String::from_utf8(std::fs::read(path).map_err(disk)?).map_err(|_| Refused::NotOne)
}

/// Written beside and moved over, so there is never half a file.
fn whole(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let part = path.with_extension("part");
    let folder = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder)
        .and_then(|()| std::fs::write(&part, bytes))
        .and_then(|()| std::fs::rename(&part, path))
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> (PathBuf, AppDirs) {
        let root = std::env::temp_dir().join(format!("concat-ext-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("a folder");
        let dirs = AppDirs::under(&root.join("app"));
        (root, dirs)
    }

    fn file(root: &Path, version: &str, body: &str) -> PathBuf {
        let path = root.join("mine.concatx");
        let text = format!(
            "// @id mine\n// @name Của tôi\n// @version {version}\n// @ask n | number | N | 1 | 0..9\n{body}"
        );
        std::fs::write(&path, text).expect("written");
        path
    }

    #[test]
    fn one_added_stays_until_it_is_taken_out() {
        let (root, dirs) = scratch("stays");
        let mut shelf = Shelf::open(&dirs);
        assert_eq!(shelf.all().len(), SHIPPED.len(), "those that come with it");
        let added = shelf.add(&file(&root, "1.0", "say(\"a\");"), None);
        assert_eq!(added, Ok(Added::New("Của tôi".into())));
        shelf.answer("mine", "n", Value::Number(4.0));
        shelf.turn("mine", false);

        // Another launch.
        let mut shelf = Shelf::open(&dirs);
        let mine = shelf.get("mine").expect("still here");
        assert!(!mine.on);
        assert_eq!(mine.answers["n"], Value::Number(4.0));

        // A newer one in its place keeps the answers, and is on.
        let added = shelf.add(&file(&root, "1.1", "say(\"b\");"), Some("mine"));
        assert_eq!(
            added,
            Ok(Added::Instead("Của tôi".into(), "1.0".into(), "1.1".into()))
        );
        let mine = shelf.get("mine").expect("here");
        assert!(mine.on && mine.script.ends_with("say(\"b\");"));
        assert_eq!(mine.answers["n"], Value::Number(4.0));

        shelf.remove("mine").expect("goes");
        assert!(Shelf::open(&dirs).get("mine").is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn what_does_not_read_leaves_the_one_there_was() {
        let (root, dirs) = scratch("bad");
        let mut shelf = Shelf::open(&dirs);
        (shelf.add(&file(&root, "1", "say(\"a\");"), None)).expect("added");
        let bad = shelf.add(&file(&root, "2", "let x = ;"), None);
        assert!(matches!(bad, Err(Refused::Script(_))), "{bad:?}");
        assert_eq!(shelf.get("mine").expect("here").head.version, "1");
        let other = shelf.add(&file(&root, "2", ""), Some("auto-transitions"));
        assert!(matches!(other, Err(Refused::Another(_))));
        std::fs::write(root.join("x.concatx"), [0xff, 0xfe, 0]).expect("written");
        assert_eq!(
            shelf.add(&root.join("x.concatx"), None),
            Err(Refused::NotOne)
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn one_that_comes_with_concat_is_the_users_to_take_out() {
        let (root, dirs) = scratch("shipped");
        let mut shelf = Shelf::open(&dirs);
        assert!(!shelf.lacks_shipped());
        shelf.remove("auto-transitions").expect("goes");
        let mut shelf = Shelf::open(&dirs);
        assert!(shelf.lacks_shipped(), "an update does not bring it back");
        shelf.restore_shipped();
        assert!(!shelf.lacks_shipped());

        // An older one from an older build is brought up to this one's.
        let path = shelf.path_of("auto-transitions");
        let text = std::fs::read_to_string(&path).expect("reads");
        let old = text.replacen("@version", "@version 0.1\n// @was", 1);
        std::fs::write(&path, old).expect("written");
        let shelf = Shelf::open(&dirs);
        let held = shelf.get("auto-transitions").expect("here");
        assert!(newer(&held.head.version, "0.1"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
