//! Moderation window: active timed bans (with "unban now") and the Woggle
//! moderators with their action counts.

use data::woggle_mod as wm;
use iced::widget::{button, column, container, row, scrollable, space, text};
use iced::{Alignment, Task};

use super::{Event, Message};
use crate::widget::Element;
use crate::{Theme, theme};

#[derive(Debug, Clone)]
pub enum Action {
    UnbanNow(String),
    Refresh,
}

#[derive(Debug, Clone)]
pub struct Moderation {
    lang: String,
}

fn tr(lang: &str, key: &str) -> &'static str {
    let i = match lang {
        "da" => 1,
        "sv" => 2,
        "en" => 3,
        _ => 0,
    };
    let row: [&'static str; 4] = match key {
        "title" => ["Moderasjon", "Moderation", "Moderering", "Moderation"],
        "bans" => ["Aktive bans", "Aktive bans", "Aktiva bans", "Active bans"],
        "mods" => ["Moderatorer", "Moderatorer", "Moderatorer", "Moderators"],
        "no_bans" => [
            "Ingen aktive tidsbegrensede bans",
            "Ingen aktive tidsbegrænsede bans",
            "Inga aktiva tidsbegränsade bans",
            "No active timed bans",
        ],
        "no_mods" => [
            "Ingen andre Woggle-moderatorer har svart ennå",
            "Ingen andre Woggle-moderatorer har svaret endnu",
            "Inga andra Woggle-moderatorer har svarat än",
            "No other Woggle moderators have answered yet",
        ],
        "unban_now" => ["Opphev nå", "Ophæv nu", "Häv nu", "Unban now"],
        "overdue" => ["forfalt", "forfaldet", "förfallen", "overdue"],
        "unban_failed" => [
            "ikke opphevet",
            "ikke ophævet",
            "inte hävd",
            "unban failed",
        ],
        "owner" => ["eier", "ejer", "ägare", "owner"],
        "refresh" => ["Oppdater", "Opdater", "Uppdatera", "Refresh"],
        "close" => ["Lukk", "Luk", "Stäng", "Close"],
        "warns" => ["advarsler", "advarsler", "varningar", "warnings"],
        "kicks" => ["kicks", "kicks", "kickar", "kicks"],
        "banc" => ["bans", "bans", "bans", "bans"],
        "flags" => ["flagg", "flag", "flaggor", "flags"],
        "since" => ["siden", "siden", "sedan", "since"],
        "you" => ["Deg", "Dig", "Du", "You"],
        _ => ["", "", "", ""],
    };
    row[i]
}

impl Moderation {
    pub fn new(lang: &str) -> Self {
        Self {
            lang: lang.to_string(),
        }
    }

    fn t(&self, key: &str) -> &'static str {
        tr(&self.lang, key)
    }

    pub fn update(&mut self, action: Action) -> (Task<Message>, Option<Event>) {
        match action {
            Action::UnbanNow(id) => wm::unban_now(&id),
            Action::Refresh => wm::want_peer_stats(),
        }
        (Task::none(), None)
    }

    pub fn view<'a>(&'a self, theme: &'a Theme) -> Element<'a, Message> {
        let small = theme::TEXT_SIZE - 1.0;
        let colors = theme.styles().text;
        let accent = colors.warning.color.unwrap_or(colors.primary.color);

        let btn = move |label: &'a str, primary: bool, message: Message| {
            button(text(label).size(small))
                .padding([4, 12])
                .style(move |theme, status| {
                    if primary {
                        theme::button::tinted_selected(theme, status, accent)
                    } else {
                        theme::button::tinted(theme, status, colors.primary.color)
                    }
                })
                .on_press(message)
        };
        let secondary = |label: String| {
            text(label).size(small).style(theme::text::secondary)
        };

        let now = wm::now();
        let mut bans = column![
            text(self.t("bans")).size(theme::TEXT_SIZE + 1.0)
        ]
        .spacing(6);
        let list = wm::active_bans();
        if list.is_empty() {
            bans = bans.push(secondary(self.t("no_bans").to_string()));
        }
        for ban in list {
            let left = if ban.failed {
                self.t("unban_failed").to_string()
            } else if ban.expires > now {
                let s = ban.expires - now;
                format!("{}:{:02}", s / 60, s % 60)
            } else {
                self.t("overdue").to_string()
            };
            bans = bans.push(
                row![
                    column![
                        text(format!("{} {}", ban.channel, ban.mask))
                            .size(small),
                        secondary(format!(
                            "{left} \u{b7} {} {}",
                            self.t("owner"),
                            ban.owner
                        )),
                    ]
                    .width(iced::Length::Fill),
                    btn(
                        self.t("unban_now"),
                        false,
                        Message::Moderation(Action::UnbanNow(ban.id.clone())),
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }

        let describe = |s: &wm::Stats| {
            format!(
                "{} {} \u{b7} {} {} \u{b7} {} {} \u{b7} {} {} \u{b7} {} {}",
                s.warns,
                self.t("warns"),
                s.kicks,
                self.t("kicks"),
                s.bans,
                self.t("banc"),
                s.flags,
                self.t("flags"),
                self.t("since"),
                s.since,
            )
        };
        let mut mods = column![
            text(self.t("mods")).size(theme::TEXT_SIZE + 1.0)
        ]
        .spacing(6);
        mods = mods.push(column![
            text(self.t("you")).size(small),
            secondary(describe(&wm::own_stats())),
        ]);
        let others = wm::moderators();
        if others.is_empty() {
            mods = mods.push(secondary(self.t("no_mods").to_string()));
        }
        for (nick, stats) in others {
            mods = mods.push(column![
                text(nick).size(small),
                secondary(describe(&stats)),
            ]);
        }

        let buttons = row![
            space::horizontal(),
            btn(self.t("refresh"), false, Message::Moderation(Action::Refresh)),
            btn(self.t("close"), false, Message::Cancel),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let body = column![
            text(self.t("title")).size(theme::TEXT_SIZE + 3.0),
            scrollable(column![bans, mods].spacing(14)).height(320),
            buttons,
        ]
        .spacing(10);

        container(body)
            .width(520)
            .padding(16)
            .style(theme::container::card)
            .into()
    }
}
