// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The library's Extensions page: functions the user adds to Concat while
//! it runs. A file picked is there to be used at once and stays until it is
//! taken out; it runs when its button is pressed, over the open project,
//! and what it did is one step to undo. See `concat_ext`.

use std::cell::Cell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use concat_doc::commands::Command;
use concat_doc::{Document, model::Model};
use concat_ext::file::{ANY, Ask, AskKind, Refused, Value};
use concat_ext::run::{Failed, transitions};
use concat_ext::{Added, Done, Extension, SUFFIX, Scene, Shelf};
use slint::{ModelRc, SharedString, VecModel};

use crate::i18n::{t, tf};
use crate::panes::Msg;
use crate::studio::Studio;
use crate::ui::{AskData, ExtensionData};

/// Everything that can happen to the page.
#[derive(Clone, Debug)]
pub enum ExtensionsMsg {
    /// The page is up.
    Shown,
    /// A file is to be asked for; with an id, one to replace it.
    Add(Option<String>),
    Picked(Option<String>, Vec<PathBuf>),
    Open(String),
    Turn(String, bool),
    Remove(String),
    /// Those that come with Concat, taken out before, put back.
    Restore,
    /// An answer to what one asks: its id, the question, what was said.
    Said(String, String, String),
    Switched(String, String, bool),
    Chosen(String, String, i32),
    Run(String),
}

/// The page's state.
#[derive(Default)]
pub struct ExtensionsPane {
    /// None until the page is first up: the folder is read then.
    shelf: Option<Shelf>,
    open: String,
    /// The one running.
    running: Option<String>,
    dirty: Cell<bool>,
}

impl ExtensionsPane {
    /// Whether the page is to be made again; asking is being told once.
    pub fn changed(&self) -> bool {
        self.dirty.replace(false)
    }

    pub fn update(&mut self, msg: ExtensionsMsg, studio: &mut Studio) {
        self.dirty.set(true);
        let shelf = (self.shelf).get_or_insert_with(|| Shelf::open(&studio.host.dirs));
        match msg {
            ExtensionsMsg::Shown => {
                if self.open.is_empty()
                    && let Some(first) = shelf.all().first()
                {
                    self.open.clone_from(&first.head.id);
                }
            }
            ExtensionsMsg::Add(instead) => {
                crate::host::pick_files_then(
                    t("extensions.pick"),
                    Some((t("extensions.extension"), &[SUFFIX])),
                    |studio, _, _, paths| {
                        let msg = ExtensionsMsg::Picked(instead, paths);
                        studio.handle(Msg::Extensions(msg));
                    },
                );
            }
            ExtensionsMsg::Picked(instead, paths) => {
                for path in paths {
                    match shelf.add(&path, instead.as_deref()) {
                        Ok(added) => {
                            let words = match &added {
                                Added::New(name) => tf("extensions.added", &[name]),
                                Added::Instead(name, before, now) => {
                                    tf("extensions.replaced", &[name, before, now])
                                }
                            };
                            if let Ok(head) = std::fs::read_to_string(&path)
                                .map_err(drop)
                                .and_then(|text| concat_ext::Head::read(&text).map_err(drop))
                            {
                                self.open = head.id;
                            }
                            studio.notify(&words, false);
                        }
                        Err(why) => studio.notify(&refused(&path, &why), true),
                    }
                }
            }
            ExtensionsMsg::Open(id) => {
                self.open = if self.open == id { String::new() } else { id };
            }
            ExtensionsMsg::Turn(id, on) => shelf.turn(&id, on),
            ExtensionsMsg::Remove(id) => {
                let name = shelf.get(&id).map(|held| held.head.name.clone());
                match shelf.remove(&id) {
                    Ok(()) => {
                        let name = name.unwrap_or_default();
                        studio.notify(&tf("extensions.removed", &[&name]), false);
                    }
                    Err(why) => studio.notify(&why, true),
                }
            }
            ExtensionsMsg::Restore => shelf.restore_shipped(),
            ExtensionsMsg::Said(id, name, text) => {
                if let Ok(number) = text.trim().replace(',', ".").parse() {
                    shelf.answer(&id, &name, Value::Number(number));
                }
            }
            ExtensionsMsg::Switched(id, name, on) => {
                shelf.answer(&id, &name, Value::Switch(on));
            }
            ExtensionsMsg::Chosen(id, name, nth) => {
                let ask = shelf
                    .get(&id)
                    .and_then(|held| held.head.asks.iter().find(|ask| ask.name == name));
                let key = ask.and_then(|ask| {
                    let list = choices(ask);
                    list.get(nth.max(0) as usize).map(|(key, _)| key.clone())
                });
                if let Some(key) = key {
                    shelf.answer(&id, &name, Value::Choice(key));
                }
            }
            ExtensionsMsg::Run(id) => {
                let Some(held) = shelf.get(&id).filter(|held| held.on).cloned() else {
                    return;
                };
                self.start(held, studio);
            }
        }
    }

    fn start(&mut self, held: Extension, studio: &mut Studio) {
        if self.running.is_some() {
            return;
        }
        // An inspector's last move, still waiting on its timer, is part of
        // the project the extension is shown.
        studio.flush_commit();
        let Some(document) = studio.session.as_ref().map(|session| session.document()) else {
            studio.notify(&t("sounds.openProjectFirst"), true);
            return;
        };
        let locked = crate::doc_view::lanes(&document)
            .into_iter()
            .filter(|lane| studio.lane_locked(*lane))
            .map(|lane| lane.to_string())
            .collect();
        let scene = Scene {
            document,
            selected: studio.selection.iter().cloned().collect::<HashSet<_>>(),
            locked,
            playhead: f64::from(studio.playhead.max(0.0)),
            names: named().into_iter().collect(),
        };
        self.running = Some(held.head.id.clone());
        let name = held.head.name.clone();
        log::info!("extensions: {} {} started", held.head.id, held.head.version);
        crate::host::spawn_long(
            move || {
                let done = concat_ext::run(&held.head, &held.script, &held.answers, &scene);
                (done, scene.document)
            },
            move |studio, _, _, (done, before)| {
                studio.extensions.running = None;
                studio.extensions.dirty.set(true);
                studio.extension_ran(&name, done, &before);
            },
        );
    }

    /// Hands the page all it shows.
    pub fn publish(&self, page: &crate::ui::Extensions<'_>) {
        let Some(shelf) = &self.shelf else {
            return;
        };
        let rows: Vec<ExtensionData> = (shelf.all().iter())
            .map(|held| ExtensionData {
                id: held.head.id.as_str().into(),
                name: held.head.name.as_str().into(),
                version: held.head.version.as_str().into(),
                about: held.head.about.as_str().into(),
                on: held.on,
                open: self.open == held.head.id,
                running: self.running.as_deref() == Some(held.head.id.as_str()),
                asks: ModelRc::new(VecModel::from(
                    (held.head.asks.iter())
                        .map(|ask| asked(ask, &ask.answer(held.answers.get(&ask.name))))
                        .collect::<Vec<_>>(),
                )),
            })
            .collect();
        page.set_rows(ModelRc::new(VecModel::from(rows)));
        page.set_busy(self.running.is_some());
        page.set_lacks_shipped(shelf.lacks_shipped());
    }
}

/// The transitions as the window calls them, by id.
fn named() -> Vec<(String, String)> {
    let catalogue = concat_effects::catalogue::Catalogue::builtin();
    (transitions().into_iter())
        .map(|(id, name)| {
            let name = catalogue.get(&id).map_or(name, crate::i18n::package_name);
            (id, name)
        })
        .collect()
}

/// What a list offers: each one's key, and its words.
fn choices(ask: &Ask) -> Vec<(String, String)> {
    match &ask.kind {
        AskKind::Choice(list) => list.clone(),
        AskKind::Transition => {
            let mut list = named();
            list.sort_by_key(|(_, name)| name.to_lowercase());
            list.insert(0, (ANY.to_owned(), t("extensions.anyTransition")));
            list
        }
        AskKind::Number(..) | AskKind::Switch => Vec::new(),
    }
}

fn asked(ask: &Ask, value: &Value) -> AskData {
    let list = choices(ask);
    AskData {
        name: ask.name.as_str().into(),
        label: ask.label.as_str().into(),
        kind: match ask.kind {
            AskKind::Number(..) => 0,
            AskKind::Switch => 1,
            AskKind::Choice(_) | AskKind::Transition => 2,
        },
        value: match value {
            Value::Number(number) => SharedString::from(number.to_string()),
            _ => SharedString::new(),
        },
        on: *value == Value::Switch(true),
        current: (list.iter())
            .position(|(key, _)| *value == Value::Choice(key.clone()))
            .map_or(-1, |nth| nth as i32),
        options: ModelRc::new(VecModel::from(
            (list.into_iter())
                .map(|(_, label)| SharedString::from(label))
                .collect::<Vec<_>>(),
        )),
    }
}

/// Why a file was not taken, in the page's words.
fn refused(path: &Path, why: &Refused) -> String {
    let file = path.file_name().unwrap_or_default().to_string_lossy();
    match why {
        Refused::NotOne => tf("extensions.notOne", &[&file]),
        Refused::Line(line) => tf("extensions.badLine", &[&file, line]),
        Refused::Wants(what) => tf("extensions.wants", &[&file, what]),
        Refused::Script(why) => tf("extensions.badScript", &[&file, why]),
        Refused::Disk(why) => tf("extensions.badFile", &[&file, why]),
        Refused::Another(name) => tf("extensions.another", &[&file, name]),
    }
}

impl Studio {
    /// What a run came to, made on the project as one step.
    fn extension_ran(&mut self, name: &str, done: Result<Done, Failed>, before: &Document<Model>) {
        let done = match done {
            Ok(done) => done,
            Err(why) => {
                log::warn!("extensions: {name} came to nothing: {why:?}");
                let words = match &why {
                    Failed::Said(words) => tf("extensions.said", &[&name, words]),
                    Failed::Endless => tf("extensions.endless", &[&name]),
                    Failed::Fault(why) => tf("extensions.fault", &[&name, why]),
                };
                self.notify(&words, true);
                return;
            }
        };
        if !done.edits.is_empty() {
            self.flush_commit();
            // Its edits are of the project it was shown and of no other.
            let same = (self.session.as_ref()).is_some_and(|session| {
                session.document().revision() == before.revision()
                    && session.document().same_content(before)
            });
            if !same {
                self.notify(&tf("extensions.changed", &[&name]), true);
                return;
            }
            log::info!("extensions: {name} made {} edits", done.edits.len());
            self.apply(Command::Batch {
                commands: done.edits,
            });
        }
        let words = if done.said.is_empty() {
            tf("extensions.done", &[&name])
        } else {
            done.said.join("\n")
        };
        self.notify(&words, false);
    }
}
