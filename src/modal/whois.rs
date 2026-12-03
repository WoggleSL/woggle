//! WHOIS card opened from the nick context menu.

use data::client::Whois;
use data::config::scoutlink::ScoutLink;
use iced::widget::{button, column, container, row, scrollable, svg, text};
use iced::{Alignment, Color, Length};

use super::Message;
use crate::widget::Element;
use crate::{Theme, font, icon, theme};

#[derive(Debug)]
pub struct WhoisModal {
    logo: svg::Handle,
    info: Whois,
    lang: ScoutLink,
}

impl WhoisModal {
    pub fn new(info: Whois, lang: ScoutLink) -> Self {
        Self {
            logo: svg::Handle::from_memory(
                include_bytes!("../../assets/scoutlink-logo.svg").as_slice(),
            ),
            info,
            lang,
        }
    }

    fn t(&self, key: &str) -> &'static str {
        self.lang.t(key)
    }

    pub fn view<'a>(&'a self, theme: &'a Theme) -> Element<'a, Message> {
        let small = theme::TEXT_SIZE - 1.0;
        let info = &self.info;
        let colors = theme.styles().text;

        let chip = move |label: String, color: Color| {
            container(text(label).size(small - 1.0))
                .padding([1, 8])
                .style(move |theme: &Theme| theme::container::chip(theme, color))
        };

        let mut chips = row![].spacing(6);
        if info.secure {
            chips = chips.push(chip(self.t("whois_secure").into(), colors.success.color));
        }
        if info.ircop {
            chips = chips.push(chip(self.t("whois_ircop").into(), colors.warning.color.unwrap_or(colors.success.color)));
        }
        if let Some(account) = &info.account {
            let color = colors.success.color;
            chips = chips.push(
                container(
                    row![
                        icon::check().width(9).height(9).style(
                            move |_: &Theme| iced::widget::text::Style {
                                color: Some(color)
                            }
                        ),
                        text(account.to_string()).size(small - 1.0),
                    ]
                    .spacing(4)
                    .align_y(iced::Alignment::Center),
                )
                .padding([1, 8])
                .style(move |theme: &Theme| {
                    theme::container::chip(theme, color)
                }),
            );
        }
        if info.away.is_some() {
            chips = chips.push(chip(self.t("whois_away").into(), colors.secondary.color));
        }

        let close = button(icon::cancel().size(12))
            .padding(6)
            .style(theme::button::action_secondary)
            .on_press(Message::Cancel);

        let header = row![
            svg(self.logo.clone()).width(34).height(34),
            column![
                text(info.nick.clone())
                    .size(theme::TEXT_SIZE + 6.0)
                    .style(theme::text::primary)
                    .font_maybe(theme::font_style::primary(theme).map(font::get)),
                text(format!("{}@{}", info.user, info.host))
                    .size(small)
                    .style(theme::text::secondary),
            ]
            .spacing(1)
            .width(Length::Fill),
            close,
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let field = |label: &'static str, value: String| {
            row![
                text(label).size(small).style(theme::text::secondary).width(96),
                text(value).size(small).width(Length::Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        };

        // Copyable value, used for manual ban commands.
        let copyable = |label: &'static str, value: String| {
            let copy = button(icon::copy().size(11))
                .padding(3)
                .style(|theme, status| {
                    theme::button::tinted(
                        theme,
                        status,
                        theme.styles().text.secondary.color,
                    )
                })
                .on_press(Message::Copy(value.clone()));
            row![
                text(label).size(small).style(theme::text::secondary).width(96),
                text(value).size(small).width(Length::Fill),
                copy,
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        };

        let mut rows = column![].spacing(6);
        rows = rows.push(copyable(self.t("whois_nick"), info.nick.clone()));
        if !info.user.is_empty() {
            rows = rows.push(copyable(self.t("whois_ident"), info.user.clone()));
        }
        if !info.host.is_empty() {
            rows = rows.push(copyable(self.t("whois_hostname"), info.host.clone()));
            rows = rows.push(copyable(
                self.t("whois_host"),
                format!("{}@{}", info.user, info.host),
            ));
        }
        if !info.realname.is_empty() {
            rows = rows.push(copyable(self.t("whois_name"), info.realname.clone()));
        }
        if let Some(account) = &info.account {
            rows = rows.push(copyable(self.t("whois_account"), account.clone()));
        }
        if let Some(actual) = &info.actual_host {
            rows = rows.push(copyable(self.t("whois_actual"), actual.clone()));
        }
        if !info.server.is_empty() {
            rows = rows.push(copyable(self.t("whois_server"), info.server.clone()));
        }
        let (client, clock) = crate::buffer::context_menu::ctcp_texts(
            &self.lang,
            &info.network,
            &info.nick,
        );
        rows = rows.push(field(self.t("ctcp_client"), client));
        rows = rows.push(field(self.t("ctcp_clock"), clock));
        if let Some(idle) = info.idle_secs {
            rows = rows.push(field(self.t("whois_idle"), human_duration(idle, self.t("hour_abbr"))));
        }
        if let Some(signon) = info.signon {
            let now = chrono::Utc::now().timestamp();
            let ago = u64::try_from(now - signon).unwrap_or_default();
            rows = rows.push(field(
                self.t("whois_signon"),
                format!("{} {}", human_duration(ago, self.t("hour_abbr")), self.t("whois_ago")),
            ));
        }
        if let Some(away) = &info.away {
            rows = rows.push(field(self.t("whois_away"), away.clone()));
        }
        if let Some(fp) = &info.certfp {
            rows = rows.push(copyable(self.t("whois_certfp"), fp.clone()));
        }

        let mut content = column![header].spacing(10);
        if info.secure || info.ircop || info.account.is_some() || info.away.is_some() {
            content = content.push(chips);
        }
        content = content.push(
            container(rows).padding(10).width(Length::Fill).style(theme::container::section),
        );

        if !info.channels.is_empty() {
            let accent = colors.primary.color;
            let tags = info.channels.iter().fold(row![].spacing(4), |r, channel| {
                r.push(chip(channel.clone(), accent))
            });
            content = content.push(
                column![
                    text(self.t("whois_channels")).size(small).style(theme::text::secondary),
                    tags.wrap().vertical_spacing(4),
                ]
                .spacing(4),
            );
        }

        if !info.extra.is_empty() {
            content = content.push(
                column(info.extra.iter().map(|line| {
                    text(line.clone()).size(small - 1.0).style(theme::text::tertiary).into()
                }))
                .spacing(2),
            );
        }

        container(scrollable(content).height(Length::Shrink))
            .width(380)
            .padding(theme::MODAL_PADDING)
            .style(theme::container::card)
            .into()
    }
}

fn human_duration(secs: u64, hour: &str) -> String {
    let (d, h, m, s) =
        (secs / 86400, secs % 86400 / 3600, secs % 3600 / 60, secs % 60);
    if d > 0 {
        format!("{d}d {h}{hour} {m}m")
    } else if h > 0 {
        format!("{h}{hour} {m}m")
    } else if m > 0 {
        format!("{m}m {s}s")
    } else {
        format!("{s}s")
    }
}
