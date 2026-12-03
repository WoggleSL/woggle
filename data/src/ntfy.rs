//! Moderation notifications pushed to the user's own ntfy topic.
//!
//! Privacy: the pushed text is built in this file. It contains the nick, the
//! channel and, for flags and watch words, a short excerpt (the matched
//! phrase plus up to two words each side); mentions carry no excerpt. Only
//! channel messages are sent, and never for secret (+s) or private (+p)
//! channels. Channels whose modes are not yet known are not sent either.

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, RwLock};
use std::time::{Duration, Instant};

use unicode_segmentation::UnicodeSegmentation;

use crate::config::scoutlink::{ChannelFilter, FilterMode, NtfySettings};

static SETTINGS: RwLock<Option<NtfySettings>> = RwLock::new(None);
static LIMITER: Mutex<Option<Limiter>> = Mutex::new(None);
static LAST_ERROR: Mutex<Option<String>> = Mutex::new(None);

const PER_CHANNEL: Duration = Duration::from_secs(10);
const PER_MINUTE: usize = 20;

#[derive(Default)]
struct Limiter {
    channels: HashMap<(Kind, String), Instant>,
    recent: VecDeque<Instant>,
}

/// Remembers the settings used by the message hook.
pub fn configure(settings: &NtfySettings) {
    if let Ok(mut guard) = SETTINGS.write() {
        *guard = Some(settings.clone());
    }
}

/// The latest send error, shown in the settings window.
pub fn last_error() -> Option<String> {
    LAST_ERROR.lock().ok().and_then(|e| e.clone())
}

fn set_error(error: Option<String>) {
    if let Ok(mut guard) = LAST_ERROR.lock() {
        *guard = error;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Flag,
    Keyword,
    Mention,
}

struct Notice {
    kind: Kind,
    severity: u8,
    body: String,
}

/// True when the mode string (`+nts`) says secret or private.
fn hidden_channel(modes: &str) -> bool {
    let mut adding = true;
    for c in modes.split_whitespace().next().unwrap_or("").chars() {
        match c {
            '+' => adding = true,
            '-' => adding = false,
            's' | 'p' if adding => return true,
            _ => {}
        }
    }
    false
}

fn words(text: &str) -> Vec<(usize, usize, String)> {
    text.unicode_word_indices()
        .map(|(i, w)| (i, i + w.len(), w.to_lowercase()))
        .collect()
}

/// Matched phrase plus at most two words each side, `…` where cut.
fn context(text: &str, phrase: &str) -> Option<String> {
    let all = words(text);
    let needle: Vec<String> =
        phrase.unicode_words().map(str::to_lowercase).collect();
    if needle.is_empty() || needle.len() > all.len() {
        return None;
    }
    let at = (0..=all.len() - needle.len()).find(|&i| {
        needle.iter().enumerate().all(|(k, n)| all[i + k].2 == *n)
    })?;
    Some(cut(text, &all, at, at + needle.len()))
}

fn cut(
    text: &str,
    all: &[(usize, usize, String)],
    from: usize,
    to: usize,
) -> String {
    let start = from.saturating_sub(2);
    let end = (to + 2).min(all.len());
    format!(
        "{}{}{}",
        if start > 0 { "…" } else { "" },
        &text[all[start].0..all[end - 1].1],
        if end < all.len() { "…" } else { "" },
    )
}

fn decide(
    s: &NtfySettings,
    channel: &str,
    nick: &str,
    text: &str,
    flags: Option<&crate::flags::Flags>,
    mention: bool,
) -> Vec<Notice> {
    let mut out = Vec::new();
    if let Some(f) = flags {
        let hits: Vec<_> = f
            .hits
            .iter()
            .filter(|h| s.categories.iter().any(|c| c == h.category))
            .collect();
        if !hits.is_empty() {
            let ctx = hits
                .iter()
                .find_map(|h| {
                    h.words.first().and_then(|(w, _)| context(text, w))
                })
                .or_else(|| {
                    let all = words(text);
                    (!all.is_empty()).then(|| cut(text, &all, 0, 1))
                })
                .unwrap_or_default();
            out.push(Notice {
                kind: Kind::Flag,
                severity: hits.iter().map(|h| h.severity).max().unwrap_or(1),
                body: format!(
                    "Message was flagged in {channel} sent by \"{nick}\" [{}] \"{ctx}\"",
                    hits.iter()
                        .map(|h| h.category)
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            });
        }
    }
    if out.is_empty()
        && let Some(ctx) = s.keywords.iter().find_map(|k| context(text, k))
    {
        out.push(Notice {
            kind: Kind::Keyword,
            severity: 1,
            body: format!(
                "Message matched a watch word in {channel} sent by \"{nick}\" [keyword] \"{ctx}\""
            ),
        });
    }
    if mention && s.mentions {
        out.push(Notice {
            kind: Kind::Mention,
            severity: 1,
            body: format!("{nick} mentioned you in {channel}"),
        });
    }
    out
}

fn filter_allows(
    filter: &ChannelFilter,
    channel: &str,
    modes_known: bool,
) -> bool {
    let listed = filter
        .channels
        .iter()
        .any(|c| c.eq_ignore_ascii_case(channel));
    match filter.mode {
        FilterMode::Blacklist => modes_known && !listed,
        FilterMode::Whitelist => modes_known && listed,
    }
}

fn rate_ok(kind: Kind, channel: &str) -> Result<(), &'static str> {
    let Ok(mut guard) = LIMITER.lock() else {
        return Err("limiter unavailable");
    };
    let l = guard.get_or_insert_with(Limiter::default);
    let now = Instant::now();
    while l
        .recent
        .front()
        .is_some_and(|t| now.duration_since(*t) > Duration::from_secs(60))
    {
        l.recent.pop_front();
    }
    let key = (kind, channel.to_lowercase());
    if l.channels
        .get(&key)
        .is_some_and(|t| now.duration_since(*t) < PER_CHANNEL)
    {
        return Err("max 1 per kind per channel per 10 s");
    }
    if l.recent.len() >= PER_MINUTE {
        return Err("max 20 per minute");
    }
    l.channels.retain(|_, t| now.duration_since(*t) < PER_CHANNEL);
    l.channels.insert(key, now);
    l.recent.push_back(now);
    Ok(())
}

/// Called for every received message. `channel` is `None` for anything that
/// is not a channel message. `modes` is the channel's mode string if known.
pub fn message(
    channel: Option<&str>,
    nick: &str,
    text: &str,
    modes: Option<&str>,
    flags: Option<&crate::flags::Flags>,
    mention: bool,
) {
    let Some(channel) = channel else { return };
    let Some(s) = SETTINGS.read().ok().and_then(|g| g.clone()) else {
        return;
    };
    if !s.enabled || s.topic.trim().is_empty() {
        return;
    }
    if modes.is_some_and(hidden_channel) {
        return;
    }
    for notice in decide(&s, channel, nick, text, flags, mention) {
        let filter = if notice.kind == Kind::Mention {
            &s.mention_filter
        } else {
            &s.flag_filter
        };
        if !filter_allows(filter, channel, modes.is_some()) {
            continue;
        }
        if let Err(why) = rate_ok(notice.kind, channel) {
            log::info!(target: "woggle", "ntfy: dropped for {channel} ({why})");
            continue;
        }
        let priority = match (notice.kind, notice.severity) {
            (Kind::Flag, 3) => "high",
            (Kind::Flag, 2) => "default",
            _ => "low",
        };
        let tags = if notice.kind == Kind::Mention {
            "speech_balloon"
        } else {
            "triangular_flag_on_post"
        };
        log::info!(target: "woggle", "ntfy: sending for {channel} ({priority})");
        spawn(&s, notice.body, priority, tags);
    }
}

fn spawn(
    s: &NtfySettings,
    body: String,
    priority: &'static str,
    tags: &'static str,
) {
    let (url, topic, token) = (s.url.clone(), s.topic.clone(), s.token.clone());
    let fut = async move {
        match post(&url, &topic, &token, body, priority, tags).await {
            Ok(()) => {
                set_error(None);
                log::info!(target: "woggle", "ntfy: sent");
            }
            Err(e) => {
                log::info!(target: "woggle", "ntfy: send failed: {e}");
                set_error(Some(e));
            }
        }
    };
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        handle.spawn(fut);
    } else {
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(fut);
            }
        });
    }
}

/// Sends the test notification (used by the settings window).
pub async fn send_test(
    url: String,
    topic: String,
    token: String,
) -> Result<(), String> {
    let result = post(
        &url,
        &topic,
        &token,
        "Woggle test notification".to_string(),
        "default",
        "triangular_flag_on_post",
    )
    .await;
    log::info!(
        target: "woggle",
        "ntfy: test {}",
        match &result {
            Ok(()) => "sent".to_string(),
            Err(e) => format!("failed: {e}"),
        }
    );
    result
}

async fn post(
    url: &str,
    topic: &str,
    token: &str,
    body: String,
    priority: &str,
    tags: &str,
) -> Result<(), String> {
    let topic = topic.trim();
    if topic.is_empty()
        || !topic
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("invalid topic".to_string());
    }
    let url = format!("{}/{topic}", url.trim().trim_end_matches('/'));
    if !token.trim().is_empty()
        && !url
            .get(..8)
            .is_some_and(|p| p.eq_ignore_ascii_case("https://"))
    {
        log::warn!(
            target: "woggle",
            "ntfy: not sending, the access token is only sent over https"
        );
        return Err("an access token needs an https:// server URL".to_string());
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;
    let mut request = client
        .post(url)
        .header("Title", "Woggle")
        .header("Priority", priority)
        .header("Tags", tags)
        .body(body);
    if !token.trim().is_empty() {
        request = request.bearer_auth(token.trim());
    }
    let response = request
        .send()
        .await
        .map_err(|e| e.without_url().to_string())?;
    if response.status().is_success() {
        Ok(())
    } else {
        Err(format!("HTTP {}", response.status()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filter(mode: FilterMode, channels: &[&str]) -> ChannelFilter {
        ChannelFilter {
            mode,
            channels: channels
                .iter()
                .map(std::string::ToString::to_string)
                .collect(),
        }
    }

    #[test]
    fn whitelist_needs_known_modes() {
        let f = filter(FilterMode::Whitelist, &["#a"]);
        assert!(!filter_allows(&f, "#a", false));
        assert!(filter_allows(&f, "#a", true));
        assert!(!filter_allows(&f, "#b", true));
    }

    #[test]
    fn kinds_have_separate_buckets() {
        assert!(rate_ok(Kind::Mention, "#bucket-test").is_ok());
        assert!(rate_ok(Kind::Mention, "#bucket-test").is_err());
        assert!(rate_ok(Kind::Flag, "#bucket-test").is_ok());
    }

    #[tokio::test]
    async fn refuses_token_over_http() {
        let r = post(
            "http://ntfy.example",
            "topic",
            "secret",
            String::new(),
            "low",
            "x",
        )
        .await;
        assert!(r.unwrap_err().contains("https"));
    }
}
