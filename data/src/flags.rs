//! Moderation flags: word and phrase lists that hint a chanop should take a
//! look at a message. Nothing is hidden or acted on.
//!
//! Built-in lists live in `flags/<category>-<lang>.txt`. A file with the same
//! name in `<config dir>/flags/` replaces the built-in list, and
//! `<config dir>/flags/allow.txt` adds words that are never flagged.
//!
//! List line: `word`, `word # meaning`, optionally ending in ` !N` (severity
//! 1-3, overriding the category default).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};

use unicode_segmentation::UnicodeSegmentation;

/// Highest priority first.
pub const CATEGORIES: [&str; 6] =
    ["grooming", "personal", "slur", "sexual", "swear", "dating"];
pub const LANGUAGES: [&str; 4] = ["no", "da", "sv", "en"];
/// Category name of the wrong-language flag.
pub const LANGUAGE: &str = "language";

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
    defaults!(
        "grooming",
        "personal",
        "slur",
        "sexual",
        "swear",
        "dating",
        "pattern-age",
        "pattern-apps",
        "pattern-private"
    );
const DEFAULT_ALLOW: &str = include_str!("../../flags/allow.txt");
const COMMON: [(&str, &str); 4] = [
    ("no", include_str!("../../flags/common-no.txt")),
    ("da", include_str!("../../flags/common-da.txt")),
    ("sv", include_str!("../../flags/common-sv.txt")),
    ("en", include_str!("../../flags/common-en.txt")),
];

/// Severity 1 (yellow), 2 (orange) or 3 (magenta) a category has unless an
/// entry says otherwise.
pub fn category_severity(category: &str) -> u8 {
    match category {
        "slur" | "grooming" => 3,
        "sexual" | "dating" | "personal" => 2,
        c if crate::behaviour::CATEGORIES.contains(&c) => {
            crate::behaviour::severity(c)
        }
        _ => 1,
    }
}

/// Flag colour for a severity.
pub fn severity_rgb(severity: u8) -> (u8, u8, u8) {
    match severity {
        3 => (0xcc, 0x00, 0x66),
        2 => (0xff, 0x8a, 0x00),
        _ => (0xff, 0xcc, 0x00),
    }
}

/// Default allowed languages per channel for the wrong-language flag.
pub fn default_channel_languages() -> BTreeMap<String, Vec<String>> {
    [
        ("#norge", vec!["no"]),
        ("#danmark", vec!["da"]),
        ("#sverige", vec!["sv"]),
        ("#english", vec!["en"]),
        ("#scandinavia", vec!["no", "da", "sv"]),
    ]
    .into_iter()
    .map(|(c, l)| {
        (c.to_string(), l.into_iter().map(ToString::to_string).collect())
    })
    .collect()
}

#[derive(Default)]
struct State {
    enabled: bool,
    /// phrase (space separated tokens) -> (category index, meaning, severity)
    phrases: HashMap<String, (usize, String, u8)>,
    max_len: usize,
    allow: HashSet<String>,
    common: Vec<(&'static str, HashSet<String>)>,
    channels: BTreeMap<String, Vec<String>>,
}

static STATE: RwLock<Option<State>> = RwLock::new(None);
static UNREAD: Mutex<Option<HashMap<String, usize>>> = Mutex::new(None);

/// One list entry. `severity` 0 means the category default.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Entry {
    pub word: String,
    pub meaning: String,
    pub severity: u8,
}

/// Entries of a list: full-line comments and blanks removed, lowercased words.
pub fn parse(text: &str) -> Vec<Entry> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|line| {
            let (line, severity) = match line.rsplit_once(" !") {
                Some((rest, n)) if matches!(n.trim(), "1" | "2" | "3") => {
                    (rest.trim_end(), n.trim().parse().unwrap_or(0))
                }
                _ => (line, 0),
            };
            match line.split_once(" # ") {
                Some((w, m)) => Entry {
                    word: w.trim().to_lowercase(),
                    meaning: m.trim().to_string(),
                    severity,
                },
                None => Entry {
                    word: line.to_lowercase(),
                    meaning: String::new(),
                    severity,
                },
            }
        })
        .collect()
}

pub(crate) fn tokens(text: &str) -> Vec<String> {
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

/// Writes a local list, sorted and without duplicates. The severity is only
/// written when it differs from the category default.
pub fn save_list(
    dir: &Path,
    category: &str,
    language: &str,
    entries: &[Entry],
) -> Result<(), String> {
    let default = category_severity(category);
    let mut entries: Vec<Entry> = entries
        .iter()
        .map(|e| Entry {
            word: e.word.trim().to_lowercase(),
            meaning: e.meaning.trim().to_string(),
            severity: if e.severity == default { 0 } else { e.severity },
        })
        .filter(|e| !e.word.is_empty())
        .collect();
    entries.sort();
    entries.dedup_by(|a, b| a.word == b.word);
    let path = local_path(dir, category, language);
    std::fs::create_dir_all(path.parent().unwrap_or(dir))
        .map_err(|e| e.to_string())?;
    let text: Vec<String> = entries
        .iter()
        .map(|e| {
            let mut line = e.word.clone();
            if !e.meaning.is_empty() {
                line = format!("{line} # {}", e.meaning);
            }
            if e.severity != 0 {
                line = format!("{line} !{}", e.severity);
            }
            line
        })
        .collect();
    std::fs::write(path, text.join("\n") + "\n").map_err(|e| e.to_string())
}

/// Deletes the local list so the built-in one is used again.
pub fn reset_list(dir: &Path, category: &str, language: &str) {
    let _ = std::fs::remove_file(local_path(dir, category, language));
}

/// Rebuilds the matcher. Call on config load and after editing lists.
pub fn reload(
    dir: &Path,
    enabled: bool,
    languages: &[String],
    channels: &BTreeMap<String, Vec<String>>,
) {
    let mut state = State {
        enabled,
        channels: channels
            .iter()
            .map(|(c, l)| (c.to_lowercase(), l.clone()))
            .collect(),
        ..State::default()
    };
    if enabled {
        for (index, category) in CATEGORIES.iter().enumerate() {
            let default = category_severity(category);
            for language in languages {
                for entry in list(dir, category, language) {
                    let t = tokens(&entry.word);
                    if t.is_empty() {
                        continue;
                    }
                    state.max_len = state.max_len.max(t.len());
                    let severity = if entry.severity == 0 {
                        default
                    } else {
                        entry.severity
                    };
                    state
                        .phrases
                        .entry(t.join(" "))
                        .or_insert((index, entry.meaning, severity));
                }
            }
        }
        let allow = std::fs::read_to_string(dir.join("flags").join("allow.txt"))
            .map(|t| parse(&t))
            .unwrap_or_else(|_| parse(DEFAULT_ALLOW));
        state.allow = allow.iter().flat_map(|e| tokens(&e.word)).collect();
        state.common = COMMON
            .iter()
            .map(|(l, text)| {
                (*l, parse(text).iter().flat_map(|e| tokens(&e.word)).collect())
            })
            .collect();
    }
    if let Ok(mut guard) = STATE.write() {
        *guard = Some(state);
    }
    crate::behaviour::reload_patterns(dir, languages);
}

/// One flag on a message: a category and what matched.
#[derive(Debug, Clone)]
pub struct Hit {
    pub category: &'static str,
    pub severity: u8,
    /// Matched words or phrases with their meaning.
    pub words: Vec<(String, String)>,
    /// For the wrong-language flag: (looks like, allowed in the channel).
    pub language: Option<(&'static str, Vec<String>)>,
}

#[derive(Debug, Clone, Default)]
pub struct Flags {
    pub hits: Vec<Hit>,
    /// Every matched span with its severity.
    pub spans: Vec<(Range<usize>, u8)>,
}

impl Flags {
    pub fn max_severity(&self) -> u8 {
        self.hits.iter().map(|h| h.severity).max().unwrap_or(1)
    }
}

/// Word and phrase matches in a text, whole words only.
fn word_hits(state: &State, text: &str) -> Flags {
    let words: Vec<(usize, usize, String)> = text
        .unicode_word_indices()
        .map(|(i, w)| (i, i + w.len(), w.to_lowercase()))
        .collect();
    let mut by_category: BTreeMap<usize, Hit> = BTreeMap::new();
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
            let Some((index, meaning, severity)) = state.phrases.get(&phrase)
            else {
                continue;
            };
            if len == 1 && state.allow.contains(&phrase) {
                continue;
            }
            spans.push((words[start].0..words[start + len - 1].1, *severity));
            advance = len;
            let hit = by_category.entry(*index).or_insert_with(|| Hit {
                category: CATEGORIES[*index],
                severity: *severity,
                words: Vec::new(),
                language: None,
            });
            hit.severity = hit.severity.max(*severity);
            if !hit.words.iter().any(|(w, _)| *w == phrase) {
                hit.words.push((phrase, meaning.clone()));
            }
            break;
        }
        start += advance;
    }
    Flags {
        hits: by_category.into_values().collect(),
        spans,
    }
}

/// Spans only, for marking words inside a fragment of text.
pub fn spans(text: &str) -> Vec<(Range<usize>, u8)> {
    let Ok(guard) = STATE.read() else {
        return Vec::new();
    };
    match guard.as_ref().filter(|s| s.enabled) {
        Some(state) => word_hits(state, text).spans,
        None => Vec::new(),
    }
}

/// Guess a wrong language: the share of words found in each common-word list.
fn wrong_language(state: &State, text: &str, channel: &str) -> Option<Hit> {
    let allowed = state.channels.get(&channel.to_lowercase())?;
    let words = tokens(text);
    if words.len() < 4 {
        return None;
    }
    let score = |set: &HashSet<String>| {
        words.iter().filter(|w| set.contains(*w)).count() as f32
            / words.len() as f32
    };
    let scores: Vec<(&'static str, f32)> =
        state.common.iter().map(|(l, set)| (*l, score(set))).collect();
    let (best, best_score) =
        scores.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1))?;
    if allowed.iter().any(|a| a == best) {
        return None;
    }
    let best_allowed = scores
        .iter()
        .filter(|(l, _)| allowed.iter().any(|a| a == l))
        .map(|(_, s)| *s)
        .fold(0.0_f32, f32::max);
    (best_score >= 0.3 && best_score - best_allowed >= 0.15).then(|| Hit {
        category: LANGUAGE,
        severity: category_severity(LANGUAGE),
        words: Vec::new(),
        language: Some((best, allowed.clone())),
    })
}

/// Whether flagging is switched on.
pub fn enabled() -> bool {
    STATE
        .read()
        .ok()
        .is_some_and(|g| g.as_ref().is_some_and(|s| s.enabled))
}

/// All flags on a text. `channel` (normalized) enables the language flag.
pub fn check(text: &str, channel: Option<&str>) -> Option<Flags> {
    let guard = STATE.read().ok()?;
    let state = guard.as_ref().filter(|s| s.enabled)?;
    let mut flags = word_hits(state, text);
    if let Some(hit) = channel.and_then(|c| wrong_language(state, text, c)) {
        flags.hits.push(hit);
    }
    (!flags.hits.is_empty()).then_some(flags)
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
