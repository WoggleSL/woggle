use iced::Alignment;
use iced::widget::{column, container, row, text, toggler};

use super::Element;
use crate::{Theme, font, theme};

/// A labelled toggle row: switch, title, one-line hint and optional chips
/// ("default: on", "Farlig").
pub struct Switch<'a, Message> {
    title: &'a str,
    hint: Option<&'a str>,
    on: bool,
    default_chip: Option<&'a str>,
    danger_chip: Option<&'a str>,
    note_chip: Option<&'a str>,
    on_toggle: Option<Box<dyn Fn(bool) -> Message + 'a>>,
    theme: &'a Theme,
}

pub fn switch<'a, Message>(
    title: &'a str,
    on: bool,
    theme: &'a Theme,
) -> Switch<'a, Message> {
    Switch {
        title,
        hint: None,
        on,
        default_chip: None,
        danger_chip: None,
        note_chip: None,
        on_toggle: None,
        theme,
    }
}

impl<'a, Message> Switch<'a, Message> {
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
        self
    }

    /// Small neutral chip, e.g. "standard: paa". Pass already translated text.
    pub fn default_chip(mut self, label: &'a str) -> Self {
        self.default_chip = Some(label);
        self
    }

    /// Red chip marking a setting with side effects.
    pub fn danger(mut self, label: &'a str) -> Self {
        self.danger_chip = Some(label);
        self
    }

    /// Blue chip for a side note, e.g. "Trenger ny tilkobling".
    pub fn note(mut self, label: &'a str) -> Self {
        self.note_chip = Some(label);
        self
    }

    pub fn on_toggle(mut self, f: impl Fn(bool) -> Message + 'a) -> Self {
        self.on_toggle = Some(Box::new(f));
        self
    }
}

impl<'a, Message: 'a> From<Switch<'a, Message>> for Element<'a, Message> {
    fn from(switch: Switch<'a, Message>) -> Self {
        let Switch {
            title,
            hint,
            on,
            default_chip,
            danger_chip,
            note_chip,
            on_toggle,
            theme,
        } = switch;
        let colors = theme.styles().text;

        let mut heading = row![
            text(title)
                .style(theme::text::primary)
                .font_maybe(theme::font_style::primary(theme).map(font::get))
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        if let Some(label) = default_chip {
            heading = heading.push(chip(label, colors.secondary.color));
        }
        if let Some(label) = note_chip {
            heading = heading.push(chip(
                label,
                colors.info.color.unwrap_or(colors.primary.color),
            ));
        }
        if let Some(label) = danger_chip {
            heading = heading.push(chip(label, colors.error.color));
        }

        let mut body = column![heading].spacing(2);
        if let Some(hint) = hint {
            body = body.push(
                text(hint)
                    .size(theme::TEXT_SIZE - 1.0)
                    .style(theme::text::secondary)
                    .font_maybe(
                        theme::font_style::secondary(theme).map(font::get),
                    ),
            );
        }

        let toggle = toggler(on).size(18).on_toggle_maybe(on_toggle);

        row![toggle, body]
            .spacing(12)
            .align_y(Alignment::Center)
            .into()
    }
}

fn chip<'a, Message: 'a>(
    label: &'a str,
    color: iced::Color,
) -> Element<'a, Message> {
    container(text(label).size(theme::TEXT_SIZE - 3.0))
        .padding([0, 6])
        .style(move |theme: &Theme| theme::container::chip(theme, color))
        .into()
}
