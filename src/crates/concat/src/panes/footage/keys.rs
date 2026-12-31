// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The user's keys to an AI. One pasted among those of the makers of models
//! is told by how it begins, and the user says whether that is right before
//! it is sent anywhere: a shop's often begin the same. A shop's goes with
//! the shop's address, and nowhere else.

use concat_host::gemini::{self, Key, Maker, Trouble, relay_at};

use super::{FootageMsg, FootagePane, apart};
use crate::i18n::{t, tf};
use crate::panes::Msg;
use crate::prefs::AiKey;
use crate::studio::Studio;
use crate::ui::{AiKeyData, Footage};

/// What is asked of the keys.
#[derive(Clone, Debug)]
pub enum KeysMsg {
    /// One or several, of whoever makes the models.
    Pasted(String),
    /// Whose the one asked about is: a place in `Maker::ALL`, after those a
    /// shop's, and else nobody's.
    Answered(i32),
    /// Where a shop's go, and one or several of them.
    Address(String),
    ShopPasted(String),
    Used(usize, bool),
    Paid(usize, bool),
    /// Before the one above it.
    Raised(usize),
    Removed(usize),
    /// Whether they open anything.
    Try,
    Tried(String),
    /// Whose models are shown, a place among the sellers.
    Seller(usize),
    /// Where the keys of that one go now.
    Moved(String),
    /// Which of its models are used.
    Models(String),
    Hard(String),
}

/// What is not kept: keys nobody said yet whose they are.
#[derive(Default)]
pub(super) struct Asked {
    /// Pasted, and the user is asked whose they are.
    asking: Vec<String>,
    /// A shop's, whose address is not known.
    waiting: Vec<String>,
    address: String,
    /// Whose models are shown.
    pub(super) picked: String,
}

/// The end of a key, which is all of it that is ever shown.
pub(super) fn tail(key: &str) -> String {
    let from = key.len().saturating_sub(4);
    format!("•••• {}", key.get(from..).unwrap_or_default())
}

/// Whoever is at `base`, as the page calls them.
pub(super) fn who(base: &str) -> String {
    match Maker::at(base) {
        Some(maker) => maker.name().to_owned(),
        None => {
            let host = base.split("://").nth(1).unwrap_or(base);
            host.split('/').next().unwrap_or(host).to_owned()
        }
    }
}

fn is_shop(base: &str) -> bool {
    Maker::at(base).is_none()
}

/// Everybody but Google whom there are keys of, each once.
pub(super) fn sellers(studio: &Studio) -> Vec<String> {
    let mut bases: Vec<String> = Vec::new();
    for key in &studio.prefs.ai_keys {
        if !key.base.is_empty() && !bases.contains(&key.base) {
            bases.push(key.base.clone());
        }
    }
    bases
}

/// Whether a key of whoever is at `base` is used.
pub(super) fn is_used(studio: &Studio, base: &str) -> bool {
    (studio.prefs.ai_keys.iter()).any(|key| key.base == base && !key.off)
}

/// `keys` with the one at `at` before the nearest above it that is in the
/// same box.
fn raised(keys: &mut [AiKey], at: usize) {
    let Some(key) = keys.get(at) else {
        return;
    };
    let shop = is_shop(&key.base);
    if let Some(above) = (0..at).rev().find(|nth| is_shop(&keys[*nth].base) == shop) {
        keys.swap(above, at);
    }
}

/// Why `base` gave nothing, in the page's words.
pub(super) fn sold_words(base: &str, trouble: &Trouble) -> String {
    if is_shop(base) {
        return super::script::relay_words(trouble);
    }
    let name = who(base);
    match trouble {
        Trouble::Key => t("footage.keyRefused"),
        Trouble::Gone | Trouble::Wrong => tf("footage.aiGone", &[&name]),
        Trouble::Drained | Trouble::Spent => t("footage.relayDrained"),
        Trouble::Busy => tf("footage.busy", &[&name]),
        Trouble::Offline(why) => tf("footage.offline", &[&name, why]),
        other => super::script::gemini_words(other),
    }
}

/// What came of asking with `key`, once for each of its models.
fn tries(key: &Key, base: &str) -> Vec<String> {
    let asked = if key.is_relayed() {
        (key.models().into_iter())
            .map(|model| gemini::tried_with(key, model))
            .collect()
    } else {
        vec![gemini::tried(key)]
    };
    (asked.into_iter())
        .map(|tried| match tried {
            Ok(tried) if tried.sees => tf("footage.keyWorks", &[&tried.model]),
            Ok(tried) => tf("footage.keyWorksBlind", &[&tried.model]),
            Err(why) if key.is_relayed() => sold_words(base, &why),
            Err(why) => super::script::gemini_words(&why),
        })
        .collect()
}

impl FootagePane {
    /// Whose models are shown: whom the user picked, or else the first that
    /// is used.
    pub(super) fn picked_seller(&self, studio: &Studio) -> Option<String> {
        let sellers = sellers(studio);
        (sellers.iter().find(|base| **base == self.keys.picked))
            .or_else(|| sellers.iter().find(|base| is_used(studio, base)))
            .or(sellers.first())
            .cloned()
    }

    /// Holds `secrets`, which go to `base`.
    fn hold_keys(&mut self, secrets: Vec<String>, base: &str, studio: &mut Studio) {
        self.tried.1.clear();
        let dirs = studio.host.dirs.clone();
        studio.prefs.change_ai(&dirs, |held| {
            for secret in secrets {
                match held.ai_keys.iter_mut().find(|key| key.secret == secret) {
                    // Pasted again to say it is somebody else's.
                    Some(key) => base.clone_into(&mut key.base),
                    None => held.ai_keys.push(AiKey {
                        secret,
                        base: base.to_owned(),
                        ..AiKey::default()
                    }),
                }
            }
            if !base.is_empty() {
                held.seller_mut(base);
            }
        });
        if !base.is_empty() {
            base.clone_into(&mut self.keys.picked);
            self.read_list(base, studio);
        }
    }

    pub(super) fn update_keys(&mut self, msg: KeysMsg, studio: &mut Studio) {
        let dirs = studio.host.dirs.clone();
        match msg {
            KeysMsg::Pasted(text) => {
                let Some(pasted) = concat_host::keys::parted(&text) else {
                    studio.notify(&t("footage.notAKey"), true);
                    return;
                };
                let (google, others): (Vec<_>, Vec<_>) =
                    (pasted.into_iter()).partition(|key| Maker::of(key) == Some(Maker::Google));
                if !google.is_empty() {
                    self.hold_keys(google, "", studio);
                }
                for key in others {
                    if !self.keys.asking.contains(&key) {
                        self.keys.asking.push(key);
                    }
                }
            }
            KeysMsg::Answered(answer) => {
                let Some(first) = self.keys.asking.first() else {
                    return;
                };
                // Those that look alike are answered for together.
                let like = Maker::of(first);
                let (these, rest) = std::mem::take(&mut self.keys.asking)
                    .into_iter()
                    .partition(|key| Maker::of(key) == like);
                self.keys.asking = rest;
                let shop = Maker::ALL.len();
                match usize::try_from(answer) {
                    Ok(nth) if nth < shop => {
                        self.hold_keys(these, Maker::ALL[nth].base(), studio);
                    }
                    Ok(nth) if nth == shop => {
                        self.keys.waiting.extend(these);
                        // An address that is there may be another shop's.
                        self.keys.address.clear();
                    }
                    _ => {}
                }
            }
            KeysMsg::Address(text) => {
                let text = text.trim();
                let base = relay_at(text);
                if !text.is_empty() && base.as_deref().is_none_or(|base| !is_shop(base)) {
                    studio.notify(&t("footage.relayBad"), true);
                    return;
                }
                self.keys.address = base.unwrap_or_default();
                let waiting = std::mem::take(&mut self.keys.waiting);
                if self.keys.address.is_empty() {
                    self.keys.waiting = waiting;
                } else if !waiting.is_empty() {
                    let base = self.keys.address.clone();
                    self.hold_keys(waiting, &base, studio);
                }
            }
            KeysMsg::ShopPasted(text) => {
                let Some(pasted) = concat_host::keys::parted(&text) else {
                    studio.notify(&t("footage.notAKey"), true);
                    return;
                };
                let base = self.keys.address.clone();
                if base.is_empty() {
                    self.keys.waiting.extend(pasted);
                } else {
                    self.hold_keys(pasted, &base, studio);
                }
            }
            KeysMsg::Used(nth, on) => studio.prefs.change_ai(&dirs, |held| {
                if let Some(key) = held.ai_keys.get_mut(nth) {
                    key.off = !on;
                }
            }),
            KeysMsg::Paid(nth, on) => studio.prefs.change_ai(&dirs, |held| {
                if let Some(key) = held.ai_keys.get_mut(nth) {
                    key.paid = on;
                }
            }),
            KeysMsg::Raised(nth) => {
                (studio.prefs).change_ai(&dirs, |held| raised(&mut held.ai_keys, nth));
            }
            KeysMsg::Removed(nth) => {
                self.tried.1.clear();
                studio.prefs.change_ai(&dirs, |held| {
                    if nth < held.ai_keys.len() {
                        held.ai_keys.remove(nth);
                    }
                });
            }
            KeysMsg::Try => self.try_keys(studio),
            KeysMsg::Tried(said) => {
                self.trying = false;
                self.tried = (0, said);
            }
            KeysMsg::Seller(nth) => {
                if let Some(base) = sellers(studio).into_iter().nth(nth) {
                    self.keys.picked = base;
                }
            }
            KeysMsg::Moved(text) => {
                let Some(from) = self.picked_seller(studio).filter(|base| is_shop(base)) else {
                    return;
                };
                let Some(to) = relay_at(&text).filter(|base| is_shop(base)) else {
                    studio.notify(&t("footage.relayBad"), true);
                    return;
                };
                if to == from {
                    return;
                }
                studio.prefs.change_ai(&dirs, |held| {
                    let was = held.seller(&from).cloned().unwrap_or_default();
                    if held.seller(&to).is_none() {
                        let now = held.seller_mut(&to);
                        (now.models, now.hard) = (was.models, was.hard);
                    }
                    for key in &mut held.ai_keys {
                        if key.base == from {
                            to.clone_into(&mut key.base);
                        }
                    }
                });
                self.keys.picked.clone_from(&to);
                self.read_list(&to, studio);
            }
            KeysMsg::Models(text) => self.write_models(&text, false, studio),
            KeysMsg::Hard(text) => self.write_models(&text, true, studio),
        }
    }

    fn write_models(&mut self, text: &str, hard: bool, studio: &mut Studio) {
        let Some(base) = self.picked_seller(studio) else {
            return;
        };
        self.tried.1.clear();
        let dirs = studio.host.dirs.clone();
        studio.prefs.change_ai(&dirs, |held| {
            let seller = held.seller_mut(&base);
            let place = if hard {
                &mut seller.hard
            } else {
                &mut seller.models
            };
            text.trim().clone_into(place);
        });
        self.models_changed(&base, true, studio);
    }

    /// Asks with every key there is, used or not.
    fn try_keys(&mut self, studio: &Studio) {
        if self.trying || studio.prefs.ai_keys.is_empty() {
            return;
        }
        let keys: Vec<(String, String, Option<Key>)> = (studio.prefs.ai_keys.iter())
            .map(|key| {
                let named = format!("{} {}", who(&key.base), tail(&key.secret));
                (named, key.base.clone(), studio.prefs.opens(key))
            })
            .collect();
        self.trying = true;
        self.tried = (0, String::new());
        apart(
            move || {
                // All at once: one that is slow does not hold up the others.
                std::thread::scope(|scope| {
                    let asked: Vec<_> = (keys.iter())
                        .map(|(named, base, key)| {
                            scope.spawn(move || {
                                let said = match key {
                                    Some(key) => tries(key, base),
                                    None => vec![t("footage.aiNoModel")],
                                };
                                (said.into_iter())
                                    .map(|said| format!("{named}: {said}"))
                                    .collect::<Vec<_>>()
                            })
                        })
                        .collect();
                    (asked.into_iter())
                        .flat_map(|one| one.join().unwrap_or_default())
                        .collect::<Vec<_>>()
                        .join("\n")
                })
            },
            |studio, said| {
                studio.handle(Msg::Footage(FootageMsg::Keys(KeysMsg::Tried(said))));
            },
        );
    }

    pub(super) fn sync_keys(&self, page: &Footage, studio: &Studio) {
        let held = &studio.prefs.ai_keys;
        let rows = |shop: bool| {
            let mut first = true;
            let rows: Vec<AiKeyData> = (held.iter().enumerate())
                .filter(|(_, key)| is_shop(&key.base) == shop)
                .map(|(nth, key)| {
                    let google = key.base.is_empty();
                    let mut told = Vec::new();
                    if google {
                        // Each by itself: what is not written as one is taken
                        // out of the languages as said by nobody.
                        told.push(if key.paid {
                            t("footage.aiPaid")
                        } else {
                            t("footage.aiFree")
                        });
                    } else if let Some(key) = studio.prefs.opens(key) {
                        told.extend(key.models().into_iter().map(str::to_owned));
                    } else {
                        told.push(t("footage.aiNoModel"));
                    }
                    let refused = concat_host::keys::refused(&key.secret);
                    if concat_host::keys::drained(&key.secret) {
                        told.push(t("footage.aiDrained"));
                    }
                    AiKeyData {
                        id: nth as i32,
                        name: format!("{} {}", who(&key.base), tail(&key.secret)).into(),
                        detail: told.join(" · ").into(),
                        on: !key.off,
                        google,
                        paid: key.paid,
                        refused,
                        can_rise: !std::mem::take(&mut first),
                    }
                })
                .collect();
            slint::ModelRc::new(slint::VecModel::from(rows))
        };
        page.set_ai_own(rows(false));
        page.set_ai_shops(rows(true));
        page.set_ai_count(held.len() as i32);
        let asked = self.keys.asking.first();
        let looks = asked.and_then(|key| Maker::of(key));
        page.set_ai_looks(looks.map_or(-1, |maker| {
            (Maker::ALL.iter())
                .position(|one| *one == maker)
                .map_or(-1, |nth| nth as i32)
        }));
        page.set_ai_question(match (asked, looks) {
            (Some(key), Some(maker)) => tf("footage.aiLooks", &[&tail(key), &maker.name()]).into(),
            (Some(key), None) => tf("footage.aiUnknown", &[&tail(key)]).into(),
            (None, _) => slint::SharedString::default(),
        });
        page.set_ai_waiting(
            (self.keys.waiting.first())
                .map(|key| tf("footage.aiWaits", &[&tail(key)]))
                .unwrap_or_default()
                .into(),
        );
        page.set_ai_address(self.keys.address.as_str().into());
        let sellers = sellers(studio);
        let picked = self.picked_seller(studio).unwrap_or_default();
        let at = sellers.iter().position(|base| *base == picked);
        page.set_ai_seller(at.unwrap_or_default() as i32);
        let names: Vec<slint::SharedString> = sellers.iter().map(|base| who(base).into()).collect();
        page.set_ai_sellers(slint::ModelRc::new(slint::VecModel::from(names)));
        page.set_ai_seller_is_shop(is_shop(&picked));
        page.set_ai_seller_base(picked.as_str().into());
        let seller = studio.prefs.seller(&picked).cloned().unwrap_or_default();
        page.set_ai_models(seller.models.as_str().into());
        page.set_ai_hard(seller.hard.as_str().into());
        page.set_keys_order(i32::from(studio.prefs.gemini_order.min(2)));
        page.set_keys_off(!held.is_empty() && held.iter().all(|key| key.off));
        // Only Google's own watch a video: a shop is shown small pictures of it.
        let on = || held.iter().filter(|key| !key.off);
        page.set_none_watches(on().next().is_some() && !on().any(|key| key.base.is_empty()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_goes_up_among_its_own() {
        let key = |secret: &str, base: &str| AiKey {
            secret: secret.into(),
            base: base.into(),
            ..AiKey::default()
        };
        let mut keys = [
            key("a", ""),
            key("s", "https://a.vn/v1"),
            key("o", gemini::OPENAI),
        ];
        let order = |keys: &[AiKey]| {
            keys.iter()
                .map(|key| key.secret.clone())
                .collect::<String>()
        };
        raised(&mut keys, 1);
        assert_eq!(order(&keys), "aso", "the first of the shops stays");
        raised(&mut keys, 2);
        assert_eq!(order(&keys), "osa");
        raised(&mut keys, 9);
        assert_eq!(order(&keys), "osa");
    }

    #[test]
    fn of_a_key_only_the_end_is_shown() {
        assert_eq!(tail("sk-0123456789"), "•••• 6789");
        assert_eq!(who("https://api.a.vn/v1"), "api.a.vn");
        assert_eq!(who(""), "Gemini");
        assert_eq!(who(gemini::CLAUDE), "Claude");
    }
}
