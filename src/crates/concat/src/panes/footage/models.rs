// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The models of the shop the user's keys are of: which there are, which are
//! put to the test, and which to use instead of the one in use. Read once a
//! day; what is new is tried within an allowance, and used only once the
//! user says so.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use concat_host::exam::Slip;
use concat_host::gemini::{self, Compared, Judged, Key, Maker};
use concat_host::shop::{self, Family, Mark, Pair, Shop, Sold};

use super::keys::{is_used, sellers};
use super::{FootageMsg, FootagePane, apart};
use crate::i18n::{t, tf};
use crate::panes::Msg;
use crate::prefs::Seller;
use crate::studio::Studio;
use crate::ui::{Footage, ShopModelData, ShopModelGroup};

/// What is asked of the shop's models.
#[derive(Clone, Debug)]
pub enum ModelsMsg {
    /// The list is read again, asked for or because it is another day.
    Read,
    /// Whose, what the key opens, and what the shop tells of it.
    Heard(String, Vec<String>, Vec<Sold>),
    Tick(String, bool),
    /// Those ticked are put to the test.
    Compare,
    /// One came to its end, unasked for or not.
    Tested(String, Compared, bool),
    TestsOver(String),
    Stop,
    Take,
    Decline,
    Keep,
    GiveBack,
    /// What a week's tests may take, in thousands of tokens.
    Allowance(String),
    /// The passages whose scene was right, or was not, as they are counted.
    OwnSet(bool, String),
    /// Those ticked are asked about these.
    OwnCompare,
    /// One was, and what its shop counts a token as.
    OwnJudged(String, Judged),
}

/// The scenes of the user's own narration that models are tried with.
#[derive(Default)]
pub(super) struct Own {
    wrong: Vec<usize>,
    right: Vec<usize>,
    /// Which of them there is a scene of, of the project they were told of.
    there: Vec<usize>,
    scenes: usize,
    /// What came of it, a line for each.
    told: Vec<String>,
}

/// The numbers in what was written, each once.
fn numbers(text: &str) -> Vec<usize> {
    let mut found: Vec<usize> = (text.split(|c: char| !c.is_ascii_digit()))
        .filter_map(|one| one.parse().ok())
        .filter(|one| *one > 0)
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

fn listed(numbers: &[usize]) -> String {
    (numbers.iter().map(usize::to_string))
        .collect::<Vec<_>>()
        .join(", ")
}

/// What asking about `scenes` takes, before what the shop counts it as.
fn own_takes(scenes: usize) -> u64 {
    scenes as u64 * 1_800 + scenes.div_ceil(concat_host::exam::AT_ONCE) as u64 * 5_000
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

/// The models in use of whoever is at `base`, for what is ordinary and for
/// what is hard.
fn used(studio: &Studio, base: &str) -> Pair {
    let own = Seller::default();
    let seller = studio.prefs.seller(base).unwrap_or(&own);
    let ordinary = first_of(&seller.models).unwrap_or(gemini::FIRST);
    let hard = first_of(&seller.hard).unwrap_or(ordinary);
    Pair {
        ordinary: ordinary.to_owned(),
        hard: hard.to_owned(),
    }
}

/// A key to whoever is at `base`, one that is used where there is one.
fn key_to(studio: &Studio, base: &str) -> Option<Key> {
    let held = (studio.prefs.ai_keys.iter())
        .filter(|key| key.base == base)
        .min_by_key(|key| key.off)?;
    Key::relay(held.secret.clone(), base)
}

fn thousands(tokens: f64) -> String {
    format!("{}", (tokens / 1000.0).round() as u64)
}

impl FootagePane {
    /// What is known of the shop at `base`.
    fn shop(&mut self, base: &str) -> Option<&mut Shop> {
        let dirs = self.dirs.as_ref()?;
        let shop =
            (self.shops.entry(base.to_owned())).or_insert_with(|| Shop::of(&dirs.config, base));
        Some(shop)
    }

    fn keep_shop(&self, base: &str) {
        if let (Some(shop), Some(dirs)) = (self.shops.get(base), &self.dirs) {
            shop.save(&dirs.config);
        }
    }

    /// Whose list is of another day. Nothing is asked of anybody whose keys
    /// are not to be used.
    pub(super) fn look_at_shop(&mut self, studio: &mut Studio) {
        for base in sellers(studio) {
            // What is known of them is shown all the same.
            let read = self.shop(&base).and_then(|shop| shop.read);
            if !is_used(studio, &base) {
                continue;
            }
            let chosen = (studio.prefs.seller(&base))
                .is_some_and(|seller| !seller.models.trim().is_empty())
                || Maker::at(&base).is_none();
            if read == Some(shop::today()) && chosen {
                self.try_new(&base, studio);
            } else {
                self.read_list(&base, studio);
            }
        }
    }

    /// Reads which models whoever is at `base` has.
    pub(super) fn read_list(&mut self, base: &str, studio: &Studio) {
        let Some(key) = key_to(studio, base) else {
            return;
        };
        if !self.reading.insert(base.to_owned()) {
            return;
        }
        let base = base.to_owned();
        apart(
            move || (gemini::on_offer(&key), shop::told_by(&key)),
            move |studio, (opens, told)| {
                let msg = ModelsMsg::Heard(base, opens, told);
                studio.handle(Msg::Footage(FootageMsg::Models(msg)));
            },
        );
    }

    /// Where whoever makes the models has none chosen yet: the newest quick
    /// one, and the next for what is hard.
    fn begin_with(&mut self, base: &str, there: &[String], studio: &mut Studio) {
        let Some(maker) = Maker::at(base) else {
            return;
        };
        if (studio.prefs.seller(base)).is_some_and(|seller| !seller.models.trim().is_empty()) {
            return;
        }
        let Some((models, hard)) = maker.first(there) else {
            return;
        };
        log::info!("keys: {} is begun with {models} and {hard}", maker.name());
        let dirs = studio.host.dirs.clone();
        studio.prefs.change_ai(&dirs, |held| {
            let seller = held.seller_mut(base);
            (seller.models, seller.hard) = (models, hard);
        });
    }

    /// Whatever the user wrote in the boxes: what is offered is held against
    /// that, and one that passed stands ready.
    pub(super) fn models_changed(&mut self, base: &str, by_hand: bool, studio: &mut Studio) {
        let pair = used(studio, base);
        let Some(shop) = self.shop(base) else {
            return;
        };
        if by_hand {
            shop.before = None;
        }
        shop.weigh(&pair);
        let spare = shop.spare(&pair).unwrap_or_default();
        self.keep_shop(base);
        if (studio.prefs.seller(base)).is_none_or(|seller| seller.spare != spare) {
            let dirs = studio.host.dirs.clone();
            (studio.prefs).change_ai(&dirs, |held| held.seller_mut(base).spare = spare);
        }
    }

    fn use_pair(&mut self, base: &str, pair: &Pair, studio: &mut Studio) {
        // What the user left empty stays so where it comes to the same.
        let was = used(studio, base);
        let dirs = studio.host.dirs.clone();
        studio.prefs.change_ai(&dirs, |held| {
            let seller = held.seller_mut(base);
            // The hard one was the ordinary one where none was written.
            if was.ordinary != pair.ordinary {
                pair.ordinary.clone_into(&mut seller.models);
            }
            if first_of(&seller.hard).unwrap_or(&pair.ordinary) != pair.hard {
                pair.hard.clone_into(&mut seller.hard);
            }
        });
        for model in [&pair.ordinary, &pair.hard] {
            gemini::fared(model);
        }
        self.models_changed(base, false, studio);
    }

    /// Whose offer or trial is shown: whose models are, or else the first
    /// there is one of.
    fn offering(&self, studio: &Studio) -> Option<String> {
        let has = |base: &String| {
            (self.shops.get(base)).is_some_and(|shop| shop.offer.is_some() || shop.before.is_some())
        };
        (self.picked_seller(studio).into_iter())
            .chain(sellers(studio))
            .find(has)
    }

    fn put_to_test(&mut self, base: &str, models: Vec<String>, unasked: bool, studio: &Studio) {
        let Some(key) = key_to(studio, base) else {
            return;
        };
        let (base, whose) = (base.to_owned(), base.to_owned());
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
            move |studio, ()| {
                studio.handle(Msg::Footage(FootageMsg::Models(ModelsMsg::TestsOver(
                    whose,
                ))));
            },
        );
    }

    /// New models are tried, where nothing else is asked of the shop.
    fn try_new(&mut self, base: &str, studio: &mut Studio) {
        // Those who make models do not say what a test costs: only what the
        // user asks for is tried there.
        if self.testing.is_some()
            || self.script.running.is_some()
            || !is_used(studio, base)
            || Maker::at(base).is_some()
        {
            return;
        }
        let pair = used(studio, base);
        let due = match self.shop(base) {
            Some(shop) => shop.due(&pair.ordinary, shop::today()),
            None => return,
        };
        self.keep_shop(base);
        if !due.is_empty() {
            log::info!("shop: {} are tried unasked", due.join(", "));
            self.put_to_test(base, due, true, studio);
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
        for base in sellers(studio) {
            if is_used(studio, &base) {
                self.trial_over_at(&base, studio);
            }
        }
    }

    fn trial_over_at(&mut self, base: &str, studio: &mut Studio) {
        let pair = used(studio, base);
        let Some(before) = self.shop(base).and_then(|shop| shop.before.clone()) else {
            return;
        };
        let (mut well, mut ill) = gemini::fared(&pair.ordinary);
        if pair.hard != pair.ordinary {
            let hard = gemini::fared(&pair.hard);
            (well, ill) = (well + hard.0, ill + hard.1);
        }
        log::info!("shop: on trial, {well} answers and {ill} times none");
        if gives_way(well, ill) {
            self.give_back(base, studio);
            let said = tf(
                "footage.modelsWentBack",
                &[&pair.ordinary, &before.ordinary],
            );
            studio.notify(&said, true);
        } else if well > 0 {
            studio.notify(&tf("footage.modelsHow", &[&pair.ordinary]), false);
        }
    }

    fn give_back(&mut self, base: &str, studio: &mut Studio) {
        let pair = used(studio, base);
        if let Some(before) = self.shop(base).and_then(|shop| shop.give_back(pair)) {
            self.use_pair(base, &before, studio);
        }
    }

    pub(super) fn update_models(&mut self, msg: ModelsMsg, studio: &mut Studio) {
        let picked = self.picked_seller(studio).unwrap_or_default();
        let offering = self.offering(studio).unwrap_or_default();
        match msg {
            ModelsMsg::Read => self.read_list(&picked, studio),
            ModelsMsg::Heard(base, opens, told) => {
                self.reading.remove(&base);
                // Its keys may have been taken out meanwhile.
                if !sellers(studio).contains(&base) {
                    return;
                }
                self.begin_with(&base, &opens, studio);
                let pair = used(studio, &base);
                let Some(shop) = self.shop(&base) else {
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
                if news.count == 0 {
                    self.shops_silent.insert(base.clone());
                } else {
                    self.shops_silent.remove(&base);
                }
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
                    if let Some(shop) = self.shop(&base) {
                        // There is no going back to what is not there.
                        shop.before = None;
                    }
                    self.use_pair(&base, &instead, studio);
                } else {
                    self.models_changed(&base, false, studio);
                }
                self.try_new(&base, studio);
            }
            ModelsMsg::Tick(name, on) => {
                if let Some(shop) = self.shop(&picked) {
                    shop.ticked.retain(|held| *held != name);
                    if on {
                        shop.ticked.push(name);
                    }
                    self.keep_shop(&picked);
                }
            }
            ModelsMsg::Compare => {
                if self.testing.is_some() {
                    return;
                }
                let ticked = self.shop(&picked).map(|shop| shop.ticked.clone());
                if let Some(ticked) = ticked.filter(|ticked| !ticked.is_empty()) {
                    self.put_to_test(&picked, ticked, false, studio);
                }
            }
            ModelsMsg::Tested(base, one, unasked) => {
                if let Some(testing) = &mut self.testing {
                    testing.left = testing.left.saturating_sub(1);
                }
                if let Some(shop) = self.shop(&base) {
                    shop.marked(&one, unasked);
                    self.keep_shop(&base);
                }
                self.untested = match &one.right {
                    Err(why) => Some(format!(
                        "{}: {}",
                        one.model,
                        super::keys::sold_words(&base, why)
                    )),
                    Ok(_) => self.untested.take(),
                };
            }
            ModelsMsg::TestsOver(base) => {
                let unasked = self.testing.take().is_some_and(|testing| testing.unasked);
                self.models_changed(&base, false, studio);
                let offer = (self.shops.get(&base)).and_then(|shop| shop.offer.clone());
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
                let pair = used(studio, &offering);
                if let Some(taken) = self.shop(&offering).and_then(|shop| shop.take(pair)) {
                    self.use_pair(&offering, &taken, studio);
                }
            }
            ModelsMsg::Decline => {
                if let Some(shop) = self.shop(&offering) {
                    shop.decline();
                }
                self.models_changed(&offering, false, studio);
            }
            ModelsMsg::Keep => {
                if let Some(shop) = self.shop(&offering) {
                    shop.before = None;
                    self.keep_shop(&offering);
                }
            }
            ModelsMsg::GiveBack => self.give_back(&offering, studio),
            ModelsMsg::Allowance(text) => {
                let digits: String = text.chars().filter(char::is_ascii_digit).collect();
                if let Some(shop) = self.shop(&picked) {
                    // Nothing written is as it comes.
                    shop.allowance =
                        (digits.parse::<u64>().ok()).map(|thousands| thousands.min(100_000) * 1000);
                    self.keep_shop(&picked);
                }
            }
            ModelsMsg::OwnSet(right, text) => {
                let found = numbers(&text);
                if right {
                    self.own.right = found;
                } else {
                    self.own.wrong = found;
                }
                // One cannot be both: what is wrong is what is looked for.
                let wrong = self.own.wrong.clone();
                self.own.right.retain(|one| !wrong.contains(one));
                self.own.told.clear();
                let all: Vec<usize> = (wrong.iter().chain(&self.own.right)).copied().collect();
                let scenes = self.own_scenes(&all);
                self.own.scenes = scenes.len();
                self.own.there = scenes.into_iter().map(|(number, ..)| number).collect();
                self.own.there.sort_unstable();
                self.own.there.dedup();
            }
            ModelsMsg::OwnCompare => self.compare_own(&picked, studio),
            ModelsMsg::OwnJudged(base, one) => {
                if let Some(testing) = &mut self.testing {
                    testing.left = testing.left.saturating_sub(1);
                }
                let times = (self.shops.get(&base))
                    .and_then(|shop| shop.sells(&one.model))
                    .and_then(|sold| sold.times);
                let said = own_words(&base, &one, times);
                self.own.told.push(said);
            }
        }
    }

    /// Those ticked asked about the scenes the user said something of.
    fn compare_own(&mut self, base: &str, studio: &Studio) {
        if self.testing.is_some() || self.script.running.is_some() {
            return;
        }
        let all: Vec<usize> = (self.own.wrong.iter().chain(&self.own.right))
            .copied()
            .collect();
        let scenes = self.own_scenes(&all);
        let models = (self.shop(base)).map_or_else(Vec::new, |shop| shop.ticked.clone());
        let Some(key) = key_to(studio, base).filter(|_| !scenes.is_empty() && !models.is_empty())
        else {
            return;
        };
        let wrong = self.own.wrong.clone();
        let about = self.own_about();
        let (base, whose) = (base.to_owned(), base.to_owned());
        let stop = Arc::new(AtomicBool::new(false));
        self.own.told.clear();
        self.testing = Some(Testing {
            stop: Arc::clone(&stop),
            unasked: false,
            left: models.len(),
        });
        apart(
            move || {
                let scenes: Vec<gemini::Own> = (scenes.into_iter())
                    .filter_map(|(passage, needed, path)| {
                        let sheet = concat_host::look::strip(&super::auto::frames(&path, true))?;
                        Some(gemini::Own {
                            passage,
                            needed,
                            sheet,
                            right: !wrong.contains(&passage),
                        })
                    })
                    .collect();
                gemini::judged(&key, &models, &about, &scenes, &stop, |one| {
                    let (base, one) = (base.clone(), one.clone());
                    crate::host::on_ui(move |studio, _, _| {
                        let msg = ModelsMsg::OwnJudged(base, one);
                        studio.handle(Msg::Footage(FootageMsg::Models(msg)));
                    });
                });
            },
            move |studio, ()| {
                studio.handle(Msg::Footage(FootageMsg::Models(ModelsMsg::TestsOver(
                    whose,
                ))));
            },
        );
    }

    /// What is written under the boxes for the scenes of this project.
    fn sync_own(&self, page: &Footage, shop: &Shop) {
        let own = &self.own;
        page.set_own_there(self.has_scenes());
        page.set_own_wrong(listed(&own.wrong).into());
        page.set_own_right(listed(&own.right).into());
        page.set_own_ready(!own.there.is_empty() && !shop.ticked.is_empty());
        let mut notes = Vec::new();
        let mut lacking: Vec<usize> = (own.wrong.iter().chain(&own.right))
            .copied()
            .filter(|one| !own.there.contains(one))
            .collect();
        lacking.sort_unstable();
        if !lacking.is_empty() {
            notes.push(tf("footage.ownLacking", &[&listed(&lacking)]));
        }
        if !own.there.is_empty() {
            let times: f64 = (shop.ticked.iter())
                .filter_map(|name| shop.sells(name)?.times)
                .sum();
            let takes = own_takes(own.scenes) as f64 * times;
            notes.push(tf(
                "footage.ownEstimate",
                &[&own.there.len(), &shop.ticked.len(), &thousands(takes)],
            ));
        }
        notes.extend(own.told.iter().cloned());
        page.set_own_note(notes.join("\n").into());
    }

    pub(super) fn sync_models(&self, page: &Footage, studio: &Studio) {
        let empty = Shop::default();
        let picked = self.picked_seller(studio).unwrap_or_default();
        let shop = self.shops.get(&picked).unwrap_or(&empty);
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
        show_groups(page, groups);
        let mut notes = Vec::new();
        if self.shops_silent.contains(&picked) {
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
        // Out in the open, whoever's models are shown below.
        let offering = self.offering(studio).unwrap_or_default();
        let pair = used(studio, &offering);
        let offers = self.shops.get(&offering).unwrap_or(&empty);
        page.set_models_offer(
            (offers.offer.as_ref())
                .map(|offer| {
                    let mut lines = vec![tf(
                        "footage.modelsOffer",
                        &[&offer.ordinary, &offer.hard, &pair.ordinary, &pair.hard],
                    )];
                    let mut told = HashSet::new();
                    for name in [&offer.ordinary, &offer.hard, &pair.ordinary, &pair.hard] {
                        if let Some(mark) = offers.mark(name).filter(|_| told.insert(name.clone()))
                        {
                            lines.push(format!("{name}: {}", mark_words(offers, mark)));
                        }
                    }
                    lines.join("\n")
                })
                .unwrap_or_default()
                .into(),
        );
        page.set_models_trial(
            (offers.before.as_ref())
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
        page.set_models_reading(self.reading.contains(&picked));
        page.set_models_testing(self.testing.is_some());
        self.sync_own(page, shop);
        page.set_models_allowance(format!("{}", shop.allowed() / 1000).into());
    }
}

/// Puts `groups` on the page. Where they are those that are there, only what
/// is another in them is changed: put there anew each was shut, and whoever
/// ticked one had to open it again to tick the next.
fn show_groups(page: &Footage, groups: Vec<ShopModelGroup>) {
    if let Some(groups) = changed_in(&page.get_model_groups(), groups) {
        page.set_model_groups(slint::ModelRc::new(slint::VecModel::from(groups)));
    }
}

/// Makes `held` what `groups` are, row by row; gives them back where they are
/// others than those held.
fn changed_in(
    held: &slint::ModelRc<ShopModelGroup>,
    groups: Vec<ShopModelGroup>,
) -> Option<Vec<ShopModelGroup>> {
    use slint::Model;
    let names = |group: &ShopModelGroup| -> Vec<slint::SharedString> {
        group.rows.iter().map(|row| row.name).collect()
    };
    let same = held.row_count() == groups.len()
        && (held.iter().zip(&groups)).all(|(held, new)| names(&held) == names(new));
    if !same {
        return Some(groups);
    }
    for (nth, (mut own, new)) in held.iter().zip(groups).enumerate() {
        for (at, row) in new.rows.iter().enumerate() {
            if own.rows.row_data(at).is_some_and(|one| one != row) {
                own.rows.set_row_data(at, row);
            }
        }
        if own.label != new.label {
            own.label = new.label;
            held.set_row_data(nth, own);
        }
    }
    None
}

/// Whether one on trial that answered `well` times and `ill` times did not
/// goes: a few lost answers are the shop's bad hour and no more.
fn gives_way(well: u32, ill: u32) -> bool {
    ill >= 4 && ill * 3 > well
}

/// How one model judged the user's own scenes, in a line.
fn own_words(base: &str, one: &Judged, times: Option<f64>) -> String {
    if let Some(why) = &one.trouble {
        return format!("{}: {}", one.model, super::keys::sold_words(base, why));
    }
    let none = |held: &[usize]| match held {
        [] => t("footage.ownNone"),
        held => listed(held),
    };
    let faults = one.let_through.len() + one.turned_down.len() + one.unsaid.len();
    tf(
        "footage.ownMark",
        &[
            &one.model,
            &(one.count - faults.min(one.count)),
            &one.count,
            &none(&one.let_through),
            &none(&one.turned_down),
            &(one.seconds.round() as u64),
            &thousands(one.tokens as f64 * times.unwrap_or(1.0)),
        ],
    )
}

fn slip_words(slip: Slip) -> String {
    match slip {
        Slip::Kind => t("footage.slipKind"),
        Slip::Deed => t("footage.slipDeed"),
        Slip::Drawn => t("footage.slipDrawn"),
        Slip::Lacks => t("footage.slipLacks"),
        Slip::Occasion => t("footage.slipOccasion"),
        Slip::Advert => t("footage.slipAdvert"),
        Slip::Words => t("footage.slipWords"),
        Slip::Title => t("footage.slipTitle"),
        Slip::Strict => t("footage.slipStrict"),
        Slip::Choice => t("footage.slipChoice"),
        Slip::Search => t("footage.slipSearch"),
        Slip::Wavers => t("footage.slipWavers"),
    }
}

fn mark_words(shop: &Shop, mark: &Mark) -> String {
    let Some(right) = mark.right else {
        return t("footage.modelFailed");
    };
    // Nothing at all right: it was shown the pictures and cannot see any.
    if right == 0 {
        return t("footage.modelBlind");
    }
    let times = shop.sells(&mark.model).and_then(|sold| sold.times);
    let mut said = tf(
        "footage.modelMark",
        &[
            &right,
            &concat_host::exam::WHOLE,
            &(mark.seconds.round() as u64),
            &(mark.longest.round() as u64),
            &thousands(mark.tokens as f64 * times.unwrap_or(1.0)),
        ],
    );
    if !mark.slips.is_empty() {
        let slips: Vec<String> = (mark.slips.iter())
            .map(|(slip, count)| format!("{} {count}", slip_words(*slip)))
            .collect();
        said.push_str(" · ");
        said.push_str(&tf("footage.modelSlips", &[&slips.join(", ")]));
    }
    if mark.leapt >= 15 {
        said.push_str(" · ");
        said.push_str(&tf("footage.modelLeapt", &[&mark.leapt]));
    }
    said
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
    fn ticking_one_leaves_the_list_that_is_open() {
        use slint::Model;
        let group = |label: &str, rows: &[(&str, bool)]| {
            let rows: Vec<ShopModelData> = (rows.iter())
                .map(|(name, on)| ShopModelData {
                    name: (*name).into(),
                    note: "".into(),
                    on: *on,
                })
                .collect();
            ShopModelGroup {
                label: label.into(),
                rows: slint::ModelRc::new(slint::VecModel::from(rows)),
            }
        };
        let before = group("GPT (0/2)", &[("a", false), ("b", false)]);
        let rows = before.rows.clone();
        let held = slint::ModelRc::new(slint::VecModel::from(vec![before]));
        let after = group("GPT (1/2)", &[("a", false), ("b", true)]);
        assert!(changed_in(&held, vec![after]).is_none());
        // The very rows that are on the page.
        assert!(rows.row_data(1).is_some_and(|row| row.on));
        assert_eq!(held.row_data(0).expect("there").label, "GPT (1/2)");
        let others = group("GPT (0/1)", &[("c", false)]);
        assert!(changed_in(&held, vec![others]).is_some());
    }

    #[test]
    fn one_on_trial_goes_only_when_it_fails_time_after_time() {
        assert!(!gives_way(40, 3));
        assert!(!gives_way(40, 6));
        assert!(gives_way(10, 5));
        assert!(gives_way(0, 4));
        assert!(!gives_way(0, 1));
    }

    #[test]
    fn the_passages_told_of_are_numbers_however_they_are_written() {
        assert_eq!(numbers("7, 14 và 18; đoạn 7, 0"), [7, 14, 18]);
        assert!(numbers("chưa rõ").is_empty());
        assert_eq!(listed(&[7, 14]), "7, 14");
    }

    #[test]
    fn whatever_the_page_says_is_in_the_languages() {
        let whole = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let read = |path: &std::path::Path| std::fs::read_to_string(path).expect("a file");
        let said = read(&whole.join("locales/en.json"));
        let mut lacking = Vec::new();
        for folder in ["src/panes", "src/panes/footage", "ui/workspace"] {
            for entry in std::fs::read_dir(whole.join(folder)).expect("a folder") {
                let path = entry.expect("an entry").path();
                if !path.is_file() {
                    continue;
                }
                for part in read(&path).split("\"footage.").skip(1) {
                    let name = part.split('"').next().unwrap_or_default();
                    let is_key = !name.is_empty() && name.chars().all(char::is_alphanumeric);
                    if is_key && !said.contains(&format!("\"footage.{name}\":")) {
                        lacking.push(name.to_owned());
                    }
                }
            }
        }
        assert!(lacking.is_empty(), "nobody says {lacking:?}");
    }

    #[test]
    fn the_first_of_a_box_is_the_one_in_use() {
        assert_eq!(first_of(" gpt-x, gemini-y"), Some("gpt-x"));
        assert_eq!(first_of("  "), None);
    }
}
