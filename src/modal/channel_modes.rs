//! Channel modes editor: toggle switches for the common channel modes.

use data::Server;
use iced::widget::{button, column, container, row, scrollable, space, text, text_input};
use iced::{Alignment, Color, Length, Task, border};

use super::{Event, Message};
use crate::widget::Element;
use crate::{Theme, theme};

/// Modes in the order they are shown
const MODES: [char; 12] =
    ['n', 't', 'm', 'i', 's', 'p', 'C', 'c', 'S', 'R', 'M', 'N'];

#[derive(Debug, Clone)]
pub enum Action {
    Toggle(char, bool),
    Key(String),
    Limit(String),
    Apply,
}

#[derive(Debug, Clone)]
struct Param {
    on: bool,
    was_on: bool,
    value: String,
}

#[derive(Debug, Clone)]
pub struct ChannelModes {
    lang: String,
    server: Server,
    channel: String,
    rows: Vec<(char, bool, bool)>, // mode, on, was_on
    key: Option<Param>,
    limit: Option<Param>,
    mode_limit: Option<u16>,
    target: data::target::Channel,
    /// Waiting for the server to tell us the current modes
    loading: bool,
    /// The cached mode string the rows were last built from
    seen: Option<String>,
}

/// The modes that are set in a string like `+nt-s`
fn active_modes(current: Option<&str>) -> String {
    let mut active = String::new();
    let mut adding = true;
    for c in current.unwrap_or_default().chars() {
        match c {
            '+' => adding = true,
            '-' => adding = false,
            c if adding => active.push(c),
            _ => {}
        }
    }
    active
}

pub fn tr(lang: &str, key: &str) -> &'static str {
    let i = match lang {
        "da" => 1,
        "sv" => 2,
        "en" => 3,
        _ => 0,
    };
    let row: [&'static str; 4] = match key {
        "title" => ["Kanalmodus", "Kanaltilstand", "Kanalläge", "Channel modes"],
        "loading" => [
            "Henter kanalmodus fra serveren ...",
            "Henter kanaltilstand fra serveren ...",
            "Hämtar kanalläge från servern ...",
            "Waiting for the channel modes from the server ...",
        ],
        "apply" => ["Bruk", "Anvend", "Tillämpa", "Apply"],
        "cancel" => ["Avbryt", "Annuller", "Avbryt", "Cancel"],
        "need_op" => [
            "Du må være operatør (+o/+h) for å endre kanalmodus",
            "Du skal være operatør (+o/+h) for at ændre kanaltilstand",
            "Du måste vara operatör (+o/+h) för att ändra kanalläge",
            "You need +o/+h to change the channel modes",
        ],
        "shield" => ["Kanalmodus", "Kanaltilstand", "Kanalläge", "Channel modes"],
        "unchanged" => ["ingen endring", "ingen ændring", "ingen ändring", "no change"],
        "key_ph" => ["passord", "adgangskode", "lösenord", "key"],
        "limit_ph" => ["antall", "antal", "antal", "number"],
        "n" => ["Ingen meldinger utenfra", "Ingen beskeder udefra", "Inga meddelanden utifrån", "No outside messages"],
        "t" => ["Kun operatører endrer emne", "Kun operatører ændrer emne", "Bara operatörer ändrar ämne", "Topic locked to operators"],
        "m" => ["Moderert (kun voice/op kan skrive)", "Modereret (kun voice/op kan skrive)", "Modererad (bara voice/op kan skriva)", "Moderated (voice/op only)"],
        "i" => ["Kun på invitasjon", "Kun efter invitation", "Endast med inbjudan", "Invite only"],
        "s" => ["Hemmelig kanal", "Hemmelig kanal", "Hemlig kanal", "Secret channel"],
        "p" => ["Privat kanal", "Privat kanal", "Privat kanal", "Private channel"],
        "C" => ["Ingen CTCP", "Ingen CTCP", "Ingen CTCP", "No CTCP"],
        "c" => ["Ingen farger", "Ingen farver", "Inga färger", "No colours"],
        "S" => ["Fjern farger", "Fjern farver", "Ta bort färger", "Strip colours"],
        "R" => ["Kun registrerte brukere kan komme inn", "Kun registrerede brugere kan komme ind", "Endast registrerade användare får komma in", "Registered users only"],
        "M" => ["Kun registrerte kan skrive", "Kun registrerede kan skrive", "Endast registrerade får skriva", "Registered users may speak"],
        "N" => ["Ingen nick-bytte", "Ingen nickskift", "Inga nickbyten", "No nick changes"],
        "k" => ["Passord for kanalen", "Adgangskode til kanalen", "Lösenord för kanalen", "Channel key"],
        "l" => ["Maks antall brukere", "Maks antal brugere", "Max antal användare", "User limit"],
        _ => ["", "", "", ""],
    };
    row[i]
}

impl ChannelModes {
    pub fn new(
        lang: &str,
        server: Server,
        channel: data::target::Channel,
        current: Option<&str>,
        advertised: Option<&str>,
        mode_limit: Option<u16>,
    ) -> Self {
        let supports = |c: char| advertised.is_none_or(|all| all.contains(c));
        let active = active_modes(current);
        let was = |c: char| active.contains(c);
        let param = |c: char| {
            supports(c).then(|| Param {
                on: was(c),
                was_on: was(c),
                value: String::new(),
            })
        };

        Self {
            lang: lang.to_string(),
            server,
            channel: channel.to_string(),
            target: channel,
            loading: current.is_none(),
            seen: current.map(str::to_string),
            rows: MODES
                .iter()
                .filter(|c| supports(**c))
                .map(|c| (*c, was(*c), was(*c)))
                .collect(),
            key: param('k'),
            limit: param('l'),
            mode_limit,
        }
    }

    fn t(&self, key: &str) -> &'static str {
        tr(&self.lang, key)
    }

    pub fn server(&self) -> &Server {
        &self.server
    }

    pub fn target(&self) -> &data::target::Channel {
        &self.target
    }

    /// Follow the cached channel modes. Rows the user has not touched are
    /// refreshed, rows they changed keep their choice.
    pub fn sync(&mut self, current: Option<&str>) {
        if self.seen.as_deref() == current {
            return;
        }
        self.seen = current.map(str::to_string);
        let Some(current) = current else {
            return;
        };
        self.loading = false;
        let active = active_modes(Some(current));
        let is_set = |c: char| active.contains(c);
        for (c, on, was) in &mut self.rows {
            let now = is_set(*c);
            if *on == *was {
                *on = now;
            }
            *was = now;
        }
        for (c, param) in [('k', &mut self.key), ('l', &mut self.limit)] {
            let Some(p) = param else { continue };
            let now = is_set(c);
            if p.on == p.was_on {
                p.on = now;
            }
            p.was_on = now;
        }
    }

    /// (sign, mode, argument) changes
    fn changes(&self) -> Vec<(char, char, Option<String>)> {
        let mut out = vec![];
        for (c, on, was) in &self.rows {
            if on != was {
                out.push((if *on { '+' } else { '-' }, *c, None));
            }
        }
        for (c, param) in [('k', &self.key), ('l', &self.limit)] {
            let Some(p) = param else { continue };
            let value = p.value.trim();
            if p.on && !value.is_empty() {
                out.push(('+', c, Some(value.to_string())));
            } else if !p.on && p.was_on {
                // The key is not known, `*` matches any key
                out.push(('-', c, (c == 'k').then(|| "*".to_string())));
            }
        }
        out
    }

    /// MODE parameter lists, batched per the server's MODES limit
    fn lines(&self) -> Vec<Vec<String>> {
        let per_line = self.mode_limit.map_or(usize::MAX, usize::from).max(1);
        self.changes()
            .chunks(per_line)
            .map(|chunk| {
                let mut modes = String::new();
                let mut sign = ' ';
                let mut args = vec![];
                for (s, c, arg) in chunk {
                    if *s != sign {
                        modes.push(*s);
                        sign = *s;
                    }
                    modes.push(*c);
                    args.extend(arg.clone());
                }
                let mut line = vec![self.channel.clone(), modes];
                line.extend(args);
                line
            })
            .collect()
    }

    pub fn update(&mut self, action: Action) -> (Task<Message>, Option<Event>) {
        if self.loading {
            return (Task::none(), None);
        }
        match action {
            Action::Toggle('k', on) => {
                if let Some(p) = &mut self.key {
                    p.on = on;
                }
            }
            Action::Toggle('l', on) => {
                if let Some(p) = &mut self.limit {
                    p.on = on;
                }
            }
            Action::Toggle(c, on) => {
                if let Some(row) = self.rows.iter_mut().find(|r| r.0 == c) {
                    row.1 = on;
                }
            }
            Action::Key(value) => {
                if let Some(p) = &mut self.key {
                    p.value =
                        value.chars().filter(|c| !c.is_whitespace()).collect();
                }
            }
            Action::Limit(value) => {
                if let Some(p) = &mut self.limit {
                    p.value =
                        value.chars().filter(char::is_ascii_digit).collect();
                }
            }
            Action::Apply => {
                let lines = self.lines();
                if lines.is_empty() {
                    return (Task::none(), Some(Event::CloseModal));
                }
                return (
                    Task::none(),
                    Some(Event::SendModes {
                        server: self.server.clone(),
                        lines,
                    }),
                );
            }
        }
        (Task::none(), None)
    }

    pub fn view<'a>(&'a self, theme: &'a Theme) -> Element<'a, Message> {
        let small = theme::TEXT_SIZE - 1.0;
        let colors = theme.styles().text;
        let lime = Color::from_rgb8(0x8b, 0xd1, 0x0f);
        let act = |a: Action| Message::ChannelModes(a);

        let loading = self.loading;
        let switch = move |on: bool, message: Message| {
            let knob = container(space::horizontal())
                .width(14)
                .height(14)
                .style(|_: &Theme| container::Style {
                    background: Some(Color::WHITE.into()),
                    border: border::rounded(7),
                    ..Default::default()
                });
            let track = container(knob)
                .width(34)
                .height(18)
                .padding(2)
                .align_x(if on {
                    Alignment::End
                } else {
                    Alignment::Start
                });
            button(track)
                .padding(0)
                .style(move |_: &Theme, _| button::Style {
                    background: Some(
                        if on {
                            lime
                        } else {
                            Color::from_rgb8(0x55, 0x5b, 0x66)
                        }
                        .into(),
                    ),
                    border: border::rounded(9),
                    ..Default::default()
                })
                .on_press_maybe((!loading).then_some(message))
        };

        let letter = |c: char| {
            container(text(c.to_string()).size(small))
                .width(22)
                .align_x(Alignment::Center)
        };

        let mut list = column![].spacing(7);
        for (c, on, _) in &self.rows {
            list = list.push(
                row![
                    switch(*on, act(Action::Toggle(*c, !*on))),
                    letter(*c),
                    text(self.t(&c.to_string())).size(small),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        if let Some(p) = &self.key {
            let input = text_input(self.t("key_ph"), &p.value)
                .size(small)
                .width(130)
                .on_input_maybe(p.on.then_some(|v| Message::ChannelModes(Action::Key(v))));
            list = list.push(
                row![
                    switch(p.on, act(Action::Toggle('k', !p.on))),
                    letter('k'),
                    text(self.t("k")).size(small),
                    input,
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        if let Some(p) = &self.limit {
            let input = text_input(self.t("limit_ph"), &p.value)
                .size(small)
                .width(80)
                .on_input_maybe(p.on.then_some(|v| Message::ChannelModes(Action::Limit(v))));
            list = list.push(
                row![
                    switch(p.on, act(Action::Toggle('l', !p.on))),
                    letter('l'),
                    text(self.t("l")).size(small),
                    input,
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }

        let accent = colors.warning.color.unwrap_or(colors.primary.color);
        let btn = move |label: &'static str,
                        primary: bool,
                        m: Message,
                        enabled: bool| {
            button(text(label).size(small))
                .padding([4, 12])
                .style(move |theme, status| {
                    if primary {
                        theme::button::tinted_selected(theme, status, accent)
                    } else {
                        theme::button::tinted(
                            theme,
                            status,
                            colors.primary.color,
                        )
                    }
                })
                .on_press_maybe(enabled.then_some(m))
        };

        let body = column![
            text(format!("{} {}", self.t("title"), self.channel))
                .size(theme::TEXT_SIZE + 3.0),
            text(if loading { self.t("loading") } else { "" })
                .size(small)
                .style(theme::text::secondary),
            scrollable(list).height(Length::Shrink),
            row![
                space::horizontal(),
                btn(self.t("apply"), true, act(Action::Apply), !loading),
                btn(self.t("cancel"), false, Message::Cancel, true),
            ]
            .spacing(6),
        ]
        .spacing(12);

        container(body)
            .width(480)
            .padding(16)
            .style(theme::container::card)
            .into()
    }
}
