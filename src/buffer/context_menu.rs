use std::str::FromStr;
use std::string::ToString;

use chrono::{DateTime, Utc};
use data::config::actions::NicknameClickAction;
use data::dashboard::BufferAction;
use data::target::Target;
use data::user::Nick;
use data::{
    Config, Server, User, buffer, ctcp, history, isupport, message, metadata,
    preview, target,
};
use iced::widget::{Space, button, center, column, container, row, rule, span};
use iced::{
    Background, Border, Color, ContentFit, Length, Padding, alignment, mouse,
};
use url::Url;

use crate::widget::{
    Element, Renderer, color_dot, context_menu, double_pass, image,
    selectable_rich_text, selectable_text, text,
};
use crate::{Theme, font, icon, theme, widget};

#[derive(Clone)]
pub struct UserContext<'a> {
    pub server: &'a Server,
    pub prefix: &'a [isupport::PrefixMap],
    pub channel: Option<&'a target::Channel>,
    pub registry: &'a dyn metadata::Registry,
    pub avatar: Option<UserAvatar<'a>>,
    pub user: &'a User,
    pub current_user: Option<&'a User>,
    pub relayed_by: Option<&'a Nick>,
    pub message: Option<&'a message::Message>,
}

#[derive(Clone)]
pub struct UrlContext<'a> {
    pub url: &'a str,
    pub message: Option<&'a message::Message>,
}

#[derive(Clone)]
pub struct ChannelContext<'a> {
    pub server: &'a Server,
    pub channel: &'a target::Channel,
    pub is_open: bool,
    pub message: Option<&'a message::Message>,
}

pub trait ChannelsContext {
    fn is_focused(&self, server: &Server, channel: &target::Channel) -> bool;
    fn is_open(&self, server: &Server, channel: &target::Channel) -> bool;

    fn channel_entries(
        &self,
        server: &Server,
        channel: &target::Channel,
    ) -> Vec<Entry> {
        Entry::channel_list(
            self.is_open(server, channel),
            self.is_focused(server, channel),
        )
    }

    fn channel_context<'a>(
        &'a self,
        server: &'a Server,
        channel: &'a target::Channel,
        message: Option<&'a message::MessageDisplay>,
    ) -> ChannelContext<'a> {
        ChannelContext {
            server,
            channel,
            is_open: self.is_open(server, channel),
            message: message.map(|message| message.inner.as_ref()),
        }
    }
}

#[derive(Clone)]
pub enum Context<'a> {
    User(UserContext<'a>),
    Url(UrlContext<'a>),
    Channel(ChannelContext<'a>),
    Timestamp(&'a DateTime<Utc>),
    NotSentMessage(&'a message::Time, &'a history::Id),
    Message { message: &'a message::Message },
}

impl<'a> Context<'a> {
    pub fn link(
        link: &'a message::Link,
        into_user_context: Option<impl Fn(&'a User) -> UserContext<'a>>,
        into_url_context: Option<impl Fn(&'a str) -> UrlContext<'a>>,
        into_channel_context: Option<
            impl Fn(&'a Server, &'a target::Channel) -> ChannelContext<'a>,
        >,
    ) -> Option<Context<'a>> {
        match link {
            message::Link::User(_, user)
            | message::Link::ExpandMessage(
                _,
                _,
                Some(message::LinkContext::User(user)),
            )
            | message::Link::ContractMessage(
                _,
                _,
                Some(message::LinkContext::User(user)),
            ) => into_user_context.map(|into_user_context| {
                Context::User(into_user_context(user))
            }),
            message::Link::Url(url)
            | message::Link::ExpandMessage(
                _,
                _,
                Some(message::LinkContext::Url(url)),
            )
            | message::Link::ContractMessage(
                _,
                _,
                Some(message::LinkContext::Url(url)),
            ) => into_url_context
                .map(|into_url_context| Context::Url(into_url_context(url))),
            message::Link::Channel(server, channel, _)
            | message::Link::GoToMessage(
                buffer::Upstream::Channel(server, channel),
                _,
                _,
            )
            | message::Link::ExpandMessage(
                _,
                _,
                Some(message::LinkContext::Channel(server, channel)),
            )
            | message::Link::ContractMessage(
                _,
                _,
                Some(message::LinkContext::Channel(server, channel)),
            ) => into_channel_context.map(|into_channel_context| {
                Context::Channel(into_channel_context(server, channel))
            }),
            message::Link::GoToMessage(..)
            | message::Link::ExpandMessage(..)
            | message::Link::ContractMessage(..) => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Entry {
    // user context
    Whois,
    Whowas,
    Query,
    SearchMessages,
    ToggleAccessLevelOp,
    ToggleAccessLevelVoice,
    SendFile,
    UserInfo,
    UserMetadata,
    HorizontalRule,
    CtcpRequestTime,
    CtcpRequestVersion,
    /// Custom action panel from `[context_menu.panel]`; bool = we are op.
    ActionPanel(bool),
    // url context
    CopyUrl,
    OpenUrl,
    HidePreview,
    ShowPreview,
    // channel context
    CopyChannel,
    OpenChannelInNewPane,
    OpenChannelInNewWindow,
    OpenChannelInFocusedPane,
    // timestamp context
    Timestamp,
    // not sent message context
    DeleteMessage,
    ResendMessage,
    // message context
    CopyMessage,
    CopyRedaction,
    Reply,
    AddReaction,
    Redact,
    HideWithRedaction,
    ShowRedactedMessage,
}

#[derive(Debug, Clone)]
pub enum UserAvatar<'a> {
    Pending,
    Loaded(&'a data::Image),
}

impl Entry {
    pub fn link_list<'a>(
        link: &'a message::Link,
        into_user_list: Option<impl Fn(&'a User) -> Vec<Self>>,
        into_url_list: Option<impl Fn(&'a str) -> Vec<Self>>,
        into_channel_list: Option<
            impl Fn(&'a Server, &'a target::Channel) -> Vec<Self>,
        >,
    ) -> Vec<Self> {
        match link {
            message::Link::User(_, user)
            | message::Link::ExpandMessage(
                _,
                _,
                Some(message::LinkContext::User(user)),
            )
            | message::Link::ContractMessage(
                _,
                _,
                Some(message::LinkContext::User(user)),
            ) => into_user_list
                .map_or(vec![], |into_user_list| into_user_list(user)),
            message::Link::Url(url)
            | message::Link::ExpandMessage(
                _,
                _,
                Some(message::LinkContext::Url(url)),
            )
            | message::Link::ContractMessage(
                _,
                _,
                Some(message::LinkContext::Url(url)),
            ) => {
                into_url_list.map_or(vec![], |into_url_list| into_url_list(url))
            }
            message::Link::Channel(server, channel, _)
            | message::Link::GoToMessage(
                buffer::Upstream::Channel(server, channel),
                _,
                _,
            )
            | message::Link::ExpandMessage(
                _,
                _,
                Some(message::LinkContext::Channel(server, channel)),
            )
            | message::Link::ContractMessage(
                _,
                _,
                Some(message::LinkContext::Channel(server, channel)),
            ) => into_channel_list.map_or(vec![], |into_channel_list| {
                into_channel_list(server, channel)
            }),
            message::Link::GoToMessage(..)
            | message::Link::ExpandMessage(..)
            | message::Link::ContractMessage(..) => vec![],
        }
    }

    pub fn not_sent_message_list(can_resend: bool) -> Vec<Self> {
        if can_resend {
            vec![Entry::DeleteMessage, Entry::ResendMessage]
        } else {
            vec![Entry::DeleteMessage]
        }
    }

    pub fn timestamp_list() -> Vec<Self> {
        vec![Entry::Timestamp]
    }

    pub fn message_list(
        has_redaction: bool,
        redaction_expanded: Option<bool>,
        can_send_reactions: bool,
        can_redact: bool,
        can_send_replies: bool,
    ) -> Vec<Self> {
        let mut entries = vec![];

        if let Some(redaction_expanded) = redaction_expanded {
            entries.push(if redaction_expanded {
                Entry::HideWithRedaction
            } else {
                Entry::ShowRedactedMessage
            });

            entries.push(Entry::HorizontalRule);
        }

        entries.push(Entry::CopyMessage);
        if has_redaction {
            entries.push(Entry::CopyRedaction);
        }

        if can_send_replies || can_send_reactions || can_redact {
            entries.push(Entry::HorizontalRule);
        }

        if can_send_replies {
            entries.push(Entry::Reply);
        }

        if can_send_reactions {
            entries.push(Entry::AddReaction);
        }

        if can_redact {
            entries.push(Entry::Redact);
        }

        entries
    }

    pub fn channel_list(is_open: bool, is_focused: bool) -> Vec<Self> {
        let mut entries = vec![Entry::CopyChannel];

        if !is_open {
            entries.push(Entry::OpenChannelInNewPane);
            entries.push(Entry::OpenChannelInNewWindow);
        }

        if !is_focused {
            entries.push(Entry::OpenChannelInFocusedPane);
        }

        entries
    }

    pub fn url_list(preview_hidden: Option<bool>) -> Vec<Self> {
        let mut entries = vec![];

        entries.push(Entry::CopyUrl);
        entries.push(Entry::OpenUrl);

        if let Some(preview_hidden) = preview_hidden {
            entries.push(Entry::HorizontalRule);
            entries.push(if preview_hidden {
                Entry::ShowPreview
            } else {
                Entry::HidePreview
            });
        }

        entries
    }

    pub fn user_list(
        is_channel: bool,
        user_in_channel: Option<&User>,
        our_user: Option<&User>,
        file_transfer_enabled: bool,
        has_metadata: bool,
        relayed_by: Option<&Nick>,
        message_is_rerouted: bool,
    ) -> Vec<Self> {
        let mut user_info_entries = vec![Entry::UserInfo];

        if relayed_by.is_some() {
            return user_info_entries;
        }

        if has_metadata {
            user_info_entries.push(Entry::HorizontalRule);
            user_info_entries.push(Entry::UserMetadata);
        }

        if is_channel {
            if user_in_channel.is_none() {
                let mut list = user_info_entries;

                list.push(Entry::HorizontalRule);

                if message_is_rerouted {
                    list.push(Entry::Whois);
                    list.push(Entry::SearchMessages);
                } else {
                    // Gone from the channel: keep what works on absent
                    // users. The panel disables what needs presence.
                    let we_are_op = our_user.is_some_and(|u| {
                        u.has_access_level(data::user::AccessLevel::Oper)
                    });
                    list.extend([
                        Entry::Whois,
                        Entry::Whowas,
                        Entry::Query,
                        Entry::SearchMessages,
                        Entry::HorizontalRule,
                        Entry::ActionPanel(we_are_op),
                    ]);
                }

                list
            } else if our_user.is_some_and(|u| {
                u.has_access_level(data::user::AccessLevel::Oper)
            }) {
                let mut list = user_info_entries;
                list.extend([
                    Entry::HorizontalRule,
                    Entry::Whois,
                    Entry::Query,
                    Entry::SearchMessages,
                ]);

                if file_transfer_enabled {
                    list.push(Entry::SendFile);
                }

                list.extend(vec![
                    Entry::HorizontalRule,
                    Entry::ToggleAccessLevelOp,
                    Entry::ToggleAccessLevelVoice,
                    Entry::HorizontalRule,
                    Entry::ActionPanel(true),
                ]);

                list
            } else {
                let mut list = user_info_entries;
                list.extend([
                    Entry::HorizontalRule,
                    Entry::Whois,
                    Entry::Query,
                    Entry::SearchMessages,
                ]);

                if file_transfer_enabled {
                    list.push(Entry::SendFile);
                }

                list.extend(vec![
                    Entry::HorizontalRule,
                    Entry::ActionPanel(false),
                ]);

                list
            }
        } else {
            // In a query, server notice, or WALLOPS scenario we don't know
            // whether the user is online or not
            let mut list =
                vec![Entry::Whois, Entry::Whowas, Entry::SearchMessages];

            if file_transfer_enabled {
                list.push(Entry::SendFile);
            }

            list.extend([
                Entry::HorizontalRule,
            ]);

            list
        }
    }

    pub fn view<'a>(
        self,
        context: Option<Context<'_>>,
        length: Length,
        config: &'a Config,
        theme: &'a Theme,
        selected: bool,
    ) -> Element<'a, Message> {
        context.map_or(row![].into(), |context| match (self, context) {
            (
                Entry::UserInfo,
                Context::User(UserContext {
                    user,
                    current_user,
                    relayed_by,
                    ..
                }),
            ) => user_info(
                current_user,
                relayed_by,
                user.nickname().to_owned(),
                length,
                config,
                theme,
            ),
            (
                Entry::UserMetadata,
                Context::User(UserContext {
                    user,
                    registry,
                    avatar,
                    ..
                }),
            ) => user_metadata(
                user,
                registry,
                avatar.as_ref(),
                config,
                theme,
                length,
            ),
            (
                Entry::ActionPanel(we_are_op),
                Context::User(UserContext {
                    server,
                    channel: Some(channel),
                    user,
                    current_user,
                    ..
                }),
            ) => action_panel(
                we_are_op,
                current_user.is_none(),
                server,
                channel,
                user,
                length,
                config,
                theme,
            ),
            (Entry::ActionPanel(_), _) => row![].into(),
            (Entry::HorizontalRule, _) => match length {
                Length::Fill => {
                    container(rule::horizontal(1)).padding([0, 6]).into()
                }
                _ => Space::new().width(length).height(1).into(),
            },
            (_, context) => self.as_label_and_message(&context, config).map_or(
                row![].into(),
                |(label, message)| {
                    menu_button(label, message, selected, length, theme, config)
                },
            ),
        })
    }

    pub fn as_label_and_message(
        &self,
        context: &Context<'_>,
        config: &Config,
    ) -> Option<(String, Option<Message>)> {
        match (self, context) {
            (Entry::Whois, Context::User(UserContext { server, user, .. })) => {
                Some((
                    "Whois".to_string(),
                    Some(Message::Whois(
                        (*server).clone(),
                        user.nickname().to_owned(),
                    )),
                ))
            }
            (
                Entry::Whowas,
                Context::User(UserContext { server, user, .. }),
            ) => Some((
                "Whowas".to_string(),
                Some(Message::Whowas(
                    (*server).clone(),
                    user.nickname().to_owned(),
                )),
            )),
            (
                Entry::SearchMessages,
                Context::User(UserContext { user, .. }),
            ) => Some((
                "Search messages".to_string(),
                Some(Message::SearchMessages(user.nickname().to_owned())),
            )),
            (Entry::Query, Context::User(UserContext { server, user, .. })) => {
                Some((
                    "Message".to_string(),
                    Some(Message::OpenTarget(
                        (*server).clone(),
                        target::Query::from(*user).into_target(),
                        config.actions.buffer.message_user,
                    )),
                ))
            }
            (
                Entry::ToggleAccessLevelOp,
                Context::User(UserContext {
                    server,
                    prefix,
                    channel,
                    user,
                    ..
                }),
            ) => {
                let operator_mode = prefix.iter().find_map(|prefix_map| {
                    (prefix_map.prefix == '@').then_some(prefix_map.mode)
                });

                if let (Some(channel), Some(operator_mode)) =
                    (channel, operator_mode)
                {
                    let is_op =
                        user.has_access_level(data::user::AccessLevel::Oper);
                    let prefix = if is_op { "-" } else { "+" };
                    let action = format!("{prefix}{operator_mode}");

                    Some((
                        format!(
                            "{} Op ({action})",
                            if is_op { "Take" } else { "Give" }
                        ),
                        Some(Message::ToggleAccessLevel(
                            (*server).clone(),
                            (*channel).clone(),
                            user.nickname().to_owned(),
                            action,
                        )),
                    ))
                } else {
                    None
                }
            }
            (
                Entry::ToggleAccessLevelVoice,
                Context::User(UserContext {
                    server,
                    prefix,
                    channel,
                    user,
                    ..
                }),
            ) => {
                let voice_mode = prefix.iter().find_map(|prefix_map| {
                    (prefix_map.prefix == '+').then_some(prefix_map.mode)
                });

                if let (Some(channel), Some(voice_mode)) = (channel, voice_mode)
                {
                    let has_voice =
                        user.has_access_level(data::user::AccessLevel::Voice);
                    let prefix = if has_voice { "-" } else { "+" };
                    let action = format!("{prefix}{voice_mode}");

                    Some((
                        format!(
                            "{} Voice ({action})",
                            if has_voice { "Take" } else { "Give" }
                        ),
                        Some(Message::ToggleAccessLevel(
                            (*server).clone(),
                            (*channel).clone(),
                            user.nickname().to_owned(),
                            action,
                        )),
                    ))
                } else {
                    None
                }
            }
            (
                Entry::SendFile,
                Context::User(UserContext { server, user, .. }),
            ) => Some((
                "Send File".to_string(),
                Some(Message::SendFile((*server).clone(), (*user).clone())),
            )),
            (
                Entry::CtcpRequestTime,
                Context::User(UserContext { server, user, .. }),
            ) => Some((
                config.scoutlink.t("ctcp_time_menu").to_string(),
                Some(Message::CtcpRequest(
                    ctcp::Command::Time,
                    (*server).clone(),
                    user.nickname().to_owned(),
                    None,
                )),
            )),
            (
                Entry::CtcpRequestVersion,
                Context::User(UserContext { server, user, .. }),
            ) => Some((
                config.scoutlink.t("ctcp_version_menu").to_string(),
                Some(Message::CtcpRequest(
                    ctcp::Command::Version,
                    (*server).clone(),
                    user.nickname().to_owned(),
                    None,
                )),
            )),
            (Entry::CopyUrl, Context::Url(UrlContext { url, .. })) => Some((
                "Copy URL".to_string(),
                Some(Message::CopyText(url.to_string())),
            )),
            (Entry::OpenUrl, Context::Url(UrlContext { url, .. })) => Some((
                "Open URL".to_string(),
                Some(Message::OpenUrl(url.to_string())),
            )),
            (
                Entry::HidePreview,
                Context::Url(UrlContext { url, message, .. }),
            ) => Some((
                "Hide preview".to_string(),
                message.map(|message| {
                    Message::HidePreview(
                        preview_history(message),
                        message.history_id,
                        message.time,
                        url.to_string(),
                    )
                }),
            )),
            (
                Entry::ShowPreview,
                Context::Url(UrlContext { url, message, .. }),
            ) => Some((
                "Show preview".to_string(),
                message.map(|message| {
                    Message::ShowPreview(
                        preview_history(message),
                        message.history_id,
                        message.time,
                        url.to_string(),
                    )
                }),
            )),
            (
                Entry::CopyChannel,
                Context::Channel(ChannelContext { channel, .. }),
            ) => Some((
                "Copy channel".to_string(),
                Some(Message::CopyText(channel.to_string())),
            )),
            (
                Entry::OpenChannelInNewPane,
                Context::Channel(ChannelContext {
                    server, channel, ..
                }),
            ) => Some((
                "Open channel in new pane".to_string(),
                Some(Message::OpenTarget(
                    (*server).clone(),
                    channel.to_target(),
                    BufferAction::NewPane,
                )),
            )),
            (
                Entry::OpenChannelInNewWindow,
                Context::Channel(ChannelContext {
                    server, channel, ..
                }),
            ) => Some((
                "Open channel in new window".to_string(),
                Some(Message::OpenTarget(
                    (*server).clone(),
                    channel.to_target(),
                    BufferAction::NewWindow,
                )),
            )),
            (
                Entry::OpenChannelInFocusedPane,
                Context::Channel(ChannelContext {
                    server,
                    channel,
                    is_open,
                    ..
                }),
            ) => Some((
                if *is_open {
                    "Swap channel pane with current pane".to_string()
                } else {
                    "Replace current pane with channel".to_string()
                },
                Some(Message::OpenTarget(
                    (*server).clone(),
                    channel.to_target(),
                    BufferAction::ReplacePane,
                )),
            )),
            (Entry::Timestamp, Context::Timestamp(date_time)) => Some((
                config.buffer.format_context_menu_timestamp(date_time),
                Some(Message::CopyTimestamp(**date_time)),
            )),
            (
                Entry::DeleteMessage,
                Context::NotSentMessage(time, history_id),
            ) => Some((
                "Delete Message".to_string(),
                Some(Message::DeleteMessage(**time, **history_id)),
            )),
            (
                Entry::ResendMessage,
                Context::NotSentMessage(time, history_id),
            ) => Some((
                "Re-send Message".to_string(),
                Some(Message::ResendMessage(**time, **history_id)),
            )),
            (
                Entry::CopyMessage,
                Context::Message { message, .. }
                | Context::User(UserContext {
                    message: Some(message),
                    ..
                })
                | Context::Url(UrlContext {
                    message: Some(message),
                    ..
                })
                | Context::Channel(ChannelContext {
                    message: Some(message),
                    ..
                }),
            ) => Some((
                "Copy message".to_string(),
                Some(Message::CopyText(message.text().into_owned())),
            )),
            (
                Entry::CopyRedaction,
                Context::Message { message, .. }
                | Context::User(UserContext {
                    message: Some(message),
                    ..
                })
                | Context::Url(UrlContext {
                    message: Some(message),
                    ..
                })
                | Context::Channel(ChannelContext {
                    message: Some(message),
                    ..
                }),
            ) => message.redaction.as_ref().map(|redaction| {
                (
                    "Copy redaction".to_string(),
                    Some(Message::CopyText(redaction.message())),
                )
            }),
            (
                Entry::Reply,
                Context::Message { message, .. }
                | Context::User(UserContext {
                    message: Some(message),
                    ..
                })
                | Context::Url(UrlContext {
                    message: Some(message),
                    ..
                })
                | Context::Channel(ChannelContext {
                    message: Some(message),
                    ..
                }),
            ) => {
                message
                    .id
                    .as_ref()
                    .zip(message.user())
                    .map(|(msgid, user)| {
                        (
                            "Reply".to_string(),
                            Some(Message::Reply {
                                msgid: msgid.clone(),
                                time: message.time,
                                to_nick: user.nickname().to_owned(),
                            }),
                        )
                    })
            }
            (
                Entry::AddReaction,
                Context::Message { message }
                | Context::User(UserContext {
                    message: Some(message),
                    ..
                })
                | Context::Url(UrlContext {
                    message: Some(message),
                    ..
                })
                | Context::Channel(ChannelContext {
                    message: Some(message),
                    ..
                }),
            ) => message.id.as_ref().map(|msgid| {
                (
                    "Add reaction".to_string(),
                    Some(Message::OpenReactionModal(
                        msgid.clone(),
                        message.time,
                    )),
                )
            }),
            (
                Entry::Redact,
                Context::Message { message, .. }
                | Context::User(UserContext {
                    message: Some(message),
                    ..
                })
                | Context::Url(UrlContext {
                    message: Some(message),
                    ..
                })
                | Context::Channel(ChannelContext {
                    message: Some(message),
                    ..
                }),
            ) => message.id.as_ref().map(|msgid| {
                (
                    "Redact message".to_string(),
                    Some(Message::Redact(msgid.clone())),
                )
            }),
            (
                Entry::HideWithRedaction,
                Context::Message { message, .. }
                | Context::User(UserContext {
                    message: Some(message),
                    ..
                })
                | Context::Url(UrlContext {
                    message: Some(message),
                    ..
                })
                | Context::Channel(ChannelContext {
                    message: Some(message),
                    ..
                }),
            ) => Some((
                "Hide with redaction".to_string(),
                Some(Message::ContractMessage(
                    message.time,
                    message.history_id,
                )),
            )),
            (Entry::ShowRedactedMessage, Context::Message { message, .. }) => {
                Some((
                    "Show redacted message".to_string(),
                    Some(Message::ExpandMessage(
                        message.time,
                        message.history_id,
                    )),
                ))
            }
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    Whois(Server, Nick),
    Whowas(Server, Nick),
    SearchMessages(Nick),
    OpenTarget(Server, Target, BufferAction),
    ToggleAccessLevel(Server, target::Channel, Nick, String),
    SendFile(Server, User),
    InsertNickname(Nick),
    CtcpRequest(ctcp::Command, Server, Nick, Option<String>),
    RunCommands(Server, target::Channel, Vec<String>),
    SetBanMinutes(u32),
    SetPanelLanguage(u8),
    CopyText(String),
    OpenUrl(String),
    HidePreview(Option<history::Kind>, history::Id, message::Time, String),
    ShowPreview(Option<history::Kind>, history::Id, message::Time, String),
    CopyTimestamp(DateTime<Utc>),
    #[allow(clippy::enum_variant_names)]
    DeleteMessage(message::Time, history::Id),
    #[allow(clippy::enum_variant_names)]
    ResendMessage(message::Time, history::Id),
    OpenReactionModal(message::Id, message::Time),
    Redact(message::Id),
    Reply {
        msgid: message::Id,
        time: message::Time,
        to_nick: Nick,
    },
    LoadUserAvatar(Server, url::Url),
    Link(message::Link),
    #[allow(clippy::enum_variant_names)]
    ExpandMessage(message::Time, history::Id),
    #[allow(clippy::enum_variant_names)]
    ContractMessage(message::Time, history::Id),
}

#[derive(Debug, Clone)]
pub enum Event {
    SendWhois(Server, Nick),
    SendWhowas(Server, Nick),
    SearchMessages(Nick),
    OpenTarget(Server, Target, BufferAction),
    ToggleAccessLevel(Server, target::Channel, Nick, String),
    SendFile(Server, User),
    InsertNickname(Nick),
    CtcpRequest(ctcp::Command, Server, Nick, Option<String>),
    RunCommands(Server, target::Channel, Vec<String>),
    CopyText(String),
    OpenUrl(String),
    HidePreview(Option<history::Kind>, history::Id, message::Time, String),
    ShowPreview(Option<history::Kind>, history::Id, message::Time, String),
    CopyTimestamp(DateTime<Utc>),
    DeleteMessage(message::Time, history::Id),
    ResendMessage(message::Time, history::Id),
    OpenReactionModal(message::Id, message::Time),
    RedactMessage(message::Id),
    Reply {
        msgid: message::Id,
        time: message::Time,
        to_nick: Nick,
    },
    LoadUserAvatar(Server, url::Url),
    ExpandMessage(message::Time, history::Id),
    ContractMessage(message::Time, history::Id),
}

pub fn update(message: Message) -> Option<Event> {
    match message {
        Message::Whois(server, nick) => Some(Event::SendWhois(server, nick)),
        Message::Whowas(server, nick) => Some(Event::SendWhowas(server, nick)),
        Message::SearchMessages(nick) => Some(Event::SearchMessages(nick)),
        Message::OpenTarget(server, target, buffer_action) => {
            Some(Event::OpenTarget(server, target, buffer_action))
        }
        Message::ToggleAccessLevel(server, target, nick, mode) => {
            Some(Event::ToggleAccessLevel(server, target, nick, mode))
        }
        Message::SendFile(server, user) => Some(Event::SendFile(server, user)),
        Message::InsertNickname(nick) => Some(Event::InsertNickname(nick)),
        Message::CtcpRequest(command, server, nick, params) => {
            Some(Event::CtcpRequest(command, server, nick, params))
        }
        Message::SetPanelLanguage(language) => {
            PANEL_LANGUAGE.store(language, std::sync::atomic::Ordering::Relaxed);
            None
        }
        Message::SetBanMinutes(minutes) => {
            BAN_MINUTES.store(minutes, std::sync::atomic::Ordering::Relaxed);
            None
        }
        Message::RunCommands(server, channel, lines) => {
            Some(Event::RunCommands(server, channel, lines))
        }
        Message::CopyText(text) => Some(Event::CopyText(text)),
        Message::OpenUrl(url) => Some(Event::OpenUrl(url)),
        Message::HidePreview(kind, history_id, time, url) => {
            Some(Event::HidePreview(kind, history_id, time, url))
        }
        Message::ShowPreview(kind, history_id, time, url) => {
            Some(Event::ShowPreview(kind, history_id, time, url))
        }
        Message::CopyTimestamp(date_time) => {
            Some(Event::CopyTimestamp(date_time))
        }
        Message::DeleteMessage(time, history_id) => {
            Some(Event::DeleteMessage(time, history_id))
        }
        Message::ResendMessage(time, history_id) => {
            Some(Event::ResendMessage(time, history_id))
        }
        Message::OpenReactionModal(msgid, time) => {
            Some(Event::OpenReactionModal(msgid, time))
        }
        Message::Redact(msgid) => Some(Event::RedactMessage(msgid)),
        Message::Reply {
            msgid,
            time,
            to_nick,
        } => Some(Event::Reply {
            msgid,
            time,
            to_nick,
        }),
        Message::LoadUserAvatar(server, url) => {
            Some(Event::LoadUserAvatar(server, url))
        }
        Message::Link(message::Link::Url(url)) => Some(Event::OpenUrl(url)),
        Message::Link(_) => None,
        Message::ExpandMessage(time, history_id) => {
            Some(Event::ExpandMessage(time, history_id))
        }
        Message::ContractMessage(time, history_id) => {
            Some(Event::ContractMessage(time, history_id))
        }
    }
}

pub fn message<'a, M>(
    content: impl Into<Element<'a, M>>,
    message: &'a message::MessageDisplay,
    can_send_replies: bool,
    can_send_reactions: bool,
    can_redact: bool,
    config: &'a Config,
    theme: &'a Theme,
) -> Element<'a, M>
where
    M: From<Message> + 'a,
{
    if matches!(message.inner.source, message::Source::Internal(_)) {
        return content.into();
    }

    let entries = Entry::message_list(
        message.inner.redaction.is_some(),
        message.redaction_expanded(&config.buffer.redaction),
        can_send_reactions && message.inner.id.is_some(),
        can_redact && message.inner.id.is_some(),
        can_send_replies
            && message.inner.id.is_some()
            && message.inner.rerouted_from.is_none(),
    );

    context_menu(
        context_menu::MouseButton::default(),
        context_menu::Anchor::Cursor,
        context_menu::ToggleBehavior::KeepOpen,
        None,
        content,
        entries,
        move |entry, length| {
            entry
                .view(
                    Some(Context::Message {
                        message: &message.inner,
                    }),
                    length,
                    config,
                    theme,
                    false,
                )
                .map(M::from)
        },
    )
    .into()
}

pub fn preview<'a, M>(
    content: impl Into<Element<'a, M>>,
    url: &'a str,
    message: &'a message::MessageDisplay,
    append_entries: Vec<Entry>,
    config: &'a Config,
    theme: &'a Theme,
) -> Element<'a, M>
where
    M: From<Message> + 'a,
{
    let mut entries = Entry::url_list(Some(false));

    if !append_entries.is_empty() {
        entries.push(Entry::HorizontalRule);

        entries.extend(append_entries);
    }

    context_menu(
        context_menu::MouseButton::Right,
        context_menu::Anchor::Cursor,
        context_menu::ToggleBehavior::KeepOpen,
        None,
        content,
        entries,
        move |entry, length| {
            entry
                .view(
                    Some(Context::Url(UrlContext {
                        url,
                        message: Some(&message.inner),
                    })),
                    length,
                    config,
                    theme,
                    false,
                )
                .map(M::from)
        },
    )
    .into()
}

pub fn user<'a>(
    content: impl Into<Element<'a, Message>>,
    server: &'a Server,
    prefix: &'a [isupport::PrefixMap],
    channel: Option<&'a target::Channel>,
    registry: &'a dyn metadata::Registry,
    previews: &'a preview::Collection,
    user: &'a User,
    current_user: Option<&'a User>,
    our_user: Option<&'a User>,
    relayed_by: Option<&'a Nick>,
    config: &'a Config,
    theme: &'a Theme,
    click: &'a NicknameClickAction,
) -> Element<'a, Message> {
    let entries = Entry::user_list(
        channel.is_some(),
        current_user,
        our_user,
        config.file_transfer.enabled,
        has_user_metadata(user, registry, config),
        relayed_by,
        false,
    );

    user_with_entries(
        content,
        server,
        prefix,
        channel,
        registry,
        previews,
        user,
        current_user,
        relayed_by,
        config,
        theme,
        click,
        entries,
        context_menu::MouseButton::default(),
    )
}

/// Menu for the flag tag on a message: the same entries as the nick menu,
/// opened by a left or right click on the tag.
pub fn flag_tag<'a>(
    content: impl Into<Element<'a, Message>>,
    server: &'a Server,
    prefix: &'a [isupport::PrefixMap],
    channel: Option<&'a target::Channel>,
    registry: &'a dyn metadata::Registry,
    previews: &'a preview::Collection,
    user: &'a User,
    current_user: Option<&'a User>,
    our_user: Option<&'a User>,
    config: &'a Config,
    theme: &'a Theme,
) -> Element<'a, Message> {
    let entries = |(): ()| {
        Entry::user_list(
            channel.is_some(),
            current_user,
            our_user,
            config.file_transfer.enabled,
            has_user_metadata(user, registry, config),
            None,
            false,
        )
    };
    let right = user_with_entries(
        content,
        server,
        prefix,
        channel,
        registry,
        previews,
        user,
        current_user,
        None,
        config,
        theme,
        &NicknameClickAction::Noop,
        entries(()),
        context_menu::MouseButton::Right,
    );
    user_with_entries(
        right,
        server,
        prefix,
        channel,
        registry,
        previews,
        user,
        current_user,
        None,
        config,
        theme,
        &NicknameClickAction::Noop,
        entries(()),
        context_menu::MouseButton::Left,
    )
}

pub fn rerouted_message_user<'a>(
    content: impl Into<Element<'a, Message>>,
    server: &'a Server,
    prefix: &'a [isupport::PrefixMap],
    registry: &'a dyn metadata::Registry,
    previews: &'a preview::Collection,
    user: &'a User,
    config: &'a Config,
    theme: &'a Theme,
    click: &'a NicknameClickAction,
) -> Element<'a, Message> {
    user_with_entries(
        content,
        server,
        prefix,
        None,
        registry,
        previews,
        user,
        None,
        None,
        config,
        theme,
        click,
        vec![Entry::Whois],
        context_menu::MouseButton::default(),
    )
}

fn user_with_entries<'a>(
    content: impl Into<Element<'a, Message>>,
    server: &'a Server,
    prefix: &'a [isupport::PrefixMap],
    channel: Option<&'a target::Channel>,
    registry: &'a dyn metadata::Registry,
    previews: &'a preview::Collection,
    user: &'a User,
    current_user: Option<&'a User>,
    relayed_by: Option<&'a Nick>,
    config: &'a Config,
    theme: &'a Theme,
    click: &'a NicknameClickAction,
    entries: Vec<Entry>,
    mouse: context_menu::MouseButton,
) -> Element<'a, Message> {
    let message = match click {
        NicknameClickAction::OpenQuery(buffer_action) => {
            Some(Message::OpenTarget(
                server.clone(),
                target::Query::from(user).into_target(),
                *buffer_action,
            ))
        }
        NicknameClickAction::InsertNickname => {
            Some(Message::InsertNickname(user.nickname().to_owned()))
        }
        NicknameClickAction::Noop => None,
    };

    let base = if let Some(message) = message {
        widget::button::transparent_button(content, message)
    } else {
        content.into()
    };
    let avatar_size = config.metadata.avatar_size();
    let avatar = user_avatar(user, registry, previews, avatar_size);
    let on_open = avatar_size
        .filter(|_| config.context_menu.show_user_metadata)
        .and_then(|size| metadata::avatar_url(user, registry, size))
        .filter(|url| !previews.contains_key(url))
        .map(|url| {
            let server = server.clone();

            move || Message::LoadUserAvatar(server.clone(), url.clone())
        });

    let key = format!("user:{}", user.nickname());
    let menu = context_menu(
        mouse,
        context_menu::Anchor::Cursor,
        context_menu::ToggleBehavior::KeepOpen,
        Some(mouse::Interaction::Pointer),
        base,
        entries,
        move |entry, length| {
            entry.view(
                Some(Context::User(UserContext {
                    server,
                    prefix,
                    channel,
                    registry,
                    avatar: avatar.clone(),
                    user,
                    current_user,
                    relayed_by,
                    message: None,
                })),
                length,
                config,
                theme,
                false,
            )
        },
    )
    .key(key);

    if let Some(on_open) = on_open {
        menu.on_open(on_open).into()
    } else {
        menu.into()
    }
}

pub fn timestamp<'a>(
    content: impl Into<Element<'a, Message>>,
    date_time: &'a DateTime<Utc>,
    config: &'a Config,
    theme: &'a Theme,
) -> Element<'a, Message> {
    let entries = Entry::timestamp_list();

    context_menu(
        context_menu::MouseButton::default(),
        context_menu::Anchor::Cursor,
        context_menu::ToggleBehavior::KeepOpen,
        None,
        content,
        entries,
        move |entry, length| {
            entry.view(
                Some(Context::Timestamp(date_time)),
                length,
                config,
                theme,
                false,
            )
        },
    )
    .into()
}

pub fn not_sent_message<'a>(
    content: impl Into<Element<'a, Message>>,
    time: &'a message::Time,
    history_id: &'a history::Id,
    can_resend: bool,
    config: &'a Config,
    theme: &'a Theme,
) -> Element<'a, Message> {
    let entries = Entry::not_sent_message_list(can_resend);

    context_menu(
        context_menu::MouseButton::Left,
        context_menu::Anchor::Cursor,
        context_menu::ToggleBehavior::KeepOpen,
        Some(mouse::Interaction::Pointer),
        content,
        entries,
        move |entry, length| {
            entry.view(
                Some(Context::NotSentMessage(time, history_id)),
                length,
                config,
                theme,
                false,
            )
        },
    )
    .into()
}

pub(crate) fn menu_button<'a, M: Clone + 'a>(
    content: String,
    message: Option<M>,
    selected: bool,
    length: Length,
    theme: &Theme,
    config: &Config,
) -> Element<'a, M> {
    let text_style = if message.is_some() {
        theme::text::primary
    } else {
        theme::text::secondary
    };

    button(
        text(content)
            .style(text_style)
            .font_maybe(theme::font_style::primary(theme).map(font::get)),
    )
    .padding(config.context_menu.padding.entry)
    .width(length)
    .on_press_maybe(message)
    .style(move |theme, status| theme::button::primary(theme, status, selected))
    .into()
}

fn right_justified_padding(config: &Config) -> Padding {
    let padding = config.context_menu.padding.entry;
    Padding::from(padding)
        .right(f32::from(padding[1]) + double_pass::horizontal_expansion())
}

fn user_info<'a>(
    current_user: Option<&User>,
    relayed_by: Option<&Nick>,
    nickname: Nick,
    length: Length,
    config: &Config,
    theme: &Theme,
) -> Element<'a, Message> {
    let state = if let Some(relayed_by) = relayed_by {
        Some(format!("Relayed by {relayed_by}"))
    } else if current_user.is_some_and(User::is_away) {
        Some("Away".to_string())
    } else if current_user.is_none() {
        Some("Offline".to_string())
    } else {
        None
    };
    let state = state.map(|state| {
        text(format!("({state})"))
            .style(theme::text::secondary)
            .font_maybe(theme::font_style::secondary(theme).map(font::get))
            .width(length)
    });

    let user_away_alpha = config
        .buffer
        .nickname
        .away
        .alpha(current_user.is_some_and(User::is_away));
    let user_is_offline = current_user.is_none() && relayed_by.is_none();
    let user_offline_style =
        config.buffer.nickname.offline.style(user_is_offline);
    let style = theme::text::nickname(
        theme,
        &config.buffer.nickname.color,
        Some(nickname.seed()),
        config.buffer.nickname.color_override(nickname.as_str()),
        user_away_alpha,
        user_offline_style,
    );

    let nickname = text(nickname.to_string()).style(move |_| style).font_maybe(
        theme::font_style::nickname(theme, user_is_offline).map(font::get),
    );

    column![
        container(row![nickname, state].width(length).spacing(4))
            .padding(right_justified_padding(config))
    ]
    .into()
}

pub fn has_user_metadata(
    user: &User,
    registry: &dyn metadata::Registry,
    config: &Config,
) -> bool {
    if !config.context_menu.show_user_metadata {
        return false;
    }

    let query = target::Query::from(user);

    config.metadata.preferred_keys.iter().copied().any(|key| {
        registry
            .get_user(&query, key)
            .is_some_and(|value| !value.is_empty())
    })
}

fn user_metadata<'a>(
    user: &User,
    registry: &dyn metadata::Registry,
    avatar: Option<&UserAvatar>,
    config: &Config,
    theme: &'a Theme,
    length: Length,
) -> Element<'a, Message> {
    let query = target::Query::from(user);
    let avatar_size = config.metadata.avatar.size;
    let avatar: Option<Element<'a, Message>> = avatar.map(|avatar| {
        let content: Element<'a, Message> = match avatar {
            UserAvatar::Loaded(data) => {
                container(image::from_data(data, true, ContentFit::Cover))
                    .width(f32::from(avatar_size))
                    .height(f32::from(avatar_size))
                    .into()
            }
            UserAvatar::Pending => avatar_placeholder(avatar_size),
        };

        container(content)
            .width(Length::Fixed(f32::from(avatar_size)))
            .height(Length::Fixed(f32::from(avatar_size)))
            .into()
    });
    let rows = config
        .metadata
        .preferred_keys
        .iter()
        .copied()
        .filter(|key| !matches!(key, metadata::Key::Avatar))
        .filter_map(|key| {
            registry
                .get_user(&query, key)
                .filter(|value| !value.is_empty())
                .map(|value| (key, value))
        })
        .map(|(key, value)| {
            match key {
                metadata::Key::Homepage => Url::parse(value).ok().map(|url| {
                    selectable_rich_text::<
                        Message,
                        message::Link,
                        (),
                        Theme,
                        Renderer,
                    >(vec![
                        if config.display.decode_urls {
                            span(data::url::display(&url).to_string())
                        } else {
                            span(value.to_string())
                        }
                        .color(theme.styles().buffer.url.color)
                        .link(message::Link::Url(url.as_str().to_string())),
                        span(format!(" ({key})")),
                    ])
                    .on_link(Message::Link)
                    .style(theme::selectable_text::secondary)
                    .font_maybe(
                        theme::font_style::secondary(theme).map(font::get),
                    )
                    .width(length)
                    .into()
                }),
                metadata::Key::Color => {
                    Color::from_str(value).ok().map(|color| {
                        row![
                            color_dot(color),
                            selectable_text(format!("{value} ({key})"))
                                .style(theme::selectable_text::secondary)
                                .font_maybe(
                                    theme::font_style::secondary(theme)
                                        .map(font::get),
                                )
                        ]
                        .spacing(5)
                        .align_y(alignment::Vertical::Center)
                        .width(length)
                        .into()
                    })
                }
                _ => None,
            }
            .unwrap_or(
                selectable_text(format!("{value} ({key})"))
                    .style(theme::selectable_text::secondary)
                    .font_maybe(
                        theme::font_style::secondary(theme).map(font::get),
                    )
                    .width(length)
                    .into(),
            )
        });

    let rows = column(rows).spacing(2);
    let content = if let Some(avatar) = avatar {
        column![avatar, rows].spacing(6)
    } else {
        column![rows]
    };

    content.padding(right_justified_padding(config)).into()
}

pub fn user_avatar<'a>(
    user: &User,
    registry: &dyn metadata::Registry,
    previews: &'a preview::Collection,
    size: Option<u16>,
) -> Option<UserAvatar<'a>> {
    let size = size?;

    metadata::avatar_url(user, registry, size).map(|url| {
        match previews.get(&url) {
            Some(preview::State::Loaded(preview)) => {
                UserAvatar::Loaded(preview.image())
            }
            _ => UserAvatar::Pending,
        }
    })
}

fn avatar_placeholder<'a>(size: u16) -> Element<'a, Message> {
    center(icon::people().size(16).style(theme::text::secondary))
        .width(Length::Fixed(f32::from(size)))
        .height(Length::Fixed(f32::from(size)))
        .style(|theme| {
            let general = theme.styles().general;
            let text = theme.styles().text;

            container::Style {
                background: Some(Background::Color(general.background)),
                border: Border {
                    radius: 4.0.into(),
                    width: 0.5,
                    color: text.secondary.color,
                },
                ..Default::default()
            }
        })
        .into()
}

fn preview_history(message: &message::Message) -> Option<history::Kind> {
    match &message.target {
        message::Target::ChannelMonitor {
            server, channel, ..
        } => Some(history::Kind::Channel(server.clone(), channel.clone())),
        _ => None,
    }
}

fn panel_lines(
    lines: &[String],
    channel: &target::Channel,
    user: &User,
) -> Vec<String> {
    let nick = user.nickname().to_string();
    let host = user.hostname().map(ToString::to_string);
    // Same masks as the official ScoutLink scripts: a normal ban is
    // *!ident@host, the "whole address" variant is *!*@host.
    let mask_host = host
        .as_ref()
        .map_or_else(|| format!("{nick}!*@*"), |host| format!("*!*@{host}"));
    let mask = match (user.username(), host.as_ref()) {
        (Some(ident), Some(host)) => format!("*!{ident}@{host}"),
        _ => mask_host.clone(),
    };
    let host = host.unwrap_or_else(|| "*".to_string());

    lines
        .iter()
        .map(|line| {
            line.replace("$nick", &nick)
                .replace("$channel", channel.as_str())
                .replace("$mask_host", &mask_host)
                .replace("$mask", &mask)
                .replace("$host", &host)
        })
        .collect()
}

/// Ban length picked in the ScoutLink panel (minutes, 0 = permanent).
/// `u32::MAX` means "not chosen yet": use the length from the panel config.
static BAN_MINUTES: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(u32::MAX);

const BAN_PRESETS: [u32; 7] = [5, 10, 30, 60, 1440, 10080, 0];

/// Language the panel sends in, just for this session (0 = from settings,
/// otherwise index + 1 into `PANEL_LANGUAGES`). Not saved.
static PANEL_LANGUAGE: std::sync::atomic::AtomicU8 =
    std::sync::atomic::AtomicU8::new(0);

const PANEL_LANGUAGES: [&str; 4] = ["no", "da", "sv", "en"];

fn ban_label(minutes: u32, hour: &str) -> String {
    match minutes {
        0 => "∞".to_string(),
        m if m % 1440 == 0 => format!("{}d", m / 1440),
        m if m % 60 == 0 => format!("{}{hour}", m / 60),
        m => format!("{m}m"),
    }
}

fn ban_step(minutes: u32, up: bool) -> u32 {
    let step = |m: u32| match m {
        0..60 => 5,
        60..1440 => 60,
        _ => 1440,
    };
    if up {
        if minutes == 0 { 5 } else { minutes + step(minutes) }
    } else if minutes <= 5 {
        5
    } else {
        minutes - step(minutes - 1)
    }
}

/// Ban lines with the chosen length: the `/delay` + unban part is
/// rewritten, or dropped for a permanent ban.
fn with_ban_length(lines: &[String], minutes: u32) -> Vec<String> {
    let mut out = Vec::new();
    for line in lines {
        if line.trim_start().starts_with("/delay") {
            if minutes == 0 {
                break;
            }
            out.push(format!("/delay {}", u64::from(minutes) * 60));
        } else {
            out.push(line.clone());
        }
    }
    out
}

fn panel_button_maybe<'a>(
    label: String,
    message: Message,
    color: iced::Color,
    disabled_tip: Option<&'static str>,
    theme: &'a Theme,
) -> Element<'a, Message> {
    let Some(tip) = disabled_tip else {
        return panel_button(label, message, color);
    };
    crate::widget::tooltip::tooltip(
        button(
            text(label)
                .size(theme::TEXT_SIZE - 1.0)
                .align_x(alignment::Horizontal::Center)
                .width(Length::Fill),
        )
        .padding([4, 4])
        .width(Length::Fill)
        .style(move |theme, status| theme::button::tinted(theme, status, color)),
        Some(tip),
        crate::widget::tooltip::Position::Top,
        theme,
    )
}

fn panel_button<'a>(
    label: String,
    message: Message,
    color: iced::Color,
) -> Element<'a, Message> {
    button(
        text(label)
            .size(theme::TEXT_SIZE - 1.0)
            .align_x(alignment::Horizontal::Center)
            .width(Length::Fill),
    )
    .padding([4, 4])
    .width(Length::Fill)
    .style(move |theme, status| theme::button::tinted(theme, status, color))
    .on_press(message)
    .into()
}

/// Client and local time of a nick for display. Asks for them the first
/// time (see `data::ctcp_cache`).
pub fn ctcp_texts(
    sl: &data::config::scoutlink::ScoutLink,
    server: &str,
    nick: &str,
) -> (String, String) {
    data::ctcp_cache::want(server, nick);
    let snapshot = data::ctcp_cache::get(server, nick).unwrap_or_default();
    let missing = if snapshot.waiting {
        "\u{2026}".to_string()
    } else {
        sl.t("ctcp_none").to_string()
    };
    (
        snapshot.version.unwrap_or_else(|| missing.clone()),
        snapshot.time.unwrap_or(missing),
    )
}

fn action_panel<'a>(
    we_are_op: bool,
    absent: bool,
    server: &Server,
    channel: &target::Channel,
    user: &User,
    length: Length,
    config: &'a Config,
    theme: &'a Theme,
) -> Element<'a, Message> {
    let Some(panel) = config.context_menu.panel.as_ref() else {
        return row![].into();
    };
    if (panel.only_when_op && !we_are_op)
        || (!panel.servers.is_empty()
            && !panel.servers.iter().any(|s| s.as_str() == &*server.name))
    {
        return row![].into();
    }

    // One-off language switch: same panel, other language's messages.
    let chosen = PANEL_LANGUAGE.load(std::sync::atomic::Ordering::Relaxed);
    let language = match chosen {
        1..=4 => PANEL_LANGUAGES[usize::from(chosen) - 1],
        _ => config.scoutlink.language.as_str(),
    };
    let panel = if chosen == 0 {
        panel
    } else {
        data::config::scoutlink::ScoutLink::panel_in(language).unwrap_or(panel)
    };

    let colors = theme.styles().text;
    let primary = colors.primary.color;
    let warn = colors.warning.color.unwrap_or(primary);
    let danger = colors.error.color;
    let accent = colors.success.color;
    let small = theme::TEXT_SIZE - 1.0;
    let hour = config.scoutlink.t("hour_abbr");

    // Ban length: what the panel config says, unless picked here.
    let configured = panel
        .rows
        .iter()
        .find_map(|r| r.commands.get(2))
        .and_then(|lines| {
            lines.iter().find_map(|l| {
                l.trim_start()
                    .strip_prefix("/delay")
                    .and_then(|n| n.trim().parse::<u32>().ok())
            })
        })
        .map_or(10, |secs| secs / 60);
    let minutes = match BAN_MINUTES.load(std::sync::atomic::Ordering::Relaxed)
    {
        u32::MAX => configured,
        m => m,
    };

    let run = |lines: Vec<String>| {
        Message::RunCommands(
            server.clone(),
            channel.clone(),
            panel_lines(&lines, channel, user),
        )
    };

    // Header: title + nick chip (+ away)
    let mut header = row![
        text(panel.title.clone())
            .style(theme::text::primary)
            .font_maybe(theme::font_style::primary(theme).map(font::get)),
        container(text(user.nickname().to_string()).size(small))
            .padding([1, 8])
            .style(move |theme: &Theme| theme::container::chip(theme, accent)),
    ]
    .spacing(8)
    .align_y(alignment::Vertical::Center);
    if user.is_away() {
        header = header.push(
            text("away").size(small - 1.0).style(theme::text::tertiary),
        );
    }
    let switch = PANEL_LANGUAGES.iter().enumerate().fold(
        row![].spacing(2),
        |r, (i, code)| {
            let selected = *code == language;
            let index = u8::try_from(i + 1).unwrap_or(0);
            r.push(
                button(text(code.to_uppercase()).size(small - 2.0))
                    .padding([1, 5])
                    .style(move |theme, status| {
                        if selected {
                            theme::button::tinted_selected(theme, status, accent)
                        } else {
                            theme::button::tinted(theme, status, primary)
                        }
                    })
                    .on_press(Message::SetPanelLanguage(index)),
            )
        },
    );
    let header = header.push(Space::new().width(Length::Fill)).push(switch);
    let claim_line: Option<Element<'a, Message>> = {
        let server_name = server.name.to_string();
        let nick = user.nickname().to_string();
        data::woggle_mod::claim_wanted(&server_name, channel.as_str(), &nick);
        data::woggle_mod::claimed_by(&server_name, channel.as_str(), &nick)
            .map(|by| {
                text(data::woggle_mod::claim_text(
                    &config.scoutlink.language,
                    &by,
                    &nick,
                ))
                .size(small)
                .style(theme::text::error)
                .into()
            })
    };
    let ctcp_line: Option<Element<'a, Message>> = (!absent).then(|| {
        let (version, time) = ctcp_texts(
            &config.scoutlink,
            &server.name,
            &user.nickname().to_string(),
        );
        text(format!(
            "{}: {version} \u{b7} {}: {time}",
            config.scoutlink.t("ctcp_client"),
            config.scoutlink.t("ctcp_clock"),
        ))
        .size(small - 1.0)
        .style(theme::text::secondary)
        .into()
    });

    // Reason rows
    let column_label = |i: usize| panel.columns.get(i).cloned().unwrap_or_default();
    let ban_title = format!(
        "{} {}",
        column_label(2)
            .split_whitespace()
            .next()
            .unwrap_or("Ban"),
        ban_label(minutes, hour)
    );
    let mut rows = column![].spacing(4);
    for panel_row in &panel.rows {
        let mut r = row![
            text(panel_row.label.clone())
                .size(small)
                .width(Length::FillPortion(4))
        ]
        .spacing(4)
        .align_y(alignment::Vertical::Center);
        for (i, lines) in panel_row.commands.iter().enumerate() {
            let (label, color, lines) = match i {
                0 => (column_label(0), warn, lines.clone()),
                2 => (ban_title.clone(), danger, with_ban_length(lines, minutes)),
                _ => (column_label(i), primary, lines.clone()),
            };
            // Kick and warn need the user in the channel; bans do not.
            let tip = (absent && i != 2)
                .then(|| config.scoutlink.t("not_in_channel"));
            r = r.push(
                container(panel_button_maybe(
                    label,
                    run(lines),
                    color,
                    tip,
                    theme,
                ))
                .width(Length::FillPortion(3)),
            );
        }
        rows = rows.push(r);
    }

    // Ban length picker
    let presets = BAN_PRESETS.iter().fold(row![].spacing(3), |r, &m| {
        let selected = m == minutes;
        r.push(
            button(
                text(ban_label(m, hour))
                    .size(small - 1.0)
                    .align_x(alignment::Horizontal::Center)
                    .width(Length::Fill),
            )
            .padding([2, 2])
            .width(Length::Fill)
            .style(move |theme, status| {
                if selected {
                    theme::button::tinted_selected(theme, status, danger)
                } else {
                    theme::button::tinted(theme, status, danger)
                }
            })
            .on_press(Message::SetBanMinutes(m)),
        )
    });
    let stepper = row![
        button(text("−").size(small).align_x(alignment::Horizontal::Center).width(Length::Fill))
            .width(24)
            .padding([2, 0])
            .style(move |theme, status| theme::button::tinted(theme, status, primary))
            .on_press(Message::SetBanMinutes(ban_step(minutes, false))),
        container(text(ban_label(minutes, hour)).size(small))
            .width(Length::Fill)
            .align_x(alignment::Horizontal::Center),
        button(text("+").size(small).align_x(alignment::Horizontal::Center).width(Length::Fill))
            .width(24)
            .padding([2, 0])
            .style(move |theme, status| theme::button::tinted(theme, status, primary))
            .on_press(Message::SetBanMinutes(ban_step(minutes, true))),
    ]
    .spacing(4)
    .align_y(alignment::Vertical::Center);

    let ban_box = column![
        row![
            text(match config.scoutlink.language.as_str() {
                "da" => "Ban-tid",
                "sv" => "Bantid",
                "en" => "Ban length",
                _ => "Ban-tid",
            })
            .size(small - 1.0)
            .style(theme::text::secondary)
            .width(Length::Fill),
            container(stepper).width(110),
        ]
        .align_y(alignment::Vertical::Center),
        presets,
    ]
    .spacing(4);

    let mut grid = column![
        header,
        claim_line,
        ctcp_line,
        container(column![rows, ban_box].spacing(10))
            .padding(8)
            .width(Length::Fill)
            .style(theme::container::section),
    ]
    .spacing(8);

    if !panel.chips.is_empty() {
        let mut chips = column![].spacing(3);
        for chunk in panel.chips.chunks(3) {
            let mut r = row![].spacing(3);
            for chip in chunk {
                r = r.push(
                    container(panel_button_maybe(
                        chip.label.clone(),
                        run(chip.commands.clone()),
                        primary,
                        absent.then(|| config.scoutlink.t("not_in_channel")),
                        theme,
                    ))
                    .width(Length::FillPortion(1)),
                );
            }
            for _ in chunk.len()..3 {
                r = r.push(Space::new().width(Length::FillPortion(1)));
            }
            chips = chips.push(r);
        }
        grid = grid.push(
            container(
                column![
                    text(panel.chips_title.clone())
                        .size(small - 1.0)
                        .style(theme::text::secondary),
                    chips,
                ]
                .spacing(4),
            )
            .padding(8)
            .width(Length::Fill)
            .style(theme::container::section),
        );
    }

    // Like Entry::HorizontalRule: only draw the rule once the menu knows
    // its width, so the panel does not stretch the menu to the window.
    let divider: Element<'a, Message> = match length {
        Length::Fill => container(rule::horizontal(1)).padding([0, 6]).into(),
        _ => Space::new().width(Length::Shrink).height(1).into(),
    };

    column![divider, container(grid).padding([4, 8]).width(380)]
        .spacing(4)
        .into()
}
