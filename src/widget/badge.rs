use iced::widget::{container, text};
use iced::{Background, Border};

use super::Element;
use crate::{Theme, font, theme};

/// Small round number badge in the info colour ("99+" past 99).
pub fn count<'a, Message: 'a>(
    count: usize,
    theme: &'a Theme,
) -> Element<'a, Message> {
    let styles = theme.styles();
    let fill = styles.text.info.color.unwrap_or(styles.text.primary.color);
    let ink = styles.general.background;
    let label = if count > 99 {
        "99+".to_string()
    } else {
        count.to_string()
    };

    container(
        text(label)
            .size(theme::TEXT_SIZE - 5.0)
            .color(ink)
            .font_maybe(theme::font_style::primary(theme).map(font::get)),
    )
    .padding([0, 4])
    .style(move |_: &Theme| container::Style {
        background: Some(Background::Color(fill)),
        border: Border {
            radius: 8.0.into(),
            ..Default::default()
        },
        ..Default::default()
    })
    .into()
}
