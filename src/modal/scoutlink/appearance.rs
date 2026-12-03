//! Utseende: language, theme, name colour, font size, time format.

use data::config::scoutlink::LANGUAGES;
use iced::widget::{Space, button, column, row, text, text_input};
use iced::{Alignment, Length};

use super::rows::{Row, Rows, hint, label};
use super::{Action, Settings, Toggle};
use crate::modal::Message;
use crate::widget::Element;
use crate::widget::segmented::segmented;
use crate::{Theme, theme};

impl Settings {
    pub(super) fn appearance_rows<'a>(
        &'a self,
        theme: &'a Theme,
    ) -> Vec<Row<'a>> {
        let msg = Message::ScoutLink;
        let mut rows = Rows::new(theme);

        let language = self.t("language");
        let language_hint = self.t("language_hint");
        rows.add(
            &[language, language_hint],
            column![
                label(language, theme),
                segmented(
                    LANGUAGES
                        .iter()
                        .map(|(code, name)| (
                            *name,
                            self.draft.language == *code,
                            msg(Action::Language((*code).to_string())),
                        ))
                        .collect(),
                    theme,
                ),
                hint(language_hint, theme),
            ]
            .spacing(6),
        );

        rows.heading(self.t("theme_title"));
        rows.add(
            &[
                self.t("theme_title"),
                self.t("theme_hint"),
                self.t("mode_dark"),
                self.t("mode_light"),
                self.t("theme_folder"),
            ],
            self.theme_picker(theme),
        );

        rows.heading(self.t("sec_you"));
        let lang = self.draft.language.as_str();
        let colour = data::woggle_ctcp::tr(lang, "name_colour");
        let colour_hint = data::woggle_ctcp::tr(lang, "name_colour_hint");
        rows.add(
            &[colour, colour_hint],
            column![
                label(colour, theme),
                self.name_colour_picker(),
                hint(colour_hint, theme),
            ]
            .spacing(6),
        );

        let show = data::woggle_ctcp::tr(lang, "show_colours");
        rows.add(
            &[show],
            self.toggle(
                theme,
                show,
                None,
                self.draft.show_woggle_colours,
                Toggle::ShowColours,
                true,
            ),
        );

        rows.add(
            &[self.t("sidebar_sections"), self.t("sidebar_sections_hint")],
            self.toggle(
                theme,
                self.t("sidebar_sections"),
                Some(self.t("sidebar_sections_hint")),
                self.draft.sidebar_sections,
                Toggle::SidebarSections,
                true,
            ),
        );

        rows.heading(self.t("font_size"));
        let size = &self.extra.font_size;
        let size_bad = !size.trim().is_empty()
            && data::config::scoutlink::parse_font_size(size.trim()).is_none();
        let mut font_input = text_input("14", size)
            .on_input(move |v| msg(Action::FontSize(v)))
            .padding(6)
            .width(90);
        if size_bad {
            font_input = font_input.style(|theme, status| {
                let mut style = theme::text_input::primary(theme, status);
                style.border.color = theme.styles().text.error.color;
                style
            });
        }
        let mut font_col = column![
            label(self.t("font_size"), theme),
            row![
                font_input,
                text(self.t("unit_pt")).style(theme::text::secondary),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(6);
        font_col = font_col.push(if size_bad {
            text(self.t("font_size_hint"))
                .size(theme::TEXT_SIZE - 1.0)
                .style(theme::text::error)
                .into()
        } else {
            hint(self.t("font_size_hint"), theme)
        });
        rows.add(&[self.t("font_size"), self.t("unit_pt")], font_col);

        rows.add(
            &[self.t("timestamp_format"), self.t("timestamp_hint")],
            column![
                label(self.t("timestamp_format"), theme),
                text_input("%H:%M", &self.extra.timestamp)
                    .on_input(move |v| msg(Action::Timestamp(v)))
                    .padding(6)
                    .width(180),
                hint(self.t("timestamp_hint"), theme),
            ]
            .spacing(6),
        );

        rows.into_vec()
    }

    fn name_colour_picker<'a>(&'a self) -> Element<'a, Message> {
        let msg = Message::ScoutLink;
        let lang = self.draft.language.as_str();
        let current = data::woggle_ctcp::normalize_hex(&self.draft.name_colour);

        let mut swatches = row![].spacing(4).align_y(Alignment::Center);
        for hex in data::woggle_ctcp::SWATCHES {
            let [r, g, b] =
                data::woggle_ctcp::parse_rgb(hex).unwrap_or_default();
            let selected = current.as_deref() == Some(hex);
            swatches = swatches.push(
                button(Space::new().width(16).height(16))
                    .padding(2)
                    .style(move |_: &Theme, _| button::Style {
                        background: Some(
                            iced::Color::from_rgb8(r, g, b).into(),
                        ),
                        border: iced::Border {
                            color: iced::Color::WHITE,
                            width: if selected { 2.0 } else { 0.0 },
                            radius: 8.0.into(),
                        },
                        ..Default::default()
                    })
                    .on_press(msg(Action::NameColour(hex.to_string()))),
            );
        }
        swatches
            .push(
                text_input("#rrggbb", &self.draft.name_colour)
                    .on_input(move |v| msg(Action::NameColour(v)))
                    .padding(4)
                    .width(90),
            )
            .push(
                button(text(data::woggle_ctcp::tr(lang, "no_colour")))
                    .padding([4, 8])
                    .style(move |theme, status| {
                        theme::button::secondary(
                            theme,
                            status,
                            current.is_none(),
                        )
                    })
                    .on_press(msg(Action::NameColour(String::new()))),
            )
            .width(Length::Shrink)
            .into()
    }
}
