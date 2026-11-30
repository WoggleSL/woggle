//! Small badge shown next to users who run Woggle.

use iced::widget::svg;
use iced::Length;

use super::Element;
use crate::Theme;

/// The badge with a tooltip, `size` pixels square.
pub fn badge<'a, M: 'a>(
    size: f32,
    tooltip: &'static str,
    theme: &'a Theme,
) -> Element<'a, M> {
    let handle = svg::Handle::from_memory(
        include_bytes!("../../assets/woggle-badge.svg").as_slice(),
    );
    super::tooltip::tooltip(
        svg(handle).width(Length::Fixed(size)).height(Length::Fixed(size)),
        Some(tooltip),
        super::tooltip::Position::Top,
        theme,
    )
}
