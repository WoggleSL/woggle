//! "Logs" window: size of the chat history, cleanup and export.

use std::path::PathBuf;

use chrono::{DateTime, Duration, Local, TimeZone, Utc};
use data::chatlog::{self, Buffer, Settings};
use iced::widget::{button, column, container, row, rule, scrollable, space, text};
use iced::{Alignment, Length, Task};

use super::{Event, Message};
use crate::widget::Element;
use crate::{Theme, icon, theme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Range {
    Session,
    Today,
    Week,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pending {
    Older(u64),
    Buffer(i64),
}

#[derive(Debug, Clone)]
pub enum Action {
    Range(Range),
    Export(i64),
    Delete(Pending),
    WarnMb(u64),
    OpenExports,
    Loaded(Result<(u64, Vec<Buffer>), String>),
    Exported(Result<chatlog::Exported, String>),
    Deleted(Result<usize, String>),
}

/// Runs blocking database work off the UI thread.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())?
}

#[derive(Debug)]
pub struct ChatLogs {
    lang: usize,
    db: PathBuf,
    buffers: Vec<Buffer>,
    total: u64,
    settings: Settings,
    range: Range,
    armed: Option<Pending>,
    status: Option<String>,
    busy: bool,
}

const WARN_CHOICES: [u64; 5] = [250, 500, 1024, 2048, 0];

fn tr(lang: usize, key: &str) -> &'static str {
    let all: [&'static str; 4] = match key {
        "title" => ["Chatlogger", "Chatlogs", "Chattloggar", "Chat logs"],
        "intro" => [
            "All chat lagres med tid i én database. Her kan du se størrelsen, rydde og eksportere.",
            "Al chat gemmes med tid i én database. Her kan du se størrelsen, rydde op og eksportere.",
            "All chatt sparas med tid i en databas. Här kan du se storleken, rensa och exportera.",
            "All chat is stored with timestamps in one database. See its size, clean up and export here.",
        ],
        "large" => [
            "Loggene er store. Vurder å slette gamle meldinger.",
            "Loggene er store. Overvej at slette gamle beskeder.",
            "Loggarna är stora. Överväg att radera gamla meddelanden.",
            "The logs are large. Consider deleting old messages.",
        ],
        "cleanup" => ["Rydd opp", "Ryd op", "Rensa", "Clean up"],
        "older" => ["Slett eldre enn", "Slet ældre end", "Radera äldre än", "Delete older than"],
        "days30" => ["30 dager", "30 dage", "30 dagar", "30 days"],
        "days90" => ["90 dager", "90 dage", "90 dagar", "90 days"],
        "year" => ["1 år", "1 år", "1 år", "1 year"],
        "warn" => ["Varsle over", "Advar over", "Varna över", "Warn above"],
        "never" => ["Aldri", "Aldrig", "Aldrig", "Never"],
        "export" => ["Eksporter", "Eksporter", "Exportera", "Export"],
        "delete" => ["Slett", "Slet", "Radera", "Delete"],
        "confirm" => ["Sikker?", "Sikker?", "Säker?", "Sure?"],
        "session" => ["Denne økten", "Denne session", "Denna session", "This session"],
        "today" => ["I dag", "I dag", "I dag", "Today"],
        "week" => ["Siste 7 dager", "Sidste 7 dage", "Senaste 7 dagarna", "Last 7 days"],
        "all" => ["Alt", "Alt", "Allt", "Everything"],
        "messages" => ["meldinger", "beskeder", "meddelanden", "messages"],
        "since" => ["siden", "siden", "sedan", "since"],
        "empty" => ["Ingen logger ennå.", "Ingen logs endnu.", "Inga loggar ännu.", "No logs yet."],
        "folder" => ["Åpne eksportmappe", "Åbn eksportmappe", "Öppna exportmapp", "Open export folder"],
        "close" => ["Lukk", "Luk", "Stäng", "Close"],
        "exported" => ["Eksportert", "Eksporteret", "Exporterade", "Exported"],
        "lines" => ["linjer til", "linjer til", "rader till", "lines to"],
        "deleted" => ["Slettet", "Slettede", "Raderade", "Deleted"],
        "restart" => [
            "(vises helt etter omstart)",
            "(vises helt efter genstart)",
            "(syns helt efter omstart)",
            "(fully visible after a restart)",
        ],
        "error" => ["Feil", "Fejl", "Fel", "Error"],
        "skipped" => [
            "rader kunne ikke leses og mangler",
            "rækker kunne ikke læses og mangler",
            "rader kunde inte läsas och saknas",
            "rows could not be read and are missing",
        ],
        _ => ["?", "?", "?", "?"],
    };
    all[lang.min(3)]
}

pub fn export_dir() -> PathBuf {
    dirs_next::document_dir()
        .or_else(dirs_next::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Woggle logs")
}

impl ChatLogs {
    pub fn new(config: &crate::Config) -> (Self, Task<Message>) {
        let lang = match config.scoutlink.language.as_str() {
            "da" => 1,
            "sv" => 2,
            "en" => 3,
            _ => 0,
        };
        let mut state = Self {
            lang,
            db: chatlog::db_path(),
            buffers: Vec::new(),
            total: 0,
            settings: Settings::load(),
            range: Range::Session,
            armed: None,
            status: None,
            busy: true,
        };
        let task = state.reload();
        (state, task)
    }

    fn t(&self, key: &str) -> &'static str {
        tr(self.lang, key)
    }

    fn reload(&mut self) -> Task<Message> {
        self.busy = true;
        let db = self.db.clone();
        Task::perform(
            blocking(move || {
                chatlog::refresh_cached_bytes();
                let total = chatlog::database_bytes(
                    db.parent().unwrap_or(std::path::Path::new(".")),
                );
                let buffers =
                    chatlog::buffers(&db).map_err(|e| e.to_string())?;
                Ok((total, buffers))
            }),
            |result| Message::ChatLogs(Action::Loaded(result)),
        )
    }

    fn range_bounds(&self) -> (Option<DateTime<Utc>>, &'static str) {
        let now = Local::now();
        match self.range {
            Range::Session => (self.settings.current_session(), "session"),
            Range::Today => (
                Local
                    .from_local_datetime(&now.date_naive().and_hms_opt(0, 0, 0).unwrap_or_default())
                    .earliest()
                    .map(|time| time.with_timezone(&Utc)),
                "today",
            ),
            Range::Week => (Some(Utc::now() - Duration::days(7)), "7days"),
            Range::All => (None, "all"),
        }
    }

    pub fn update(&mut self, action: Action) -> (Task<Message>, Option<Event>) {
        match action {
            Action::Range(range) => {
                self.range = range;
                self.armed = None;
            }
            Action::WarnMb(mb) => {
                self.settings.warn_mb = mb;
                if let Err(error) = self.settings.save() {
                    self.status = Some(format!("{}: {error}", self.t("error")));
                }
            }
            Action::OpenExports => {
                let dir = export_dir();
                if let Err(error) = std::fs::create_dir_all(&dir)
                    .and_then(|()| open::that_detached(&dir))
                {
                    self.status =
                        Some(format!("{}: {error}", self.t("error")));
                }
            }
            Action::Loaded(result) => {
                self.busy = false;
                match result {
                    Ok((total, buffers)) => {
                        self.total = total;
                        self.buffers = buffers;
                    }
                    Err(error) => {
                        self.buffers.clear();
                        self.status =
                            Some(format!("{}: {error}", self.t("error")));
                    }
                }
            }
            Action::Exported(result) => {
                self.busy = false;
                self.status = Some(match result {
                    Ok(done) => {
                        let mut text = format!(
                            "{} {} {} {}",
                            self.t("exported"),
                            done.lines,
                            self.t("lines"),
                            done.path.display()
                        );
                        if done.skipped > 0 {
                            text.push_str(&format!(
                                " ({} {})",
                                done.skipped,
                                self.t("skipped")
                            ));
                        }
                        text
                    }
                    Err(error) => format!("{}: {error}", self.t("error")),
                });
            }
            Action::Deleted(result) => {
                self.status = Some(match result {
                    Ok(count) => format!(
                        "{} {count} {} {}",
                        self.t("deleted"),
                        self.t("messages"),
                        self.t("restart")
                    ),
                    Err(error) => format!("{}: {error}", self.t("error")),
                });
                return (self.reload(), None);
            }
            Action::Export(history) => {
                self.armed = None;
                if self.busy {
                    return (Task::none(), None);
                }
                if let Some(buffer) = self
                    .buffers
                    .iter()
                    .find(|b| b.history == history)
                    .cloned()
                {
                    let (from, label) = self.range_bounds();
                    let out =
                        export_dir().join(chatlog::export_name(&buffer, label));
                    let db = self.db.clone();
                    self.busy = true;
                    return (
                        Task::perform(
                            blocking(move || {
                                chatlog::export(&db, &buffer, from, None, &out)
                                    .map_err(|e| e.to_string())
                            }),
                            |result| Message::ChatLogs(Action::Exported(result)),
                        ),
                        None,
                    );
                }
            }
            Action::Delete(pending) => {
                if self.busy {
                    return (Task::none(), None);
                }
                if self.armed != Some(pending) {
                    // First click only arms the button.
                    self.armed = Some(pending);
                    return (Task::none(), None);
                }
                self.armed = None;
                let db = self.db.clone();
                let (history, before) = match pending {
                    Pending::Older(days) => (
                        None,
                        Utc::now()
                            - Duration::days(i64::try_from(days).unwrap_or(0)),
                    ),
                    Pending::Buffer(history) => {
                        (Some(history), Utc::now() + Duration::days(1))
                    }
                };
                self.busy = true;
                return (
                    Task::perform(
                        blocking(move || {
                            chatlog::delete_before(&db, history, before)
                                .map_err(|e| e.to_string())
                        }),
                        |result| Message::ChatLogs(Action::Deleted(result)),
                    ),
                    None,
                );
            }
        }
        (Task::none(), None)
    }

    pub fn view<'a>(&'a self, theme: &'a Theme) -> Element<'a, Message> {
        let small = theme::TEXT_SIZE - 1.0;
        let colors = theme.styles().text;
        let accent = colors.warning.color.unwrap_or(colors.primary.color);
        let danger = colors.error.color;
        let act = |action: Action| Message::ChatLogs(action);

        let chip = move |label: &'a str, selected: bool, message: Message| {
            button(text(label).size(small - 1.0))
                .padding([2, 9])
                .style(move |theme, status| {
                    if selected {
                        theme::button::tinted_selected(theme, status, accent)
                    } else {
                        theme::button::tinted(theme, status, colors.primary.color)
                    }
                })
                .on_press(message)
        };
        let delete_button = move |label: &'a str, pending: Pending, armed: bool| {
            button(text(if armed { tr(self.lang, "confirm") } else { label }).size(small - 1.0))
                .padding([2, 9])
                .style(move |theme, status| {
                    if armed {
                        theme::button::tinted_selected(theme, status, danger)
                    } else {
                        theme::button::action_danger(theme, status)
                    }
                })
                .on_press(act(Action::Delete(pending)))
        };

        let action = move |label: &'a str, primary: bool, message: Message| {
            button(text(label).size(small - 1.0))
                .padding([theme::SPACE_XS, theme::SPACE_M])
                .style(move |theme, status| {
                    if primary {
                        theme::button::action_primary(theme, status)
                    } else {
                        theme::button::action_secondary(theme, status)
                    }
                })
                .on_press(message)
        };

        let close = button(icon::cancel().size(12))
            .padding(6)
            .style(theme::button::action_secondary)
            .on_press(Message::Cancel);

        let header = row![
            column![
                text(self.t("title")).size(theme::TEXT_SIZE + 3.0),
                text(chatlog::human_size(self.total))
                    .size(small)
                    .style(theme::text::secondary),
            ]
            .spacing(2),
            space::horizontal(),
            close,
        ]
        .align_y(Alignment::Center);

        let mut body = column![
            header,
            text(self.t("intro")).size(small).style(theme::text::secondary),
        ]
        .spacing(10);

        if self.settings.is_large(self.total) {
            body = body.push(
                container(text(self.t("large")).size(small))
                    .padding([6, 10])
                    .width(Length::Fill)
                    .style(move |theme: &Theme| theme::container::chip(theme, danger)),
            );
        }

        let is = |p: Pending| self.armed == Some(p);
        let cleanup = column![
            text(self.t("cleanup")).size(small).style(theme::text::secondary),
            row![
                text(self.t("older")).size(small),
                delete_button(self.t("days30"), Pending::Older(30), is(Pending::Older(30))),
                delete_button(self.t("days90"), Pending::Older(90), is(Pending::Older(90))),
                delete_button(self.t("year"), Pending::Older(365), is(Pending::Older(365))),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            WARN_CHOICES.iter().fold(
                row![text(self.t("warn")).size(small)].spacing(6).align_y(Alignment::Center),
                |r, mb| {
                    let label: &'a str = match mb {
                        0 => self.t("never"),
                        250 => "250 MB",
                        500 => "500 MB",
                        1024 => "1 GB",
                        _ => "2 GB",
                    };
                    r.push(chip(label, self.settings.warn_mb == *mb, act(Action::WarnMb(*mb))))
                },
            ),
        ]
        .spacing(8);
        body = body.push(container(cleanup).padding(10).width(Length::Fill).style(theme::container::section));

        let ranges = [
            (Range::Session, "session"),
            (Range::Today, "today"),
            (Range::Week, "week"),
            (Range::All, "all"),
        ]
        .into_iter()
        .fold(
            row![text(self.t("export")).size(small)].spacing(6).align_y(Alignment::Center),
            |r, (range, key)| r.push(chip(self.t(key), self.range == range, act(Action::Range(range)))),
        );

        let list = if self.buffers.is_empty() {
            column![text(self.t("empty")).size(small).style(theme::text::secondary)]
        } else {
            column(self.buffers.iter().map(|buffer| {
                let name = if buffer.kind == "server" {
                    buffer.server.clone()
                } else {
                    format!("{} · {}", buffer.target, buffer.server)
                };
                let since = buffer
                    .oldest
                    .map(|time| time.with_timezone(&Local).format("%d.%m.%Y").to_string())
                    .unwrap_or_default();
                row![
                    column![
                        text(name).size(small),
                        text(format!(
                            "{} {} · {} · {} {since}",
                            buffer.messages,
                            self.t("messages"),
                            chatlog::human_size(buffer.bytes),
                            self.t("since"),
                        ))
                        .size(small - 2.0)
                        .style(theme::text::secondary),
                    ]
                    .spacing(1)
                    .width(Length::Fill),
                    action(self.t("export"), false, act(Action::Export(buffer.history))),
                    delete_button(
                        self.t("delete"),
                        Pending::Buffer(buffer.history),
                        is(Pending::Buffer(buffer.history)),
                    ),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .into()
            }))
            .spacing(6)
        };

        body = body.push(
            container(
                column![ranges, rule::horizontal(1), scrollable(list).height(Length::Fixed(260.0))]
                    .spacing(8),
            )
            .padding(10)
            .width(Length::Fill)
            .style(theme::container::section),
        );

        if let Some(status) = &self.status {
            body = body.push(text(status.as_str()).size(small - 1.0).style(theme::text::secondary));
        }

        body = body.push(
            row![
                space::horizontal(),
                action(self.t("folder"), false, act(Action::OpenExports)),
                action(self.t("close"), true, Message::Cancel),
            ]
            .spacing(6),
        );

        container(body)
            .width(600)
            .padding(theme::MODAL_PADDING)
            .style(theme::container::card)
            .into()
    }
}

