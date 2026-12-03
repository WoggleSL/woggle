//! Taster: the current keyboard list. A capture based editor replaces it
//! later; the content stays as it was.

use data::config::scoutlink::{self, KEYBOARD_ACTIONS, keybind_label};
use iced::widget::{button, column, row, text, text_input};
use iced::{Alignment, Length};

use super::rows::{Row, Rows, hint};
use super::{Action, Settings};
use crate::modal::Message;
use crate::widget::tooltip;
use crate::{Theme, icon, theme};

impl Settings {
    pub(super) fn keyboard_rows<'a>(&'a self, theme: &'a Theme) -> Vec<Row<'a>> {
        let msg = Message::ScoutLink;
        let small = theme::TEXT_SIZE - 1.0;
        let mut rows = Rows::new(theme);

        rows.add(
            &[self.t("keyboard_help"), self.t("kb_search")],
            column![
                hint(self.t("keyboard_help"), theme),
                text_input(self.t("kb_search"), &self.kb_search)
                    .on_input(move |v| msg(Action::KbSearch(v)))
                    .padding(6),
            ]
            .spacing(6),
        );

        let needle = self.kb_search.trim().to_lowercase();
        let mut shown_group = "";
        for (i, (action, value, original)) in self.keybinds.iter().enumerate() {
            let ok = value == original
                || value.trim().is_empty()
                || scoutlink::valid_keybind(value);
            let group = KEYBOARD_ACTIONS[i].0;
            let label_text = keybind_label(&self.draft.language, action);
            if !needle.is_empty()
                && !label_text.to_lowercase().contains(&needle)
                && !value.to_lowercase().contains(&needle)
            {
                continue;
            }
            if shown_group != group {
                shown_group = group;
                let key = format!("kb_{group}");
                rows.heading(self.t(&key));
            }
            rows.add(
                &[label_text, value],
                row![
                    text(label_text)
                        .size(small)
                        .width(Length::FillPortion(5)),
                    text_input("", value)
                        .on_input(move |v| msg(Action::Keybind(i, v)))
                        .padding(5)
                        .style(move |theme, status| {
                            let mut style =
                                theme::text_input::primary(theme, status);
                            if !ok {
                                style.border.color =
                                    theme.styles().text.error.color;
                                style.border.width = 1.0;
                            }
                            style
                        })
                        .width(Length::FillPortion(6)),
                    tooltip(
                        button(icon::undo())
                            .padding([4, 8])
                            .style(|theme, status| {
                                theme::button::secondary(theme, status, false)
                            })
                            .on_press(msg(Action::ResetKeybind(i))),
                        Some(self.t("kb_reset_tip")),
                        tooltip::Position::Left,
                        theme,
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }

        rows.into_vec()
    }
}
