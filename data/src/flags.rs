//! Moderation flags: word and phrase lists that hint a chanop should take a
//! look at a message. Nothing is hidden or acted on.
//!
//! Built-in lists live in `flags/<category>-<lang>.txt`. A file with the same
//! name in `<config dir>/flags/` replaces the built-in list, and
//! `<config dir>/flags/allow.txt` adds words that are never flagged.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};

use unicode_segmentation::UnicodeSegmentation;

/// Highest priority first.
pub const CATEGORIES: [&str; 6] =
    ["grooming", "personal", "slur", "sexual", "swear", "dating"];
pub const LANGUAGES: [&str; 4] = ["no", "da", "sv", "en"];

macro_rules! defaults {
    ($($c:literal),*) => {
        &[$(
            ($c, "no", include_str!(concat!("../../flags/", $c, "-no.txt"))),
            ($c, "da", include_str!(concat!("../../flags/", $c, "-da.txt"))),
            ($c, "sv", include_str!(concat!("../../flags/", $c, "-sv.txt"))),
            ($c, "en", include_str!(concat!("../../flags/", $c, "-en.txt"))),
        )*]
    };
}

const DEFAULTS: &[(&str, &str, &str)] =
    defaults!("grooming", "personal", "slur", "sexual", "swear", "dating");
const DEFAULT_ALLOW: &str = include_str!("../../flags/allow.txt");

#[derive(Default)]
struct State {
    enabled: bool,
    /// phrase (space separated tokens) -> category index
    phrases: HashMap<String, (usize, String)>,
    max_len: usize,
    allow: HashSet<String>,
}

static STATE: RwLock<Option<State>> = RwLock::new(None);
static UNREAD: Mutex<Option<HashMap<String, usize>>> = Mutex::new(None);

/// One list entry: the word or phrase and an optional English meaning
/// (written as `word # meaning`).
pub type Entry = (String, String);

/// Entries of a list: full-line comments and blanks removed, lowercased words.
pub fn parse(text: &str) -> Vec<Entry> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| match l.split_once(" # ") {
            Some((w, m)) => (w.trim().to_lowercase(), m.trim().to_string()),
            None => (l.to_lowercase(), String::new()),
        })
        .collect()
}

fn tokens(text: &str) -> Vec<String> {
    text.to_lowercase()
        .unicode_words()
        .map(ToString::to_string)
        .collect()
}

pub fn default_list(category: &str, language: &str) -> Vec<Entry> {
    DEFAULTS
        .iter()
        .find(|(c, l, _)| *c == category && *l == language)
        .map(|(_, _, text)| parse(text))
        .unwrap_or_default()
}

pub fn local_path(dir: &Path, category: &str, language: &str) -> PathBuf {
    dir.join("flags").join(format!("{category}-{language}.txt"))
}

/// The list in use: the local file if there is one, else the built-in.
pub fn list(dir: &Path, category: &str, language: &str) -> Vec<Entry> {
    match std::fs::read_to_string(local_path(dir, category, language)) {
        Ok(text) => parse(&text),
        Err(_) => default_list(category, language),
    }
}

pub fn has_local(dir: &Path, category: &str, language: &str) -> bool {
    local_path(dir, category, language).exists()
}

/// Writes a local list, sorted and without duplicates.
pub fn save_list(
    dir: &Path,
    category: &str,
    language: &str,
    entries: &[Entry],
) -> Result<(), String> {
    let mut entries: Vec<Entry> = entries
        .iter()
        .map(|(w, m)| (w.trim().to_lowercase(), m.trim().to_string()))
        .filter(|(w, _)| !w.is_empty())
        .collect();
    entries.sort();
    entries.dedup_by(|a, b| a.0 == b.0);
    let path = local_path(dir, category, language);
    std::fs::create_dir_all(path.parent().unwrap_or(dir))
        .map_err(|e| e.to_string())?;
    let text: Vec<String> = entries
        .iter()
        .map(|(w, m)| {
            if m.is_empty() {
                w.clone()
            } else {
                format!("{w} # {m}")
            }
        })
        .collect();
    std::fs::write(path, text.join("\n") + "\n").map_err(|e| e.to_string())
}

/// Deletes the local list so the built-in one is used again.
pub fn reset_list(dir: &Path, category: &str, language: &str) {
    let _ = std::fs::remove_file(local_path(dir, category, language));
}

/// Rebuilds the matcher. Call on config load and after editing lists.
pub fn reload(dir: &Path, enabled: bool, languages: &[String]) {
    let mut state = State {
        enabled,
        ..State::default()
    };
    if enabled {
        for (index, category) in CATEGORIES.iter().enumerate() {
            for language in languages {
                for (entry, meaning) in list(dir, category, language) {
                    let t = tokens(&entry);
                    if t.is_empty() {
                        continue;
                    }
                    state.max_len = state.max_len.max(t.len());
                    state
                        .phrases
                        .entry(t.join(" "))
                        .or_insert((index, meaning));
                }
            }
        }
        let allow = std::fs::read_to_string(dir.join("flags").join("allow.txt"))
            .map(|t| parse(&t))
            .unwrap_or_else(|_| parse(DEFAULT_ALLOW));
        state.allow = allow.iter().flat_map(|(a, _)| tokens(a)).collect();
    }
    if let Ok(mut guard) = STATE.write() {
        *guard = Some(state);
    }
}

/// A match: the strongest category, its first matched word or phrase and
/// meaning, and the byte ranges of every match in the text.
pub struct Flag {
    pub category: &'static str,
    pub word: String,
    pub meaning: String,
    pub spans: Vec<std::ops::Range<usize>>,
}

/// Flag check on a text. Whole words and phrases only.
pub fn check(text: &str) -> Option<Flag> {
    let guard = STATE.read().ok()?;
    let state = guard.as_ref().filter(|s| s.enabled)?;
    let words: Vec<(usize, usize, String)> = text
        .unicode_word_indices()
        .map(|(i, w)| (i, i + w.len(), w.to_lowercase()))
        .collect();
    let mut best: Option<(usize, String, String)> = None;
    let mut spans = Vec::new();
    let mut start = 0;
    while start < words.len() {
        let mut advance = 1;
        // Longest phrase starting here wins.
        for len in (1..=state.max_len.min(words.len() - start)).rev() {
            let phrase = words[start..start + len]
                .iter()
                .map(|w| w.2.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            let Some((index, meaning)) = state.phrases.get(&phrase) else {
                continue;
            };
            if len == 1 && state.allow.contains(&phrase) {
                continue;
            }
            spans.push(words[start].0..words[start + len - 1].1);
            advance = len;
            if best.as_ref().is_none_or(|(b, _, _)| index < b) {
                best = Some((*index, phrase, meaning.clone()));
            }
            break;
        }
        start += advance;
    }
    best.map(|(i, word, meaning)| Flag {
        category: CATEGORIES[i],
        word,
        meaning,
        spans,
    })
}

fn key(server: &str, target: &str) -> String {
    format!("{server}|{}", target.to_lowercase())
}

/// Counts one more unread flagged message in a buffer.
pub fn note_unread(server: &str, target: &str) {
    if let Ok(mut guard) = UNREAD.lock() {
        *guard
            .get_or_insert_with(HashMap::new)
            .entry(key(server, target))
            .or_default() += 1;
    }
}

pub fn unread_count(server: &str, target: &str) -> usize {
    UNREAD
        .lock()
        .ok()
        .and_then(|g| {
            g.as_ref().and_then(|m| m.get(&key(server, target)).copied())
        })
        .unwrap_or(0)
}

/// Clears the count, for example when the buffer is viewed.
pub fn clear_unread(server: &str, target: &str) {
    if unread_count(server, target) == 0 {
        return;
    }
    if let Ok(mut guard) = UNREAD.lock()
        && let Some(m) = guard.as_mut()
    {
        m.remove(&key(server, target));
    }
}

/// Whether messages from this user are skipped: ops (+o, +h), IRCops and
/// services. Voiced users are flagged.
pub fn is_exempt(user: &crate::User) -> bool {
    user.highest_access_level() >= crate::user::AccessLevel::HalfOp
        || user.is_ircop()
        || user.nickname().as_str().to_lowercase().ends_with("serv")
}
