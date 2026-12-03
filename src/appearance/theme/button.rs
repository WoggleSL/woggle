use iced::widget::button::{Catalog, Status, Style, StyleFn};
use iced::{Background, Border, Color};

use super::Theme;

impl Catalog for Theme {
    type Class<'a> = StyleFn<'a, Self>;

    fn default<'a>() -> Self::Class<'a> {
        Box::new(default)
    }

    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style {
        class(self, status)
    }
}

fn default(theme: &Theme, status: Status) -> Style {
    primary(theme, status, false)
}

fn button(
    foreground: Color,
    background: Color,
    background_hover: Color,
    background_pressed: Color,
    border_color: Option<Color>,
    status: Status,
) -> Style {
    let border = Border {
        radius: super::RADIUS.into(),
        color: border_color.unwrap_or(Color::TRANSPARENT),
        width: 1.0,
    };

    match status {
        Status::Active => Style {
            background: Some(Background::Color(background)),
            text_color: foreground,
            border,
            ..Default::default()
        },
        Status::Hovered => Style {
            background: Some(Background::Color(background_hover)),
            text_color: foreground,
            border,
            ..Default::default()
        },
        Status::Pressed => Style {
            background: Some(Background::Color(background_pressed)),
            text_color: foreground,
            border,
            ..Default::default()
        },
        Status::Disabled => {
            let active: Style = button(
                foreground,
                background,
                background_hover,
                background_pressed,
                border_color,
                Status::Active,
            );

            Style {
                text_color: Color {
                    a: 0.2,
                    ..active.text_color
                },
                ..active
            }
        }
    }
}

pub fn sidebar_buffer(
    theme: &Theme,
    status: Status,
    is_focused: bool,
    is_open: bool,
) -> Style {
    let foreground = theme.styles().text.primary.color;
    let button_colors = theme.styles().buttons.primary;

    let background = if is_open {
        button_colors.background_selected
    } else {
        button_colors.background
    };

    let background_hover = if is_open {
        button_colors.background_selected_hover
    } else {
        button_colors.background_hover
    };

    let background_pressed = button_colors.background_selected;

    button(
        foreground,
        background,
        background_hover,
        background_pressed,
        if matches!(status, Status::Pressed) {
            !is_focused
        } else {
            is_focused
        }
        .then_some(
            button_colors
                .border_active
                .unwrap_or(theme.styles().buffer.border_selected),
        ),
        status,
    )
}

pub fn primary(theme: &Theme, status: Status, selected: bool) -> Style {
    let foreground = theme.styles().text.primary.color;
    let button_colors = theme.styles().buttons.primary;

    let background = if selected {
        button_colors.background_selected
    } else {
        button_colors.background
    };

    let background_hover = if selected {
        button_colors.background_selected_hover
    } else {
        button_colors.background_hover
    };

    let background_pressed = if selected {
        button_colors.background_hover
    } else {
        button_colors.background_selected_hover
    };

    button(
        foreground,
        background,
        background_hover,
        background_pressed,
        None,
        status,
    )
}

pub fn secondary(theme: &Theme, status: Status, selected: bool) -> Style {
    let foreground = theme.styles().text.primary.color;
    let button_colors = theme.styles().buttons.secondary;

    let background = if selected {
        button_colors.background_selected
    } else {
        button_colors.background
    };

    let background_hover = if selected {
        button_colors.background_selected_hover
    } else {
        button_colors.background_hover
    };

    let background_pressed = if selected {
        button_colors.background_hover
    } else {
        button_colors.background_selected_hover
    };

    button(
        foreground,
        background,
        background_hover,
        background_pressed,
        None,
        status,
    )
}

pub fn picker(theme: &Theme, status: Status, is_selected: bool) -> Style {
    let foreground = theme.styles().text.primary.color;
    let button_colors = theme.styles().buttons.primary;

    let background = if is_selected {
        button_colors.background_hover
    } else {
        button_colors.background
    };

    let background_hover = if is_selected {
        button_colors.background_selected
    } else {
        button_colors.background_hover
    };

    let background_pressed = if is_selected {
        button_colors.background_selected_hover
    } else {
        button_colors.background_selected
    };

    button(
        foreground,
        background,
        background_hover,
        background_pressed,
        None,
        status,
    )
}

pub fn reaction(
    theme: &Theme,
    status: Status,
    already_reacted: bool,
    selection: bool,
) -> Style {
    let foreground = theme.styles().text.secondary.color;
    let button_colors = theme.styles().buttons.secondary;

    let background = if selection {
        button_colors.background_selected
    } else {
        button_colors.background
    };

    let background_hover = if selection {
        button_colors.background_selected_hover
    } else {
        button_colors.background_hover
    };

    let background_pressed = button_colors.background_selected;

    button(
        foreground,
        background,
        background_hover,
        background_pressed,
        if matches!(status, Status::Pressed) {
            !already_reacted
        } else {
            already_reacted
        }
        .then_some(button_colors.border_active.unwrap_or(foreground)),
        status,
    )
}

pub fn bare(_theme: &Theme, status: Status) -> Style {
    match status {
        Status::Active | Status::Pressed | Status::Hovered => Style {
            background: Some(Background::Color(Color::TRANSPARENT)),
            ..Default::default()
        },
        Status::Disabled => {
            let active = bare(_theme, Status::Active);

            Style {
                text_color: Color {
                    a: 0.2,
                    ..active.text_color
                },
                border: Border {
                    color: Color {
                        a: 0.2,
                        ..active.text_color
                    },
                    ..Default::default()
                },
                ..active
            }
        }
    }
}

pub fn reply_preview(theme: &Theme, status: Status) -> Style {
    let text = theme.styles().text;
    Style {
        background: Some(Background::Color(Color::TRANSPARENT)),
        text_color: match status {
            Status::Active | Status::Pressed => text.secondary.color,
            Status::Hovered => text.primary.color,
            Status::Disabled => Color {
                a: 0.2,
                ..text.secondary.color
            },
        },
        ..Default::default()
    }
}

pub fn preview_card(theme: &Theme, status: Status) -> Style {
    let foreground = theme.styles().text.primary.color;
    let background = theme.styles().buttons.secondary.background;
    let background_hover = theme.styles().buttons.secondary.background_hover;

    let border = Border {
        radius: super::RADIUS.into(),
        width: 1.0,
        color: theme.styles().general.border,
    };

    match status {
        Status::Active | Status::Pressed => Style {
            background: Some(Background::Color(background)),
            text_color: foreground,
            border,
            ..Default::default()
        },
        Status::Hovered => Style {
            background: Some(Background::Color(background_hover)),
            text_color: foreground,
            border,
            ..Default::default()
        },
        // Not possible to disable this button style.
        Status::Disabled => self::primary(theme, status, false),
    }
}

/// Colour-tinted button used by the ScoutLink panels.
pub fn tinted(theme: &Theme, status: Status, color: Color) -> Style {
    let _ = theme;
    let (bg, border) = match status {
        Status::Active => (0.16, 0.38),
        Status::Hovered => (0.30, 0.75),
        Status::Pressed => (0.45, 0.9),
        Status::Disabled => (0.05, 0.15),
    };
    Style {
        background: Some(Background::Color(Color { a: bg, ..color })),
        text_color: if matches!(status, Status::Disabled) {
            Color { a: 0.45, ..color }
        } else {
            color
        },
        border: Border {
            radius: super::RADIUS.into(),
            width: 1.0,
            color: Color { a: border, ..color },
        },
        ..Default::default()
    }
}

/// Selected variant of `tinted` (filled).
pub fn tinted_selected(theme: &Theme, status: Status, color: Color) -> Style {
    let background = theme.styles().general.background;
    let alpha = if matches!(status, Status::Hovered) { 0.85 } else { 1.0 };
    Style {
        background: Some(Background::Color(Color { a: alpha, ..color })),
        text_color: background,
        border: Border {
            radius: super::RADIUS.into(),
            width: 1.0,
            color,
        },
        ..Default::default()
    }
}

pub fn accent(theme: &Theme) -> Color {
    let text = theme.styles().text;
    text.warning.color.unwrap_or(text.primary.color)
}

/// Icon-only control: neutral glyph, accent glyph and soft accent fill on hover.
pub fn icon(theme: &Theme, status: Status) -> Style {
    let accent = accent(theme);
    let neutral = theme.styles().text.secondary.color;
    let (color, background) = match status {
        Status::Hovered | Status::Pressed => {
            (accent, Some(Background::Color(Color { a: 0.18, ..accent })))
        }
        Status::Active => (neutral, None),
        Status::Disabled => (Color { a: 0.35, ..neutral }, None),
    };
    Style {
        background,
        text_color: color,
        border: Border {
            radius: 8.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Primary action (Save, Close): filled with the accent colour.
pub fn action_primary(theme: &Theme, status: Status) -> Style {
    let accent = accent(theme);
    let (alpha, border_alpha) = match status {
        Status::Active => (1.0, 1.0),
        Status::Hovered => (0.85, 1.0),
        Status::Pressed => (0.7, 1.0),
        Status::Disabled => (0.25, 0.25),
    };
    Style {
        background: Some(Background::Color(Color { a: alpha, ..accent })),
        text_color: if matches!(status, Status::Disabled) {
            theme.styles().text.secondary.color
        } else {
            theme.styles().general.background
        },
        border: Border {
            radius: super::RADIUS.into(),
            width: 1.0,
            color: Color { a: border_alpha, ..accent },
        },
        ..Default::default()
    }
}

/// Secondary action (Cancel, Export): neutral fill with a visible border.
pub fn action_secondary(theme: &Theme, status: Status) -> Style {
    let colors = theme.styles().buttons.secondary;
    let border = colors.border_active.unwrap_or(theme.styles().general.border);
    let border = match status {
        Status::Hovered | Status::Pressed => theme.styles().text.secondary.color,
        _ => border,
    };
    button(
        theme.styles().text.primary.color,
        colors.background,
        colors.background_hover,
        colors.background_selected,
        Some(border),
        status,
    )
}

/// Destructive action (Delete, Ban): error colour, outlined until hovered.
pub fn action_danger(theme: &Theme, status: Status) -> Style {
    tinted(theme, status, theme.styles().text.error.color)
}

/// Settings tab header: the active tab is accent coloured and outlined.
pub fn tab(theme: &Theme, status: Status, selected: bool) -> Style {
    if selected {
        let accent = accent(theme);
        return Style {
            background: Some(Background::Color(Color { a: 0.18, ..accent })),
            text_color: accent,
            border: Border {
                radius: super::RADIUS.into(),
                width: 1.0,
                color: accent,
            },
            ..Default::default()
        };
    }

    let text = theme.styles().text;
    let colors = theme.styles().buttons.secondary;
    let (background, color) = match status {
        Status::Hovered | Status::Pressed => {
            (colors.background_hover, text.primary.color)
        }
        _ => (Color::TRANSPARENT, text.secondary.color),
    };
    Style {
        background: Some(Background::Color(background)),
        text_color: color,
        border: Border {
            radius: super::RADIUS.into(),
            width: 1.0,
            color: Color::TRANSPARENT,
        },
        ..Default::default()
    }
}
