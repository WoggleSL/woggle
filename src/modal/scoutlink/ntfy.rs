//! Varsler: push alerts to the phone through ntfy, as four steps.

use data::config::scoutlink::FilterMode;
use iced::widget::{Space, button, column, container, row, text, text_input};
use iced::{Alignment, Length};

use super::rows::{
    Row, Rows, action_button, check_chip, hint, label, remove_button,
};
use super::{Action, Settings, Toggle};
use crate::modal::Message;
use crate::widget::Element;
use crate::widget::segmented::segmented;
use crate::{Theme, font, icon, theme};

impl Settings {
    pub(super) fn ntfy_rows<'a>(&'a self, theme: &'a Theme) -> Vec<Row<'a>> {
        let msg = Message::ScoutLink;
        let n = &self.draft.ntfy;
        let mut rows = Rows::new(theme);

        rows.add(
            &[self.t("ntfy_enabled"), self.t("ntfy_hint")],
            self.toggle(
                theme,
                self.t("ntfy_enabled"),
                Some(self.t("ntfy_hint")),
                n.enabled,
                Toggle::NtfyEnabled,
                false,
            ),
        );
        if !n.enabled {
            return rows.into_vec();
        }

        // 1: the app
        rows.add(
            &[self.t("ntfy_step1"), self.t("ntfy_step1_hint")],
            step(
                1,
                false,
                self.t("ntfy_step1"),
                Some(self.t("ntfy_step1_hint")),
                None,
                theme,
            ),
        );

        // 2: the secret channel name
        let topic_done = !n.topic.trim().is_empty();
        rows.add(
            &[
                self.t("ntfy_step2"),
                self.t("ntfy_step2_hint"),
                self.t("ntfy_random"),
                self.t("ntfy_channel_name"),
            ],
            step(
                2,
                topic_done,
                self.t("ntfy_step2"),
                Some(self.t("ntfy_step2_hint")),
                Some(
                    row![
                        text_input(self.t("ntfy_channel_name"), &n.topic)
                            .on_input(move |v| msg(Action::NtfyTopic(v)))
                            .padding(6)
                            .width(Length::Fill),
                        action_button(
                            self.t("ntfy_random"),
                            Some(Action::NtfyRandomTopic)
                        ),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .into(),
                ),
                theme,
            ),
        );

        // 3: a test
        let result: Option<Element<'a, Message>> = match &self.ntfy_test {
            Some(Ok(())) => Some(
                row![
                    icon::check()
                        .width(11)
                        .height(11)
                        .style(theme::text::success),
                    text(self.t("ntfy_test_ok"))
                        .size(theme::TEXT_SIZE - 1.0)
                        .style(theme::text::success),
                ]
                .spacing(5)
                .align_y(Alignment::Center)
                .into(),
            ),
            Some(Err(e)) => Some(
                text(format!("{}: {e}", self.t("ntfy_error")))
                    .size(theme::TEXT_SIZE - 1.0)
                    .style(theme::text::error)
                    .into(),
            ),
            None => data::ntfy::last_error().map(|e| {
                text(format!("{}: {e}", self.t("ntfy_error")))
                    .size(theme::TEXT_SIZE - 1.0)
                    .style(theme::text::error)
                    .into()
            }),
        };
        let mut test = row![action_button(
            self.t("ntfy_test"),
            topic_done.then_some(Action::NtfyTest)
        )]
        .spacing(10)
        .align_y(Alignment::Center);
        if let Some(result) = result {
            test = test.push(result);
        } else {
            test = test.push(hint(self.t("ntfy_step3_hint"), theme));
        }
        rows.add(
            &[self.t("ntfy_step3"), self.t("ntfy_test")],
            step(
                3,
                matches!(self.ntfy_test, Some(Ok(()))),
                self.t("ntfy_step3"),
                None,
                Some(test.into()),
                theme,
            ),
        );

        // 4: what to be told about
        let mut cats = row![].spacing(6);
        for cat in data::flags::CATEGORIES
            .iter()
            .chain(std::iter::once(&data::flags::LANGUAGE))
            .chain(data::behaviour::CATEGORIES.iter())
        {
            let on = n.categories.iter().any(|c| c == cat);
            cats = cats.push(check_chip(
                self.draft.flag_label(cat).to_string(),
                on,
                Action::NtfyCategory((*cat).to_string(), !on),
            ));
        }
        let all_none = row![
            action_button(
                self.t("select_all"),
                Some(Action::NtfySelectCategories(true))
            ),
            action_button(
                self.t("select_none"),
                Some(Action::NtfySelectCategories(false))
            ),
        ]
        .spacing(6);

        let mut keywords = column![].spacing(4);
        for (i, k) in n.keywords.iter().enumerate() {
            keywords = keywords.push(
                row![
                    text(k.clone()).width(Length::Fill),
                    remove_button(Action::NtfyKeywordRemove(i)),
                ]
                .align_y(Alignment::Center),
            );
        }

        let body4 = column![
            row![
                container(cats.wrap().vertical_spacing(6)).width(Length::Fill),
                all_none
            ]
            .spacing(10),
            self.toggle(
                theme,
                self.t("ntfy_mentions"),
                None,
                n.mentions,
                Toggle::NtfyMentions,
                false,
            ),
            label(self.t("ntfy_keywords"), theme),
            keywords,
            row![
                text_input("", &self.ntfy_keyword_new)
                    .on_input(move |v| msg(Action::NtfyKeywordNew(v)))
                    .on_submit(msg(Action::NtfyKeywordAdd))
                    .padding(5)
                    .width(Length::Fill),
                action_button(
                    self.t("flags_add"),
                    Some(Action::NtfyKeywordAdd)
                ),
            ]
            .spacing(6),
            self.ntfy_filter(false, self.t("ntfy_flag_filter"), theme),
            self.ntfy_filter(true, self.t("ntfy_mention_filter"), theme),
        ]
        .spacing(10);
        rows.add(
            &[
                self.t("ntfy_step4"),
                self.t("ntfy_categories"),
                self.t("ntfy_mentions"),
                self.t("ntfy_keywords"),
                self.t("ntfy_flag_filter"),
                self.t("ntfy_mention_filter"),
                self.t("ntfy_where"),
            ],
            step(
                4,
                false,
                self.t("ntfy_step4"),
                None,
                Some(body4.into()),
                theme,
            ),
        );

        // Advanced: own server and token, hidden until asked for
        let chevron = if self.ntfy_advanced {
            icon::chevron_down()
        } else {
            icon::chevron_right()
        };
        let mut advanced = column![
            button(
                row![chevron, text(self.t("ntfy_advanced"))]
                    .spacing(8)
                    .align_y(Alignment::Center)
            )
            .padding([4, 0])
            .style(theme::button::bare)
            .on_press(msg(Action::NtfyAdvanced)),
        ]
        .spacing(8);
        if self.ntfy_advanced {
            advanced = advanced
                .push(label(self.t("ntfy_url"), theme))
                .push(
                    text_input("https://ntfy.sh", &n.url)
                        .on_input(move |v| msg(Action::NtfyUrl(v)))
                        .padding(6),
                )
                .push(label(self.t("ntfy_token"), theme))
                .push(
                    text_input("", &n.token)
                        .secure(true)
                        .on_input(move |v| msg(Action::NtfyToken(v)))
                        .padding(6),
                );
        }
        rows.add(
            &[
                self.t("ntfy_advanced"),
                self.t("ntfy_url"),
                self.t("ntfy_token"),
            ],
            advanced,
        );

        rows.into_vec()
    }

    fn ntfy_filter<'a>(
        &'a self,
        mention: bool,
        title: &'a str,
        theme: &'a Theme,
    ) -> Element<'a, Message> {
        let msg = Message::ScoutLink;
        let n = &self.draft.ntfy;
        let f = if mention {
            &n.mention_filter
        } else {
            &n.flag_filter
        };
        let mut list = column![].spacing(4);
        for (i, c) in f.channels.iter().enumerate() {
            list = list.push(
                row![
                    text(c.clone()).width(Length::Fill),
                    remove_button(Action::NtfyChanRemove(mention, i)),
                ]
                .align_y(Alignment::Center),
            );
        }
        column![
            label(title, theme),
            segmented(
                vec![
                    (
                        self.t("ntfy_all_except"),
                        f.mode == FilterMode::Blacklist,
                        msg(Action::NtfyMode(mention, FilterMode::Blacklist)),
                    ),
                    (
                        self.t("ntfy_only"),
                        f.mode == FilterMode::Whitelist,
                        msg(Action::NtfyMode(mention, FilterMode::Whitelist)),
                    ),
                ],
                theme,
            ),
            hint(self.t("ntfy_where_hint"), theme),
            list,
            row![
                text_input(
                    "#channel",
                    &self.ntfy_chan_new[usize::from(mention)]
                )
                .on_input(move |v| msg(Action::NtfyChanNew(mention, v)))
                .on_submit(msg(Action::NtfyChanAdd(mention)))
                .padding(5)
                .width(Length::Fill),
                action_button(
                    self.t("flags_add"),
                    Some(Action::NtfyChanAdd(mention))
                ),
            ]
            .spacing(6),
        ]
        .spacing(6)
        .into()
    }
}

/// A numbered step of a checklist. Done steps show a tick instead.
fn step<'a>(
    number: u8,
    done: bool,
    title: &'a str,
    description: Option<&'a str>,
    body: Option<Element<'a, Message>>,
    theme: &'a Theme,
) -> Element<'a, Message> {
    let colors = theme.styles().text;
    let accent = if done {
        colors.success.color
    } else {
        colors.secondary.color
    };

    let marker: Element<'a, Message> = if done {
        icon::check()
            .width(11)
            .height(11)
            .style(theme::text::success)
            .into()
    } else {
        text(number.to_string())
            .size(theme::TEXT_SIZE - 1.0)
            .color(accent)
            .into()
    };
    let badge = container(marker)
        .width(22)
        .height(22)
        .center_x(22)
        .center_y(22)
        .style(move |theme: &Theme| theme::container::chip(theme, accent));

    let mut content = column![
        text(title)
            .style(theme::text::primary)
            .font_maybe(theme::font_style::primary(theme).map(font::get))
    ]
    .spacing(4);
    if let Some(description) = description {
        content = content.push(hint(description, theme));
    }
    if let Some(body) = body {
        content = content.push(Space::new().height(2)).push(body);
    }

    container(
        row![badge, container(content).width(Length::Fill)]
            .spacing(12)
            .align_y(Alignment::Start),
    )
    .padding(10)
    .width(Length::Fill)
    .style(theme::container::section)
    .into()
}
