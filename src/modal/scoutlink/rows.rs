//! Building blocks shared by the settings tabs.
//!
//! A tab is a list of rows. Search keeps the rows whose label or hint
//! contains what was typed, from every tab.

use iced::Alignment;
use iced::widget::{button, container, row, text};

use super::{Action, Tab};
use crate::modal::Message;
use crate::widget::Element;
use crate::{Theme, font, icon, theme};

pub struct Row<'a> {
    /// Lower-case label and hint text the search looks through.
    pub keys: String,
    pub heading: bool,
    pub view: Element<'a, Message>,
}

pub struct Rows<'a> {
    items: Vec<Row<'a>>,
    theme: &'a Theme,
}

impl<'a> Rows<'a> {
    pub fn new(theme: &'a Theme) -> Self {
        Self {
            items: Vec::new(),
            theme,
        }
    }

    /// A section title. Search leaves these out.
    pub fn heading(&mut self, title: &'a str) {
        self.items.push(Row {
            keys: String::new(),
            heading: true,
            view: container(
                text(title)
                    .size(theme::TEXT_SIZE + 1.0)
                    .style(theme::text::primary)
                    .font_maybe(
                        theme::font_style::primary(self.theme).map(font::get),
                    ),
            )
            .padding(iced::Padding::default().top(10))
            .into(),
        });
    }

    /// A row of settings. `keys` are the visible texts, for search.
    pub fn add(
        &mut self,
        keys: &[&str],
        view: impl Into<Element<'a, Message>>,
    ) {
        self.items.push(Row {
            keys: keys.join(" ").to_lowercase(),
            heading: false,
            view: view.into(),
        });
    }

    pub fn into_vec(self) -> Vec<Row<'a>> {
        self.items
    }
}

/// Small grey explanation under a control.
pub fn hint<'a>(content: &'a str, theme: &'a Theme) -> Element<'a, Message> {
    text(content)
        .size(theme::TEXT_SIZE - 1.0)
        .style(theme::text::secondary)
        .font_maybe(theme::font_style::secondary(theme).map(font::get))
        .into()
}

/// A bold label for a group of controls.
pub fn label<'a>(content: &'a str, theme: &'a Theme) -> Element<'a, Message> {
    text(content)
        .style(theme::text::primary)
        .font_maybe(theme::font_style::primary(theme).map(font::get))
        .into()
}

/// Round `x` button that removes a list entry.
pub fn remove_button<'a>(action: Action) -> Element<'a, Message> {
    button(icon::cross().width(10).height(10))
        .padding([4, 9])
        .style(|theme, status| theme::button::secondary(theme, status, false))
        .on_press(Message::ScoutLink(action))
        .into()
}

/// Plain secondary button.
pub fn action_button<'a>(
    label: &'a str,
    action: Option<Action>,
) -> Element<'a, Message> {
    button(text(label))
        .padding([5, 14])
        .style(|theme, status| theme::button::secondary(theme, status, false))
        .on_press_maybe(action.map(Message::ScoutLink))
        .into()
}

/// A toggleable chip. A tick before the label shows it is on, so the state
/// does not rest on colour alone.
pub fn check_chip<'a>(
    label: String,
    selected: bool,
    action: Action,
) -> Element<'a, Message> {
    let mut content = row![].spacing(5).align_y(Alignment::Center);
    if selected {
        content = content.push(icon::check().width(10).height(10));
    }
    content = content.push(text(label).size(theme::TEXT_SIZE - 1.0));

    button(content)
        .padding([4, 10])
        .style(move |theme, status| {
            theme::button::secondary(theme, status, selected)
        })
        .on_press(Message::ScoutLink(action))
        .into()
}

/// Section tab label with its icon.
pub fn tab_icon<'a>(tab: Tab) -> Element<'a, Message> {
    let size = 13;
    match tab {
        Tab::Appearance => icon::theme_editor().width(size).height(size).into(),
        Tab::Moderation => icon::shield().width(size).height(size).into(),
        Tab::Flags => icon::flag().width(size).height(size).into(),
        Tab::Ntfy => icon::speaker().width(size).height(size).into(),
        Tab::AutoReply => icon::reply().size(size).into(),
        Tab::Connection => icon::connected().width(size).height(size).into(),
        Tab::Keyboard => icon::keyboard().width(size).height(size).into(),
    }
}

/// Blue chip with a short note, e.g. "Trenger ny tilkobling".
pub fn note_chip<'a>(label: &'a str, theme: &'a Theme) -> Element<'a, Message> {
    let colors = theme.styles().text;
    let color = colors.info.color.unwrap_or(colors.primary.color);
    container(text(label).size(theme::TEXT_SIZE - 3.0))
        .padding([1, 7])
        .style(move |theme: &Theme| theme::container::chip(theme, color))
        .into()
}

/// A list kept in the editor pane: its name, how many entries it has and the
/// recommended way to change it.
pub fn list_row<'a>(
    title: impl Into<String>,
    count: usize,
    kind: data::lists::ListKind,
    settings: &'a super::Settings,
    theme: &'a Theme,
) -> Element<'a, Message> {
    let colors = theme.styles().text;
    let info = colors.info.color.unwrap_or(colors.primary.color);
    let edit = button(
        row![
            icon::config().width(13).height(13),
            text(settings.t("fv_edit")),
            container(
                text(settings.t("fv_recommended")).size(theme::TEXT_SIZE - 3.0)
            )
            .padding([1, 7])
            .style(move |theme: &Theme| theme::container::chip(theme, info)),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .padding([5, 12])
    .style(theme::button::action_primary)
    .on_press(Message::ScoutLink(Action::EditList(kind)));

    row![
        iced::widget::column![
            text(title.into())
                .style(theme::text::primary)
                .font_maybe(theme::font_style::primary(theme).map(font::get)),
            text(format!("{count} {}", settings.t("list_entries")))
                .size(theme::TEXT_SIZE - 1.0)
                .style(theme::text::secondary)
                .font_maybe(theme::font_style::secondary(theme).map(font::get)),
        ]
        .spacing(2)
        .width(iced::Length::Fill),
        edit,
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .into()
}
