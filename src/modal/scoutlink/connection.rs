//! Tilkobling: nick, channels to join and which servers Woggle applies to.

use data::lists::ListKind;
use iced::Alignment;
use iced::widget::{column, row, text, text_input};

use super::rows::{Row, Rows, hint, label, list_row, note_chip};
use super::{Action, Settings};
use crate::modal::Message;
use crate::{Theme, theme};

impl Settings {
    pub(super) fn connection_rows<'a>(
        &'a self,
        theme: &'a Theme,
    ) -> Vec<Row<'a>> {
        let msg = Message::ScoutLink;
        let mut rows = Rows::new(theme);

        rows.add(
            &[self.t("badge_reconnect"), self.t("conn_hint")],
            row![
                note_chip(self.t("badge_reconnect"), theme),
                hint(self.t("conn_hint"), theme),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        );

        rows.add(
            &[self.t("conn_nick")],
            column![
                text(format!(
                    "{}: {}",
                    self.t("conn_server"),
                    self.extra.server
                ))
                .size(theme::TEXT_SIZE - 1.0)
                .style(theme::text::secondary),
                label(self.t("conn_nick"), theme),
                text_input("", &self.extra.nickname)
                    .on_input(move |v| msg(Action::Nick(v)))
                    .padding(6),
            ]
            .spacing(6),
        );
        rows.add(
            &[self.t("conn_alt_nicks"), self.t("list_altnicks")],
            list_row(
                self.t("list_altnicks"),
                self.extra
                    .alt_nicks
                    .split([',', ' '])
                    .filter(|n| !n.trim().is_empty())
                    .count(),
                ListKind::AltNicks,
                self,
                theme,
            ),
        );
        rows.add(
            &[self.t("conn_channels"), self.t("list_autojoin")],
            list_row(
                self.t("conn_channels"),
                self.extra.channels.len(),
                ListKind::AutoJoin,
                self,
                theme,
            ),
        );

        rows.add(
            &[self.t("servers"), self.t("servers_hint")],
            column![
                label(self.t("servers"), theme),
                text_input("scoutlink", &self.servers)
                    .on_input(move |v| msg(Action::Servers(v)))
                    .padding(6),
                hint(self.t("servers_hint"), theme),
            ]
            .spacing(6),
        );

        rows.into_vec()
    }
}
