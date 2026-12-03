//! The theme picker in Utseende: one preview card per theme.

use data::appearance::theme::Styles;
use iced::widget::{Space, button, column, container, row, text};
use iced::{Alignment, Background, Border, Color, Length};

use super::rows::{hint, label};
use super::{Action, Settings};
use crate::modal::Message;
use crate::widget::segmented::segmented;
use crate::widget::{Element, tooltip};
use crate::{Theme, font, icon, theme};

/// Built-in themes first, in this order, then the user's own.
const FIRST: [&str; 4] =
    ["woggle-night", "scoutlink-dark", "scoutlink-light", "ferra"];

#[derive(Debug, Clone)]
pub struct Card {
    /// What config.toml stores.
    pub key: String,
    pub styles: Styles,
}

pub fn cards(all: &[data::appearance::Theme]) -> Vec<Card> {
    let find = |key: &str| {
        all.iter()
            .find(|t| t.name.eq_ignore_ascii_case(key))
            .map(|t| Card {
                key: key.to_string(),
                styles: t.styles,
            })
    };

    let mut out: Vec<Card> = FIRST.iter().filter_map(|key| find(key)).collect();
    let mut own: Vec<Card> = all
        .iter()
        .filter(|t| !FIRST.iter().any(|f| t.name.eq_ignore_ascii_case(f)))
        .map(|t| Card {
            key: t.name.clone(),
            styles: t.styles,
        })
        .collect();
    own.sort_by_key(|c| c.key.to_lowercase());
    out.extend(own);
    out
}

const CARD_WIDTH: f32 = 150.0;

impl Settings {
    pub(super) fn theme_picker<'a>(
        &'a self,
        theme: &'a Theme,
    ) -> Element<'a, Message> {
        let msg = Message::ScoutLink;
        let dark = self.theme_dark_mode;
        let current = if dark {
            &self.extra.theme_dark
        } else {
            &self.extra.theme_light
        };

        let modes = segmented(
            vec![
                (
                    self.t("mode_dark"),
                    dark,
                    msg(Action::ThemeMode(true)),
                ),
                (
                    self.t("mode_light"),
                    !dark,
                    msg(Action::ThemeMode(false)),
                ),
            ],
            theme,
        );

        let mut grid = row![].spacing(10);
        for card in &self.themes {
            let selected = if current.is_empty() {
                card.key == "ferra"
            } else {
                card.key.eq_ignore_ascii_case(current)
            };
            let pick = if dark {
                Action::ThemeDark(card.key.clone())
            } else {
                Action::ThemeLight(card.key.clone())
            };
            grid = grid.push(self.theme_card(card, selected, pick, theme));
        }

        let folder = row![
            button(
                row![
                    icon::open(),
                    text(self.t("theme_folder")),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([5, 12])
            .style(|theme, status| theme::button::secondary(
                theme, status, false
            ))
            .on_press(msg(Action::OpenThemeFolder)),
            hint(self.t("theme_folder_hint"), theme),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        column![
            label(self.t("theme_title"), theme),
            hint(self.t("theme_hint"), theme),
            modes,
            grid.wrap().vertical_spacing(10),
            folder,
        ]
        .spacing(8)
        .into()
    }

    fn theme_card<'a>(
        &'a self,
        card: &'a Card,
        selected: bool,
        pick: Action,
        theme: &'a Theme,
    ) -> Element<'a, Message> {
        let styles = card.styles;
        let accent = styles.text.warning.color.unwrap_or(styles.text.primary.color);
        let swatch = |color: Color, w: f32| -> Element<'a, Message> {
            container(Space::new().width(w).height(5))
                .style(move |_: &Theme| container::Style {
                    background: Some(Background::Color(color)),
                    border: Border {
                        radius: 3.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .into()
        };
        let line = |nick: Color, w: f32| -> Element<'a, Message> {
            row![
                swatch(styles.buffer.timestamp.color, 12.0),
                swatch(nick, 18.0),
                swatch(styles.text.primary.color, w),
            ]
            .spacing(4)
            .align_y(Alignment::Center)
            .into()
        };

        let buffer = container(
            column![
                line(styles.buffer.nickname.color, 46.0),
                line(accent, 30.0),
                line(styles.buffer.nickname.color, 56.0),
            ]
            .spacing(5),
        )
        .padding(7)
        .width(Length::Fill)
        .style(move |_: &Theme| container::Style {
            background: Some(Background::Color(styles.buffer.background)),
            border: Border {
                radius: 4.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });

        let preview = container(
            row![
                container(Space::new().width(10).height(Length::Fill)).style(
                    move |_: &Theme| container::Style {
                        background: Some(Background::Color(
                            styles.buffer.background_title_bar,
                        )),
                        border: Border {
                            radius: 3.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                ),
                buffer,
            ]
            .spacing(4)
            .height(Length::Fixed(58.0)),
        )
        .padding(5)
        .width(Length::Fill)
        .style(move |_: &Theme| container::Style {
            background: Some(Background::Color(styles.general.background)),
            border: Border {
                radius: 6.0.into(),
                width: 1.0,
                color: styles.general.border,
            },
            ..Default::default()
        });

        let mut name = row![
            text(card.key.clone())
                .size(theme::TEXT_SIZE - 1.0)
                .font_maybe(theme::font_style::primary(theme).map(font::get))
        ]
        .spacing(5)
        .align_y(Alignment::Center);
        if selected {
            name = name.push(
                icon::check()
                    .width(10)
                    .height(10)
                    .style(theme::text::success),
            );
        }

        let body = column![preview, name].spacing(5);
        let accent_now = theme::button::accent(theme);

        let card_button = button(body)
            .padding(6)
            .width(CARD_WIDTH)
            .style(move |theme, status| {
                let mut style = theme::button::secondary(theme, status, false);
                style.border.radius = 8.0.into();
                style.border.width = if selected { 2.0 } else { 1.0 };
                style.border.color = if selected {
                    accent_now
                } else {
                    theme.styles().general.border
                };
                style
            })
            .on_press(Message::ScoutLink(pick));

        tooltip(
            card_button,
            Some(if selected {
                self.t("theme_in_use")
            } else {
                card.key.as_str()
            }),
            tooltip::Position::Bottom,
            theme,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_cards_come_first_in_the_agreed_order() {
        let all = data::appearance::theme::built_in();
        let keys: Vec<_> =
            cards(&all).into_iter().map(|c| c.key).collect();
        assert_eq!(
            keys,
            ["woggle-night", "scoutlink-dark", "scoutlink-light", "ferra"]
        );
    }

    #[test]
    fn own_themes_follow_sorted() {
        let mut all = data::appearance::theme::built_in();
        for name in ["zebra", "apple"] {
            all.push(data::appearance::Theme::new(
                name.to_string(),
                Styles::default(),
            ));
        }
        let keys: Vec<_> = cards(&all)
            .into_iter()
            .skip(4)
            .map(|c| c.key)
            .collect();
        assert_eq!(keys, ["apple", "zebra"]);
    }
}
