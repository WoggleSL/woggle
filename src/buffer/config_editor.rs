use std::ops::Range;

use data::Config;
use data::config::buffer::text_input::KeyBindings;
use data::config::scoutlink::ScoutLink;
use data::lists::ListKind;
use iced::widget::text::Wrapping;
use iced::widget::text::highlighter::Style;
use iced::widget::{
    self, Space, button, column, container, operation, row, rule, text,
    text_editor, text_input,
};
use iced::{Length, Task, highlighter, padding};

use crate::appearance::theme;
use crate::widget::{Element, text_editor_key_bindings, tooltip};
use crate::{Theme, font, icon};

#[derive(Debug, Clone)]
pub enum Message {
    Action(text_editor::Action),
    Save,
    Refresh,
    Kill(text_editor_key_bindings::Kill, bool),
    Indent(usize),
    OpenDirectory,
    OpenConfigFile,
    Saved(String, Result<(), String>),
    /// What was typed in the "find" box of a list.
    Find(String),
    FindNext,
    /// Load the built-in text of a list. It still has to be saved.
    ResetDefault,
}

/// What the pane edits: config.toml, or one list as plain text.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    Config,
    List(ListKind),
}

pub enum Event {
    ConfigSaved,
}

#[derive(Debug, Clone)]
struct Error {
    /// Single-line summary shown in the footer.
    message: String,
    /// Full rendered error shown on hover, when available.
    details: Option<String>,
    /// Zero-indexed line to mark in the editor, when available.
    line: Option<usize>,
}

impl Error {
    fn message(message: String) -> Self {
        Self {
            message,
            details: None,
            line: None,
        }
    }

    fn parse(error: &data::config::Error) -> Self {
        let data::config::Error::Parse(parse) = error else {
            return Self::message(error.to_string());
        };

        Self {
            message: match parse.line {
                Some(line) => format!("line {}: {}", line + 1, parse.message),
                None => parse.message.clone(),
            },
            details: Some(parse.details.clone()),
            line: parse.line,
        }
    }
}

#[derive(Debug)]
pub struct ConfigEditor {
    target: Target,
    title: String,
    /// Config name of the ScoutLink server, for lists inside its entry.
    server: String,
    issues: data::flags::Issues,
    find: String,
    id: widget::Id,
    content: text_editor::Content,
    saved_text: String,
    dirty: bool,
    error: Option<Error>,
}

impl Clone for ConfigEditor {
    fn clone(&self) -> Self {
        Self {
            target: self.target.clone(),
            title: self.title.clone(),
            server: self.server.clone(),
            issues: self.issues.clone(),
            find: self.find.clone(),
            id: self.id.clone(),
            content: text_editor::Content::with_text(&self.content.text()),
            saved_text: self.saved_text.clone(),
            dirty: self.dirty,
            error: self.error.clone(),
        }
    }
}

impl Default for ConfigEditor {
    fn default() -> Self {
        Self::new()
    }
}

impl ConfigEditor {
    pub fn new() -> Self {
        let (text, error) = read_config();

        Self {
            target: Target::Config,
            title: "Config Editor".to_owned(),
            server: String::new(),
            issues: data::flags::Issues::default(),
            find: String::new(),
            id: widget::Id::unique(),
            content: text_editor::Content::with_text(&text),
            saved_text: text,
            dirty: false,
            error,
        }
    }

    /// A pane that edits one list.
    pub fn list(kind: ListKind, scoutlink: &ScoutLink) -> Self {
        let server = scoutlink
            .servers
            .first()
            .cloned()
            .unwrap_or_else(|| "scoutlink".to_owned());
        let (text, error) = read_list(&kind, &server);
        let issues = kind.validate(&text);

        Self {
            title: scoutlink.list_title(&kind),
            target: Target::List(kind),
            server,
            issues,
            find: String::new(),
            id: widget::Id::unique(),
            content: text_editor::Content::with_text(&text),
            saved_text: text,
            dirty: false,
            error,
        }
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    /// The buffer this pane is stored as.
    pub fn internal(&self) -> data::buffer::Internal {
        match &self.target {
            Target::Config => data::buffer::Internal::ConfigEditor,
            Target::List(kind) => {
                data::buffer::Internal::ListEditor(kind.clone())
            }
        }
    }

    fn read(&self) -> (String, Option<Error>) {
        match &self.target {
            Target::Config => read_config(),
            Target::List(kind) => read_list(kind, &self.server),
        }
    }

    fn revalidate(&mut self) {
        if let Target::List(kind) = &self.target {
            self.issues = kind.validate(&self.content.text());
        }
    }

    /// Moves the cursor to the next line after the cursor that holds the
    /// find text, wrapping around at the end.
    fn find_next(&mut self) {
        let needle = self.find.trim().to_lowercase();
        if needle.is_empty() {
            return;
        }
        let count = self.content.line_count();
        let cursor = self.content.cursor().position;
        for step in 1..=count {
            let line = (cursor.line + step) % count;
            let Some(text) = self.content.line(line) else {
                continue;
            };
            if let Some(at) = text.text.to_lowercase().find(&needle) {
                let start = iced::advanced::text::Position { line, index: at };
                let end = iced::advanced::text::Position {
                    line,
                    index: at + needle.len(),
                };
                self.content.move_to(text_editor::Cursor {
                    position: end,
                    selection: Some(start),
                });
                return;
            }
        }
    }

    pub fn focus(&self) -> Task<Message> {
        let id = self.id.clone();

        operation::is_focused(id.clone()).then(move |is_focused| {
            if is_focused {
                Task::none()
            } else {
                operation::focus(id.clone())
            }
        })
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.dirty
    }

    fn is_dirty(&self) -> bool {
        self.content.text() != self.saved_text
    }

    pub fn config_reloaded(&mut self, error: Option<&data::config::Error>) {
        self.error = error.map(Error::parse);
    }

    fn move_cursor(&mut self, motion: text_editor::Motion) {
        let action = text_editor::Action::Move(motion);
        self.content.perform(action);
    }

    pub fn scroll_up_page(&mut self) {
        self.move_cursor(text_editor::Motion::PageUp);
    }

    pub fn scroll_down_page(&mut self) {
        self.move_cursor(text_editor::Motion::PageDown);
    }

    pub fn scroll_to_start(&mut self) {
        self.move_cursor(text_editor::Motion::DocumentStart);
    }

    pub fn scroll_to_end(&mut self) {
        self.move_cursor(text_editor::Motion::DocumentEnd);
    }

    pub fn update(
        &mut self,
        message: Message,
        config: &Config,
    ) -> (Task<Message>, Option<Event>) {
        match message {
            Message::Action(action) => {
                let is_edit = action.is_edit();

                if is_edit {
                    self.error = None;
                }

                self.content.perform(action);

                if is_edit {
                    self.dirty = self.is_dirty();
                    self.revalidate();
                }

                (Task::none(), None)
            }
            Message::Indent(n) => {
                self.content.perform(text_editor::Action::Edit(
                    text_editor::Edit::Paste(std::sync::Arc::new(
                        " ".repeat(n),
                    )),
                ));

                self.error = None;
                self.dirty = self.is_dirty();
                self.revalidate();

                (Task::none(), None)
            }
            Message::Kill(kill, save_to_clipboard) => {
                let task = text_editor_key_bindings::perform_kill(
                    &mut self.content,
                    kill,
                    save_to_clipboard,
                    config.buffer.text_input.kill_to_clipboard,
                );

                self.dirty = self.is_dirty();
                self.error = None;
                self.revalidate();

                (task, None)
            }
            Message::Refresh => {
                let (text, error) = self.read();

                self.content = text_editor::Content::with_text(&text);
                self.saved_text = text;
                self.dirty = false;
                self.error = error;
                self.revalidate();

                (Task::none(), None)
            }
            Message::Save => {
                let contents = self.content.text();
                let saved_text = contents.clone();

                if let Target::List(kind) = &self.target {
                    if let Some((line, reason)) = self.issues.invalid.first() {
                        self.error = Some(Error {
                            message: format!("line {}: {reason}", line + 1),
                            details: Some(reason.clone()),
                            line: Some(*line),
                        });

                        return (Task::none(), None);
                    }

                    let kind = kind.clone();
                    let server = self.server.clone();

                    return (
                        Task::perform(
                            async move {
                                tokio::task::spawn_blocking(move || {
                                    kind.save(
                                        &Config::path(),
                                        &server,
                                        &contents,
                                    )
                                })
                                .await
                                .map_err(|error| error.to_string())?
                            },
                            move |result| Message::Saved(saved_text, result),
                        ),
                        None,
                    );
                }

                (
                    Task::perform(
                        async move {
                            tokio::fs::write(Config::path(), contents)
                                .await
                                .map_err(|error| error.to_string())
                        },
                        move |result| Message::Saved(saved_text, result),
                    ),
                    None,
                )
            }
            Message::Find(find) => {
                self.find = find;

                (Task::none(), None)
            }
            Message::FindNext => {
                self.find_next();

                (Task::none(), None)
            }
            Message::ResetDefault => {
                if let Target::List(kind) = &self.target
                    && let Some(text) = kind.default_text()
                {
                    self.content = text_editor::Content::with_text(&text);
                    self.dirty = self.is_dirty();
                    self.error = None;
                    self.revalidate();
                }

                (Task::none(), None)
            }
            Message::OpenDirectory => {
                let _ = crate::open_url::open(Config::config_dir());

                (Task::none(), None)
            }
            Message::OpenConfigFile => {
                let _ = crate::open_url::open(Config::path());

                (Task::none(), None)
            }
            Message::Saved(saved_text, Ok(())) => {
                self.saved_text = saved_text;
                self.dirty = self.is_dirty();
                self.error = None;

                (Task::none(), Some(Event::ConfigSaved))
            }
            Message::Saved(_, Err(error)) => {
                self.error = Some(Error::message(error));

                (Task::none(), None)
            }
        }
    }
}

fn read_config() -> (String, Option<Error>) {
    match std::fs::read_to_string(Config::path()) {
        Ok(text) => (text, None),
        Err(error) => (String::new(), Some(Error::message(error.to_string()))),
    }
}

fn read_list(kind: &ListKind, server: &str) -> (String, Option<Error>) {
    match kind.load(&Config::path(), server) {
        Ok(text) => (text, None),
        Err(error) => (String::new(), Some(Error::message(error))),
    }
}

fn current_toml_section(
    content: &text_editor::Content,
    cursor_line: usize,
) -> Option<String> {
    content
        .lines()
        .take(cursor_line + 1)
        .filter_map(|line| {
            let line = line.text.trim();

            (line.starts_with('[')
                && line.ends_with(']')
                && !line.starts_with("[#"))
            .then(|| line.to_owned())
        })
        .last()
}

pub fn view<'a>(
    state: &'a ConfigEditor,
    config: &'a Config,
    theme: &'a Theme,
) -> Element<'a, Message> {
    let scoutlink = &config.scoutlink;
    let file_path = text(match &state.target {
        Target::Config => Config::path().display().to_string(),
        Target::List(kind) => match kind.file(&Config::config_dir()) {
            Some(file) => file.display().to_string(),
            None => format!(
                "{}  [{}]",
                Config::path().display(),
                kind.toml_path(&state.server)
                    .map_or_default(|path| path.join("."))
            ),
        },
    })
        .style(theme::text::secondary)
        .font_maybe(theme::font_style::secondary(theme).map(font::get));

    let cursor = state.content.cursor();
    let line = cursor.position.line + 1;
    let column =
        state
            .content
            .line(cursor.position.line)
            .map_or_default(|line| {
                unicode_segmentation::UnicodeSegmentation::graphemes(
                    &line.text[..cursor.position.index],
                    true,
                )
                .count()
            })
            + 1;
    let position = text(format!("{line}:{column}"))
        .style(theme::text::secondary)
        .font_maybe(theme::font_style::secondary(theme).map(font::get));

    let error_or_section = if let Some(error) = &state.error {
        tooltip(
            text(error.message.as_str())
                .style(theme::text::error)
                .font_maybe(theme::font_style::error(theme).map(font::get))
                .wrapping(Wrapping::None)
                .ellipsis(text::Ellipsis::End),
            error.details.as_deref(),
            tooltip::Position::Top,
            theme,
        )
    } else if let Target::List(_) = &state.target {
        let issues = &state.issues;
        let mut parts = vec![format!(
            "{} {}",
            issues.entries,
            scoutlink.t("list_entries")
        )];
        if !issues.duplicates.is_empty() {
            parts.push(format!(
                "{} {}",
                issues.duplicates.len(),
                scoutlink.t("list_duplicates")
            ));
        }
        if let Some((line, _)) = issues.invalid.first() {
            parts.push(format!(
                "{} {} ({} {})",
                issues.invalid.len(),
                scoutlink.t("list_invalid"),
                scoutlink.t("list_line"),
                line + 1
            ));
        }
        let reason = issues.invalid.first().map(|(_, reason)| reason.as_str());

        tooltip(
            text(parts.join(", "))
                .style(if !issues.invalid.is_empty() {
                    theme::text::error
                } else if !issues.duplicates.is_empty() {
                    theme::text::warning
                } else {
                    theme::text::secondary
                })
                .wrapping(Wrapping::None)
                .ellipsis(text::Ellipsis::End),
            reason,
            tooltip::Position::Top,
            theme,
        )
    } else {
        let section =
            current_toml_section(&state.content, cursor.position.line);

        text(section.unwrap_or_default())
            .style(theme::text::secondary)
            .font_maybe(theme::font_style::secondary(theme).map(font::get))
            .wrapping(Wrapping::None)
            .ellipsis(text::Ellipsis::End)
            .into()
    };

    let first_row = row![
        file_path,
        Space::new().width(Length::Fill),
        Space::new().width(Length::Fill),
        position,
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);

    let dirty_indicator: Element<'a, Message> = if state.dirty {
        tooltip(
            icon::dot().style(theme::text::tertiary).size(8),
            Some("Unsaved changes"),
            tooltip::Position::Top,
            theme,
        )
    } else {
        Space::new().into()
    };

    let second_row = row![
        error_or_section,
        Space::new().width(Length::Fill),
        container(dirty_indicator)
            .width(12)
            .align_x(iced::Alignment::Center),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);

    let info = column![first_row, second_row]
        .spacing(4)
        .padding(padding::bottom(6));

    let footer = container(
        column![container(rule::horizontal(1)).width(Length::Fill), info]
            .spacing(6),
    )
    .padding(padding::horizontal(4))
    .width(Length::Fill);

    let editor = text_editor(&state.content)
        .id(state.id.clone())
        .padding(8)
        .height(Length::Fill)
        .font(font::CODE.clone())
        .style(theme::text_editor::primary)
        .on_action(Message::Action)
        .key_binding(move |key_press| {
            if !key_press.is_focused {
                return None;
            }

            if matches!(
                config.buffer.text_input.key_bindings,
                KeyBindings::Emacs
            ) && let Some(binding) =
                text_editor_key_bindings::emacs(&key_press, |kill| {
                    text_editor::Binding::Custom(Message::Kill(kill, true))
                })
            {
                return Some(binding);
            }

            if let Some(binding) = text_editor_key_bindings::platform_kill(
                &key_press,
                state.content.selection().is_some(),
                |kill| text_editor::Binding::Custom(Message::Kill(kill, false)),
            ) {
                return Some(binding);
            }

            if matches!(
                key_press.key.as_ref(),
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Tab)
            ) && !key_press.modifiers.shift()
                && !key_press.modifiers.control()
                && !key_press.modifiers.alt()
                && !key_press.modifiers.logo()
            {
                return Some(match config.config_editor.indent {
                    data::config::config_editor::Indent::Tab => {
                        text_editor::Binding::Insert('\t')
                    }
                    data::config::config_editor::Indent::Spaces(n) => {
                        text_editor::Binding::Custom(Message::Indent(n))
                    }
                });
            }

            text_editor::Binding::from_key_press(key_press)
        })
        .highlight_with::<ConfigParser>(
            Settings {
                inner: highlighter::Settings {
                    token: "toml".to_owned(),
                },
                error_line: state.error.as_ref().and_then(|error| error.line),
                list: match &state.target {
                    Target::Config => None,
                    Target::List(kind) => Some(ListMode {
                        syntax: kind.has_syntax(),
                        duplicates: state.issues.duplicates.clone(),
                        invalid: state
                            .issues
                            .invalid
                            .iter()
                            .map(|(line, _)| *line)
                            .collect(),
                    }),
                },
            },
            config_highlight,
        );

    let content = if let Target::List(kind) = &state.target {
        let hint = text(if kind.has_syntax() {
            scoutlink.t("list_syntax")
        } else {
            scoutlink.t("list_plain")
        })
        .size(theme::TEXT_SIZE - 1.0)
        .style(theme::text::secondary)
        .font_maybe(theme::font_style::secondary(theme).map(font::get));

        let find = row![
            icon::search().width(12).height(12),
            text_input(scoutlink.t("list_find"), &state.find)
                .on_input(Message::Find)
                .on_submit(Message::FindNext)
                .padding(4)
                .width(Length::FillPortion(2)),
            button(text(scoutlink.t("list_next")))
                .padding([4, 12])
                .style(|theme, status| {
                    theme::button::secondary(theme, status, false)
                })
                .on_press(Message::FindNext),
            Space::new().width(Length::FillPortion(3)),
            button(text(scoutlink.t("list_reset")))
                .padding([4, 12])
                .style(|theme, status| {
                    theme::button::secondary(theme, status, false)
                })
                .on_press_maybe(
                    kind.default_text().map(|_| Message::ResetDefault)
                ),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);

        column![
            container(hint).padding([4, 8]),
            editor,
            container(find).padding([4, 8]),
            footer
        ]
        .spacing(1)
        .padding([2, 2])
    } else {
        column![editor, footer].spacing(1).padding([2, 2])
    };

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

#[derive(Debug, Clone, PartialEq)]
struct Settings {
    inner: highlighter::Settings,
    /// Zero-indexed line of a config parse error, marked as an error.
    error_line: Option<usize>,
    /// Set when the pane edits a list instead of config.toml.
    list: Option<ListMode>,
}

#[derive(Debug, Clone, PartialEq)]
struct ListMode {
    /// Word lists: `word # meaning !2` lines and `#` comments.
    syntax: bool,
    duplicates: Vec<usize>,
    invalid: Vec<usize>,
}

enum Code {
    Syntax(iced::Code),
    Error,
    List(ListCode),
}

#[derive(Debug, Clone, Copy)]
enum ListCode {
    /// Text without a colour of its own.
    Plain,
    Comment,
    Meaning,
    /// `word*` or `*word`
    Affix,
    Regex,
    Severity,
    Duplicate,
    Invalid,
}

/// Covers the whole line: what no part claims is plain text, so it is drawn
/// in the normal text colour.
fn fill_gaps(
    line: &str,
    mut parts: Vec<(Range<usize>, ListCode)>,
) -> Vec<(Range<usize>, ListCode)> {
    parts.sort_by_key(|(range, _)| range.start);

    let mut out = Vec::new();
    let mut at = 0;
    for (range, code) in parts {
        if range.start > at {
            out.push((at..range.start, ListCode::Plain));
        }
        at = at.max(range.end);
        out.push((range, code));
    }
    if at < line.len() {
        out.push((at..line.len(), ListCode::Plain));
    }

    out
}

/// The coloured parts of one line of a word list.
fn list_line(line: &str) -> Vec<(Range<usize>, ListCode)> {
    let trimmed = line.trim_start();
    if trimmed.starts_with('#') {
        return vec![(0..line.len(), ListCode::Comment)];
    }

    let mut out = Vec::new();
    let mut end = line.len();

    if let Some((rest, n)) = line.rsplit_once(" !")
        && matches!(n.trim(), "1" | "2" | "3")
    {
        out.push((rest.len()..line.len(), ListCode::Severity));
        end = rest.len();
    }
    if let Some(at) = line[..end].find(" # ") {
        out.push((at..end, ListCode::Meaning));
        end = at;
    }

    let word = line[..end].trim();
    if word.starts_with("re:") {
        out.push((0..end, ListCode::Regex));
    } else if word.starts_with('*') || word.ends_with('*') {
        out.push((0..end, ListCode::Affix));
    }

    out
}

// iced toml parser, with the config error lines.
struct ConfigParser {
    inner: highlighter::Parser,
    error_line: Option<usize>,
    list: Option<ListMode>,
    line: usize,
}

type ConfigCodeIterator<'a> =
    Box<dyn Iterator<Item = (Range<usize>, Code)> + 'a>;

impl ConfigParser {
    fn new(settings: &Settings) -> Self {
        Self {
            inner: highlighter::Parser::new(&settings.inner),
            error_line: settings.error_line,
            list: settings.list.clone(),
            line: 0,
        }
    }

    fn update(&mut self, settings: &Settings) {
        self.inner.update(&settings.inner);
        self.error_line = settings.error_line;
        self.list = settings.list.clone();
        // New settings restart the parser from the first line.
        self.line = 0;
    }

    fn change_line(&mut self, line: usize) {
        self.inner.change_line(line);
        self.line = line;
    }

    fn parse_line(&mut self, line: &str) -> ConfigCodeIterator<'_> {
        if let Some(list) = &self.list {
            let number = self.line;
            self.line += 1;

            let parts = if list.invalid.contains(&number) {
                vec![(0..line.len(), ListCode::Invalid)]
            } else if list.duplicates.contains(&number) {
                vec![(0..line.len(), ListCode::Duplicate)]
            } else if list.syntax {
                list_line(line)
            } else {
                Vec::new()
            };
            let parts = fill_gaps(line, parts);

            return Box::new(
                parts
                    .into_iter()
                    .filter(|(range, _)| range.start < range.end)
                    .map(|(range, code)| (range, Code::List(code))),
            );
        }

        self.line += 1;

        if Some(self.inner.current_line()) == self.error_line {
            self.inner.parse_line(line).for_each(drop);

            Box::new(std::iter::once((0..line.len(), Code::Error)))
        } else {
            Box::new(
                self.inner
                    .parse_line(line)
                    .map(|(range, code)| (range, Code::Syntax(code))),
            )
        }
    }

    fn current_line(&self) -> usize {
        if self.list.is_some() {
            self.line
        } else {
            self.inner.current_line()
        }
    }
}

impl text::Parser for ConfigParser {
    type Settings = Settings;
    type Output = Code;
    type Iterator<'a> = ConfigCodeIterator<'a>;

    fn new(settings: &Self::Settings) -> Self {
        Self::new(settings)
    }

    fn update(&mut self, new_settings: &Self::Settings) {
        self.update(new_settings);
    }

    fn change_line(&mut self, line: usize) {
        self.change_line(line);
    }

    fn parse_line(&mut self, line: &str) -> Self::Iterator<'_> {
        self.parse_line(line)
    }

    fn current_line(&self) -> usize {
        self.current_line()
    }
}

fn config_highlight(output: Code, theme: &Theme) -> Style {
    let background =
        data::appearance::theme::to_hsl(theme.styles().general.background);

    let syntax_theme = if background.lightness < 0.5 {
        iced::Theme::SolarizedDark
    } else {
        iced::Theme::SolarizedLight
    };

    match output {
        Code::Syntax(code) => code.highlight(&syntax_theme),
        Code::Error => Style {
            color: Some(theme.styles().text.error.color),
            style: None,
        },
        Code::List(code) => {
            let text = theme.styles().text;
            let color = match code {
                ListCode::Plain => text.primary.color,
                ListCode::Comment | ListCode::Meaning => text.secondary.color,
                ListCode::Affix => {
                    text.info.color.unwrap_or(text.primary.color)
                }
                ListCode::Regex => {
                    text.debug.color.unwrap_or(text.primary.color)
                }
                ListCode::Severity | ListCode::Duplicate => {
                    text.warning.color.unwrap_or(text.error.color)
                }
                ListCode::Invalid => text.error.color,
            };

            Style {
                color: Some(color),
                style: None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parser(syntax: bool) -> ConfigParser {
        ConfigParser::new(&Settings {
            inner: highlighter::Settings {
                token: "toml".to_owned(),
            },
            error_line: None,
            list: Some(ListMode {
                syntax,
                duplicates: vec![2],
                invalid: vec![],
            }),
        })
    }

    fn codes(
        parser: &mut ConfigParser,
        line: &str,
    ) -> Vec<(Range<usize>, &'static str)> {
        parser
            .parse_line(line)
            .map(|(range, code)| {
                let name = match code {
                    Code::List(ListCode::Plain) => "plain",
                    Code::List(ListCode::Comment) => "comment",
                    Code::List(ListCode::Meaning) => "meaning",
                    Code::List(ListCode::Affix) => "affix",
                    Code::List(ListCode::Regex) => "regex",
                    Code::List(ListCode::Severity) => "severity",
                    Code::List(ListCode::Duplicate) => "duplicate",
                    Code::List(ListCode::Invalid) => "invalid",
                    _ => "other",
                };
                (range, name)
            })
            .collect()
    }

    #[test]
    fn list_lines_are_covered_end_to_end() {
        let mut p = parser(true);

        assert_eq!(codes(&mut p, "# note"), vec![(0..6, "comment")]);
        assert_eq!(
            codes(&mut p, "dritt # shit !2"),
            vec![(0..5, "plain"), (5..12, "meaning"), (12..15, "severity")]
        );
        // The third line (index 2) is a duplicate.
        assert_eq!(codes(&mut p, "dritt"), vec![(0..5, "duplicate")]);
        assert_eq!(codes(&mut p, "fan*"), vec![(0..4, "affix")]);
        assert_eq!(p.current_line(), 4);
    }

    #[test]
    fn new_settings_restart_line_numbers() {
        let mut p = parser(true);

        codes(&mut p, "a");
        codes(&mut p, "b");
        // New settings (an edit marked line 2 as a duplicate) restart highlighting at the top.
        p.update(&Settings {
            inner: highlighter::Settings {
                token: "toml".to_owned(),
            },
            error_line: None,
            list: Some(ListMode {
                syntax: true,
                duplicates: vec![0],
                invalid: vec![],
            }),
        });

        assert_eq!(p.current_line(), 0);
        assert_eq!(codes(&mut p, "dritt"), vec![(0..5, "duplicate")]);
    }

    #[test]
    fn plain_lists_have_no_syntax_colours() {
        let mut p = parser(false);

        assert_eq!(codes(&mut p, "nora"), vec![(0..4, "plain")]);
    }
}
