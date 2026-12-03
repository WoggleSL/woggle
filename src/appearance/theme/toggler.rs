use iced::widget::toggler::{Catalog, Status, Style, StyleFn};
use iced::{Background, Color};

use super::Theme;

impl Catalog for Theme {
    type Class<'a> = StyleFn<'a, Self>;

    fn default<'a>() -> Self::Class<'a> {
        Box::new(primary)
    }

    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style {
        class(self, status)
    }
}

/// On is the success colour, off is grey.
pub fn primary(theme: &Theme, status: Status) -> Style {
    let styles = theme.styles();
    let text = styles.text;
    let on = text.success.color;
    let off = styles.buttons.secondary.background_hover;

    let (is_toggled, hovered, disabled) = match status {
        Status::Active { is_toggled } => (is_toggled, false, false),
        Status::Hovered { is_toggled } => (is_toggled, true, false),
        Status::Disabled { is_toggled } => (is_toggled, false, true),
    };

    let mut background = if is_toggled { on } else { off };
    if hovered {
        background.a = 0.85;
    }
    if disabled {
        background.a = 0.4;
    }

    Style {
        background: Background::Color(background),
        background_border_width: 0.0,
        background_border_color: Color::TRANSPARENT,
        foreground: Background::Color(if is_toggled {
            styles.general.background
        } else {
            text.secondary.color
        }),
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
        text_color: Some(text.primary.color),
        border_radius: None,
        padding_ratio: 0.2,
    }
}
