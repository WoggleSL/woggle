use iced::Alignment;
use iced::widget::{button, row, text, text_input};

use super::Element;
use crate::{Theme, font, theme};

/// Parse and range-check the text of a number field.
pub fn validate(value: &str, min: i64, max: i64) -> Result<i64, ()> {
    match value.trim().parse::<i64>() {
        Ok(n) if (min..=max).contains(&n) => Ok(n),
        _ => Err(()),
    }
}

/// A number field with a unit suffix and `-` / `+` step buttons. The caller
/// keeps the text; `on_step` gets the new valid value.
pub fn number_field<'a, Message>(
    value: &'a str,
    unit: &'a str,
    min: i64,
    max: i64,
    step: i64,
    theme: &'a Theme,
    on_input: impl Fn(String) -> Message + 'a,
    on_step: impl Fn(i64) -> Message + 'a,
) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    let current = validate(value, min, max);
    let step_button = |label: &'static str, target: Option<i64>| {
        button(text(label))
            .padding([4, 10])
            .style(|theme, status| {
                theme::button::secondary(theme, status, false)
            })
            .on_press_maybe(target.map(&on_step))
    };

    let minus = step_button("-", current.ok().map(|n| (n - step).max(min)));
    let plus = step_button("+", current.ok().map(|n| (n + step).min(max)));

    let mut input = text_input("", value)
        .on_input(on_input)
        .padding(6)
        .width(80);
    if current.is_err() {
        input = input.style(|theme, status| {
            let mut style = theme::text_input::primary(theme, status);
            style.border.color = theme.styles().text.error.color;
            style
        });
    }

    row![
        minus,
        input,
        plus,
        text(unit)
            .style(theme::text::secondary)
            .font_maybe(theme::font_style::secondary(theme).map(font::get)),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

/// The red hint under an invalid number field, e.g. "Mellom 60 og 3600".
pub fn range_hint<'a, Message: 'a>(
    value: &str,
    min: i64,
    max: i64,
    message: &'a str,
    theme: &'a Theme,
) -> Option<Element<'a, Message>> {
    validate(value, min, max).is_err().then(|| {
        text(message)
            .size(theme::TEXT_SIZE - 1.0)
            .style(theme::text::error)
            .font_maybe(theme::font_style::primary(theme).map(font::get))
            .into()
    })
}

#[cfg(test)]
mod tests {
    use super::validate;

    #[test]
    fn range_is_inclusive_and_rejects_text() {
        assert_eq!(validate("60", 60, 3600), Ok(60));
        assert_eq!(validate(" 3600 ", 60, 3600), Ok(3600));
        assert!(validate("59", 60, 3600).is_err());
        assert!(validate("abc", 60, 3600).is_err());
        assert!(validate("", 60, 3600).is_err());
    }
}
