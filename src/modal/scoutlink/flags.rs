//! Flagging: what Woggle watches for. The word lists stay editable here.

use data::config::scoutlink::LANGUAGES;
use iced::widget::{
    button, column, container, row, scrollable, text, text_input,
};
use iced::{Alignment, Length};

use super::rows::{
    Row, Rows, action_button, check_chip, hint, label, remove_button,
};
use super::{Action, Settings, Toggle};
use crate::modal::Message;
use crate::widget::Element;
use crate::widget::segmented::segmented;
use crate::{Theme, theme};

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
            data::flags::has_local(&self.flag_dir(), cat, &self.flag_language)
                || self.flag_edits.contains_key(&(
                    self.flag_category,
                    self.flag_language.clone(),
                ));
        let default_severity = data::flags::category_severity(cat);

        let mut entries = column![].spacing(4);
        for (i, item) in self.flag_list.iter().enumerate() {
            let effective = if item.severity == 0 {
                default_severity
            } else {
                item.severity
            };
            entries = entries.push(
                row![
                    text_input("", &item.word)
                        .on_input(move |v| msg(Action::FlagEntry(i, v)))
                        .padding(4)
                        .width(Length::FillPortion(3)),
                    text_input("EN", &item.meaning)
                        .on_input(move |v| msg(Action::FlagMeaning(i, v)))
                        .padding(4)
                        .width(Length::FillPortion(4)),
                    row((1..=3u8).map(|n| {
                        let (r, g, b) = data::flags::severity_rgb(n);
                        let color = iced::Color::from_rgb8(r, g, b);
                        let selected = effective == n;
                        button(text(n.to_string()).size(small))
                            .padding([3, 7])
                            .style(move |theme, status| {
                                if selected {
                                    theme::button::tinted_selected(
                                        theme, status, color,
                                    )
                                } else {
                                    theme::button::tinted(theme, status, color)
                                }
                            })
                            .on_press(msg(Action::FlagSeverity(i, n)))
                            .into()
                    }))
                    .spacing(2),
                    remove_button(Action::FlagRemove(i)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
        }

        let count =
            format!("{} {}", self.flag_list.len(), self.t("flags_words"));

        column![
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
                text(count).size(small).style(theme::text::secondary),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            row![
                text_input("", &self.flag_new)
                    .on_input(move |v| msg(Action::FlagNew(v)))
                    .on_submit(msg(Action::FlagAdd))
                    .padding(5)
                    .width(Length::Fill),
                action_button(self.t("flags_add"), Some(Action::FlagAdd)),
                action_button(
                    self.t("flags_reset"),
                    local.then_some(Action::FlagReset)
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            scrollable(container(entries).padding([0, 8]))
                .height(Length::Fixed(190.0)),
        ]
        .spacing(8)
        .into()
    }
}
