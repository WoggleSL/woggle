use iced::Length;
use iced::widget::{button, row, text};

use super::Element;
use crate::{Theme, font, theme};

/// A row of buttons where exactly one is selected. Each option is
/// `(label, selected, message)`.
pub fn segmented<'a, Message>(
    options: Vec<(&'a str, bool, Message)>,
    theme: &'a Theme,
) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    row(options.into_iter().map(|(label, selected, message)| {
        button(
            text(label)
                .font_maybe(theme::font_style::primary(theme).map(font::get)),
        )
        .padding([4, 12])
        .width(Length::Shrink)
        .style(move |theme, status| {
            theme::button::secondary(theme, status, selected)
        })
        .on_press(message)
        .into()
    }))
    .spacing(4)
    .into()
}
