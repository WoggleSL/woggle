//! ScoutLink settings window (opened from the cog in the sidebar).

use std::path::PathBuf;

use data::config::scoutlink::{
    self, Extra, KEYBOARD_ACTIONS, LANGUAGES, ScoutLink, keybind_label,
};
use data::{Config, config};
use iced::widget::{
    Space, button, checkbox, column, container, image, row, rule, scrollable,
    text, text_input,
};
use iced::{Alignment, Length, Task, alignment};

use super::{Event, Message};
use crate::widget::Element;
use crate::{Theme, font, theme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    General,
    Connection,
    AutoReply,
    Keyboard,
}

#[derive(Debug, Clone, Copy)]
pub enum Toggle {
    Panel,
    OnlyWhenOp,
    NicklistGroups,
    SidebarSections,
    ShowWoggle,
    AutoReply,
    ExemptOps,
    ExemptIrcops,
    ExemptVoiced,
}

#[derive(Debug, Clone)]
pub enum Action {
    Tab(Tab),
    Language(String),
    Toggle(Toggle, bool),
    Servers(String),
    Exempt(String),
    Cooldown(String),
    Line(usize, String),
    AddLine,
    RemoveLine(usize),
    Nick(String),
    AltNicks(String),
    NewChannel(String),
    AddChannel,
    RemoveChannel(usize),
    ThemeDark(String),
    ThemeLight(String),
    FontSize(String),
    Timestamp(String),
    Keybind(usize, String),
    ResetKeybind(usize),
    Save,
    Saved(Result<(), String>),
}

#[derive(Debug)]
pub struct Settings {
    logo: image::Handle,
    path: PathBuf,
    draft: ScoutLink,
    tab: Tab,
    servers: String,
    exempt: String,
    cooldown: String,
    /// (action, value, value when opened)
    keybinds: Vec<(String, String, String)>,
    extra: Extra,
    original_extra: Extra,
    themes: Vec<String>,
    new_channel: String,
    error: Option<String>,
    saving: bool,
}

impl Settings {
    pub fn new(config: &Config) -> Self {
        let draft = config.scoutlink.clone();
        let keybinds = KEYBOARD_ACTIONS
            .iter()
            .map(|(_, action)| {
                let current =
                    scoutlink::current_keybind(&config.keyboard, action);
                ((*action).to_string(), current.clone(), current)
            })
            .collect();

        let path = Config::path();
        let server = draft
            .servers
            .first()
            .cloned()
            .unwrap_or_else(|| "scoutlink".to_string());
        let extra = Extra::load(&path, &server);

        Self {
            themes: Extra::themes(&path),
            original_extra: extra.clone(),
            extra,
            new_channel: String::new(),
            logo: image::Handle::from_bytes(
                include_bytes!("../../assets/scoutlink-logo-96.png").to_vec(),
            ),
            path,
            servers: draft.servers.join(", "),
            exempt: draft.autoreply.exempt.join(", "),
            cooldown: draft.autoreply.cooldown.to_string(),
            draft,
            tab: Tab::General,
            keybinds,
            error: None,
            saving: false,
        }
    }

    fn t(&self, key: &str) -> &'static str {
        self.draft.t(key)
    }

    fn invalid_keybind(&self) -> Option<&str> {
        self.keybinds
            .iter()
            .find(|(_, value, original)| {
                value != original
                    && !value.trim().is_empty()
                    && !scoutlink::valid_keybind(value)
            })
            .map(|(action, _, _)| action.as_str())
    }

    pub fn update(&mut self, action: Action) -> (Task<Message>, Option<Event>) {
        let a = &mut self.draft.autoreply;
        match action {
            Action::Tab(tab) => self.tab = tab,
            Action::Language(language) => self.draft.language = language,
            Action::Toggle(which, on) => match which {
                Toggle::Panel => self.draft.panel = on,
                Toggle::OnlyWhenOp => self.draft.only_when_op = on,
                Toggle::NicklistGroups => self.draft.nicklist_groups = on,
                Toggle::SidebarSections => self.draft.sidebar_sections = on,
                Toggle::ShowWoggle => self.draft.show_woggle = on,
                Toggle::AutoReply => a.enabled = on,
                Toggle::ExemptOps => a.exempt_ops = on,
                Toggle::ExemptIrcops => a.exempt_ircops = on,
                Toggle::ExemptVoiced => a.exempt_voiced = on,
            },
            Action::Servers(value) => self.servers = value,
            Action::Exempt(value) => self.exempt = value,
            Action::Cooldown(value) => {
                if value.chars().all(|c| c.is_ascii_digit()) {
                    self.cooldown = value;
                }
            }
            Action::Line(i, value) => {
                if let Some(line) = a.lines.get_mut(i) {
                    *line = value;
                }
            }
            Action::AddLine => a.lines.push(String::new()),
            Action::RemoveLine(i) => {
                if i < a.lines.len() {
                    a.lines.remove(i);
                }
            }
            Action::Nick(v) => self.extra.nickname = v,
            Action::AltNicks(v) => self.extra.alt_nicks = v,
            Action::NewChannel(v) => self.new_channel = v,
            Action::AddChannel => {
                let name = self.new_channel.trim();
                if !name.is_empty() {
                    let name = if name.starts_with(['#', '&', '+', '!']) {
                        name.to_string()
                    } else {
                        format!("#{name}")
                    };
                    if !self.extra.channels.contains(&name) {
                        self.extra.channels.push(name);
                    }
                    self.new_channel.clear();
                }
            }
            Action::RemoveChannel(i) => {
                if i < self.extra.channels.len() {
                    self.extra.channels.remove(i);
                }
            }
            Action::ThemeDark(v) => self.extra.theme_dark = v,
            Action::ThemeLight(v) => self.extra.theme_light = v,
            Action::FontSize(v) => {
                if v.len() <= 2 && v.chars().all(|c| c.is_ascii_digit()) {
                    self.extra.font_size = v;
                }
            }
            Action::Timestamp(v) => self.extra.timestamp = v,
            Action::Keybind(i, value) => {
                if let Some(k) = self.keybinds.get_mut(i) {
                    k.1 = value;
                }
            }
            Action::ResetKeybind(i) => {
                if let Some(k) = self.keybinds.get_mut(i) {
                    k.1.clear();
                }
            }
            Action::Save => {
                if self.saving {
                    return (Task::none(), None);
                }
                if let Some(action) = self.invalid_keybind() {
                    self.error =
                        Some(format!("{}: {action}", self.t("invalid_key")));
                    return (Task::none(), None);
                }
                let split = |s: &str| {
                    s.split([',', '\n', ' '])
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                };
                self.draft.servers = split(&self.servers);
                self.draft.autoreply.exempt = split(&self.exempt);
                self.draft.autoreply.cooldown =
                    self.cooldown.parse().unwrap_or(600);
                self.draft.autoreply.lines.retain(|l| !l.trim().is_empty());

                let changed: Vec<(String, String)> = self
                    .keybinds
                    .iter()
                    .filter(|(_, value, original)| value != original)
                    .map(|(action, value, _)| (action.clone(), value.clone()))
                    .collect();

                self.saving = true;
                self.error = None;
                let path = self.path.clone();
                let settings = self.draft.clone();
                let extra = self.extra.clone();
                let original = self.original_extra.clone();
                return (
                    Task::perform(
                        async move {
                            config::scoutlink::save(
                                &path, &settings, &changed, &extra, &original,
                            )
                        },
                        |result| Message::ScoutLink(Action::Saved(result)),
                    ),
                    None,
                );
            }
            Action::Saved(Ok(())) => {
                self.saving = false;
                return (Task::none(), Some(Event::ScoutLinkSaved));
            }
            Action::Saved(Err(error)) => {
                self.saving = false;
                self.error = Some(error);
            }
        }
        (Task::none(), None)
    }

    pub fn view<'a>(
        &'a self,
        _font_config: &config::Font,
        theme: &'a Theme,
    ) -> Element<'a, Message> {
        let msg = |a: Action| Message::ScoutLink(a);
        let small = theme::TEXT_SIZE - 1.0;

        let header = row![
            image(self.logo.clone()).width(36).height(36),
            column![
                text(self.t("settings"))
                    .size(theme::TEXT_SIZE + 4.0)
                    .style(theme::text::primary)
                    .font_maybe(theme::font_style::primary(theme).map(font::get)),
                text("Red Scripts · ScoutLink Scandinavia")
                    .size(small)
                    .style(theme::text::secondary),
            ]
            .spacing(2),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        let tab = |label: &'static str, tab: Tab| {
            let selected = self.tab == tab;
            button(
                container(text(label))
                    .align_x(alignment::Horizontal::Center)
                    .width(Length::Fill),
            )
            .padding([6, 12])
            .width(Length::Fill)
            .style(move |theme, status| {
                theme::button::secondary(theme, status, selected)
            })
            .on_press(msg(Action::Tab(tab)))
        };
        let tabs = row![
            tab(self.t("general"), Tab::General),
            tab(self.t("connection"), Tab::Connection),
            tab(self.t("autoreply"), Tab::AutoReply),
            tab(self.t("keyboard"), Tab::Keyboard),
        ]
        .spacing(6);

        let label = |s: &'static str| {
            text(s).size(small).style(theme::text::secondary)
        };
        let toggle = |on: bool, which: Toggle, s: &'static str| {
            checkbox(on)
                .label(s)
                .on_toggle(move |v| msg(Action::Toggle(which, v)))
        };

        let theme_row = |current: &str, dark: bool| -> Element<'a, Message> {
            let mut r = row![].spacing(6);
            for name in &self.themes {
                let selected = current == name;
                let n = name.clone();
                r = r.push(
                    button(text(name.clone()).size(small))
                        .padding([4, 10])
                        .style(move |theme, status| {
                            theme::button::secondary(theme, status, selected)
                        })
                        .on_press(msg(if dark {
                            Action::ThemeDark(n)
                        } else {
                            Action::ThemeLight(n)
                        })),
                );
            }
            r.wrap().vertical_spacing(6).into()
        };

        let body: Element<'a, Message> = match self.tab {
            Tab::Connection => {
                let mut channels = column![].spacing(6);
                for (i, name) in self.extra.channels.iter().enumerate() {
                    channels = channels.push(
                        row![
                            text(name.clone()).size(small).width(Length::Fill),
                            button(text("✕"))
                                .padding([4, 10])
                                .style(|theme, status| {
                                    theme::button::secondary(theme, status, false)
                                })
                                .on_press(msg(Action::RemoveChannel(i))),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    );
                }
                column![
                    text(format!(
                        "{}: {}",
                        self.t("conn_server"),
                        self.extra.server
                    ))
                    .size(small)
                    .style(theme::text::secondary),
                    label(self.t("conn_nick")),
                    text_input("", &self.extra.nickname)
                        .on_input(move |v| msg(Action::Nick(v)))
                        .padding(6),
                    label(self.t("conn_alt_nicks")),
                    text_input("", &self.extra.alt_nicks)
                        .on_input(move |v| msg(Action::AltNicks(v)))
                        .padding(6),
                    Space::new().height(6),
                    label(self.t("conn_channels")),
                    channels,
                    row![
                        text_input("#scandinavia", &self.new_channel)
                            .on_input(move |v| msg(Action::NewChannel(v)))
                            .on_submit(msg(Action::AddChannel))
                            .padding(6)
                            .width(Length::Fill),
                        button(text(self.t("conn_add_channel")))
                            .padding([5, 14])
                            .style(|theme, status| {
                                theme::button::secondary(theme, status, false)
                            })
                            .on_press(msg(Action::AddChannel)),
                    ]
                    .spacing(6),
                    label(self.t("conn_restart_hint")),
                ]
                .spacing(10)
                .into()
            }
            Tab::General => {
                let mut langs = row![].spacing(6);
                for (code, name) in LANGUAGES {
                    let selected = self.draft.language == code;
                    langs = langs.push(
                        button(text(name))
                            .padding([5, 12])
                            .style(move |theme, status| {
                                theme::button::secondary(theme, status, selected)
                            })
                            .on_press(msg(Action::Language(code.to_string()))),
                    );
                }
                column![
                    label(self.t("language")),
                    langs,
                    Space::new().height(6),
                    toggle(self.draft.panel, Toggle::Panel, self.t("panel")),
                    toggle(
                        self.draft.only_when_op,
                        Toggle::OnlyWhenOp,
                        self.t("only_when_op")
                    ),
                    toggle(
                        self.draft.nicklist_groups,
                        Toggle::NicklistGroups,
                        self.t("nicklist_groups")
                    ),
                    toggle(
                        self.draft.sidebar_sections,
                        Toggle::SidebarSections,
                        self.t("sidebar_sections")
                    ),
                    toggle(
                        self.draft.show_woggle,
                        Toggle::ShowWoggle,
                        self.t("show_woggle")
                    ),
                    text(self.t("show_woggle_hint"))
                        .size(12)
                        .style(theme::text::secondary),
                    Space::new().height(6),
                    label(self.t("theme_dark")),
                    theme_row(&self.extra.theme_dark, true),
                    label(self.t("theme_light")),
                    theme_row(&self.extra.theme_light, false),
                    row![
                        column![
                            label(self.t("font_size")),
                            text_input("14", &self.extra.font_size)
                                .on_input(move |v| msg(Action::FontSize(v)))
                                .padding(6)
                                .width(90),
                        ]
                        .spacing(4),
                        column![
                            label(self.t("timestamp_format")),
                            text_input("%H:%M", &self.extra.timestamp)
                                .on_input(move |v| msg(Action::Timestamp(v)))
                                .padding(6)
                                .width(180),
                        ]
                        .spacing(4),
                    ]
                    .spacing(16),
                    Space::new().height(6),
                    label(self.t("servers")),
                    text_input("scoutlink", &self.servers)
                        .on_input(move |v| msg(Action::Servers(v)))
                        .padding(6),
                ]
                .spacing(10)
                .into()
            }
            Tab::AutoReply => {
                let a = &self.draft.autoreply;
                let mut lines = column![].spacing(6);
                for (i, line) in a.lines.iter().enumerate() {
                    lines = lines.push(
                        row![
                            text_input("", line)
                                .on_input(move |v| msg(Action::Line(i, v)))
                                .padding(6)
                                .width(Length::Fill),
                            button(text("✕"))
                                .padding([5, 10])
                                .style(|theme, status| {
                                    theme::button::secondary(theme, status, false)
                                })
                                .on_press(msg(Action::RemoveLine(i))),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    );
                }
                lines = lines.push(
                    button(text("+"))
                        .padding([5, 14])
                        .style(|theme, status| {
                            theme::button::secondary(theme, status, false)
                        })
                        .on_press(msg(Action::AddLine)),
                );
                column![
                    toggle(a.enabled, Toggle::AutoReply, self.t("autoreply_enabled")),
                    toggle(a.exempt_ops, Toggle::ExemptOps, self.t("exempt_ops")),
                    toggle(
                        a.exempt_ircops,
                        Toggle::ExemptIrcops,
                        self.t("exempt_ircops")
                    ),
                    toggle(
                        a.exempt_voiced,
                        Toggle::ExemptVoiced,
                        self.t("exempt_voiced")
                    ),
                    Space::new().height(6),
                    label(self.t("exempt")),
                    text_input("ChanServ, NickServ", &self.exempt)
                        .on_input(move |v| msg(Action::Exempt(v)))
                        .padding(6),
                    label(self.t("cooldown")),
                    text_input("600", &self.cooldown)
                        .on_input(move |v| msg(Action::Cooldown(v)))
                        .padding(6)
                        .width(120),
                    label(self.t("lines")),
                    lines,
                ]
                .spacing(10)
                .into()
            }
            Tab::Keyboard => {
                let mut list = column![label(self.t("keyboard_help"))].spacing(6);
                for (i, (action, value, original)) in self.keybinds.iter().enumerate() {
                    let ok = value == original
                        || value.trim().is_empty()
                        || scoutlink::valid_keybind(value);
                    let group = KEYBOARD_ACTIONS[i].0;
                    if i == 0 || KEYBOARD_ACTIONS[i - 1].0 != group {
                        let key = format!("kb_{group}");
                        list = list.push(
                            container(
                                text(self.t(&key))
                                    .size(small)
                                    .style(theme::text::primary),
                            )
                            .padding(iced::Padding::default().top(8)),
                        );
                    }
                    list = list.push(
                        row![
                            text(keybind_label(&self.draft.language, action))
                                .size(small)
                                .width(Length::FillPortion(5)),
                            text_input("", value)
                                .on_input(move |v| msg(Action::Keybind(i, v)))
                                .padding(5)
                                .style(move |theme, status| {
                                    let mut style =
                                        theme::text_input::primary(theme, status);
                                    if !ok {
                                        style.border.color =
                                            theme.styles().text.error.color;
                                        style.border.width = 1.0;
                                    }
                                    style
                                })
                                .width(Length::FillPortion(6)),
                            button(text("↺").size(small))
                                .padding([4, 8])
                                .style(|theme, status| {
                                    theme::button::secondary(theme, status, false)
                                })
                                .on_press(msg(Action::ResetKeybind(i))),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    );
                }
                list.into()
            }
        };

        let mut footer = row![Space::new().width(Length::Fill)]
            .spacing(8)
            .align_y(Alignment::Center);
        if let Some(error) = &self.error {
            footer = row![
                text(error.clone())
                    .size(small)
                    .style(theme::text::error)
                    .width(Length::Fill)
            ]
            .spacing(8)
            .align_y(Alignment::Center);
        }
        footer = footer
            .push(
                button(text(self.t("cancel")))
                    .padding([6, 16])
                    .style(|theme, status| {
                        theme::button::secondary(theme, status, false)
                    })
                    .on_press_maybe((!self.saving).then_some(Message::Cancel)),
            )
            .push(
                button(text(self.t("save")))
                    .padding([6, 20])
                    .style(|theme, status| {
                        theme::button::secondary(theme, status, true)
                    })
                    .on_press_maybe(
                        (!self.saving).then_some(msg(Action::Save)),
                    ),
            );

        let content = column![
            header,
            tabs,
            rule::horizontal(1),
            scrollable(container(body).padding([4, 12]))
                .height(Length::Fixed(420.0)),
            rule::horizontal(1),
            footer,
        ]
        .spacing(14);

        container(content)
            .width(680)
            .padding(22)
            .style(theme::container::tooltip)
            .into()
    }
}
