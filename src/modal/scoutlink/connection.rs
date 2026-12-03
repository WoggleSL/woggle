//! Tilkobling: nick, channels to join and which servers Woggle applies to.

use iced::widget::{column, row, text, text_input};
use iced::{Alignment, Length};

use super::rows::{
    Row, Rows, action_button, hint, label, note_chip, remove_button,
};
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
            &[self.t("conn_alt_nicks")],
            column![
                label(self.t("conn_alt_nicks"), theme),
                text_input("", &self.extra.alt_nicks)
                    .on_input(move |v| msg(Action::AltNicks(v)))
                    .padding(6),
            ]
            .spacing(6),
        );

        let mut channels =
            column![label(self.t("conn_channels"), theme)].spacing(6);
        for (i, name) in self.extra.channels.iter().enumerate() {
            channels = channels.push(
                row![
                    text(name.clone()).width(Length::Fill),
                    remove_button(Action::RemoveChannel(i)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
        }
        channels = channels.push(
            row![
                text_input("#scandinavia", &self.new_channel)
                    .on_input(move |v| msg(Action::NewChannel(v)))
                    .on_submit(msg(Action::AddChannel))
                    .padding(6)
                    .width(Length::Fill),
                action_button(
                    self.t("conn_add_channel"),
                    Some(Action::AddChannel)
                ),
            ]
            .spacing(6),
        );
        rows.add(
            &[self.t("conn_channels"), self.t("conn_add_channel")],
            channels,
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
