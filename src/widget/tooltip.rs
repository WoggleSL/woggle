use std::borrow::Cow;

use iced::widget::text::LineHeight;
pub use iced::widget::tooltip::Position;
use iced::widget::{container, text};

use super::Element;
use crate::{Theme, font, theme};

pub fn tooltip<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    tooltip: Option<impl Into<Cow<'a, str>>>,
    position: Position,
    theme: &'a Theme,
) -> Element<'a, Message> {
    match tooltip {
        Some(tooltip) => iced::widget::tooltip(
            content,
            container(
                text(tooltip.into())
                    .style(theme::text::secondary)
                    .line_height(LineHeight::Relative(1.0))
                    .font_maybe(
                        theme::font_style::secondary(theme).map(font::get),
                    ),
            )
            .style(theme::container::tooltip)
            .padding(8),
            position,
        )
        .delay(iced::time::Duration::ZERO)
        .smart_placement(true)
        .into(),
        None => content.into(),
    }
}

/// "Name  (Ctrl+M)": the tooltip text of an icon-only control, with its key
/// when one is bound.
pub fn with_shortcut(
    name: &str,
    key_bind: Option<&data::shortcut::KeyBind>,
) -> String {
    match key_bind {
        Some(key_bind @ data::shortcut::KeyBind::Bind { .. }) => {
            format!("{name}  ({key_bind})")
        }
        _ => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_is_appended_only_when_bound() {
        assert_eq!(with_shortcut("Kanalmodus", None), "Kanalmodus");
        assert_eq!(
            with_shortcut(
                "Kanalmodus",
                Some(&data::shortcut::KeyBind::Unbind)
            ),
            "Kanalmodus"
        );
    }
}
