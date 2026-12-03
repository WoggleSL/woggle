//! ScoutLink settings window (opened from the cog in the sidebar).
//!
//! Seven tabs grouped by what the person is trying to do. Each tab builds a
//! list of rows (see `rows`), which is also what the search box filters.

mod appearance;
mod autoreply;
mod connection;
mod flags;
mod keys;
pub use keys::CaptureEvent;
mod moderation;
mod ntfy;
mod rows;
mod themes;

use std::path::PathBuf;

use data::config::scoutlink::{self, Extra, KEYBOARD_ACTIONS, ScoutLink};
use data::{Config, config};
use iced::widget::{
    Space, button, column, container, row, rule, scrollable, svg, text,
    text_input,
};
use iced::{Alignment, Length, Task, alignment};

use super::{Event, Message};
use crate::widget::Element;
use crate::{Theme, font, icon, theme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Appearance,
    Moderation,
    Flags,
    Ntfy,
    AutoReply,
    Connection,
    Keyboard,
}

impl Tab {
    const ALL: [Tab; 7] = [
        Tab::Appearance,
        Tab::Moderation,
        Tab::Flags,
        Tab::Ntfy,
        Tab::AutoReply,
        Tab::Connection,
        Tab::Keyboard,
    ];

    fn label_key(self) -> &'static str {
        match self {
            Tab::Appearance => "tab_appearance",
            Tab::Moderation => "tab_moderation",
            Tab::Flags => "tab_flags",
            Tab::Ntfy => "tab_alerts",
            Tab::AutoReply => "autoreply",
            Tab::Connection => "connection",
            Tab::Keyboard => "tab_keys",
        }
    }
}

/// Longest autoreply cooldown the window accepts, in seconds.
const COOLDOWN_MAX: u64 = 86_400;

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
    Search(String),
    /// Which mode the theme cards change: true = dark.
    ThemeMode(bool),
    OpenThemeFolder,
    NtfyRandomTopic,
    NtfyAdvanced,
    NtfySelectCategories(bool),
    Cancel,
    KeepEditing,
    Discard,
    Nick(String),
    AltNicks(String),
    NewChannel(String),
    AddChannel,
    RemoveChannel(usize),
    ThemeDark(String),
    ThemeLight(String),
    FontSize(String),
    Timestamp(String),
    /// A key chip was clicked: start (or stop) listening for a combination.
    KeyCapture(usize),
    KeyEvent(keys::CaptureEvent),
    UnbindKey(usize),
    ResetKeybind(usize),
    ResetAllKeys,
    /// Give the combination to this row and take it from its other owner.
    KeySwap(usize, data::shortcut::KeyBind),
    KeyKeep,
    Save,
    Saved(Result<(), String>),
}

#[derive(Debug)]
pub struct Settings {
    logo: svg::Handle,
    path: PathBuf,
    draft: ScoutLink,
    tab: Tab,
    servers: String,
    exempt: String,
    cooldown: String,
    keybinds: Vec<keys::KeyRow>,
    kb_search: String,
    /// The row waiting for a key press, and the modifiers held so far.
    capture: Option<keys::Capture>,
    /// A captured combination another action already uses.
    clash: Option<keys::Clash>,
    /// The row whose last key press could not be used.
    kb_bad_key: Option<usize>,
    /// "Tilbakestill alle" waits for a second click.
    kb_reset_armed: bool,
    /// When the last capture ended, so the Escape that ended it does not
    /// also close the window.
    capture_ended: Option<std::time::Instant>,
    /// What the person typed in the search box at the top.
    search: String,
    /// Settings as they were when the window opened.
    original: ScoutLink,
    /// Servers, exempt nicks and cooldown as they were when it opened.
    original_text: [String; 3],
    /// Theme cards: every theme the app knows, built-in first.
    themes: Vec<themes::Card>,
    theme_dark_mode: bool,
    ntfy_advanced: bool,
    confirm_discard: bool,
    flag_category: usize,
    flag_language: String,
    flag_list: Vec<data::flags::Entry>,
    flag_new: String,
    flag_chan_new: String,
    ntfy_keyword_new: String,
    ntfy_chan_new: [String; 2],
    ntfy_test: Option<Result<(), String>>,
    /// Lists edited in this window, written on save.
    flag_edits:
        std::collections::BTreeMap<(usize, String), Vec<data::flags::Entry>>,
    extra: Extra,
    original_extra: Extra,
    new_channel: String,
    error: Option<String>,
    saving: bool,
}

impl Settings {
    pub fn new(config: &Config) -> Self {
        let draft = config.scoutlink.clone();
        let defaults = data::config::keys::Keyboard::default();
        let keybinds = KEYBOARD_ACTIONS
            .iter()
            .map(|(_, action)| {
                let current =
                    scoutlink::current_keybind(&config.keyboard, action);
                keys::KeyRow {
                    action,
                    original: current.clone(),
                    value: current,
                    default: scoutlink::current_keybind(&defaults, action),
                }
            })
            .collect();

        let path = Config::path();
        let server = draft
            .servers
            .first()
            .cloned()
            .unwrap_or_else(|| "scoutlink".to_string());
        let extra = Extra::load(&path, &server);

        let original_text = [
            draft.servers.join(", "),
            draft.autoreply.exempt.join(", "),
            draft.autoreply.cooldown.to_string(),
        ];

        let mut settings = Self {
            kb_search: String::new(),
            capture: None,
            clash: None,
            kb_bad_key: None,
            kb_reset_armed: false,
            capture_ended: None,
            search: String::new(),
            original: draft.clone(),
            original_text,
            themes: themes::cards(&config.appearance.all),
            theme_dark_mode: true,
            ntfy_advanced: false,
            confirm_discard: false,
            flag_category: 0,
            flag_language: draft
                .flags
                .languages
                .first()
                .cloned()
                .unwrap_or_else(|| "no".to_string()),
            flag_list: Vec::new(),
            flag_new: String::new(),
            flag_chan_new: String::new(),
            ntfy_keyword_new: String::new(),
            ntfy_chan_new: [String::new(), String::new()],
            ntfy_test: None,
            flag_edits: std::collections::BTreeMap::new(),
            original_extra: extra.clone(),
            extra,
            new_channel: String::new(),
            logo: svg::Handle::from_memory(
                include_bytes!("../../../assets/scoutlink-logo.svg").as_slice(),
            ),
            path,
            servers: draft.servers.join(", "),
            exempt: draft.autoreply.exempt.join(", "),
            cooldown: draft.autoreply.cooldown.to_string(),
            draft,
            tab: Tab::Appearance,
            keybinds,
            error: None,
            saving: false,
        };
        settings.load_flag_list();
        settings
    }

    fn t(&self, key: &str) -> &'static str {
        self.draft.t(key)
    }

    fn flag_dir(&self) -> std::path::PathBuf {
        self.path
            .parent()
            .map_or_default(std::path::Path::to_path_buf)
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

    /// One entry per edited setting, tagged with the tab it lives on.
    fn changes(&self) -> Vec<Tab> {
        let (d, o) = (&self.draft, &self.original);
        let (e, oe) = (&self.extra, &self.original_extra);
        let mut out = Vec::new();
        let mut note = |changed: bool, tab: Tab| {
            if changed {
                out.push(tab);
            }
        };

        note(d.language != o.language, Tab::Appearance);
        note(d.name_colour != o.name_colour, Tab::Appearance);
        note(
            d.show_woggle_colours != o.show_woggle_colours,
            Tab::Appearance,
        );
        note(d.sidebar_sections != o.sidebar_sections, Tab::Appearance);
        note(e.theme_dark != oe.theme_dark, Tab::Appearance);
        note(e.theme_light != oe.theme_light, Tab::Appearance);
        note(e.font_size != oe.font_size, Tab::Appearance);
        note(e.timestamp != oe.timestamp, Tab::Appearance);

        note(d.panel != o.panel, Tab::Moderation);
        note(d.only_when_op != o.only_when_op, Tab::Moderation);
        note(d.chanserv_all != o.chanserv_all, Tab::Moderation);
        note(d.nicklist_groups != o.nicklist_groups, Tab::Moderation);
        note(d.show_woggle != o.show_woggle, Tab::Moderation);

        note(d.flags != o.flags, Tab::Flags);
        note(!self.flag_edits.is_empty(), Tab::Flags);

        note(d.ntfy != o.ntfy, Tab::Ntfy);

        let (a, oa) = (&d.autoreply, &o.autoreply);
        note(a.enabled != oa.enabled, Tab::AutoReply);
        note(a.exempt_ops != oa.exempt_ops, Tab::AutoReply);
        note(a.exempt_ircops != oa.exempt_ircops, Tab::AutoReply);
        note(a.exempt_voiced != oa.exempt_voiced, Tab::AutoReply);
        note(a.lines != oa.lines, Tab::AutoReply);
        note(self.exempt != self.original_text[1], Tab::AutoReply);
        note(self.cooldown != self.original_text[2], Tab::AutoReply);

        note(self.servers != self.original_text[0], Tab::Connection);
        note(e.nickname != oe.nickname, Tab::Connection);
        note(e.alt_nicks != oe.alt_nicks, Tab::Connection);
        note(e.channels != oe.channels, Tab::Connection);

        for key in &self.keybinds {
            note(key.value != key.original, Tab::Keyboard);
        }
        out
    }

    pub fn is_dirty(&self) -> bool {
        !self.changes().is_empty()
    }

    /// The theme choice as it stands, for showing it before it is saved.
    fn theme_preview(&self) -> Event {
        Event::PreviewTheme {
            dark: self.extra.theme_dark.clone(),
            light: self.extra.theme_light.clone(),
        }
    }

    pub fn update(&mut self, action: Action) -> (Task<Message>, Option<Event>) {
        if !matches!(action, Action::ResetAllKeys) {
            self.kb_reset_armed = false;
        }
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
                let langs =
                    self.draft.flags.channels.entry(channel).or_default();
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
            Action::ThemeDark(v) => {
                if self.extra.theme_light.is_empty() {
                    self.extra.theme_light = "ferra".to_string();
                }
                self.extra.theme_dark = v;
                return (Task::none(), Some(self.theme_preview()));
            }
            Action::ThemeLight(v) => {
                if self.extra.theme_dark.is_empty() {
                    self.extra.theme_dark = "ferra".to_string();
                }
                self.extra.theme_light = v;
                return (Task::none(), Some(self.theme_preview()));
            }
            Action::ThemeMode(dark) => self.theme_dark_mode = dark,
            Action::OpenThemeFolder => {
                if let Some(dir) = self.path.parent().map(|p| p.join("themes"))
                {
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = crate::open_url::open(dir);
                }
            }
            Action::Search(v) => self.search = v,
            Action::NtfyRandomTopic => {
                self.draft.ntfy.topic = scoutlink::random_topic();
            }
            Action::NtfyAdvanced => self.ntfy_advanced = !self.ntfy_advanced,
            Action::NtfySelectCategories(all) => {
                let n = &mut self.draft.ntfy;
                n.categories = if all {
                    data::flags::CATEGORIES
                        .iter()
                        .chain(std::iter::once(&data::flags::LANGUAGE))
                        .chain(data::behaviour::CATEGORIES.iter())
                        .map(|c| (*c).to_string())
                        .collect()
                } else {
                    Vec::new()
                };
            }
            Action::Cancel => {
                if self.ignore_cancel() {
                    return (Task::none(), None);
                }
                if self.is_dirty() && !self.saving {
                    self.confirm_discard = true;
                } else {
                    return (Task::none(), Some(Event::CloseModal));
                }
            }
            Action::KeepEditing => self.confirm_discard = false,
            Action::Discard => {
                return (Task::none(), Some(Event::CloseModal));
            }
            Action::FontSize(v) => {
                if v.len() <= 2 && v.chars().all(|c| c.is_ascii_digit()) {
                    self.extra.font_size = v;
                }
            }
            Action::Timestamp(v) => self.extra.timestamp = v,
            Action::KeyCapture(i) => {
                self.start_capture(i);
                return (
                    iced::advanced::widget::operate(
                        iced::advanced::widget::operation::focusable::unfocus(),
                    ),
                    None,
                );
            }
            Action::KeyEvent(event) => self.key_event(event),
            Action::UnbindKey(i) => self.unbind_key(i),
            Action::ResetKeybind(i) => self.reset_key(i),
            Action::ResetAllKeys => self.reset_all_keys(),
            Action::KeySwap(i, key_bind) => self.swap_key(i, &key_bind),
            Action::KeyKeep => self.clash = None,
            Action::Save => {
                if self.saving {
                    return (Task::none(), None);
                }
                if self.key_conflict() {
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
                    self.error = Some(format!(
                        "{}: {format}",
                        self.t("invalid_timestamp")
                    ));
                    return (Task::none(), None);
                }
                let Ok(cooldown) = self.cooldown.trim().parse::<u64>() else {
                    self.error = Some(self.t("invalid_cooldown").to_string());
                    return (Task::none(), None);
                };
                if cooldown > COOLDOWN_MAX {
                    self.error = Some(self.t("invalid_cooldown").to_string());
                    return (Task::none(), None);
                }
                self.draft.servers = split(&self.servers);
                self.draft.autoreply.exempt = split(&self.exempt);
                self.draft.autoreply.cooldown = cooldown;
                self.draft.autoreply.lines.retain(|l| !l.trim().is_empty());

                let changed = self.changed_keybinds();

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
}

impl Settings {
    /// A switch row with its default marked. Callers add chips and `.into()`.
    fn switch<'a>(
        &'a self,
        theme: &'a Theme,
        title: &'a str,
        hint: Option<&'a str>,
        on: bool,
        which: Toggle,
        default_on: bool,
    ) -> crate::widget::switch::Switch<'a, Message> {
        let mut switch = crate::widget::switch::switch(title, on, theme)
            .default_chip(if default_on {
                self.t("badge_default_on")
            } else {
                self.t("badge_default_off")
            })
            .on_toggle(move |v| Message::ScoutLink(Action::Toggle(which, v)));
        if let Some(hint) = hint {
            switch = switch.hint(hint);
        }
        switch
    }

    fn toggle<'a>(
        &'a self,
        theme: &'a Theme,
        title: &'a str,
        hint: Option<&'a str>,
        on: bool,
        which: Toggle,
        default_on: bool,
    ) -> Element<'a, Message> {
        self.switch(theme, title, hint, on, which, default_on)
            .into()
    }

    fn tab_rows<'a>(
        &'a self,
        tab: Tab,
        theme: &'a Theme,
    ) -> Vec<rows::Row<'a>> {
        match tab {
            Tab::Appearance => self.appearance_rows(theme),
            Tab::Moderation => self.moderation_rows(theme),
            Tab::Flags => self.flags_rows(theme),
            Tab::Ntfy => self.ntfy_rows(theme),
            Tab::AutoReply => self.autoreply_rows(theme),
            Tab::Connection => self.connection_rows(theme),
            Tab::Keyboard => self.keyboard_rows(theme),
        }
    }

    /// The rows of the open tab, or the matches from every tab while the
    /// search box has text in it.
    fn body<'a>(&'a self, theme: &'a Theme) -> Element<'a, Message> {
        let needle = self.search.trim().to_lowercase();
        let mut body = column![].spacing(12);

        if needle.is_empty() {
            for row in self.tab_rows(self.tab, theme) {
                body = body.push(row.view);
            }
            return body.into();
        }

        let mut found = false;
        for tab in Tab::ALL {
            let mut first = true;
            for row in self.tab_rows(tab, theme) {
                if row.heading || !row.keys.contains(&needle) {
                    continue;
                }
                if first {
                    first = false;
                    body = body.push(
                        container(
                            text(self.t(tab.label_key()))
                                .size(theme::TEXT_SIZE + 1.0)
                                .style(theme::text::secondary),
                        )
                        .padding(iced::Padding::default().top(6)),
                    );
                }
                found = true;
                body = body.push(row.view);
            }
        }
        if !found {
            body = body.push(
                text(self.t("search_none")).style(theme::text::secondary),
            );
        }
        body.into()
    }

    pub fn view<'a>(
        &'a self,
        _font_config: &config::Font,
        theme: &'a Theme,
        window_height: f32,
    ) -> Element<'a, Message> {
        let msg = Message::ScoutLink;
        let small = theme::TEXT_SIZE - 1.0;
        let changes = self.changes();

        let header = row![
            svg(self.logo.clone()).width(36).height(36),
            column![
                text(self.t("settings"))
                    .size(theme::TEXT_SIZE + 4.0)
                    .style(theme::text::primary)
                    .font_maybe(
                        theme::font_style::primary(theme).map(font::get)
                    ),
                text("Red Scripts · ScoutLink Scandinavia")
                    .size(small)
                    .style(theme::text::secondary),
            ]
            .spacing(2),
            Space::new().width(Length::Fill),
            row![
                icon::search().width(13).height(13),
                text_input(self.t("search_settings"), &self.search)
                    .on_input(move |v| msg(Action::Search(v)))
                    .padding(6)
                    .width(220),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        let searching = !self.search.trim().is_empty();
        let tabs = row(Tab::ALL.iter().map(|tab| {
            let tab = *tab;
            let selected = self.tab == tab && !searching;
            let mut label = row![
                rows::tab_icon(tab),
                text(self.t(tab.label_key())).size(small),
            ]
            .spacing(6)
            .align_y(Alignment::Center);
            if changes.contains(&tab) {
                label = label.push(
                    icon::circle()
                        .width(6)
                        .height(6)
                        .style(theme::text::warning),
                );
            }
            button(
                container(label)
                    .align_x(alignment::Horizontal::Center)
                    .width(Length::Fill),
            )
            .padding([6, 6])
            .width(Length::Fill)
            .style(move |theme, status| {
                theme::button::tab(theme, status, selected)
            })
            .on_press(msg(Action::Tab(tab)))
            .into()
        }))
        .spacing(4);

        let footer = if self.confirm_discard {
            row![
                icon::warning()
                    .width(14)
                    .height(14)
                    .style(theme::text::warning),
                text(self.t("discard_q"))
                    .style(theme::text::primary)
                    .width(Length::Fill),
                button(text(self.t("keep_editing")))
                    .padding([theme::SPACE_S, 20.0])
                    .style(theme::button::action_secondary)
                    .on_press(msg(Action::KeepEditing)),
                button(text(self.t("discard")))
                    .padding([theme::SPACE_S, 20.0])
                    .style(theme::button::action_danger)
                    .on_press(msg(Action::Discard)),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        } else {
            let status: Element<'a, Message> = if let Some(error) = &self.error
            {
                text(error.clone())
                    .size(small)
                    .style(theme::text::error)
                    .into()
            } else if self.key_conflict() {
                row![
                    icon::warning()
                        .width(13)
                        .height(13)
                        .style(theme::text::error),
                    text(self.t("kb_conflict_footer"))
                        .size(small)
                        .style(theme::text::error),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .into()
            } else if changes.is_empty() {
                Space::new().into()
            } else {
                row![
                    icon::circle()
                        .width(8)
                        .height(8)
                        .style(theme::text::warning),
                    text(format!(
                        "{} {}",
                        changes.len(),
                        if changes.len() == 1 {
                            self.t("unsaved_one")
                        } else {
                            self.t("unsaved")
                        }
                    ))
                    .size(small)
                    .style(theme::text::secondary),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .into()
            };
            row![
                container(status).width(Length::Fill),
                button(text(self.t("cancel")))
                    .padding([theme::SPACE_S, 20.0])
                    .style(theme::button::action_secondary)
                    .on_press_maybe(
                        (!self.saving).then_some(msg(Action::Cancel))
                    ),
                button(text(self.t("save")))
                    .padding([theme::SPACE_S, 20.0])
                    .style(theme::button::action_primary)
                    .on_press_maybe(
                        (!self.saving && !self.key_conflict())
                            .then_some(msg(Action::Save)),
                    ),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        };

        // The modal may use up to 80% of the window; the rest is header,
        // tabs, footer and padding.
        let body_height = (window_height * 0.8 - 240.0).clamp(240.0, 760.0);

        let content = column![
            header,
            tabs,
            rule::horizontal(1),
            scrollable(container(self.body(theme)).padding([4, 12]))
                .height(Length::Fixed(body_height)),
            rule::horizontal(1),
            footer,
        ]
        .spacing(14);

        container(content)
            .width(780)
            .padding(theme::MODAL_PADDING)
            .style(theme::container::card)
            .into()
    }
}
