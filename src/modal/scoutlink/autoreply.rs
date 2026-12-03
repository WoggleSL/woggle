//! Autosvar: reply for you when someone writes privately.

use data::lists::ListKind;
use iced::Length;
use iced::widget::{column, container, text};

use super::rows::{Row, Rows, label, list_row};
use super::{Action, COOLDOWN_MAX, Settings, Toggle};
use crate::modal::Message;
use crate::widget::field::{number_field, range_hint};
use crate::{Theme, theme};

impl Settings {
    pub(super) fn autoreply_rows<'a>(
        &'a self,
        theme: &'a Theme,
    ) -> Vec<Row<'a>> {
        let msg = Message::ScoutLink;
        let a = &self.draft.autoreply;
        let mut rows = Rows::new(theme);

        rows.add(
            &[self.t("autoreply_enabled"), self.t("autoreply_hint")],
            self.toggle(
                theme,
                self.t("autoreply_enabled"),
                Some(self.t("autoreply_hint")),
                a.enabled,
                Toggle::AutoReply,
                false,
            ),
        );
        if !a.enabled {
            return rows.into_vec();
        }

        rows.heading(self.t("autoreply_skip"));
        for (title, on, which, default) in [
            (self.t("exempt_ops"), a.exempt_ops, Toggle::ExemptOps, true),
            (
                self.t("exempt_ircops"),
                a.exempt_ircops,
                Toggle::ExemptIrcops,
                true,
            ),
            (
                self.t("exempt_voiced"),
                a.exempt_voiced,
                Toggle::ExemptVoiced,
                false,
            ),
        ] {
            rows.add(
                &[title],
                self.toggle(theme, title, None, on, which, default),
            );
        }
        rows.add(
            &[self.t("exempt"), self.t("list_exempt")],
            list_row(
                self.t("exempt"),
                a.exempt.len(),
                ListKind::AutoReplyExempt,
                self,
                theme,
            ),
        );

        rows.heading(self.t("cooldown_title"));
        let mut cooldown = column![
            label(self.t("cooldown_title"), theme),
            number_field(
                &self.cooldown,
                self.t("unit_seconds"),
                0,
                COOLDOWN_MAX as i64,
                60,
                theme,
                move |v| msg(Action::Cooldown(v)),
                move |n| msg(Action::Cooldown(n.to_string())),
            ),
        ]
        .spacing(6);
        if let Some(bad) = range_hint(
            &self.cooldown,
            0,
            COOLDOWN_MAX as i64,
            self.t("cooldown_range"),
            theme,
        ) {
            cooldown = cooldown.push(bad);
        }
        rows.add(
            &[self.t("cooldown_title"), self.t("unit_seconds")],
            cooldown,
        );

        rows.heading(self.t("lines"));
        rows.add(
            &[self.t("lines"), self.t("list_replies")],
            list_row(
                self.t("lines"),
                a.lines.len(),
                ListKind::AutoReplyLines,
                self,
                theme,
            ),
        );

        let mut preview = column![
            text(self.t("autoreply_preview"))
                .size(theme::TEXT_SIZE - 1.0)
                .style(theme::text::secondary)
        ]
        .spacing(4);
        for line in a.lines.iter().filter(|l| !l.trim().is_empty()) {
            preview = preview.push(text(line.replace("{nick}", "Nora")));
        }
        rows.add(
            &[self.t("autoreply_preview")],
            container(preview)
                .padding(10)
                .width(Length::Fill)
                .style(theme::container::section),
        );

        rows.into_vec()
    }
}
