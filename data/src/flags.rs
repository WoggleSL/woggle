//! Moderation flags: word and phrase lists that hint a chanop should take a
//! look at a message. Nothing is hidden or acted on.
//!
//! Built-in lists live in `flags/<category>-<lang>.txt`. A file with the same
//! name in `<config dir>/flags/` replaces the built-in list, and
//! `<config dir>/flags/allow.txt` adds words that are never flagged.
//!
//! A meaning can be given per language, `word # en: age | no: alder`; it is
//! shown in the interface language and falls back to English.
//!
//! List line: `word`, `word # meaning`, optionally ending in ` !N` (severity
//! 1-3, overriding the category default). `word*` and `*word` match word
//! prefixes and suffixes, `re:<regex>` a regex on the normalised message.
//! Messages are normalised first (stretched letters, leetspeak, lookalike
//! letters, split-up letters), see `norm`.

mod lang;
pub(crate) mod norm;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};

use regex::{Regex, RegexBuilder};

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
/// Language samples: (language, common words, sample text).
const COMMON: [(&str, &str, &str); 4] = [
    (
        "no",
        include_str!("../../flags/common-no.txt"),
        include_str!("../../flags/lang-sample-no.txt"),
    ),
    (
        "da",
        include_str!("../../flags/common-da.txt"),
        include_str!("../../flags/lang-sample-da.txt"),
    ),
    (
        "sv",
        include_str!("../../flags/common-sv.txt"),
        include_str!("../../flags/lang-sample-sv.txt"),
    ),
    (
        "en",
        include_str!("../../flags/common-en.txt"),
        include_str!("../../flags/lang-sample-en.txt"),
    ),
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
    matcher: Matcher,
    allow: HashSet<String>,
    /// Allowed phrases: a flag that lies entirely inside one is dropped, so
    /// "fan of" or Swedish "klockan sex" stay clean while the words alone
    /// are still flagged.
    allow_phrases: Matcher,
    lang: lang::Model,
    channels: BTreeMap<String, Vec<String>>,
}

static STATE: RwLock<Option<State>> = RwLock::new(None);
static UNREAD: Mutex<Option<HashMap<String, usize>>> = Mutex::new(None);
/// Results of `check`, which the message view calls on every redraw.
/// Cleared when the lists reload.
type CheckCache = HashMap<(String, Option<String>), Option<Flags>>;
static CHECK_CACHE: Mutex<Option<CheckCache>> = Mutex::new(None);
const CHECK_CACHE_MAX: usize = 4096;

/// One list entry. `severity` 0 means the category default.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Entry {
    pub word: String,
    pub meaning: String,
    pub severity: u8,
}

/// Entries of a list: full-line comments and blanks removed, lowercased words.
pub fn parse(text: &str) -> Vec<Entry> {
    numbered(text).into_iter().map(|(_, entry)| entry).collect()
}

/// Like `parse`, with the zero-indexed line each entry came from.
pub fn numbered(text: &str) -> Vec<(usize, Entry)> {
    text.lines()
        .enumerate()
        .map(|(i, line)| (i, line.trim()))
        .filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
        .map(|(i, line)| (i, parse_line(line)))
        .collect()
}

fn parse_line(line: &str) -> Entry {
    let (line, severity) = match line.rsplit_once(" !") {
        Some((rest, n)) if matches!(n.trim(), "1" | "2" | "3") => {
            (rest.trim_end(), n.trim().parse().unwrap_or(0))
        }
        _ => (line, 0),
    };
    match line.split_once(" # ") {
        Some((w, m)) => Entry {
            word: fold(w.trim()),
            meaning: m.trim().to_string(),
            severity,
        },
        None => Entry {
            word: fold(line),
            meaning: String::new(),
            severity,
        },
    }
}

/// What is wrong with a list text, by zero-indexed line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Issues {
    pub entries: usize,
    /// Lines whose word already appeared higher up.
    pub duplicates: Vec<usize>,
    /// Lines with a regex that does not compile, with the reason.
    pub invalid: Vec<(usize, String)>,
}

/// Checks a list text: counts entries, finds duplicates and bad regexes.
pub fn validate(text: &str) -> Issues {
    let mut issues = Issues::default();
    let mut seen = HashSet::new();
    for (line, entry) in numbered(text) {
        issues.entries += 1;
        if !seen.insert(entry.word.clone()) {
            issues.duplicates.push(line);
        }
        if let Some(pattern) = entry.word.strip_prefix("re:")
            && let Err(reason) = compile_regex(pattern)
        {
            issues.invalid.push((line, reason));
        }
    }
    issues
}

/// The built-in text of a list, as shipped.
pub fn default_text(category: &str, language: &str) -> &'static str {
    DEFAULTS
        .iter()
        .find(|(c, l, _)| *c == category && *l == language)
        .map_or("", |(_, _, text)| text)
}

/// The built-in allow list.
pub fn default_allow() -> Vec<Entry> {
    parse(DEFAULT_ALLOW)
}

/// The local allow list: phrases added on top of the built-in ones.
pub fn allow_path(dir: &Path) -> PathBuf {
    dir.join("flags").join("allow.txt")
}

/// The part of a meaning written for `lang`. A meaning without language
/// prefixes (`en: ... | no: ...`) is returned as it is. Falls back to
/// English, then to the first language given.
pub fn localized_meaning<'a>(meaning: &'a str, lang: &str) -> &'a str {
    let parts: Option<Vec<(&str, &str)>> = meaning
        .split(" | ")
        .map(|part| {
            let (code, text) = part.split_once(':')?;
            let code = code.trim();
            LANGUAGES.contains(&code).then_some((code, text.trim()))
        })
        .collect();
    let Some(parts) = parts else {
        return meaning;
    };
    let find = |code: &str| parts.iter().find(|(c, _)| *c == code);
    find(lang).or_else(|| find("en")).unwrap_or(&parts[0]).1
}

/// Lowercases an entry, except regexes (`\D` and friends differ in case).
fn fold(word: &str) -> String {
    if word.starts_with("re:") {
        word.to_string()
    } else {
        word.to_lowercase()
    }
}

pub(crate) fn tokens(text: &str) -> Vec<String> {
    norm::Norm::new(text, norm::VARIANTS[0])
        .words()
        .into_iter()
        .map(|w| w.0)
        .collect()
}

pub fn default_list(category: &str, language: &str) -> Vec<Entry> {
    DEFAULTS
        .iter()
        .find(|(c, l, _)| *c == category && *l == language)
        .map_or_default(|(_, _, text)| parse(text))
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
            word: fold(e.word.trim()),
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

/// The built-in allow list plus the entries of a local `allow.txt`.
fn merged_allow(local: Option<&str>) -> Vec<Entry> {
    let mut all = parse(DEFAULT_ALLOW);
    if let Some(text) = local {
        all.extend(parse(text));
    }
    all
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
                    state.matcher.add(index, &entry, default);
                }
            }
        }
        let local =
            std::fs::read_to_string(dir.join("flags").join("allow.txt")).ok();
        for entry in &merged_allow(local.as_deref()) {
            if tokens(&entry.word).len() > 1 {
                state.allow_phrases.add(0, entry, 1);
            } else {
                state.allow.extend(tokens(&entry.word));
            }
        }
        state.lang = build_lang_model();
    }
    if let Ok(mut guard) = STATE.write() {
        *guard = Some(state);
    }
    if let Ok(mut cache) = CHECK_CACHE.lock() {
        *cache = None;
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

/// Word and phrase matches in a text.
fn word_hits(state: &State, text: &str) -> Flags {
    let mut by_category: BTreeMap<usize, Hit> = BTreeMap::new();
    let mut spans = Vec::new();
    let allowed: Vec<Range<usize>> = state
        .allow_phrases
        .find(text, None)
        .into_iter()
        .map(|f| f.span)
        .collect();
    for f in state
        .matcher
        .find(text, Some(&state.allow))
        .into_iter()
        .filter(|f| {
            !allowed
                .iter()
                .any(|a| a.start <= f.span.start && f.span.end <= a.end)
        })
    {
        spans.push((f.span, f.severity));
        let hit = by_category.entry(f.tag).or_insert_with(|| Hit {
            category: CATEGORIES[f.tag],
            severity: f.severity,
            words: Vec::new(),
            language: None,
        });
        hit.severity = hit.severity.max(f.severity);
        if !hit.words.iter().any(|(w, _)| *w == f.text) {
            hit.words.push((f.text, f.meaning));
        }
    }
    Flags {
        hits: by_category.into_values().collect(),
        spans,
    }
}

/// A copy of every list of every language, for trying a message against
/// them without touching what is in use.
pub struct Tester {
    matcher: Matcher,
    allow: HashSet<String>,
    allow_phrases: Matcher,
    /// What each tag of the matcher stands for: (category, language).
    tags: Vec<(&'static str, &'static str)>,
}

/// One entry that matched in `Tester::check`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestHit {
    pub category: &'static str,
    pub language: &'static str,
    pub word: String,
    pub meaning: String,
    pub severity: u8,
}

impl Tester {
    pub fn new(dir: &Path) -> Self {
        let mut matcher = Matcher::default();
        let mut tags = Vec::new();
        for category in CATEGORIES {
            let default = category_severity(category);
            for language in LANGUAGES {
                let tag = tags.len();
                tags.push((category, language));
                for entry in list(dir, category, language) {
                    matcher.add(tag, &entry, default);
                }
            }
        }
        let local = std::fs::read_to_string(allow_path(dir)).ok();
        let mut allow = HashSet::new();
        let mut allow_phrases = Matcher::default();
        for entry in &merged_allow(local.as_deref()) {
            if tokens(&entry.word).len() > 1 {
                allow_phrases.add(0, entry, 1);
            } else {
                allow.extend(tokens(&entry.word));
            }
        }
        Self {
            matcher,
            allow,
            allow_phrases,
            tags,
        }
    }

    pub fn check(&self, text: &str) -> Vec<TestHit> {
        let allowed: Vec<Range<usize>> = self
            .allow_phrases
            .find(text, None)
            .into_iter()
            .map(|f| f.span)
            .collect();
        self.matcher
            .find(text, Some(&self.allow))
            .into_iter()
            .filter(|f| {
                !allowed
                    .iter()
                    .any(|a| a.start <= f.span.start && f.span.end <= a.end)
            })
            .map(|f| {
                let (category, language) = self.tags[f.tag];
                TestHit {
                    category,
                    language,
                    word: f.text,
                    meaning: f.meaning,
                    severity: f.severity,
                }
            })
            .collect()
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

/// Guess a wrong language from character trigrams.
fn wrong_language(state: &State, text: &str, channel: &str) -> Option<Hit> {
    let allowed = state.channels.get(&channel.to_lowercase())?;
    let best = state.lang.wrong(text, allowed)?;
    Some(Hit {
        category: LANGUAGE,
        severity: category_severity(LANGUAGE),
        words: Vec::new(),
        language: Some((best, allowed.clone())),
    })
}

fn build_lang_model() -> lang::Model {
    let sources: Vec<(&'static str, String)> = COMMON
        .iter()
        .map(|(l, words, sample)| {
            (*l, format!("{sample}\n{}", words_text(words)))
        })
        .collect();
    lang::Model::new(&sources)
}

fn words_text(list: &str) -> String {
    parse(list)
        .iter()
        .map(|e| e.word.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether flagging is switched on.
pub fn enabled() -> bool {
    STATE
        .read()
        .is_ok_and(|g| g.as_ref().is_some_and(|s| s.enabled))
}

/// All flags on a text. `channel` (normalized) enables the language flag.
pub fn check(text: &str, channel: Option<&str>) -> Option<Flags> {
    let key = (text.to_string(), channel.map(str::to_string));
    if let Ok(mut cache) = CHECK_CACHE.lock()
        && let Some(hit) = cache.get_or_insert_with(HashMap::new).get(&key)
    {
        return hit.clone();
    }
    let result = check_uncached(text, channel);
    if let Ok(mut cache) = CHECK_CACHE.lock() {
        let map = cache.get_or_insert_with(HashMap::new);
        if map.len() >= CHECK_CACHE_MAX {
            map.clear();
        }
        map.insert(key, result.clone());
    }
    result
}

fn check_uncached(text: &str, channel: Option<&str>) -> Option<Flags> {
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

const SERVICE_NICKS: [&str; 7] = [
    "chanserv", "nickserv", "operserv", "memoserv", "hostserv", "botserv",
    "global",
];

/// Whether a nick is one of the known network services.
pub fn is_service_nick(nick: &str) -> bool {
    SERVICE_NICKS.iter().any(|s| nick.eq_ignore_ascii_case(s))
}

/// Whether messages from this user are skipped: ops (+o, +h), IRCops and
/// services. Voiced users are flagged.
pub fn is_exempt(user: &crate::User) -> bool {
    user.highest_access_level() >= crate::user::AccessLevel::HalfOp
        || user.is_ircop()
        || is_service_nick(user.nickname().as_str())
}

/// One match found by a `Matcher`.
#[derive(Debug, Clone)]
pub(crate) struct Found {
    pub tag: usize,
    pub text: String,
    pub meaning: String,
    pub severity: u8,
    /// Byte range in the original text.
    pub span: Range<usize>,
}

type Meta = (usize, String, u8);

/// Compiled list entries: exact words and phrases, prefixes, suffixes and
/// regexes. `tag` tells which list an entry came from; earlier tags win.
#[derive(Debug, Clone, Default)]
pub(crate) struct Matcher {
    /// phrase (space separated tokens) -> (tag, meaning, severity)
    phrases: HashMap<String, Meta>,
    max_len: usize,
    prefixes: Vec<(String, Meta)>,
    suffixes: Vec<(String, Meta)>,
    regexes: Vec<(Regex, Meta)>,
}

const MAX_REGEX_LEN: usize = 200;

/// Compiles a list regex, or says why not.
pub(crate) fn compile_regex(pattern: &str) -> Result<Regex, String> {
    if pattern.chars().count() > MAX_REGEX_LEN {
        return Err(format!("longer than {MAX_REGEX_LEN} characters"));
    }
    RegexBuilder::new(pattern)
        .size_limit(1 << 16)
        .build()
        .map_err(|e| e.to_string())
}

impl Matcher {
    /// Adds an entry. `default` is the severity when the entry has none.
    pub fn add(&mut self, tag: usize, entry: &Entry, default: u8) {
        let severity =
            if entry.severity == 0 { default } else { entry.severity };
        let meta = (tag, entry.meaning.clone(), severity);
        let word = entry.word.as_str();
        if let Some(pattern) = word.strip_prefix("re:") {
            match compile_regex(pattern) {
                Ok(re) => self.regexes.push((re, meta)),
                Err(e) => log::warn!(
                    target: "woggle",
                    "flags: ignoring regex {pattern:?}: {e}"
                ),
            }
            return;
        }
        let affix = |stem: &str| -> Option<String> {
            let t = tokens(stem);
            (t.len() == 1 && t[0].chars().count() >= 3).then(|| t[0].clone())
        };
        if let Some(stem) = word.strip_suffix('*') {
            if let Some(stem) = affix(stem) {
                self.prefixes.push((stem, meta));
            }
        } else if let Some(stem) = word.strip_prefix('*') {
            if let Some(stem) = affix(stem) {
                self.suffixes.push((stem, meta));
            }
        } else {
            let t = tokens(word);
            if t.is_empty() {
                return;
            }
            self.max_len = self.max_len.max(t.len());
            self.phrases.entry(t.join(" ")).or_insert(meta);
        }
    }

    fn is_empty(&self) -> bool {
        self.phrases.is_empty()
            && self.prefixes.is_empty()
            && self.suffixes.is_empty()
            && self.regexes.is_empty()
    }

    /// All matches in a text, trying every normalisation. Spans point into
    /// the original text.
    pub fn find(
        &self,
        text: &str,
        allow: Option<&HashSet<String>>,
    ) -> Vec<Found> {
        let mut found: Vec<Found> = Vec::new();
        if self.is_empty() {
            return found;
        }
        let mut seen: Vec<String> = Vec::new();
        for opts in norm::VARIANTS {
            let n = norm::Norm::new(text, opts);
            if seen.contains(&n.text) {
                continue;
            }
            seen.push(n.text.clone());
            self.find_in(&n, allow, &mut found);
        }
        found.sort_by_key(|f| f.span.start);
        found
    }

    fn find_in(
        &self,
        n: &norm::Norm,
        allow: Option<&HashSet<String>>,
        found: &mut Vec<Found>,
    ) {
        let allowed = |w: &str| allow.is_some_and(|a| a.contains(w));
        let words = n.words();
        let push = |found: &mut Vec<Found>, f: Found| {
            let dup = found.iter().any(|o| {
                o.tag == f.tag
                    && o.span.start < f.span.end
                    && f.span.start < o.span.end
            });
            if !dup {
                found.push(f);
            }
        };
        let mut start = 0;
        while start < words.len() {
            let mut advance = 1;
            let mut hit = None;
            for len in (1..=self.max_len.min(words.len() - start)).rev() {
                let phrase = words[start..start + len]
                    .iter()
                    .map(|w| w.0.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                let Some(meta) = self.phrases.get(&phrase) else {
                    continue;
                };
                if len == 1 && allowed(&phrase) {
                    continue;
                }
                advance = len;
                hit = Some((phrase, meta, len));
                break;
            }
            if hit.is_none() && !allowed(&words[start].0) {
                let w = words[start].0.as_str();
                hit = self
                    .prefixes
                    .iter()
                    .find(|(p, _)| w.starts_with(p.as_str()))
                    .or_else(|| {
                        self.suffixes
                            .iter()
                            .find(|(p, _)| w.ends_with(p.as_str()))
                    })
                    .map(|(_, m)| (w.to_string(), m, 1));
            }
            if let Some((phrase, (tag, meaning, severity), len)) = hit {
                let span = words[start].1.start..words[start + len - 1].1.end;
                push(
                    found,
                    Found {
                        tag: *tag,
                        text: phrase,
                        meaning: meaning.clone(),
                        severity: *severity,
                        span,
                    },
                );
            }
            start += advance;
        }
        for (re, (tag, meaning, severity)) in &self.regexes {
            for m in re.find_iter(&n.text) {
                if m.as_str().trim().is_empty() {
                    continue;
                }
                let Some(span) = n.original(m.start(), m.end()) else {
                    continue;
                };
                push(
                    found,
                    Found {
                        tag: *tag,
                        text: m.as_str().trim().to_string(),
                        meaning: meaning.clone(),
                        severity: *severity,
                        span,
                    },
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meaning_follows_language() {
        let m = "en: age | no: alder | sv: ålder";
        assert_eq!(localized_meaning(m, "sv"), "ålder");
        assert_eq!(localized_meaning(m, "da"), "age");
        assert_eq!(localized_meaning("no: alder", "da"), "alder");
        assert_eq!(localized_meaning("phone: number", "no"), "phone: number");
        assert_eq!(localized_meaning("plain", "no"), "plain");
    }

    fn matcher(lines: &str) -> Matcher {
        let mut m = Matcher::default();
        for e in parse(lines) {
            m.add(0, &e, 1);
        }
        m
    }

    fn texts(m: &Matcher, text: &str) -> Vec<String> {
        m.find(text, None).into_iter().map(|f| f.text).collect()
    }

    #[test]
    fn exact_through_tricks() {
        let m = matcher("faen\nhow old are you\n");
        assert_eq!(texts(&m, "du er faen"), ["faen"]);
        assert_eq!(texts(&m, "faaaaen"), ["faen"]);
        assert_eq!(texts(&m, "f4en"), ["faen"]);
        assert_eq!(texts(&m, "f.a.e.n"), ["faen"]);
        assert_eq!(texts(&m, "fаеn"), ["faen"]);
        assert_eq!(texts(&m, "h0w 0ld are y0u"), ["how old are you"]);
        assert!(texts(&m, "fan er ikke faens").is_empty());
        let t = "ja f-a-a-a-e-n";
        let f = m.find(t, None);
        assert_eq!(&t[f[0].span.clone()], "f-a-a-a-e-n");
    }

    #[test]
    fn doubled_letters_survive() {
        let m = matcher("kisse\nhell\n");
        assert_eq!(texts(&m, "hellll"), ["hell"]);
        assert_eq!(texts(&m, "kisssse"), ["kisse"]);
        assert_eq!(texts(&m, "hell"), ["hell"]);
    }

    #[test]
    fn prefix_and_suffix() {
        let m = matcher("fuck*\n*hore\nab*\n*xx\n");
        assert_eq!(texts(&m, "fucking hell"), ["fucking"]);
        assert_eq!(texts(&m, "en luftfuck"), Vec::<String>::new());
        assert_eq!(texts(&m, "du er en bigehore"), ["bigehore"]);
        // fewer than three chars before the star: ignored
        assert!(texts(&m, "abc about").is_empty());
        let t = "så fuuuucking dumt";
        let f = m.find(t, None);
        assert_eq!(&t[f[0].span.clone()], "fuuuucking");
    }

    #[test]
    fn allow_skips_prefix_hits() {
        let m = matcher("ass*\n");
        let allow: HashSet<String> = ["assist".to_string()].into();
        assert!(m.find("assist me", Some(&allow)).is_empty());
        assert_eq!(m.find("asshole", Some(&allow)).len(), 1);
    }

    #[test]
    fn only_known_service_nicks_are_services() {
        for n in [
            "ChanServ", "NICKSERV", "OperServ", "MemoServ", "HostServ",
            "BotServ", "Global",
        ] {
            assert!(is_service_nick(n), "{n}");
        }
        for n in ["Server", "Reserv", "Observ", "xserv", "Globalx", "bob"] {
            assert!(!is_service_nick(n), "{n}");
        }
    }

    #[test]
    fn local_allow_adds_to_built_in() {
        let built_in = parse(DEFAULT_ALLOW).len();
        assert!(built_in > 0);
        let merged = merged_allow(Some("myfriendname\n"));
        assert_eq!(merged.len(), built_in + 1);
        assert!(merged.iter().any(|e| e.word == "myfriendname"));
        assert_eq!(merged_allow(None).len(), built_in);
    }

    #[test]
    fn allowed_phrases_clear_only_their_own_words() {
        let mut state = State {
            enabled: true,
            ..State::default()
        };
        for line in ["fan # damn", "sex # sex", "date # date"] {
            for e in parse(line) {
                state.matcher.add(0, &e, 1);
            }
        }
        for e in parse("fan of\nklockan sex\nthe date") {
            state.allow_phrases.add(0, &e, 1);
        }
        let hits = |s: &str| word_hits(&state, s).spans.len();
        assert_eq!(hits("I'm a big fan of the scouts"), 0);
        assert_eq!(hits("vi ses klockan sex"), 0);
        assert_eq!(hits("what's the date today"), 0);
        assert_eq!(hits("fan, det regnar"), 1);
        assert_eq!(hits("want to have sex"), 1);
        assert_eq!(hits("fan of sex"), 1);
    }

    #[test]
    fn regex_entries() {
        let m = matcher("re:\\b\\d(?: ?\\d){7,}\\b # phone\nre:how\\s+old\\s+(?:are|r)\\s+(?:you|u)\n");
        let t = "ring 123 45 678 nå";
        let f = m.find(t, None);
        assert_eq!(f.len(), 1);
        assert_eq!(&t[f[0].span.clone()], "123 45 678");
        assert_eq!(f[0].meaning, "phone");
        assert!(texts(&m, "kl 12 34").is_empty());
        assert_eq!(texts(&m, "HOW   OLD r u").len(), 1);
    }

    #[test]
    fn bad_regex_is_rejected() {
        assert!(compile_regex("(unclosed").is_err());
        assert!(compile_regex(&"a".repeat(201)).is_err());
        assert!(compile_regex("(?:a{1000}){1000}").is_err());
        assert!(compile_regex("fine+").is_ok());
        let m = matcher("re:(unclosed\nre:ok+\n");
        assert_eq!(texts(&m, "ok fine"), ["ok"]);
    }

    #[test]
    fn entries_keep_regex_case() {
        let e = parse("re:\\D+x # n\nRE:Foo\nBar\n");
        assert_eq!(e[0].word, "re:\\D+x");
        assert_eq!(e[1].word, "re:foo");
        assert_eq!(e[2].word, "bar");
    }

    #[test]
    fn built_in_regexes_compile() {
        for (c, l, text) in DEFAULTS {
            for e in parse(text) {
                if let Some(p) = e.word.strip_prefix("re:") {
                    assert!(compile_regex(p).is_ok(), "{c}-{l}: {p}");
                }
            }
        }
    }

    fn built_in(categories: &[&str]) -> Matcher {
        let mut m = Matcher::default();
        for c in categories {
            for l in ["no", "da", "sv", "en"] {
                for e in default_list(c, l) {
                    m.add(0, &e, category_severity(c));
                }
            }
        }
        m
    }

    #[test]
    fn single_dating_words_do_not_flag() {
        let m = built_in(&["dating"]);
        for t in ["it's hot today", "cute dog", "en søt hund", "en sød hund", "en söt hund", "det er hot"] {
            assert!(texts(&m, t).is_empty(), "{t}");
        }
        for t in ["you are hot", "so cute", "du er søt", "du er sød", "du är söt", "så hot"] {
            assert_eq!(texts(&m, t).len(), 1, "{t}");
        }
    }

    #[test]
    fn fan_alone_is_not_a_swear() {
        let m = built_in(&["swear"]);
        for t in ["i am a football fan", "han er fan av laget", "hon är fan av oss"] {
            assert!(texts(&m, t).is_empty(), "{t}");
        }
        assert_eq!(texts(&m, "fy fan").len(), 1);
        assert_eq!(texts(&m, "vad fan gör du").len(), 1);
        assert_eq!(texts(&m, "hva fan").len(), 1);
    }

    #[test]
    fn phone_regex_skips_dates() {
        let m = built_in(&["personal"]);
        for t in ["den 20261202", "19991231 var fint", "ref 2026-12-02", "id 123456789012345"] {
            assert!(texts(&m, t).is_empty(), "{t}");
        }
        for t in ["ring 91234567", "ring 912 34 567", "ring +4791234567", "ring 004791234567"] {
            assert_eq!(texts(&m, t).len(), 1, "{t}");
        }
    }

    fn model() -> lang::Model {
        build_lang_model()
    }

    fn scandi() -> Vec<String> {
        ["no", "da", "sv"].map(String::from).to_vec()
    }

    #[test]
    fn language_detection() {
        let m = model();
        let cases = [
            ("no", "hva gjør du i helgen, skal du på tur?"),
            ("no", "jeg skjønner ikke hvorfor det ikke fungerer for meg"),
            ("no", "kan noen hjelpe meg med å komme inn på kanalen?"),
            ("no", "vi møtes klokken fem ved hytta i morgen"),
            ("da", "hvad laver du i weekenden, skal du på tur?"),
            ("da", "jeg forstår ikke hvorfor det ikke virker for mig"),
            ("da", "kan nogen hjælpe mig med at komme ind på kanalen?"),
            ("da", "vi mødes klokken fem ved hytten i morgen"),
            ("sv", "vad gör du i helgen, ska du på tur?"),
            ("sv", "jag förstår inte varför det inte fungerar för mig"),
            ("sv", "kan någon hjälpa mig att komma in på kanalen?"),
            ("sv", "vi ses klockan fem vid stugan i morgon"),
            ("en", "what are you doing this weekend, are you going on a trip?"),
            ("en", "i do not understand why it is not working for me"),
            ("en", "can someone help me get into the channel please?"),
            ("en", "we are meeting at five o'clock at the cabin tomorrow"),
        ];
        for (lang, line) in cases {
            assert_eq!(
                m.best(line),
                Some(lang_static(lang)),
                "{line}: {:?}",
                m.scores(line)
            );
        }
    }

    fn lang_static(l: &str) -> &'static str {
        LANGUAGES.into_iter().find(|x| *x == l).unwrap()
    }

    #[test]
    fn wrong_language_rules() {
        let m = model();
        let en = "i do not understand why it is not working for me";
        let da = "jeg forstår ikke hvorfor det ikke virker for mig";
        assert_eq!(m.wrong(en, &scandi()), Some("en"));
        assert_eq!(m.wrong(en, &["en".to_string()]), None);
        assert_eq!(m.wrong(da, &["no".to_string()]), Some("da"));
        assert_eq!(m.wrong(da, &scandi()), None);
        // too short
        assert_eq!(m.wrong("hello there", &scandi()), None);
        assert_eq!(m.wrong("hva skjer", &["en".to_string()]), None);
    }
}
