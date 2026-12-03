//! Flagging: what Woggle watches for. The word lists stay editable here.

use data::config::scoutlink::LANGUAGES;
use iced::widget::{button, column, row, text, text_input};
use iced::{Alignment, Length};

use super::rows::{
    Row, Rows, action_button, check_chip, hint, label, list_row, remove_button,
};
use super::{Action, Settings, Toggle};
use crate::modal::Message;
use crate::widget::Element;
use crate::widget::segmented::segmented;
use crate::{Theme, icon, theme};

fn upper(code: &str) -> &'static str {
    match code {
        "no" => "NO",
        "da" => "DA",
        "sv" => "SV",
        _ => "EN",
    }
}

impl Settings {
    pub(super) fn flags_rows<'a>(&'a self, theme: &'a Theme) -> Vec<Row<'a>> {
        let msg = Message::ScoutLink;
        let small = theme::TEXT_SIZE - 1.0;
        let mut rows = Rows::new(theme);

        rows.add(
            &[
                self.t("flags_enabled"),
                self.t("flags_hint"),
                self.t("flags_what"),
            ],
            column![
                self.toggle(
                    theme,
                    self.t("flags_enabled"),
                    Some(self.t("flags_what")),
                    self.draft.flags.enabled,
                    Toggle::FlagsEnabled,
                    true,
                ),
                hint(self.t("flags_hint"), theme),
            ]
            .spacing(4),
        );

        rows.heading(self.t("flags_languages"));
        let mut langs = row![].spacing(6);
        for (code, name) in LANGUAGES {
            langs = langs.push(check_chip(
                (*name).to_string(),
                self.draft.flags.languages.iter().any(|c| c == code),
                Action::FlagLanguage((*code).to_string()),
            ));
        }
        rows.add(
            &[self.t("flags_languages"), self.t("flags_lang_hint")],
            column![
                langs.wrap().vertical_spacing(6),
                hint(self.t("flags_lang_hint"), theme),
            ]
            .spacing(6),
        );

        rows.heading(self.t("flags_channels"));
        let mut chan_rows = column![].spacing(4);
        for (channel, allowed) in &self.draft.flags.channels {
            let mut r = row![text(channel.clone()).size(small).width(110)]
                .spacing(6)
                .align_y(Alignment::Center);
            for (code, _) in LANGUAGES {
                r = r.push(check_chip(
                    code.to_uppercase(),
                    allowed.iter().any(|a| a == code),
                    Action::FlagChanLang(channel.clone(), (*code).to_string()),
                ));
            }
            r = r.push(remove_button(Action::FlagChanRemove(channel.clone())));
            chan_rows = chan_rows.push(r);
        }
        let chan_add = row![
            text_input("#norge", &self.flag_chan_new)
                .on_input(move |v| msg(Action::FlagChanNew(v)))
                .on_submit(msg(Action::FlagChanAdd))
                .padding(5)
                .width(Length::Fill),
            action_button(self.t("flags_add"), Some(Action::FlagChanAdd)),
        ]
        .spacing(6);
        rows.add(
            &[self.t("flags_channels")],
            column![chan_rows, chan_add].spacing(6),
        );

        rows.heading(self.t("flags_behaviour"));
        let mut behaviours = row![].spacing(6);
        for name in data::behaviour::CATEGORIES {
            behaviours = behaviours.push(check_chip(
                self.draft.flag_label(name).to_string(),
                self.draft.flags.behaviour.iter().any(|c| c == name),
                Action::FlagBehaviour((*name).to_string()),
            ));
        }
        rows.add(
            &[self.t("flags_behaviour")],
            behaviours.wrap().vertical_spacing(6),
        );

        rows.heading(self.t("flags_categories"));
        rows.add(
            &[
                self.t("flags_categories"),
                self.t("flags_add"),
                self.t("flags_reset"),
            ],
            self.flag_list_editor(theme),
        );

        rows.into_vec()
    }

    fn flag_list_editor<'a>(
        &'a self,
        theme: &'a Theme,
    ) -> Element<'a, Message> {
        let msg = Message::ScoutLink;
        let small = theme::TEXT_SIZE - 1.0;

        let mut cats = row![].spacing(6);
        for (i, cat) in data::flags::CATEGORIES.iter().enumerate() {
            cats = cats.push(check_chip(
                self.draft.flag_label(cat).to_string(),
                self.flag_category == i,
                Action::FlagCategory(i),
            ));
        }
        let list_langs = segmented(
            LANGUAGES
                .iter()
                .map(|(code, _)| {
                    (
                        upper(code),
                        self.flag_language == *code,
                        msg(Action::FlagListLanguage((*code).to_string())),
                    )
                })
                .collect(),
            theme,
        );

        let cat = data::flags::CATEGORIES[self.flag_category];
        let local =
            data::flags::has_local(&self.flag_dir(), cat, &self.flag_language);
        let kind = data::lists::ListKind::Flag {
            category: cat.to_string(),
            language: self.flag_language.clone(),
        };
        let title = self.draft.list_title(&kind);
        let allow_count =
            std::fs::read_to_string(data::flags::allow_path(&self.flag_dir()))
                .map_or(0, |text| data::flags::parse(&text).len());

        let view = button(
            row![
                icon::flag().width(13).height(13),
                text(self.t("fv_open_all")),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding([5, 12])
        .style(|theme, status| theme::button::secondary(theme, status, false))
        .on_press(msg(Action::ViewLists));

        column![
            row![
                text(self.t("fv_intro"))
                    .size(small)
                    .style(theme::text::secondary)
            ]
            .width(Length::Fill),
            view,
            cats.wrap().vertical_spacing(6),
            row![
                label(self.t("flags_list_for"), theme),
                list_langs,
                hint(
                    if local {
                        self.t("flags_local")
                    } else {
                        self.t("flags_builtin")
                    },
                    theme
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            list_row(title, self.flag_list.len(), kind, self, theme),
            list_row(
                self.t("list_allow"),
                allow_count,
                data::lists::ListKind::Allow,
                self,
                theme,
            ),
        ]
        .spacing(8)
        .into()
    }
}
