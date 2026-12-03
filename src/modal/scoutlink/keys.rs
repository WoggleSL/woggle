//! Taster: one row per action with its keys as chips. Click a chip and press
//! the combination to use. Every combination is checked against the shared
//! registry in `data::keybinds`, so one key never has two actions.

use std::time::{Duration, Instant};

use data::config::scoutlink::{KEYBOARD_ACTIONS, keybind_label};
use data::keybinds::{self, Owner};
use data::shortcut::KeyBind;
use iced::keyboard;
use iced::widget::{Space, button, column, container, row, text, text_input};
use iced::{Alignment, Length, Subscription};

use super::rows::{Row, Rows, note_chip};
use super::{Action, Settings};
use crate::modal::Message;
use crate::widget::{key_chip, tooltip};
use crate::{Theme, icon, theme};

/// Escape ends a capture, and the same key press also asks the window to
/// close. Close requests this soon after a capture are ignored.
const CAPTURE_GRACE: Duration = Duration::from_millis(400);

/// One action and its keys, as config text (`ctrl+tab, f2`).
#[derive(Debug)]
pub struct KeyRow {
    pub action: &'static str,
    pub value: String,
    /// The value when the window opened.
    pub original: String,
    pub default: String,
}

/// The row waiting for a key press and the modifiers held so far.
#[derive(Debug)]
pub struct Capture {
    row: usize,
    mods: keyboard::Modifiers,
}

/// A captured combination that another owner already uses.
#[derive(Debug)]
pub struct Clash {
    row: usize,
    key_bind: KeyBind,
    owner: Owner,
}

#[derive(Debug, Clone)]
pub enum CaptureEvent {
    Press(KeyBind),
    Mods(keyboard::Modifiers),
}

fn listen(
    event: iced::Event,
    _status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Message> {
    let event = match event {
        iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modifiers,
            ..
        }) => {
            if let keyboard::Key::Named(named) = &key
                && is_modifier_key(*named)
            {
                return None;
            }
            if matches!(key, keyboard::Key::Unidentified) {
                return None;
            }
            CaptureEvent::Press(KeyBind::from((key, modifiers)))
        }
        iced::Event::Keyboard(keyboard::Event::ModifiersChanged(mods)) => {
            CaptureEvent::Mods(mods)
        }
        _ => return None,
    };

    Some(Message::ScoutLink(Action::KeyEvent(event)))
}

fn is_modifier_key(key: keyboard::key::Named) -> bool {
    use keyboard::key::Named;

    matches!(
        key,
        Named::Control
            | Named::Shift
            | Named::Alt
            | Named::AltGraph
            | Named::Super
            | Named::Meta
            | Named::Hyper
            | Named::CapsLock
            | Named::NumLock
            | Named::ScrollLock
            | Named::Fn
            | Named::FnLock
            | Named::Symbol
            | Named::SymbolLock
    )
}

/// `ctrl+shift` for the modifiers held so far.
fn mods_text(mods: keyboard::Modifiers) -> String {
    let mut parts = Vec::new();
    if mods.control() {
        parts.push("ctrl");
    }
    if mods.alt() {
        parts.push("alt");
    }
    if mods.shift() {
        parts.push("shift");
    }
    if mods.logo() {
        parts.push("super");
    }
    parts.join("+")
}

impl Settings {
    /// Key presses are only listened for while a chip waits for a combination.
    pub fn key_subscription(&self) -> Subscription<Message> {
        if self.capture.is_some() {
            iced::event::listen_with(listen)
        } else {
            Subscription::none()
        }
    }

    /// The Escape that ends a capture must not also close the window.
    pub(super) fn ignore_cancel(&self) -> bool {
        self.capture.is_some()
            || self
                .capture_ended
                .is_some_and(|at| at.elapsed() < CAPTURE_GRACE)
    }

    fn end_capture(&mut self) {
        if self.capture.take().is_some() {
            self.capture_ended = Some(Instant::now());
        }
    }

    pub(super) fn start_capture(&mut self, row: usize) {
        self.clash = None;
        self.kb_bad_key = None;
        if self.capture.as_ref().is_some_and(|c| c.row == row) {
            self.end_capture();
        } else if row < self.keybinds.len() {
            self.capture = Some(Capture {
                row,
                mods: keyboard::Modifiers::default(),
            });
        }
    }

    pub(super) fn key_event(&mut self, event: CaptureEvent) {
        let Some(capture) = &mut self.capture else {
            return;
        };
        let row = capture.row;

        let key_bind = match event {
            CaptureEvent::Mods(mods) => {
                capture.mods = mods;
                return;
            }
            CaptureEvent::Press(key_bind) => key_bind,
        };

        let plain = |name: &str| keybinds::config_string(&key_bind) == name;
        if plain("esc") {
            self.end_capture();
            return;
        }
        if plain("backspace") || plain("delete") {
            self.end_capture();
            self.set_value(row, String::new());
            return;
        }

        // Only combinations the config file can hold: written out and read
        // back they must be the same.
        let text = keybinds::config_string(&key_bind);
        if keybinds::parse_list(&text) != [key_bind.clone()] {
            self.kb_bad_key = Some(row);
            return;
        }

        self.end_capture();
        let registry = self.registry();
        let own = keybinds::owner_for_action(self.keybinds[row].action);
        match keybinds::owner_of(&registry, &key_bind, own.as_ref()) {
            Some(owner) => {
                self.clash = Some(Clash {
                    row,
                    key_bind,
                    owner,
                });
            }
            None => self.set_value(row, text),
        }
    }

    fn set_value(&mut self, row: usize, value: String) {
        if let Some(key) = self.keybinds.get_mut(row) {
            key.value = value;
        }
        self.clash = None;
        self.kb_bad_key = None;
    }

    pub(super) fn unbind_key(&mut self, row: usize) {
        self.end_capture();
        self.set_value(row, String::new());
    }

    pub(super) fn reset_key(&mut self, row: usize) {
        self.end_capture();
        let default = self
            .keybinds
            .get(row)
            .map_or_default(|key| key.default.clone());
        self.set_value(row, default);
    }

    /// First click arms the button, the second resets every key.
    pub(super) fn reset_all_keys(&mut self) {
        if !self.kb_reset_armed {
            self.kb_reset_armed = true;
            return;
        }
        self.kb_reset_armed = false;
        self.end_capture();
        self.clash = None;
        self.kb_bad_key = None;
        for key in &mut self.keybinds {
            key.value.clone_from(&key.default);
        }
    }

    /// Move `key_bind` to `row` and take it away from whoever had it.
    pub(super) fn swap_key(&mut self, row: usize, key_bind: &KeyBind) {
        let registry = self.registry();
        let own = self
            .keybinds
            .get(row)
            .and_then(|key| keybinds::owner_for_action(key.action));

        let others: Vec<Owner> = registry
            .iter()
            .filter(|(bind, owner)| {
                bind == key_bind && Some(owner) != own.as_ref()
            })
            .map(|(_, owner)| owner.clone())
            .collect();

        for owner in others {
            let Some(action) = keybinds::action_of(&owner) else {
                continue;
            };
            if let Some(other) =
                self.keybinds.iter_mut().find(|key| key.action == action)
            {
                other.value = keybinds::parse_list(&other.value)
                    .iter()
                    .filter(|bind| *bind != key_bind)
                    .map(keybinds::config_string)
                    .collect::<Vec<_>>()
                    .join(", ");
            }
        }

        if let Some(key) = self.keybinds.get_mut(row)
            && !keybinds::parse_list(&key.value).contains(key_bind)
        {
            // A captured key replaces the old ones.
            key.value = keybinds::config_string(key_bind);
        }
        self.clash = None;
    }

    /// Everything bound now, ready to be checked for duplicates. Custom
    /// text hotkeys join it with `keybinds::with_hotkeys`.
    fn registry(&self) -> Vec<(KeyBind, Owner)> {
        keybinds::with_hotkeys(
            keybinds::bindings_from_rows(
                self.keybinds
                    .iter()
                    .map(|key| (key.action, key.value.as_str())),
            ),
            std::iter::empty::<(KeyBind, String)>(),
        )
    }

    /// A combination is used twice, or a capture waits for an answer.
    /// Saving is off until it is sorted out.
    pub(super) fn key_conflict(&self) -> bool {
        self.clash.is_some()
            || !keybinds::conflicts(&self.registry()).is_empty()
    }

    /// `(action, text for config.toml)` of every edited row. A row back at
    /// its default drops its line, an empty one writes `none`.
    pub(super) fn changed_keybinds(&self) -> Vec<(String, String)> {
        self.keybinds
            .iter()
            .filter(|key| key.value != key.original)
            .map(|key| {
                let value = if key.value == key.default {
                    String::new()
                } else if key.value.is_empty() {
                    "none".to_string()
                } else {
                    key.value.clone()
                };
                (key.action.to_string(), value)
            })
            .collect()
    }

    /// "Brukes allerede av «Neste buffer» (Taster)".
    fn used_by(&self, owner: &Owner) -> String {
        let used = self.t("kb_used_by");
        match owner {
            Owner::Hotkey(label) => format!(
                "{used} {} «{label}» ({})",
                self.t("kb_hotkey_word"),
                self.t("kb_where_hotkeys"),
            ),
            builtin => {
                let label =
                    keybinds::action_of(builtin).map_or_default(|action| {
                        keybind_label(&self.draft.language, &action)
                    });
                format!("{used} «{label}» ({})", self.t("kb_where_keys"))
            }
        }
    }

    pub(super) fn keyboard_rows<'a>(
        &'a self,
        theme: &'a Theme,
    ) -> Vec<Row<'a>> {
        let msg = Message::ScoutLink;
        let small = theme::TEXT_SIZE - 1.0;
        let mut rows = Rows::new(theme);

        let reset_all = button(text(if self.kb_reset_armed {
            self.t("kb_reset_all_sure")
        } else {
            self.t("kb_reset_all")
        }))
        .padding([5, 14])
        .style(move |theme, status| {
            if self.kb_reset_armed {
                theme::button::action_danger(theme, status)
            } else {
                theme::button::secondary(theme, status, false)
            }
        })
        .on_press(msg(Action::ResetAllKeys));

        rows.add(
            &[self.t("keyboard_help"), self.t("kb_search")],
            column![
                row![
                    icon::search().width(13).height(13),
                    text_input(self.t("kb_search"), &self.kb_search)
                        .on_input(move |v| msg(Action::KbSearch(v)))
                        .padding(6),
                    reset_all,
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                row![
                    text(self.t("keyboard_help"))
                        .size(small)
                        .style(theme::text::secondary),
                    key_chip::key_chips("esc", theme),
                    text(self.t("kb_help_cancel"))
                        .size(small)
                        .style(theme::text::secondary),
                    key_chip::key_chips("backspace", theme),
                    text(self.t("kb_help_clear"))
                        .size(small)
                        .style(theme::text::secondary),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .wrap(),
            ]
            .spacing(8),
        );

        let registry = self.registry();
        let duplicates = keybinds::conflicts(&registry);
        let needle = self.kb_search.trim().to_lowercase();
        let mut shown_group = "";
        let mut any = false;

        for (i, key) in self.keybinds.iter().enumerate() {
            let label_text = keybind_label(&self.draft.language, key.action);
            if !needle.is_empty()
                && !label_text.to_lowercase().contains(&needle)
                && !key.value.to_lowercase().contains(&needle)
            {
                continue;
            }
            any = true;
            let group = KEYBOARD_ACTIONS[i].0;
            if shown_group != group {
                shown_group = group;
                let heading = format!("kb_{group}");
                rows.heading(self.t(&heading));
            }

            let capturing = self.capture.as_ref().filter(|c| c.row == i);
            let changed = key.value != key.default;

            let chip: crate::widget::Element<'a, Message> =
                if let Some(c) = capturing {
                    let held = mods_text(c.mods);
                    let prompt: crate::widget::Element<'a, Message> =
                        if held.is_empty() {
                            text(self.t("kb_capture_prompt")).size(small).into()
                        } else {
                            row![
                                key_chip::key_chips(&held, theme),
                                text("+ ...").size(small),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center)
                            .into()
                        };
                    row![
                        prompt,
                        Space::new().width(Length::Fill),
                        text(self.t("kb_capture_cancel"))
                            .size(small)
                            .style(theme::text::secondary),
                    ]
                    .align_y(Alignment::Center)
                    .into()
                } else if key.value.is_empty() {
                    text(self.t("kb_unset"))
                        .size(small)
                        .style(theme::text::secondary)
                        .into()
                } else {
                    row(keybinds::split_list(&key.value)
                        .into_iter()
                        .map(|binding| key_chip::key_chips(&binding, theme)))
                    .spacing(12)
                    .align_y(Alignment::Center)
                    .into()
                };

            let capture_button = button(chip)
                .padding([4, 8])
                .width(Length::Fill)
                .style(move |theme, status| {
                    theme::button::secondary(theme, status, capturing.is_some())
                })
                .on_press(msg(Action::KeyCapture(i)));

            let unbind: crate::widget::Element<'a, Message> =
                if key.value.is_empty() {
                    Space::new().width(30).into()
                } else {
                    tooltip(
                        button(icon::cross().width(10).height(10))
                            .padding([6, 10])
                            .style(|theme, status| {
                                theme::button::secondary(theme, status, false)
                            })
                            .on_press(msg(Action::UnbindKey(i))),
                        Some(self.t("kb_unbind_tip")),
                        tooltip::Position::Left,
                        theme,
                    )
                };

            let reset: crate::widget::Element<'a, Message> = if changed {
                let tip = if key.default.is_empty() {
                    self.t("kb_reset_tip").to_string()
                } else {
                    format!("{} ({})", self.t("kb_reset_tip"), key.default)
                };
                tooltip(
                    button(icon::undo())
                        .padding([4, 8])
                        .style(|theme, status| {
                            theme::button::secondary(theme, status, false)
                        })
                        .on_press(msg(Action::ResetKeybind(i))),
                    Some(tip),
                    tooltip::Position::Left,
                    theme,
                )
            } else {
                Space::new().width(30).into()
            };

            let mut label = row![text(label_text).size(small)]
                .spacing(6)
                .align_y(Alignment::Center);
            if changed {
                label = label.push(note_chip(self.t("kb_changed"), theme));
            }

            let mut item = column![
                row![
                    container(label).width(Length::FillPortion(5)),
                    container(capture_button).width(Length::FillPortion(6)),
                    unbind,
                    reset,
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(4);

            if let Some(clash) = self.clash.as_ref().filter(|c| c.row == i) {
                item = item.push(
                    row![
                        icon::warning()
                            .width(13)
                            .height(13)
                            .style(theme::text::error),
                        key_chip::key_bind_chips(&clash.key_bind, theme),
                        text(self.used_by(&clash.owner))
                            .size(small)
                            .style(theme::text::error),
                        button(text(self.t("kb_swap")).size(small))
                            .padding([3, 12])
                            .style(theme::button::action_primary)
                            .on_press(msg(Action::KeySwap(
                                i,
                                clash.key_bind.clone()
                            ))),
                        button(text(self.t("cancel")).size(small))
                            .padding([3, 12])
                            .style(theme::button::action_secondary)
                            .on_press(msg(Action::KeyKeep)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .wrap(),
                );
            }

            // Duplicates that were already in config.toml.
            let own = keybinds::owner_for_action(key.action);
            for duplicate in &duplicates {
                let Some(own) = own.as_ref() else { continue };
                if !duplicate.owners.contains(own) {
                    continue;
                }
                for other in duplicate.owners.iter().filter(|o| *o != own) {
                    item = item.push(
                        row![
                            icon::warning()
                                .width(13)
                                .height(13)
                                .style(theme::text::error),
                            key_chip::key_bind_chips(&duplicate.keybind, theme),
                            text(self.used_by(other))
                                .size(small)
                                .style(theme::text::error),
                            button(text(self.t("kb_swap")).size(small))
                                .padding([3, 12])
                                .style(theme::button::action_primary)
                                .on_press(msg(Action::KeySwap(
                                    i,
                                    duplicate.keybind.clone()
                                ))),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center)
                        .wrap(),
                    );
                }
            }

            if self.kb_bad_key == Some(i) {
                item = item.push(
                    row![
                        icon::warning()
                            .width(13)
                            .height(13)
                            .style(theme::text::error),
                        text(self.t("kb_bad_key"))
                            .size(small)
                            .style(theme::text::error),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                );
            }

            let bare = keybinds::parse_list(&key.value)
                .iter()
                .any(keybinds::is_bare_character);
            if bare {
                item = item.push(
                    row![
                        icon::warning()
                            .width(13)
                            .height(13)
                            .style(theme::text::warning),
                        text(self.t("kb_bare_warn"))
                            .size(small)
                            .style(theme::text::warning),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                );
            }

            rows.add(&[label_text, key.value.as_str()], item);
        }

        if !any {
            rows.add(
                &[],
                text(self.t("search_none")).style(theme::text::secondary),
            );
        }

        rows.into_vec()
    }
}
