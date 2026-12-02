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
    Flags,
    Ntfy,
    Connection,
    AutoReply,
    Keyboard,
}

#[derive(Debug, Clone, Copy)]
pub enum Toggle {
    Panel,
    ChanServAll,
    OnlyWhenOp,
    NicklistGroups,
    SidebarSections,
    ShowWoggle,
    ShowColours,
    FlagsEnabled,
    NtfyEnabled,
    NtfyMentions,
    AutoReply,
    ExemptOps,
    ExemptIrcops,
    ExemptVoiced,
}

#[derive(Debug, Clone)]
pub enum Action {
    Tab(Tab),
    Language(String),
    NameColour(String),
    Toggle(Toggle, bool),
    Servers(String),
    Exempt(String),
    Cooldown(String),
    Line(usize, String),
    AddLine,
    RemoveLine(usize),
    FlagLanguage(String),
    FlagBehaviour(String),
    FlagCategory(usize),
    FlagListLanguage(String),
    FlagEntry(usize, String),
    FlagMeaning(usize, String),
    FlagSeverity(usize, u8),
    FlagChanLang(String, String),
    FlagChanNew(String),
    FlagChanAdd,
    FlagChanRemove(String),
    FlagNew(String),
    FlagAdd,
    FlagRemove(usize),
    FlagReset,
    NtfyUrl(String),
    NtfyTopic(String),
    NtfyToken(String),
    NtfyCategory(String, bool),
    NtfyKeywordNew(String),
    NtfyKeywordAdd,
    NtfyKeywordRemove(usize),
    NtfyMode(bool, scoutlink::FilterMode),
    NtfyChanNew(bool, String),
    NtfyChanAdd(bool),
    NtfyChanRemove(bool, usize),
    NtfyTest,
    NtfyTested(Result<(), String>),
    KbSearch(String),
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
    kb_search: String,
    flag_category: usize,
    flag_language: String,
    flag_list: Vec<data::flags::Entry>,
    flag_new: String,
    flag_chan_new: String,
    ntfy_keyword_new: String,
    ntfy_chan_new: [String; 2],
    ntfy_test: Option<Result<(), String>>,
    /// Lists edited in this window, written on save.
    flag_edits: std::collections::BTreeMap<(usize, String), Vec<data::flags::Entry>>,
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
            kb_search: String::new(),
            flag_category: 0,
            flag_language: draft.flags.languages.first().cloned().unwrap_or_else(|| "no".to_string()),
            flag_list: Vec::new(),
            flag_new: String::new(),
            flag_chan_new: String::new(),
            ntfy_keyword_new: String::new(),
            ntfy_chan_new: [String::new(), String::new()],
            ntfy_test: None,
            flag_edits: std::collections::BTreeMap::new(),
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

    fn flag_dir(&self) -> std::path::PathBuf {
        self.path
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_default()
    }

    fn load_flag_list(&mut self) {
        let key = (self.flag_category, self.flag_language.clone());
        self.flag_list = match self.flag_edits.get(&key) {
            Some(list) => list.clone(),
            None => data::flags::list(
                &self.flag_dir(),
                data::flags::CATEGORIES[self.flag_category],
                &self.flag_language,
            ),
        };
    }

    fn store_flag_list(&mut self) {
        self.flag_edits.insert(
            (self.flag_category, self.flag_language.clone()),
            self.flag_list.clone(),
        );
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
            Action::Tab(tab) => {
                self.tab = tab;
                if tab == Tab::Flags && self.flag_list.is_empty() {
                    self.load_flag_list();
                }
            }
            Action::Language(language) => self.draft.language = language,
            Action::NameColour(value) => self.draft.name_colour = value,
            Action::Toggle(which, on) => match which {
                Toggle::Panel => self.draft.panel = on,
                Toggle::ChanServAll => self.draft.chanserv_all = on,
                Toggle::OnlyWhenOp => self.draft.only_when_op = on,
                Toggle::NicklistGroups => self.draft.nicklist_groups = on,
                Toggle::SidebarSections => self.draft.sidebar_sections = on,
                Toggle::ShowWoggle => self.draft.show_woggle = on,
                Toggle::ShowColours => self.draft.show_woggle_colours = on,
                Toggle::FlagsEnabled => self.draft.flags.enabled = on,
                Toggle::NtfyEnabled => self.draft.ntfy.enabled = on,
                Toggle::NtfyMentions => self.draft.ntfy.mentions = on,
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
            Action::FlagLanguage(code) => {
                let l = &mut self.draft.flags.languages;
                if let Some(i) = l.iter().position(|c| *c == code) {
                    l.remove(i);
                } else {
                    l.push(code);
                }
            }
            Action::FlagBehaviour(name) => {
                let l = &mut self.draft.flags.behaviour;
                if let Some(i) = l.iter().position(|c| *c == name) {
                    l.remove(i);
                } else {
                    l.push(name);
                }
            }
            Action::FlagCategory(i) => {
                self.flag_category = i;
                self.load_flag_list();
            }
            Action::FlagListLanguage(code) => {
                self.flag_language = code;
                self.load_flag_list();
            }
            Action::FlagEntry(i, v) => {
                if let Some(e) = self.flag_list.get_mut(i) {
                    e.word = v;
                }
                self.store_flag_list();
            }
            Action::FlagMeaning(i, v) => {
                if let Some(e) = self.flag_list.get_mut(i) {
                    e.meaning = v;
                }
                self.store_flag_list();
            }
            Action::FlagSeverity(i, n) => {
                let default = data::flags::category_severity(
                    data::flags::CATEGORIES[self.flag_category],
                );
                if let Some(e) = self.flag_list.get_mut(i) {
                    e.severity = if n == default { 0 } else { n };
                }
                self.store_flag_list();
            }
            Action::FlagChanLang(channel, code) => {
                let langs = self
                    .draft
                    .flags
                    .channels
                    .entry(channel)
                    .or_default();
                if let Some(i) = langs.iter().position(|c| *c == code) {
                    langs.remove(i);
                } else {
                    langs.push(code);
                }
            }
            Action::NtfyUrl(v) => self.draft.ntfy.url = v,
            Action::NtfyTopic(v) => self.draft.ntfy.topic = v,
            Action::NtfyToken(v) => self.draft.ntfy.token = v,
            Action::NtfyCategory(cat, on) => {
                let list = &mut self.draft.ntfy.categories;
                list.retain(|c| *c != cat);
                if on {
                    list.push(cat);
                }
            }
            Action::NtfyKeywordNew(v) => self.ntfy_keyword_new = v,
            Action::NtfyKeywordAdd => {
                let word = self.ntfy_keyword_new.trim().to_string();
                if !word.is_empty()
                    && !self
                        .draft
                        .ntfy
                        .keywords
                        .iter()
                        .any(|k| k.eq_ignore_ascii_case(&word))
                {
                    self.draft.ntfy.keywords.push(word);
                }
                self.ntfy_keyword_new.clear();
            }
            Action::NtfyKeywordRemove(i) => {
                if i < self.draft.ntfy.keywords.len() {
                    self.draft.ntfy.keywords.remove(i);
                }
            }
            Action::NtfyMode(mention, mode) => {
                let n = &mut self.draft.ntfy;
                if mention {
                    n.mention_filter.mode = mode;
                } else {
                    n.flag_filter.mode = mode;
                }
            }
            Action::NtfyChanNew(mention, v) => {
                self.ntfy_chan_new[usize::from(mention)] = v;
            }
            Action::NtfyChanAdd(mention) => {
                let new = &mut self.ntfy_chan_new[usize::from(mention)];
                let name = new.trim().to_lowercase();
                if !name.is_empty() {
                    let name = if name.starts_with(['#', '&', '+', '!']) {
                        name
                    } else {
                        format!("#{name}")
                    };
                    let n = &mut self.draft.ntfy;
                    let list = if mention {
                        &mut n.mention_filter.channels
                    } else {
                        &mut n.flag_filter.channels
                    };
                    if !list.contains(&name) {
                        list.push(name);
                    }
                    new.clear();
                }
            }
            Action::NtfyChanRemove(mention, i) => {
                let n = &mut self.draft.ntfy;
                let list = if mention {
                    &mut n.mention_filter.channels
                } else {
                    &mut n.flag_filter.channels
                };
                if i < list.len() {
                    list.remove(i);
                }
            }
            Action::NtfyTest => {
                self.ntfy_test = None;
                let n = &self.draft.ntfy;
                let (url, topic, token) =
                    (n.url.clone(), n.topic.clone(), n.token.clone());
                return (
                    Task::perform(
                        data::ntfy::send_test(url, topic, token),
                        |r| Message::ScoutLink(Action::NtfyTested(r)),
                    ),
                    None,
                );
            }
            Action::NtfyTested(result) => self.ntfy_test = Some(result),
            Action::FlagChanNew(v) => self.flag_chan_new = v,
            Action::FlagChanAdd => {
                let name = self.flag_chan_new.trim().to_lowercase();
                if !name.is_empty() {
                    let name = if name.starts_with(['#', '&', '+', '!']) {
                        name
                    } else {
                        format!("#{name}")
                    };
                    self.draft.flags.channels.entry(name).or_default();
                    self.flag_chan_new.clear();
                }
            }
            Action::FlagChanRemove(channel) => {
                self.draft.flags.channels.remove(&channel);
            }
            Action::FlagNew(v) => self.flag_new = v,
            Action::FlagAdd => {
                let v = self.flag_new.trim().to_lowercase();
                if !v.is_empty() {
                    self.flag_list.insert(
                        0,
                        data::flags::Entry {
                            word: v,
                            ..Default::default()
                        },
                    );
                    self.flag_new.clear();
                    self.store_flag_list();
                }
            }
            Action::FlagRemove(i) => {
                if i < self.flag_list.len() {
                    self.flag_list.remove(i);
                    self.store_flag_list();
                }
            }
            Action::FlagReset => {
                let cat = data::flags::CATEGORIES[self.flag_category];
                if let Some(dir) = self.path.parent() {
                    data::flags::reset_list(dir, cat, &self.flag_language);
                }
                self.flag_edits
                    .remove(&(self.flag_category, self.flag_language.clone()));
                self.load_flag_list();
            }
            Action::KbSearch(v) => self.kb_search = v,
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
                let size = self.extra.font_size.trim();
                if self.extra.font_size != self.original_extra.font_size
                    && !size.is_empty()
                    && scoutlink::parse_font_size(size).is_none()
                {
                    self.error = Some(self.t("invalid_font_size").to_string());
                    return (Task::none(), None);
                }
                let format = self.extra.timestamp.trim();
                if self.extra.timestamp != self.original_extra.timestamp
                    && !format.is_empty()
                    && !scoutlink::valid_timestamp(format)
                {
                    self.error =
                        Some(format!("{}: {format}", self.t("invalid_timestamp")));
                    return (Task::none(), None);
                }
                let Ok(cooldown) = self.cooldown.trim().parse::<u64>() else {
                    self.error = Some(self.t("invalid_cooldown").to_string());
                    return (Task::none(), None);
                };
                self.draft.servers = split(&self.servers);
                self.draft.autoreply.exempt = split(&self.exempt);
                self.draft.autoreply.cooldown = cooldown;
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
                if let Some(dir) = self.path.parent() {
                    for ((cat, lang), list) in &self.flag_edits {
                        let name = data::flags::CATEGORIES[*cat];
                        if let Err(e) =
                            data::flags::save_list(dir, name, lang, list)
                        {
                            self.error = Some(e);
                            self.saving = false;
                            return (Task::none(), None);
                        }
                    }
                }
                self.flag_edits.clear();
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
            tab(self.t("flags_tab"), Tab::Flags),
            tab(self.t("ntfy_tab"), Tab::Ntfy),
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
            Tab::Flags => {
                let chip = |label: String, selected: bool, a: Action| {
                    button(text(label).size(small))
                        .padding([4, 10])
                        .style(move |theme, status| {
                            theme::button::secondary(theme, status, selected)
                        })
                        .on_press(msg(a))
                };
                let mut langs = row![].spacing(6);
                let mut list_langs = row![].spacing(6);
                for (code, name) in LANGUAGES {
                    langs = langs.push(chip(
                        name.to_string(),
                        self.draft.flags.languages.iter().any(|c| c == code),
                        Action::FlagLanguage(code.to_string()),
                    ));
                    list_langs = list_langs.push(chip(
                        code.to_uppercase(),
                        self.flag_language == code,
                        Action::FlagListLanguage(code.to_string()),
                    ));
                }
                let mut behaviours = row![].spacing(6);
                for name in data::behaviour::CATEGORIES {
                    behaviours = behaviours.push(chip(
                        self.draft.flag_label(name).to_string(),
                        self.draft.flags.behaviour.iter().any(|c| c == name),
                        Action::FlagBehaviour(name.to_string()),
                    ));
                }
                let mut cats = row![].spacing(6);
                for (i, cat) in data::flags::CATEGORIES.iter().enumerate() {
                    cats = cats.push(chip(
                        self.draft.flag_label(cat).to_string(),
                        self.flag_category == i,
                        Action::FlagCategory(i),
                    ));
                }
                let cat = data::flags::CATEGORIES[self.flag_category];
                let local = data::flags::has_local(
                    &self.flag_dir(),
                    cat,
                    &self.flag_language,
                ) || self
                    .flag_edits
                    .contains_key(&(self.flag_category, self.flag_language.clone()));
                let mut entries = column![].spacing(4);
                let default_severity = data::flags::category_severity(cat);
                for (i, item) in self.flag_list.iter().enumerate() {
                    let (entry, meaning) = (&item.word, &item.meaning);
                    let effective = if item.severity == 0 {
                        default_severity
                    } else {
                        item.severity
                    };
                    entries = entries.push(
                        row![
                            text_input("", entry)
                                .on_input(move |v| msg(Action::FlagEntry(i, v)))
                                .padding(4)
                                .width(Length::FillPortion(3)),
                            text_input("EN", meaning)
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
                                            theme::button::tinted(
                                                theme, status, color,
                                            )
                                        }
                                    })
                                    .on_press(msg(Action::FlagSeverity(i, n)))
                                    .into()
                            }))
                            .spacing(2),
                            button(text("✕").size(small))
                                .padding([3, 8])
                                .style(|theme, status| {
                                    theme::button::secondary(theme, status, false)
                                })
                                .on_press(msg(Action::FlagRemove(i))),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    );
                }
                let mut chan_rows = column![].spacing(4);
                for (channel, allowed) in &self.draft.flags.channels {
                    let mut r = row![
                        text(channel.clone()).size(small).width(110)
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center);
                    for (code, _) in LANGUAGES {
                        let c = channel.clone();
                        r = r.push(chip(
                            code.to_uppercase(),
                            allowed.iter().any(|a| a == code),
                            Action::FlagChanLang(c, code.to_string()),
                        ));
                    }
                    r = r.push(
                        button(text("✕").size(small))
                            .padding([3, 8])
                            .style(|theme, status| {
                                theme::button::secondary(theme, status, false)
                            })
                            .on_press(msg(Action::FlagChanRemove(
                                channel.clone(),
                            ))),
                    );
                    chan_rows = chan_rows.push(r);
                }
                let chan_add = row![
                    text_input("#norge", &self.flag_chan_new)
                        .on_input(move |v| msg(Action::FlagChanNew(v)))
                        .on_submit(msg(Action::FlagChanAdd))
                        .padding(5)
                        .width(Length::Fill),
                    button(text(self.t("flags_add")))
                        .padding([5, 14])
                        .style(|theme, status| {
                            theme::button::secondary(theme, status, false)
                        })
                        .on_press(msg(Action::FlagChanAdd)),
                ]
                .spacing(6);
                column![
                    toggle(
                        self.draft.flags.enabled,
                        Toggle::FlagsEnabled,
                        self.t("flags_enabled")
                    ),
                    label(self.t("flags_hint")),
                    Space::new().height(6),
                    label(self.t("flags_languages")),
                    langs.wrap().vertical_spacing(6),
                    Space::new().height(6),
                    label(self.t("flags_channels")),
                    chan_rows,
                    chan_add,
                    Space::new().height(6),
                    label(self.t("flags_behaviour")),
                    behaviours.wrap().vertical_spacing(6),
                    Space::new().height(6),
                    label(self.t("flags_categories")),
                    cats.wrap().vertical_spacing(6),
                    list_langs,
                    row![
                        text_input("", &self.flag_new)
                            .on_input(move |v| msg(Action::FlagNew(v)))
                            .on_submit(msg(Action::FlagAdd))
                            .padding(5)
                            .width(Length::Fill),
                        button(text(self.t("flags_add")))
                            .padding([5, 14])
                            .style(|theme, status| {
                                theme::button::secondary(theme, status, false)
                            })
                            .on_press(msg(Action::FlagAdd)),
                        button(text(self.t("flags_reset")).size(small))
                            .padding([5, 10])
                            .style(|theme, status| {
                                theme::button::secondary(theme, status, false)
                            })
                            .on_press_maybe(local.then_some(msg(Action::FlagReset))),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                    label(if local {
                        self.t("flags_local")
                    } else {
                        self.t("flags_builtin")
                    }),
                    scrollable(container(entries).padding([0, 8]))
                        .height(Length::Fixed(190.0)),
                ]
                .spacing(8)
                .into()
            }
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
                        self.draft.chanserv_all,
                        Toggle::ChanServAll,
                        self.t("chanserv_all")
                    ),
                    text(self.t("chanserv_all_hint"))
                        .size(12)
                        .style(theme::text::secondary),
                    toggle(
                        self.draft.show_woggle,
                        Toggle::ShowWoggle,
                        self.t("show_woggle")
                    ),
                    text(self.t("show_woggle_hint"))
                        .size(12)
                        .style(theme::text::secondary),
                    Space::new().height(6),
                    label(data::woggle_ctcp::tr(&self.draft.language, "name_colour")),
                    {
                        let lang = self.draft.language.clone();
                        let current = data::woggle_ctcp::normalize_hex(
                            &self.draft.name_colour,
                        );
                        let mut swatches = row![].spacing(4).align_y(
                            iced::Alignment::Center,
                        );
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
                                    .on_press(msg(Action::NameColour(
                                        hex.to_string(),
                                    ))),
                            );
                        }
                        swatches = swatches
                            .push(
                                text_input("#rrggbb", &self.draft.name_colour)
                                    .on_input(move |v| msg(Action::NameColour(v)))
                                    .padding(4)
                                    .width(90),
                            )
                            .push(
                                button(text(data::woggle_ctcp::tr(&lang, "no_colour")))
                                    .padding([4, 8])
                                    .style(move |theme, status| {
                                        theme::button::secondary(
                                            theme,
                                            status,
                                            current.is_none(),
                                        )
                                    })
                                    .on_press(msg(Action::NameColour(
                                        String::new(),
                                    ))),
                            );
                        swatches
                    },
                    text(data::woggle_ctcp::tr(&self.draft.language, "name_colour_hint"))
                        .size(12)
                        .style(theme::text::secondary),
                    toggle(
                        self.draft.show_woggle_colours,
                        Toggle::ShowColours,
                        data::woggle_ctcp::tr(&self.draft.language, "show_colours"),
                    ),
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
            Tab::Ntfy => {
                let n = &self.draft.ntfy;
                let chip = |label: String, selected: bool, a: Action| {
                    button(text(label).size(small))
                        .padding([4, 10])
                        .style(move |theme, status| {
                            theme::button::secondary(theme, status, selected)
                        })
                        .on_press(msg(a))
                };
                let remove = |a: Action| {
                    button(text("✕"))
                        .padding([3, 9])
                        .style(|theme, status| {
                            theme::button::secondary(theme, status, false)
                        })
                        .on_press(msg(a))
                };
                let add_btn = |a: Action| {
                    button(text(self.t("flags_add")))
                        .padding([5, 14])
                        .style(|theme, status| {
                            theme::button::secondary(theme, status, false)
                        })
                        .on_press(msg(a))
                };
                let mut cats = row![].spacing(6);
                for cat in data::flags::CATEGORIES
                    .iter()
                    .chain(std::iter::once(&data::flags::LANGUAGE))
                    .chain(data::behaviour::CATEGORIES.iter())
                {
                    cats = cats.push(chip(
                        self.draft.flag_label(cat).to_string(),
                        n.categories.iter().any(|c| c == cat),
                        Action::NtfyCategory(
                            (*cat).to_string(),
                            !n.categories.iter().any(|c| c == cat),
                        ),
                    ));
                }
                let mut keywords = column![].spacing(4);
                for (i, k) in n.keywords.iter().enumerate() {
                    keywords = keywords.push(
                        row![
                            text(k.clone()).width(Length::Fill),
                            remove(Action::NtfyKeywordRemove(i)),
                        ]
                        .align_y(Alignment::Center),
                    );
                }
                let filter = |mention: bool,
                              title: &'static str|
                 -> Element<'a, Message> {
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
                                remove(Action::NtfyChanRemove(mention, i)),
                            ]
                            .align_y(Alignment::Center),
                        );
                    }
                    column![
                        label(title),
                        row![
                            chip(
                                self.t("ntfy_blacklist").to_string(),
                                f.mode == scoutlink::FilterMode::Blacklist,
                                Action::NtfyMode(
                                    mention,
                                    scoutlink::FilterMode::Blacklist
                                ),
                            ),
                            chip(
                                self.t("ntfy_whitelist").to_string(),
                                f.mode == scoutlink::FilterMode::Whitelist,
                                Action::NtfyMode(
                                    mention,
                                    scoutlink::FilterMode::Whitelist
                                ),
                            ),
                        ]
                        .spacing(6),
                        list,
                        row![
                            text_input(
                                "#channel",
                                &self.ntfy_chan_new[usize::from(mention)]
                            )
                            .on_input(move |v| msg(Action::NtfyChanNew(
                                mention, v
                            )))
                            .on_submit(msg(Action::NtfyChanAdd(mention)))
                            .padding(5)
                            .width(Length::Fill),
                            add_btn(Action::NtfyChanAdd(mention)),
                        ]
                        .spacing(6),
                    ]
                    .spacing(6)
                    .into()
                };
                let mut status = column![].spacing(4);
                if let Some(result) = &self.ntfy_test {
                    status = status.push(
                        text(match result {
                            Ok(()) => self.t("ntfy_test_ok").to_string(),
                            Err(e) => format!("{}: {e}", self.t("ntfy_error")),
                        })
                        .size(small),
                    );
                }
                if let Some(e) = data::ntfy::last_error() {
                    status = status.push(
                        text(format!("{}: {e}", self.t("ntfy_error")))
                            .size(small),
                    );
                }
                column![
                    toggle(n.enabled, Toggle::NtfyEnabled, self.t("ntfy_enabled")),
                    label(self.t("ntfy_hint")),
                    label(self.t("ntfy_url")),
                    text_input("https://ntfy.sh", &n.url)
                        .on_input(move |v| msg(Action::NtfyUrl(v)))
                        .padding(6),
                    label(self.t("ntfy_topic")),
                    text_input("", &n.topic)
                        .on_input(move |v| msg(Action::NtfyTopic(v)))
                        .padding(6),
                    label(self.t("ntfy_token")),
                    text_input("", &n.token)
                        .secure(true)
                        .on_input(move |v| msg(Action::NtfyToken(v)))
                        .padding(6),
                    button(text(self.t("ntfy_test"))).padding([5, 14]).style(|theme, status| theme::button::secondary(theme, status, false)).on_press(msg(Action::NtfyTest)),
                    status,
                    Space::new().height(6),
                    label(self.t("ntfy_categories")),
                    cats.wrap().vertical_spacing(6),
                    toggle(
                        n.mentions,
                        Toggle::NtfyMentions,
                        self.t("ntfy_mentions")
                    ),
                    label(self.t("ntfy_keywords")),
                    keywords,
                    row![
                        text_input("", &self.ntfy_keyword_new)
                            .on_input(move |v| msg(Action::NtfyKeywordNew(v)))
                            .on_submit(msg(Action::NtfyKeywordAdd))
                            .padding(5)
                            .width(Length::Fill),
                        add_btn(Action::NtfyKeywordAdd),
                    ]
                    .spacing(6),
                    Space::new().height(6),
                    filter(false, self.t("ntfy_flag_filter")),
                    filter(true, self.t("ntfy_mention_filter")),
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
                let mut list = column![
                    label(self.t("keyboard_help")),
                    text_input(self.t("kb_search"), &self.kb_search)
                        .on_input(move |v| msg(Action::KbSearch(v)))
                        .padding(6),
                ]
                .spacing(6);
                let needle = self.kb_search.trim().to_lowercase();
                let mut shown_group = "";
                for (i, (action, value, original)) in self.keybinds.iter().enumerate() {
                    let ok = value == original
                        || value.trim().is_empty()
                        || scoutlink::valid_keybind(value);
                    let group = KEYBOARD_ACTIONS[i].0;
                    let label_text = keybind_label(&self.draft.language, action);
                    if !needle.is_empty()
                        && !label_text.to_lowercase().contains(&needle)
                        && !value.to_lowercase().contains(&needle)
                    {
                        continue;
                    }
                    if shown_group != group {
                        shown_group = group;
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
