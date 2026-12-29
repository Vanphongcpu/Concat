// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The models of the shop the user's keys are of: which there are, which are
//! put to the test, and which to use instead of the one in use. Read once a
//! day; what is new is tried within an allowance, and used only once the
//! user says so.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use concat_host::gemini::{self, Compared, Key};
use concat_host::shop::{self, Family, Mark, Pair, Shop, Sold};

use super::{FootageMsg, FootagePane, apart};
use crate::i18n::{t, tf};
use crate::panes::Msg;
use crate::studio::Studio;
use crate::ui::{Footage, ShopModelData, ShopModelGroup};

/// What is asked of the shop's models.
#[derive(Clone, Debug)]
pub enum ModelsMsg {
    /// The list is read again, asked for or because it is another day.
    Read,
    Heard(String, Vec<String>, Vec<Sold>),
    Tick(String, bool),
    /// Those ticked are put to the test.
    Compare,
    /// One came to its end, unasked for or not.
    Tested(String, Compared, bool),
    TestsOver,
    Stop,
    Take,
    Decline,
    Keep,
    GiveBack,
    /// What a week's tests may take, in thousands of tokens.
    Allowance(String),
}

/// The tests that are running.
pub(super) struct Testing {
    stop: Arc<AtomicBool>,
    unasked: bool,
    left: usize,
}

/// The first of the models written in a box.
fn first_of(names: &str) -> Option<&str> {
    (names.split([',', ';', ' ', '\n']).map(str::trim)).find(|name| !name.is_empty())
}

/// The models in use, for what is ordinary and for what is hard.
fn used(studio: &Studio) -> Pair {
    let ordinary = first_of(&studio.prefs.gemini_relay_models).unwrap_or(gemini::FIRST);
    let hard = first_of(&studio.prefs.gemini_relay_hard).unwrap_or(ordinary);
    Pair {
        ordinary: ordinary.to_owned(),
        hard: hard.to_owned(),
    }
}

/// A key to the shop, whether its keys are used or not.
fn shop_key(studio: &Studio) -> Option<Key> {
    let mut held = studio.prefs.clone();
    held.gemini_off = [false; 3];
    held.gemini().into_iter().find(Key::is_relayed)
}

fn thousands(tokens: f64) -> String {
    format!("{}", (tokens / 1000.0).round() as u64)
}

impl FootagePane {
    /// What is known of the shop the key is of; none without one.
    fn shop(&mut self, studio: &Studio) -> Option<&mut Shop> {
        let dirs = self.dirs.as_ref()?;
        let base = shop_key(studio)?.shop()?.to_owned();
        if self.shop.as_ref().is_none_or(|shop| !shop.is_of(&base)) {
            self.shop = Some(Shop::of(&dirs.config, &base));
        }
        self.shop.as_mut()
    }

    fn keep_shop(&self) {
        if let (Some(shop), Some(dirs)) = (&self.shop, &self.dirs) {
            shop.save(&dirs.config);
        }
    }

    /// Whether the shop's list is of another day.
    pub(super) fn look_at_shop(&mut self, studio: &mut Studio) {
        // Nothing is asked of a shop whose keys are not to be used.
        if studio.prefs.gemini_off[2] || self.reading {
            return;
        }
        let read = match self.shop(studio) {
            Some(shop) => shop.read,
            None => return,
        };
        if read == Some(shop::today()) {
            self.try_new(studio);
        } else {
            self.update_models(ModelsMsg::Read, studio);
        }
    }

    /// Whatever the user wrote in the boxes: what is offered is held against
    /// that, and one that passed stands ready.
    pub(super) fn models_changed(&mut self, by_hand: bool, studio: &mut Studio) {
        let pair = used(studio);
        let Some(shop) = self.shop(studio) else {
            return;
        };
        if by_hand {
            shop.before = None;
        }
        shop.weigh(&pair);
        let spare = shop.spare(&pair).unwrap_or_default();
        self.keep_shop();
        if studio.prefs.gemini_relay_spare != spare {
            studio.prefs.gemini_relay_spare = spare;
            studio.prefs.save(&studio.host.dirs);
        }
    }

    fn use_pair(&mut self, pair: &Pair, studio: &mut Studio) {
        // What the user left empty stays so where it comes to the same.
        if used(studio).ordinary != pair.ordinary {
            pair.ordinary
                .clone_into(&mut studio.prefs.gemini_relay_models);
        }
        if used(studio).hard != pair.hard {
            pair.hard.clone_into(&mut studio.prefs.gemini_relay_hard);
        }
        studio.prefs.save(&studio.host.dirs);
        for model in [&pair.ordinary, &pair.hard] {
            gemini::fared(model);
        }
        self.models_changed(false, studio);
    }

    fn put_to_test(&mut self, models: Vec<String>, unasked: bool, studio: &Studio) {
        let Some(key) = shop_key(studio) else {
            return;
        };
        let base = key.shop().unwrap_or_default().to_owned();
        let stop = Arc::new(AtomicBool::new(false));
        self.testing = Some(Testing {
            stop: Arc::clone(&stop),
            unasked,
            left: models.len(),
        });
        apart(
            move || {
                gemini::compared(&key, &models, &stop, |one| {
                    let (base, one) = (base.clone(), one.clone());
                    crate::host::on_ui(move |studio, _, _| {
                        let msg = ModelsMsg::Tested(base, one, unasked);
                        studio.handle(Msg::Footage(FootageMsg::Models(msg)));
                    });
                });
            },
            |studio, ()| studio.handle(Msg::Footage(FootageMsg::Models(ModelsMsg::TestsOver))),
        );
    }

    /// New models are tried, where nothing else is asked of the shop.
    fn try_new(&mut self, studio: &mut Studio) {
        if self.testing.is_some() || self.script.running.is_some() || studio.prefs.gemini_off[2] {
            return;
        }
        let pair = used(studio);
        let due = match self.shop(studio) {
            Some(shop) => shop.due(&pair.ordinary, shop::today()),
            None => return,
        };
        self.keep_shop();
        if !due.is_empty() {
            log::info!("shop: {} are tried unasked", due.join(", "));
            self.put_to_test(due, true, studio);
        }
    }

    /// Tests nobody asked for make way for a narration.
    pub(super) fn make_way(&mut self) {
        if let Some(testing) = self.testing.as_ref().filter(|testing| testing.unasked) {
            testing.stop.store(true, Ordering::Relaxed);
        }
    }

    /// A narration was gone through: a model on trial that failed time after
    /// time gives way to the one before it, and else the user is asked.
    pub(super) fn trial_over(&mut self, studio: &mut Studio) {
        let pair = used(studio);
        let Some(before) = self.shop(studio).and_then(|shop| shop.before.clone()) else {
            return;
        };
        let (mut well, mut ill) = gemini::fared(&pair.ordinary);
        if pair.hard != pair.ordinary {
            let hard = gemini::fared(&pair.hard);
            (well, ill) = (well + hard.0, ill + hard.1);
        }
        log::info!("shop: on trial, {well} answers and {ill} times none");
        if gives_way(well, ill) {
            self.update_models(ModelsMsg::GiveBack, studio);
            let said = tf(
                "footage.modelsWentBack",
                &[&pair.ordinary, &before.ordinary],
            );
            studio.notify(&said, true);
        } else if well > 0 {
            studio.notify(&tf("footage.modelsHow", &[&pair.ordinary]), false);
        }
    }

    pub(super) fn update_models(&mut self, msg: ModelsMsg, studio: &mut Studio) {
        match msg {
            ModelsMsg::Read => {
                let Some(key) = shop_key(studio).filter(|_| !self.reading) else {
                    return;
                };
                self.reading = true;
                let base = key.shop().unwrap_or_default().to_owned();
                apart(
                    move || (gemini::on_offer(&key), shop::told_by(&key)),
                    move |studio, (opens, told)| {
                        let msg = ModelsMsg::Heard(base, opens, told);
                        studio.handle(Msg::Footage(FootageMsg::Models(msg)));
                    },
                );
            }
            ModelsMsg::Heard(base, opens, told) => {
                self.reading = false;
                let pair = used(studio);
                let Some(shop) = self.shop(studio).filter(|shop| shop.is_of(&base)) else {
                    return;
                };
                let news = shop.heard(&opens, told, shop::today());
                if shop.ticked.is_empty() {
                    // Those in use, to hold others against.
                    shop.ticked = [&pair.ordinary, &pair.hard]
                        .into_iter()
                        .filter(|name| shop.sells(name).is_some())
                        .cloned()
                        .collect();
                    shop.ticked.dedup();
                }
                let instead = shop.without_gone(&pair);
                self.shop_silent = news.count == 0;
                if !news.fresh.is_empty() {
                    let said = tf("footage.modelsFresh", &[&news.fresh.join(", ")]);
                    studio.notify(&said, false);
                }
                if let Some(instead) = instead {
                    let gone: Vec<&str> = [
                        (&pair.ordinary, &instead.ordinary),
                        (&pair.hard, &instead.hard),
                    ]
                    .into_iter()
                    .filter(|(was, is)| was != is)
                    .map(|(was, _)| was.as_str())
                    .collect::<HashSet<_>>()
                    .into_iter()
                    .collect();
                    let now = if pair.ordinary == instead.ordinary {
                        &instead.hard
                    } else {
                        &instead.ordinary
                    };
                    studio.notify(&tf("footage.modelsGone", &[&gone.join(", "), now]), true);
                    if let Some(shop) = &mut self.shop {
                        // There is no going back to what is not there.
                        shop.before = None;
                    }
                    self.use_pair(&instead, studio);
                } else {
                    self.models_changed(false, studio);
                }
                self.try_new(studio);
            }
            ModelsMsg::Tick(name, on) => {
                if let Some(shop) = self.shop(studio) {
                    shop.ticked.retain(|held| *held != name);
                    if on {
                        shop.ticked.push(name);
                    }
                    self.keep_shop();
                }
            }
            ModelsMsg::Compare => {
                if self.testing.is_some() {
                    return;
                }
                let ticked = self.shop(studio).map(|shop| shop.ticked.clone());
                if let Some(ticked) = ticked.filter(|ticked| !ticked.is_empty()) {
                    self.put_to_test(ticked, false, studio);
                }
            }
            ModelsMsg::Tested(base, one, unasked) => {
                if let Some(testing) = &mut self.testing {
                    testing.left = testing.left.saturating_sub(1);
                }
                if let Some(shop) = self.shop(studio).filter(|shop| shop.is_of(&base)) {
                    shop.marked(&one, unasked);
                    self.keep_shop();
                }
                self.untested = match &one.right {
                    Err(why) => Some(format!(
                        "{}: {}",
                        one.model,
                        super::script::relay_words(why)
                    )),
                    Ok(_) => self.untested.take(),
                };
            }
            ModelsMsg::TestsOver => {
                let unasked = self.testing.take().is_some_and(|testing| testing.unasked);
                self.models_changed(false, studio);
                let offer = self.shop.as_ref().and_then(|shop| shop.offer.clone());
                if let Some(offer) = offer.filter(|_| unasked) {
                    let said = tf("footage.modelsBetter", &[&offer.ordinary, &offer.hard]);
                    studio.notify(&said, false);
                }
            }
            ModelsMsg::Stop => {
                if let Some(testing) = &self.testing {
                    testing.stop.store(true, Ordering::Relaxed);
                }
            }
            ModelsMsg::Take => {
                let pair = used(studio);
                if let Some(taken) = self.shop(studio).and_then(|shop| shop.take(pair)) {
                    self.use_pair(&taken, studio);
                }
            }
            ModelsMsg::Decline => {
                if let Some(shop) = self.shop(studio) {
                    shop.decline();
                }
                self.models_changed(false, studio);
            }
            ModelsMsg::Keep => {
                if let Some(shop) = self.shop(studio) {
                    shop.before = None;
                    self.keep_shop();
                }
            }
            ModelsMsg::GiveBack => {
                let pair = used(studio);
                if let Some(before) = self.shop(studio).and_then(|shop| shop.give_back(pair)) {
                    self.use_pair(&before, studio);
                }
            }
            ModelsMsg::Allowance(text) => {
                let digits: String = text.chars().filter(char::is_ascii_digit).collect();
                if let Some(shop) = self.shop(studio) {
                    // Nothing written is as it comes.
                    shop.allowance =
                        (digits.parse::<u64>().ok()).map(|thousands| thousands.min(100_000) * 1000);
                    self.keep_shop();
                }
            }
        }
    }

    pub(super) fn sync_models(&self, page: &Footage, studio: &Studio) {
        let empty = Shop::default();
        let shop = self.shop.as_ref().unwrap_or(&empty);
        let groups: Vec<ShopModelGroup> = (Family::ALL.into_iter())
            .map(|family| (family, shop.family(family)))
            .filter(|(_, sold)| !sold.is_empty())
            .map(|(family, sold)| {
                let rows: Vec<ShopModelData> = sold.iter().map(|one| row(shop, one)).collect();
                let ticked = rows.iter().filter(|row| row.on).count();
                let name = match family {
                    Family::Gemini => "Gemini".to_owned(),
                    Family::Gpt => "GPT".to_owned(),
                    Family::Claude => "Claude".to_owned(),
                    Family::Grok => "Grok".to_owned(),
                    Family::Other => t("footage.modelsOther"),
                };
                ShopModelGroup {
                    label: format!("{name} ({ticked}/{})", rows.len()).into(),
                    rows: slint::ModelRc::new(slint::VecModel::from(rows)),
                }
            })
            .collect();
        page.set_model_groups(slint::ModelRc::new(slint::VecModel::from(groups)));
        let pair = used(studio);
        let mut notes = Vec::new();
        if self.shop_silent {
            notes.push(t("footage.modelsNone"));
        }
        if !shop.fresh.is_empty() {
            notes.push(tf("footage.modelsFresh", &[&shop.fresh.join(", ")]));
        }
        if let Some(testing) = &self.testing {
            notes.push(tf("footage.modelsTesting", &[&testing.left]));
        }
        notes.extend(self.untested.clone());
        page.set_models_note(notes.join("\n").into());
        page.set_models_offer(
            (shop.offer.as_ref())
                .map(|offer| {
                    let mut lines = vec![tf(
                        "footage.modelsOffer",
                        &[&offer.ordinary, &offer.hard, &pair.ordinary, &pair.hard],
                    )];
                    let mut told = HashSet::new();
                    for name in [&offer.ordinary, &offer.hard, &pair.ordinary, &pair.hard] {
                        if let Some(mark) = shop.mark(name).filter(|_| told.insert(name.clone())) {
                            lines.push(format!("{name}: {}", mark_words(shop, mark)));
                        }
                    }
                    lines.join("\n")
                })
                .unwrap_or_default()
                .into(),
        );
        page.set_models_trial(
            (shop.before.as_ref())
                .map(|before| {
                    tf(
                        "footage.modelsTrial",
                        &[&pair.ordinary, &pair.hard, &before.ordinary, &before.hard],
                    )
                })
                .unwrap_or_default()
                .into(),
        );
        let priced: Vec<Option<u64>> = (shop.ticked.iter())
            .map(|name| shop.estimate(name))
            .collect();
        let unpriced = priced.iter().filter(|one| one.is_none()).count();
        let whole = priced.iter().flatten().sum::<u64>() as f64;
        let mut estimate = tf(
            "footage.modelsEstimate",
            &[&shop.ticked.len(), &thousands(whole)],
        );
        if unpriced > 0 {
            estimate.push(' ');
            estimate.push_str(&tf("footage.modelsUnpriced", &[&unpriced]));
        }
        page.set_models_estimate(estimate.into());
        page.set_models_ticked(shop.ticked.len() as i32);
        page.set_models_reading(self.reading);
        page.set_models_testing(self.testing.is_some());
        page.set_models_allowance(format!("{}", shop.allowed() / 1000).into());
    }
}

/// Whether one on trial that answered `well` times and `ill` times did not
/// goes: a few lost answers are the shop's bad hour and no more.
fn gives_way(well: u32, ill: u32) -> bool {
    ill >= 4 && ill * 3 > well
}

fn mark_words(shop: &Shop, mark: &Mark) -> String {
    let Some(right) = mark.right else {
        return t("footage.modelFailed");
    };
    let times = shop.sells(&mark.model).and_then(|sold| sold.times);
    tf(
        "footage.modelMark",
        &[
            &right,
            &concat_host::exam::WHOLE,
            &(mark.seconds.round() as u64),
            &(mark.longest.round() as u64),
            &thousands(mark.tokens as f64 * times.unwrap_or(1.0)),
        ],
    )
}

/// One model as the list has it.
fn row(shop: &Shop, one: &Sold) -> ShopModelData {
    let mut told = vec![match one.times {
        Some(times) => format!("×{times}"),
        None => t("footage.modelUnpriced"),
    }];
    if shop.fresh.contains(&one.name) {
        told.push(t("footage.modelNew"));
    }
    if let Some(mark) = shop.mark(&one.name) {
        told.push(mark_words(shop, mark));
    }
    ShopModelData {
        name: one.name.as_str().into(),
        note: told.join(" · ").into(),
        on: shop.ticked.contains(&one.name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_on_trial_goes_only_when_it_fails_time_after_time() {
        assert!(!gives_way(40, 3));
        assert!(!gives_way(40, 6));
        assert!(gives_way(10, 5));
        assert!(gives_way(0, 4));
        assert!(!gives_way(0, 1));
    }

    #[test]
    fn the_first_of_a_box_is_the_one_in_use() {
        assert_eq!(first_of(" gpt-x, gemini-y"), Some("gpt-x"));
        assert_eq!(first_of("  "), None);
    }
}
