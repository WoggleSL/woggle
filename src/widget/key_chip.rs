use data::shortcut::KeyBind;
use iced::Alignment;
use iced::widget::{container, row, text};

use super::Element;
use crate::{Theme, font, theme};

/// Display names of the parts of a binding string such as `ctrl+shift+tab`:
/// `["Ctrl", "Shift", "Tab"]`.
pub fn parts(binding: &str) -> Vec<String> {
    // Ctrl, Alt, Shift, Super, then the key: the order people know.
    let rank = |part: &str| match part.to_lowercase().as_str() {
        "ctrl" => 0,
        "alt" | "opt" => 1,
        "shift" => 2,
        "super" | "cmd" | "win" => 3,
        _ => 4,
    };
    let mut parts: Vec<&str> = binding
        .split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    parts.sort_by_key(|part| rank(part));

    parts
        .into_iter()
        .map(|part| {
            let named = match part.to_lowercase().as_str() {
                "pageup" => Some("Page Up"),
                "pagedown" => Some("Page Down"),
                "up" => Some("\u{2191}"),
                "down" => Some("\u{2193}"),
                "left" => Some("\u{2190}"),
                "right" => Some("\u{2192}"),
                _ => None,
            };
            if let Some(named) = named {
                return named.to_string();
            }
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => {
                    first.to_uppercase().collect::<String>() + chars.as_str()
                }
                None => String::new(),
            }
        })
        .collect()
}

/// Rounded keycap chips for a binding string (`ctrl+shift+tab`).
pub fn key_chips<'a, Message: 'a>(
    binding: &str,
    theme: &'a Theme,
) -> Element<'a, Message> {
    let size = theme::TEXT_SIZE - 1.0;
    let styles = theme.styles();
    let fill = styles.buttons.secondary.background;
    let edge = styles.general.border;
    let ink = styles.text.primary.color;

    row(parts(binding).into_iter().map(|part| {
        container(
            text(part)
                .size(size)
                .color(ink)
                .font_maybe(theme::font_style::primary(theme).map(font::get)),
        )
        .padding([2, 7])
        .style(move |_: &Theme| container::Style {
            background: Some(iced::Background::Color(fill)),
            border: iced::Border {
                radius: 5.0.into(),
                width: 1.0,
                color: edge,
            },
            ..Default::default()
        })
        .into()
    }))
    .spacing(4)
    .align_y(Alignment::Center)
    .into()
}

/// Chips for a configured key bind; nothing for an unbound one.
pub fn key_bind_chips<'a, Message: 'a>(
    key_bind: &KeyBind,
    theme: &'a Theme,
) -> Element<'a, Message> {
    key_chips(&key_bind.as_config_string(), theme)
}

#[cfg(test)]
mod tests {
    use super::parts;

    #[test]
    fn splits_and_capitalises() {
        assert_eq!(parts("ctrl+shift+tab"), ["Ctrl", "Shift", "Tab"]);
        assert_eq!(parts("f11"), ["F11"]);
        assert_eq!(parts("ctrl+pageup"), ["Ctrl", "Page Up"]);
        assert_eq!(parts("alt+left"), ["Alt", "\u{2190}"]);
        assert_eq!(parts("shift+ctrl+tab"), ["Ctrl", "Shift", "Tab"]);
        assert!(parts("").is_empty());
    }
}
