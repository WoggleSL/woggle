//! Word lists, read-only: a grid of categories and languages, the entries of
//! one list in a searchable table, and a box that shows what a message hits.
//! Editing happens in the list editor pane.

use std::path::PathBuf;

use data::Config;
use data::config::scoutlink::{LANGUAGES, ScoutLink};
use data::flags::{self, Entry, TestHit, Tester};
use data::lists::ListKind;
use iced::widget::{
    button, column, container, row, rule, scrollable, space, text, text_input,
};
use iced::{Alignment, Color, Length};

use super::{Event, Message};
use crate::widget::Element;
use crate::widget::segmented::segmented;
use crate::{Theme, icon, theme};

/// Most rows drawn at once. A list can hold thousands.
const ROW_LIMIT: usize = 300;
/// Most test matches drawn.
const TEST_LIMIT: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    Flag(usize, String),
    Allow,
}

#[derive(Debug, Clone)]
pub enum Action {
    /// A list to look at, or `None` to go back to the grid.
    Show(Option<Cell>),
    Search(String),
    Severity(Option<u8>),
    Test(String),
    Edit(ListKind),
}

struct TesterBox(Tester);

impl std::fmt::Debug for TesterBox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Tester")
    }
}

#[derive(Debug)]
pub struct FlagViewer {
    scoutlink: ScoutLink,
    dir: PathBuf,
    /// Per category, per language: entries and whether a local file exists.
    counts: Vec<Vec<(usize, bool)>>,
    allow: (usize, usize),
    open: Option<Cell>,
    entries: Vec<Entry>,
    search: String,
    severity: Option<u8>,
    test: String,
    tester: Option<TesterBox>,
    hits: Vec<TestHit>,
}

impl FlagViewer {
    pub fn new(config: &Config) -> Self {
        let dir = Config::config_dir();
        let counts = flags::CATEGORIES
            .iter()
            .map(|category| {
                flags::LANGUAGES
                    .iter()
                    .map(|language| {
                        (
                            flags::list(&dir, category, language).len(),
                            flags::has_local(&dir, category, language),
                        )
                    })
                    .collect()
            })
            .collect();
        let local = std::fs::read_to_string(flags::allow_path(&dir))
            .map_or(0, |text| flags::parse(&text).len());

        Self {
            scoutlink: config.scoutlink.clone(),
            dir,
            counts,
            allow: (flags::default_allow().len(), local),
            open: None,
            entries: Vec::new(),
            search: String::new(),
            severity: None,
            test: String::new(),
            tester: None,
            hits: Vec::new(),
        }
    }

    fn t(&self, key: &str) -> &'static str {
        self.scoutlink.t(key)
    }

    fn show(&mut self, cell: Option<Cell>) {
        self.search.clear();
        self.severity = None;
        self.entries = match &cell {
            Some(Cell::Flag(category, language)) => {
                flags::list(&self.dir, flags::CATEGORIES[*category], language)
            }
            Some(Cell::Allow) => {
                let mut all = flags::default_allow();
                if let Ok(text) =
                    std::fs::read_to_string(flags::allow_path(&self.dir))
                {
                    all.extend(flags::parse(&text));
                }
                all
            }
            None => Vec::new(),
        };
        self.open = cell;
    }

    pub fn update(&mut self, action: Action) -> Option<Event> {
        match action {
            Action::Show(cell) => self.show(cell),
            Action::Search(search) => self.search = search,
            Action::Severity(severity) => self.severity = severity,
            Action::Test(test) => {
                if !test.trim().is_empty() && self.tester.is_none() {
                    self.tester = Some(TesterBox(Tester::new(&self.dir)));
                }
                self.hits = match &self.tester {
                    Some(tester) if !test.trim().is_empty() => {
                        tester.0.check(&test)
                    }
                    _ => Vec::new(),
                };
                self.test = test;
            }
            Action::Edit(kind) => {
                return Some(Event::OpenListEditor { kind, saved: false });
            }
        }

        None
    }

    fn default_severity(&self) -> u8 {
        match &self.open {
            Some(Cell::Flag(category, _)) => {
                flags::category_severity(flags::CATEGORIES[*category])
            }
            _ => 1,
        }
    }

    pub fn view<'a>(&'a self, theme: &'a Theme) -> Element<'a, Message> {
        let small = theme::TEXT_SIZE - 1.0;
        let close = button(icon::cancel().size(12))
            .padding(6)
            .style(theme::button::action_secondary)
            .on_press(Message::Cancel);

        let header = row![
            column![
                text(self.t("fv_title")).size(theme::TEXT_SIZE + 3.0),
                text(self.t("fv_intro"))
                    .size(small)
                    .style(theme::text::secondary),
            ]
            .spacing(2),
            space::horizontal(),
            close,
        ]
        .align_y(Alignment::Center);

        let body = column![
            header,
            self.test_box(theme),
            match &self.open {
                None => self.grid(theme),
                Some(cell) => self.table(cell, theme),
            },
        ]
        .spacing(10);

        container(body)
            .width(720)
            .padding(theme::MODAL_PADDING)
            .style(theme::container::card)
            .into()
    }

    fn test_box<'a>(&'a self, theme: &'a Theme) -> Element<'a, Message> {
        let small = theme::TEXT_SIZE - 1.0;
        let colors = theme.styles().text;

        let input = row![
            icon::search().width(13).height(13),
            text_input(self.t("fv_test_hint"), &self.test)
                .on_input(|v| Message::FlagViewer(Action::Test(v)))
                .padding(6)
                .width(Length::Fill),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let mut content = column![
            text(self.t("fv_test"))
                .size(small)
                .style(theme::text::secondary),
            input,
        ]
        .spacing(6);

        if !self.test.trim().is_empty() {
            if self.hits.is_empty() {
                content = content.push(
                    row![
                        icon::check()
                            .width(12)
                            .height(12)
                            .style(theme::text::success),
                        text(self.t("fv_no_match")).size(small),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                );
            } else {
                for hit in self.hits.iter().take(TEST_LIMIT) {
                    let cell = flags::CATEGORIES
                        .iter()
                        .position(|c| *c == hit.category)
                        .map(|i| Cell::Flag(i, hit.language.to_string()));
                    content = content.push(
                        row![
                            severity_mark(hit.severity, small),
                            text(hit.word.clone()).size(small).width(130),
                            text(
                                flags::localized_meaning(
                                    &hit.meaning,
                                    &self.scoutlink.language
                                )
                                .to_string()
                            )
                            .size(small)
                            .style(theme::text::secondary)
                            .width(Length::Fill),
                            text(format!(
                                "{} / {}",
                                self.scoutlink.flag_label(hit.category),
                                hit.language.to_uppercase()
                            ))
                            .size(small)
                            .color(colors.secondary.color),
                            button(text(self.t("fv_open")).size(small))
                                .padding([2, 9])
                                .style(|theme, status| {
                                    theme::button::secondary(
                                        theme, status, false,
                                    )
                                })
                                .on_press_maybe(cell.map(|c| {
                                    Message::FlagViewer(Action::Show(Some(c)))
                                })),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    );
                }
                if self.hits.len() > TEST_LIMIT {
                    content = content.push(
                        text(format!("+ {}", self.hits.len() - TEST_LIMIT))
                            .size(small)
                            .style(theme::text::secondary),
                    );
                }
            }
        }

        container(content)
            .padding(10)
            .width(Length::Fill)
            .style(theme::container::section)
            .into()
    }

    fn grid<'a>(&'a self, theme: &'a Theme) -> Element<'a, Message> {
        let small = theme::TEXT_SIZE - 1.0;
        let info = theme
            .styles()
            .text
            .info
            .color
            .unwrap_or(theme.styles().text.primary.color);

        let mut head = row![space::horizontal().width(170)].spacing(6);
        for (code, _) in LANGUAGES {
            head = head.push(
                text(code.to_uppercase())
                    .size(small)
                    .style(theme::text::secondary)
                    .width(90)
                    .align_x(Alignment::Center),
            );
        }

        let mut grid = column![head].spacing(6);
        for (i, category) in flags::CATEGORIES.iter().enumerate() {
            let mut line = row![
                row![
                    severity_mark(flags::category_severity(category), small),
                    text(self.scoutlink.flag_label(category)).size(small),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(170),
            ]
            .spacing(6)
            .align_y(Alignment::Center);
            for (j, (code, _)) in LANGUAGES.iter().enumerate() {
                let (count, local) = self.counts[i][j];
                let mut label = row![text(count.to_string()).size(small)]
                    .spacing(5)
                    .align_y(Alignment::Center);
                if local {
                    label = label.push(
                        icon::circle().width(6).height(6).style(move |_| {
                            iced::widget::text::Style { color: Some(info) }
                        }),
                    );
                }
                line = line.push(
                    button(
                        container(label)
                            .width(Length::Fill)
                            .center_x(Length::Fill),
                    )
                    .padding([5, 8])
                    .width(90)
                    .style(|theme, status| {
                        theme::button::secondary(theme, status, false)
                    })
                    .on_press(Message::FlagViewer(
                        Action::Show(Some(Cell::Flag(i, (*code).to_string()))),
                    )),
                );
            }
            grid = grid.push(line);
        }

        let allow = row![
            row![
                icon::check().width(12).height(12),
                text(self.t("list_allow")).size(small),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(170),
            button(
                text(format!("{} + {}", self.allow.0, self.allow.1))
                    .size(small),
            )
            .padding([5, 14])
            .style(|theme, status| {
                theme::button::secondary(theme, status, false)
            })
            .on_press(Message::FlagViewer(Action::Show(Some(Cell::Allow)))),
            text(self.t("fv_allow_note"))
                .size(small - 1.0)
                .style(theme::text::secondary),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let legend = row![
            icon::circle().width(6).height(6).style(move |_| {
                iced::widget::text::Style { color: Some(info) }
            }),
            text(self.t("fv_custom"))
                .size(small - 1.0)
                .style(theme::text::secondary),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        container(
            column![
                grid,
                rule::horizontal(1),
                allow,
                legend,
                text(self.t("fv_click"))
                    .size(small - 1.0)
                    .style(theme::text::secondary),
            ]
            .spacing(10),
        )
        .padding(10)
        .width(Length::Fill)
        .style(theme::container::section)
        .into()
    }

    fn table<'a>(
        &'a self,
        cell: &'a Cell,
        theme: &'a Theme,
    ) -> Element<'a, Message> {
        let small = theme::TEXT_SIZE - 1.0;
        let act = Message::FlagViewer;
        let (kind, title, with_severity) = match cell {
            Cell::Flag(category, language) => {
                let kind = ListKind::Flag {
                    category: flags::CATEGORIES[*category].to_string(),
                    language: language.clone(),
                };
                let title = self.scoutlink.list_title(&kind);
                (kind, title, true)
            }
            Cell::Allow => {
                (ListKind::Allow, self.t("list_allow").to_string(), false)
            }
        };

        let back = button(
            row![
                icon::chevron_left().size(11),
                text(self.t("fv_all")).size(small)
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([4, 10])
        .style(|theme, status| theme::button::secondary(theme, status, false))
        .on_press(act(Action::Show(None)));

        let colors = theme.styles().text;
        let info = colors.info.color.unwrap_or(colors.primary.color);
        let edit = button(
            row![
                icon::config().width(13).height(13),
                text(self.t("fv_edit")).size(small),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding([5, 12])
        .style(theme::button::action_primary)
        .on_press(act(Action::Edit(kind)));
        let recommended =
            container(text(self.t("fv_recommended")).size(small - 2.0))
                .padding([1, 7])
                .style(move |theme: &Theme| {
                    theme::container::chip(theme, info)
                });

        let mut top = row![
            back,
            text(title).size(theme::TEXT_SIZE + 1.0),
            space::horizontal(),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        if let Cell::Flag(category, current) = cell {
            top = top.push(segmented(
                LANGUAGES
                    .iter()
                    .map(|(code, _)| {
                        (
                            language_label(code),
                            code == current,
                            act(Action::Show(Some(Cell::Flag(
                                *category,
                                (*code).to_string(),
                            )))),
                        )
                    })
                    .collect(),
                theme,
            ));
        }
        top = top.push(recommended).push(edit);

        let default = self.default_severity();
        let shown = filter(
            &self.entries,
            &self.search,
            self.severity,
            default,
            with_severity,
        );

        let mut filters = row![
            icon::search().width(13).height(13),
            text_input(self.t("fv_search"), &self.search)
                .on_input(move |v| act(Action::Search(v)))
                .padding(5)
                .width(Length::Fill),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        if with_severity {
            filters = filters.push(segmented(
                vec![
                    (
                        self.t("fv_any"),
                        self.severity.is_none(),
                        act(Action::Severity(None)),
                    ),
                    (
                        "1",
                        self.severity == Some(1),
                        act(Action::Severity(Some(1))),
                    ),
                    (
                        "2",
                        self.severity == Some(2),
                        act(Action::Severity(Some(2))),
                    ),
                    (
                        "3",
                        self.severity == Some(3),
                        act(Action::Severity(Some(3))),
                    ),
                ],
                theme,
            ));
        }
        filters = filters.push(
            text(format!(
                "{} {} {}",
                shown.len(),
                self.t("fv_of"),
                self.entries.len()
            ))
            .size(small)
            .style(theme::text::secondary),
        );

        let mut head = row![
            text(self.t("fv_word")).width(Length::FillPortion(3)),
            text(self.t("fv_meaning")).width(Length::FillPortion(5)),
        ]
        .spacing(10);
        if with_severity {
            head = head.push(text(self.t("fv_severity")).width(90));
        }
        let head = head.padding([0, 8]);

        let mut rows = column![].spacing(0);
        for (n, entry) in shown.iter().take(ROW_LIMIT).enumerate() {
            let severity = if entry.severity == 0 {
                default
            } else {
                entry.severity
            };
            let mut line = row![
                text(entry.word.clone())
                    .size(small)
                    .font(crate::font::CODE.clone())
                    .width(Length::FillPortion(3)),
                text(
                    flags::localized_meaning(
                        &entry.meaning,
                        &self.scoutlink.language
                    )
                    .to_string()
                )
                .size(small)
                .style(theme::text::secondary)
                .width(Length::FillPortion(5)),
            ]
            .spacing(10)
            .align_y(Alignment::Center);
            if with_severity {
                line = line
                    .push(container(severity_mark(severity, small)).width(90));
            }
            rows = rows.push(
                container(line).padding([3, 8]).width(Length::Fill).style(
                    move |theme: &Theme| theme::container::table(theme, n),
                ),
            );
        }
        if shown.is_empty() {
            rows = rows.push(
                container(
                    text(self.t("fv_empty"))
                        .size(small)
                        .style(theme::text::secondary),
                )
                .padding(10),
            );
        } else if shown.len() > ROW_LIMIT {
            rows = rows.push(
                container(
                    text(self.t("fv_more"))
                        .size(small)
                        .style(theme::text::secondary),
                )
                .padding(8),
            );
        }

        let mut content = column![top, filters].spacing(10);
        if matches!(cell, Cell::Allow) {
            content = content.push(
                text(self.t("fv_allow_note"))
                    .size(small - 1.0)
                    .style(theme::text::secondary),
            );
        }
        content = content.push(head.spacing(10));
        content = content
            .push(scrollable(rows).height(Length::Fixed(250.0)))
            .spacing(8);

        container(content)
            .padding(10)
            .width(Length::Fill)
            .style(theme::container::section)
            .into()
    }
}

fn language_label(code: &str) -> &'static str {
    match code {
        "no" => "NO",
        "da" => "DA",
        "sv" => "SV",
        _ => "EN",
    }
}

/// A glyph with the number next to it, so severity never rests on colour.
fn severity_mark<'a>(severity: u8, size: f32) -> Element<'a, Message> {
    let (r, g, b) = flags::severity_rgb(severity);
    let color = Color::from_rgb8(r, g, b);
    let style =
        move |_: &Theme| iced::widget::text::Style { color: Some(color) };
    let glyph: Element<'a, Message> = match severity {
        3 => icon::warning().width(13).height(13).style(style).into(),
        2 => icon::dot_circled().width(13).height(13).style(style).into(),
        _ => icon::circle_empty()
            .width(13)
            .height(13)
            .style(style)
            .into(),
    };

    row![glyph, text(severity.to_string()).size(size)]
        .spacing(5)
        .align_y(Alignment::Center)
        .into()
}

/// The entries that match the search and the severity filter.
fn filter<'a>(
    entries: &'a [Entry],
    search: &str,
    severity: Option<u8>,
    default: u8,
    with_severity: bool,
) -> Vec<&'a Entry> {
    let search = search.trim().to_lowercase();

    entries
        .iter()
        .filter(|entry| {
            let level = if entry.severity == 0 {
                default
            } else {
                entry.severity
            };
            (!with_severity || severity.is_none_or(|s| s == level))
                && (search.is_empty()
                    || entry.word.to_lowercase().contains(&search)
                    || entry.meaning.to_lowercase().contains(&search))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(word: &str, meaning: &str, severity: u8) -> Entry {
        Entry {
            word: word.to_string(),
            meaning: meaning.to_string(),
            severity,
        }
    }

    #[test]
    fn filter_by_text_and_severity() {
        let entries = vec![
            entry("alpha", "first", 0),
            entry("beta", "second", 3),
            entry("gamma", "Alpha twin", 2),
        ];

        assert_eq!(filter(&entries, "", None, 1, true).len(), 3);
        assert_eq!(filter(&entries, "ALPHA", None, 1, true).len(), 2);
        assert_eq!(filter(&entries, "", Some(1), 1, true).len(), 1);
        assert_eq!(filter(&entries, "", Some(3), 1, true)[0].word, "beta");
        // The allow list has no severity, so the filter is ignored.
        assert_eq!(filter(&entries, "", Some(3), 1, false).len(), 3);
    }
}
