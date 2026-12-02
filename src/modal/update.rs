//! Update window: checks GitHub over HTTPS, installs a new Woggle build.

use std::path::PathBuf;

use data::woggle_update::{self as wu, CheckError, Release};
use iced::widget::{button, column, container, row, space, text};
use iced::{Alignment, Task};

use super::{Event, Message};
use crate::widget::Element;
use crate::{Theme, theme};

#[derive(Debug, Clone)]
pub enum Action {
    Checked(Result<Release, CheckError>),
    Install,
    Installed(Result<PathBuf, String>),
    OpenRelease,
    Restart,
}

#[derive(Debug, Clone)]
enum State {
    Checking,
    CheckFailed(String),
    Ready(Release),
    Installing(Release),
    Installed(PathBuf, Option<String>),
    Failed(Release, String),
}

#[derive(Debug, Clone)]
pub struct Update {
    lang: String,
    state: State,
}

impl Update {
    pub fn new(config: &crate::Config) -> (Self, Task<Message>) {
        (
            Self {
                lang: config.scoutlink.language.clone(),
                state: State::Checking,
            },
            Task::perform(wu::check(), |result| {
                Message::Update(Action::Checked(result))
            }),
        )
    }

    fn t(&self, key: &str) -> &'static str {
        wu::tr(&self.lang, key)
    }

    pub fn update(&mut self, action: Action) -> (Task<Message>, Option<Event>) {
        match action {
            Action::Checked(result) => {
                self.state = match result {
                    Ok(release) => State::Ready(release),
                    Err(CheckError::Failed(error)) => {
                        State::CheckFailed(error)
                    }
                };
            }
            Action::Install => {
                if let State::Ready(release) | State::Failed(release, _) =
                    self.state.clone()
                {
                    let tag = release.tag.clone();
                    self.state = State::Installing(release);

                    return (
                        Task::perform(wu::install(tag), |result| {
                            Message::Update(Action::Installed(result))
                        }),
                        None,
                    );
                }
            }
            Action::Installed(result) => {
                let release = match &self.state {
                    State::Installing(release) => Some(release.clone()),
                    _ => None,
                };
                self.state = match (result, release) {
                    (Ok(path), _) => State::Installed(path, None),
                    (Err(error), Some(release)) => {
                        State::Failed(release, error)
                    }
                    (Err(error), None) => State::CheckFailed(error),
                };
            }
            Action::OpenRelease => {
                let _ = crate::open_url::open(wu::RELEASES_URL);
            }
            Action::Restart => {
                if let State::Installed(path, _) = &self.state {
                    match wu::relaunch(path) {
                        Ok(()) => return (Task::none(), Some(Event::Quit)),
                        Err(error) => {
                            self.state =
                                State::Installed(path.clone(), Some(error));
                        }
                    }
                }
            }
        }

        (Task::none(), None)
    }

    pub fn view<'a>(&'a self, theme: &'a Theme) -> Element<'a, Message> {
        let small = theme::TEXT_SIZE - 1.0;
        let colors = theme.styles().text;
        let accent = colors.warning.color.unwrap_or(colors.primary.color);

        let btn = move |label: &'a str, primary: bool, message: Option<Message>| {
            button(text(label).size(small))
                .padding([4, 12])
                .style(move |theme, status| {
                    if primary {
                        theme::button::tinted_selected(theme, status, accent)
                    } else {
                        theme::button::tinted(theme, status, colors.primary.color)
                    }
                })
                .on_press_maybe(message)
        };
        let secondary = |label: &'a str| {
            text(label).size(small).style(theme::text::secondary)
        };

        let mut body = column![
            text(self.t("title")).size(theme::TEXT_SIZE + 3.0),
            row![
                secondary(self.t("current")),
                text(wu::tagged_version()).size(small)
            ]
            .spacing(8),
        ]
        .spacing(10);

        let mut buttons = row![space::horizontal()].spacing(6);

        match &self.state {
            State::Checking => {
                body = body.push(secondary(self.t("checking")));
            }
            State::CheckFailed(error) => {
                body = body
                    .push(text(self.t("error")).size(small))
                    .push(secondary(error.as_str()));
            }
            State::Ready(release) | State::Failed(release, _) => {
                body = body
                    .push(
                        row![
                            secondary(self.t("latest")),
                            text(release.tag.as_str()).size(small),
                            secondary(self.t("released")),
                            text(release.published.as_str()).size(small),
                        ]
                        .spacing(8),
                    )
                    .push(text(if release.is_newer() {
                        self.t("available")
                    } else {
                        self.t("up_to_date")
                    })
                    .size(small));
                if let State::Failed(_, error) = &self.state {
                    body = body.push(
                        text(format!("{}: {error}", self.t("error")))
                            .size(small)
                            .style(theme::text::error),
                    );
                }
                let can_update = release.is_newer() && wu::can_install();
                buttons = buttons
                    .push(btn(
                        self.t("update_now"),
                        can_update,
                        can_update.then_some(Message::Update(Action::Install)),
                    ))
                    .push(btn(
                        self.t("open_release"),
                        false,
                        Some(Message::Update(Action::OpenRelease)),
                    ));
            }
            State::Installing(_) => {
                body = body.push(secondary(self.t("downloading")));
            }
            State::Installed(_, error) => {
                body = body.push(text(self.t("installed")).size(small));
                if let Some(error) = error {
                    body = body.push(
                        text(format!("{}: {error}", self.t("error")))
                            .size(small)
                            .style(theme::text::error),
                    );
                }
                buttons = buttons.push(btn(
                    self.t("restart"),
                    true,
                    Some(Message::Update(Action::Restart)),
                ));
            }
        }

        buttons = buttons.push(btn(self.t("close"), false, Some(Message::Cancel)));
        body = body.push(buttons.align_y(Alignment::Center));

        container(body)
            .width(460)
            .padding(16)
            .style(theme::container::card)
            .into()
    }
}
