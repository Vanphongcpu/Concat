// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! Newer versions of TinyASR's models, in Settings: asked after once a day
//! while nothing runs, or when the button is pressed. A version that hears
//! the sample no worse is asked about; nothing is taken into use without a
//! yes, and the version before is there to go back to.
//!
//! What a version is and how it is tried is `concat_speech::tinyasr`; this
//! goes by its table, so that a model added there is looked after here.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::AtomicBool;

use concat_core::Halt;
use concat_host::AppDirs;
use concat_host::shop::today;
use concat_speech::tinyasr::{self, News, PACKS, Pack, State};
use concat_speech::transcribe::TranscribeRequest;
use concat_speech::words::Word;

use super::{SettingsMsg, SettingsPane};
use crate::host::spawn_long;
use crate::i18n::{t, tf};
use crate::panes::Msg;
use crate::studio::{Confirm, Studio};
use crate::ui::EarsData;

/// What is asked of a model's versions, by the model's id.
#[derive(Clone, Debug)]
pub enum EarsMsg {
    /// Ask after a newer one, now.
    Look(String),
    /// What came of it; whether it was asked for by hand.
    Looked(String, bool, Result<News, Halt>),
    /// Take the newer one into use, or not now, or go back.
    Accept(String),
    Later(String),
    Back(String),
}

/// What is under way, and what was last said.
#[derive(Default)]
pub struct Ears {
    looking: HashSet<&'static str>,
    news: HashMap<&'static str, String>,
}

/// A model's name and note in the reader's language, where it is TinyASR's.
pub(super) fn words(id: &str) -> Option<(String, String)> {
    match id {
        "tinyasr-vi" => Some((
            t("settings.tinyVietnamese"),
            t("settings.tinyVietnameseNote"),
        )),
        _ => None,
    }
}

/// A day counted from the first of 1970, as day/month/year.
fn day(day: u64) -> String {
    // Hinnant's civil_from_days, from the first of March of the year 0.
    let z = day + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (
        doy - (153 * mp + 2) / 5 + 1,
        if mp < 10 { mp + 3 } else { mp - 9 },
    );
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!("{day:02}/{month:02}/{year}")
}

/// Whether something runs that a version must not be changed or tried under.
fn busy(studio: &Studio) -> bool {
    studio.captions.running || studio.footage.is_looking() || studio.host.transcriber.is_busy()
}

/// How `id` hears `sample`, in a process of its own: what cannot be read
/// must not take the editor with it, so without one nothing is tried.
fn hear(dirs: &AppDirs, pack: &Pack, id: &str, sample: &Path) -> Result<Vec<Word>, Halt> {
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    let request = TranscribeRequest {
        path: sample.to_string_lossy().into_owned(),
        audio_stream: None,
        source_start: 0.0,
        window: 600.0,
        model_id: id.to_owned(),
        language: pack.languages.first().map(|&code| code.to_owned()),
        hints: Vec::new(),
    };
    let heard = concat_speech::apart::transcribe(&program, dirs, &request, |_| {})
        .ok_or_else(|| "no process could be started to try it in".to_owned())??;
    Ok(heard.into_iter().flat_map(|one| one.words).collect())
}

impl SettingsPane {
    /// Asks after newer versions of whatever is on disk and was not asked
    /// after today; and says so where a version failed and was gone back
    /// from.
    pub(super) fn look_for_ears(&mut self, studio: &mut Studio) {
        for pack in PACKS {
            if !tinyasr::installed(&studio.host.dirs, pack) {
                continue;
            }
            if tinyasr::told_back(&studio.host.dirs, pack) {
                studio.notify(&t("settings.earsReturned"), true);
            }
            if State::read(&studio.host.dirs, pack).looked != Some(today()) && !busy(studio) {
                self.look(pack, false, studio);
            }
        }
    }

    fn look(&mut self, pack: &'static Pack, by_hand: bool, studio: &Studio) {
        if !self.ears.looking.insert(pack.id) {
            return;
        }
        self.ears.news.remove(pack.id);
        let dirs = studio.host.dirs.clone();
        spawn_long(
            move || {
                let mut heard = |id: &str, sample: &Path| hear(&dirs, pack, id, sample);
                let stop = AtomicBool::new(false);
                tinyasr::look(&dirs, pack, tinyasr::HOME, &mut heard, &stop)
            },
            move |studio, _, _, news| {
                let msg = EarsMsg::Looked(pack.id.to_owned(), by_hand, news);
                studio.handle(Msg::Settings(SettingsMsg::Ears(msg)));
            },
        );
    }

    pub(super) fn update_ears(&mut self, msg: EarsMsg, studio: &mut Studio) {
        let (EarsMsg::Look(id)
        | EarsMsg::Looked(id, ..)
        | EarsMsg::Accept(id)
        | EarsMsg::Later(id)
        | EarsMsg::Back(id)) = &msg;
        let Some(pack) = tinyasr::pack(id) else {
            return;
        };
        let dirs = studio.host.dirs.clone();
        let mut say = |news: String| self.ears.news.insert(pack.id, news);
        match msg {
            EarsMsg::Look(_) => {
                if !busy(studio) {
                    self.look(pack, true, studio);
                }
            }
            EarsMsg::Looked(_, by_hand, news) => {
                match news {
                    Ok(News::Better(offer)) => {
                        // Not over a question already on the screen: it is
                        // asked again the next time.
                        if studio.confirm.is_none() {
                            studio.confirm = Some(Confirm::NewerEars {
                                id: pack.id.to_owned(),
                                now: offer.now.wrong,
                                new: offer.new.wrong,
                            });
                        }
                    }
                    Ok(News::None) if by_hand => drop(say(t("settings.earsNewest"))),
                    Ok(News::None) => {}
                    Ok(News::Worse) => drop(say(t("settings.earsWorse"))),
                    Ok(News::Unreadable) => {
                        drop(say(t("settings.earsUnreadable")));
                        studio.notify(&t("settings.earsUnreadable"), false);
                    }
                    // No line, no matter: another day.
                    Err(why) => {
                        log::info!("tinyasr: no newer version of {}: {why}", pack.id);
                        if by_hand {
                            say(why.to_string());
                        }
                    }
                }
                self.ears.looking.remove(pack.id);
            }
            // Asked again another time, sooner than changed under a run.
            EarsMsg::Accept(_) if busy(studio) => {}
            EarsMsg::Accept(_) => self.changed(tinyasr::accept(&dirs, pack), pack, studio),
            EarsMsg::Later(_) => self.changed(tinyasr::put_off(&dirs, pack), pack, studio),
            EarsMsg::Back(_) => {
                if !busy(studio) {
                    let done = tinyasr::back(&dirs, pack).map(|_| ());
                    self.changed(done, pack, studio);
                }
            }
        }
    }

    fn changed(&mut self, done: Result<(), String>, pack: &Pack, studio: &mut Studio) {
        self.ears.news.remove(pack.id);
        if let Err(why) = done {
            studio.notify(&why, true);
        }
        self.refresh(studio);
    }

    /// A line and its buttons for every model on disk.
    pub(super) fn ear_rows(&self, studio: &Studio) -> Vec<EarsData> {
        (self.transcribers.iter())
            .filter(|model| model.installed)
            .filter_map(|model| tinyasr::pack(&model.id))
            .filter_map(|pack| {
                let state = State::read(&studio.host.dirs, pack);
                let now = state.now?;
                let looked = state.looked.map_or_else(|| "–".to_owned(), day);
                Some(EarsData {
                    id: pack.id.into(),
                    name: words(pack.id)
                        .map_or_else(|| pack.label.to_owned(), |(name, _)| name)
                        .into(),
                    line: tf("settings.earsNow", &[&now.short(), &day(now.day), &looked]).into(),
                    news: (self.ears.news.get(pack.id))
                        .map(String::as_str)
                        .unwrap_or_default()
                        .into(),
                    looking: self.ears.looking.contains(pack.id),
                    busy: busy(studio),
                    back: state.before.is_some(),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_said_by_the_calendar() {
        assert_eq!(day(0), "01/01/1970");
        assert_eq!(day(19_782), "29/02/2024");
        assert_eq!(day(20_818), "31/12/2026");
        assert_eq!(day(20_819), "01/01/2027");
    }

    /// Every model the engine offers is named in the reader's language.
    #[test]
    fn every_pack_has_words() {
        for pack in PACKS {
            assert!(words(pack.id).is_some(), "{}", pack.id);
        }
    }
}
