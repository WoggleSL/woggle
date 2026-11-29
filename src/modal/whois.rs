//! WHOIS popup opened from the nick context menu.

use data::client::Whois;
use data::config::scoutlink::ScoutLink;
use iced::widget::{
    Space, button, column, container, image, row, rule, scrollable, text,
};
use iced::{Alignment, Length, alignment};

use super::Message;
use crate::widget::Element;
use crate::{Theme, font, theme};

#[derive(Debug)]
pub struct WhoisModal {
    logo: image::Handle,
    info: Whois,
    lang: ScoutLink,
}

impl WhoisModal {
    pub fn new(info: Whois, lang: ScoutLink) -> Self {
        Self {
            logo: image::Handle::from_bytes(
                include_bytes!("../../assets/scoutlink-logo-96.png").to_vec(),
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

        let header = row![
            image(self.logo.clone()).width(36).height(36),
            column![
                text(info.nick.clone())
                    .size(theme::TEXT_SIZE + 8.0)
                    .style(theme::text::primary)
                    .font_maybe(
                        theme::font_style::primary(theme).map(font::get)
                    ),
                text(self.t("whois_title"))
                    .size(small)
                    .style(theme::text::secondary),
            ]
            .spacing(2),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        let badge = |label: String, good: bool| {
            container(text(label).size(small))
                .padding([2, 8])
                .style(move |theme: &Theme| {
                    let mut style = theme::container::tooltip(theme);
                    style.border.width = 1.0;
                    style.border.color = if good {
                        theme.styles().text.success.color
                    } else {
                        theme.styles().text.secondary.color
                    };
                    style
                })
        };
        let mut badges = row![].spacing(6);
        let mut any_badge = false;
        if info.secure {
            badges = badges.push(badge(self.t("whois_secure").to_string(), true));
            any_badge = true;
        }
        if info.ircop {
            badges = badges.push(badge(self.t("whois_ircop").to_string(), true));
            any_badge = true;
        }
        if let Some(away) = &info.away {
            badges = badges.push(badge(
                format!("{}: {away}", self.t("whois_away")),
                false,
            ));
            any_badge = true;
        }

        let field = |label: &'static str, value: String| {
            row![
                text(label)
                    .size(small)
                    .style(theme::text::secondary)
                    .width(120),
                text(value).style(theme::text::primary).width(Length::Fill),
            ]
            .spacing(10)
        };

        let mut rows = column![].spacing(10);
        if !info.realname.is_empty() {
            rows = rows.push(field(self.t("whois_name"), info.realname.clone()));
        }
        rows = rows.push(field(
            self.t("whois_host"),
            format!("{}@{}", info.user, info.host),
        ));
        if let Some(actual) = &info.actual_host {
            rows = rows.push(field(self.t("whois_actual"), actual.clone()));
        }
        if let Some(account) = &info.account {
            rows = rows.push(field(self.t("whois_account"), account.clone()));
        }
        if !info.server.is_empty() {
            let server = if info.server_info.is_empty() {
                info.server.clone()
            } else {
                format!("{} ({})", info.server, info.server_info)
            };
            rows = rows.push(field(self.t("whois_server"), server));
        }
        if let Some(idle) = info.idle_secs {
            rows = rows.push(field(self.t("whois_idle"), human_duration(idle)));
        }
        if let Some(signon) = info.signon {
            let now = chrono::Utc::now().timestamp();
            let ago = u64::try_from(now - signon).unwrap_or_default();
            rows = rows.push(field(
                self.t("whois_signon"),
                format!("{} {}", human_duration(ago), self.t("whois_ago")),
            ));
        }
        if let Some(fp) = &info.certfp {
            rows = rows.push(field(self.t("whois_certfp"), fp.clone()));
        }
        if !info.channels.is_empty() {
            rows = rows.push(field(
                self.t("whois_channels"),
                info.channels.join("  "),
            ));
        }

        let footer = row![
            Space::new().width(Length::Fill),
            button(
                container(text(self.t("whois_close")))
                    .align_x(alignment::Horizontal::Center)
            )
            .padding([6, 20])
            .style(|theme, status| {
                theme::button::secondary(theme, status, true)
            })
            .on_press(Message::Cancel),
        ];

        let mut content = column![header].spacing(14);
        if any_badge {
            content = content.push(badges);
        }
        let content = content
            .push(rule::horizontal(1))
            .push(scrollable(container(rows).padding([4, 4])))
            .push(rule::horizontal(1))
            .push(footer);

        container(content)
            .width(520)
            .padding(22)
            .style(theme::container::tooltip)
            .into()
    }
}

fn human_duration(secs: u64) -> String {
    let (d, h, m, s) =
        (secs / 86400, secs % 86400 / 3600, secs % 3600 / 60, secs % 60);
    if d > 0 {
        format!("{d}d {h}t {m}m")
    } else if h > 0 {
        format!("{h}t {m}m")
    } else if m > 0 {
        format!("{m}m {s}s")
    } else {
        format!("{s}s")
    }
}
