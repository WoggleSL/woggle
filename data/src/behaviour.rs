//! Behaviour flags: patterns over time in a channel (flooding, caps bursts,
//! nick spam, join loops, ban evasion and a grooming pattern) rather than
//! single words. Nothing is hidden or acted on, same as `flags`.
//!
//! The detectors live in `Tracker` and take explicit timestamps (Unix
//! milliseconds), so they are pure and testable. The global functions at the
//! bottom feed one tracker per server and keep the flags found on messages so
//! the message view can show them.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::{Mutex, RwLock};

use crate::flags::{self, Entry, Flags, Hit};

pub const FLOOD: &str = "flood";
pub const CAPS: &str = "caps";
pub const NICKSPAM: &str = "nickspam";
pub const JOINLOOP: &str = "joinloop";
pub const BANEVASION: &str = "banevasion";
pub const PATTERN: &str = "pattern";

/// Behaviour categories, in tag order.
pub const CATEGORIES: [&str; 6] =
    [BANEVASION, PATTERN, FLOOD, NICKSPAM, CAPS, JOINLOOP];

/// Severity of a behaviour category (1 yellow, 2 orange, 3 magenta).
pub fn severity(category: &str) -> u8 {
    match category {
        BANEVASION | PATTERN => 3,
        FLOOD | NICKSPAM => 2,
        _ => 1,
    }
}

// ---- Thresholds: everything tunable lives here. ----

const SEC: i64 = 1000;
/// Flood: the same text this many times ...
pub const FLOOD_REPEATS: usize = 3;
/// ... within this window.
pub const FLOOD_REPEAT_WINDOW: i64 = 30 * SEC;
/// Flood: this many lines ...
pub const FLOOD_LINES: usize = 6;
/// ... within this window.
pub const FLOOD_LINE_WINDOW: i64 = 10 * SEC;
/// Caps: a line counts when it has at least this many letters ...
pub const CAPS_MIN_LETTERS: usize = 8;
/// ... and at least this share of them is uppercase.
pub const CAPS_RATIO: f32 = 0.7;
/// Caps: this many such lines ...
pub const CAPS_LINES: usize = 3;
/// ... within this window.
pub const CAPS_WINDOW: i64 = 20 * SEC;
/// Nick spam: this many nick changes ...
pub const NICK_CHANGES: usize = 3;
/// ... within this window.
pub const NICK_WINDOW: i64 = 60 * SEC;
/// Join loop: this many joins ...
pub const JOINS: usize = 3;
/// ... within this window.
pub const JOIN_WINDOW: i64 = 120 * SEC;
/// Ban evasion: a join matching a ban seen this recently.
pub const BAN_HOST_WINDOW: i64 = 24 * 3600 * SEC;
/// Ban evasion: a similar nick to one banned this recently.
pub const BAN_NICK_WINDOW: i64 = 3600 * SEC;
/// Largest edit distance for a similar nick.
pub const BAN_NICK_DISTANCE: usize = 2;
/// Shortest nick compared by edit distance (short nicks match too much).
pub const BAN_NICK_MIN_LEN: usize = 4;
/// Grooming pattern: cue hits from the same sender within this window ...
pub const GROOMING_WINDOW: i64 = 10 * 60 * SEC;
/// ... from at least this many different cue groups.
pub const GROOMING_GROUPS: usize = 2;

// ---- Memory bounds. ----

/// Events kept per user and kind.
const MAX_EVENTS: usize = 32;
/// Users tracked per channel and kind.
const MAX_USERS: usize = 256;
/// Bans kept per channel.
const MAX_BANS: usize = 128;
/// Channels tracked per server.
const MAX_CHANNELS: usize = 64;
/// Servers tracked.
const MAX_SERVERS: usize = 8;
/// Message annotations kept for the message view.
const MAX_ANNOTATIONS: usize = 512;
/// Longest history any detector looks at.
const LONGEST: i64 = BAN_HOST_WINDOW;

/// Cue groups of the grooming pattern, with their list names.
pub const CUE_GROUPS: [&str; 3] =
    ["pattern-age", "pattern-apps", "pattern-private"];

type Events<T> = HashMap<String, VecDeque<(i64, T)>>;

/// Adds an event and drops what is too old or too many. Returns how many
/// events the user has within the window.
fn push<T>(
    map: &mut Events<T>,
    key: &str,
    now: i64,
    window: i64,
    value: T,
) -> usize {
    let q = map.entry(key.to_string()).or_default();
    while q.front().is_some_and(|(t, _)| now - *t > window) {
        q.pop_front();
    }
    q.push_back((now, value));
    while q.len() > MAX_EVENTS {
        q.pop_front();
    }
    let len = q.len();
    if map.len() > MAX_USERS {
        prune(map, now, window);
        while map.len() > MAX_USERS {
            let oldest = map
                .iter()
                .min_by_key(|(_, q)| q.back().map_or(i64::MIN, |e| e.0))
                .map(|(k, _)| k.clone());
            match oldest {
                Some(k) => map.remove(&k),
                None => break,
            };
        }
    }
    len
}

fn prune<T>(map: &mut Events<T>, now: i64, window: i64) {
    map.retain(|_, q| {
        while q.front().is_some_and(|(t, _)| now - *t > window) {
            q.pop_front();
        }
        !q.is_empty()
    });
}

fn count_within<T>(q: &VecDeque<(i64, T)>, now: i64, window: i64) -> usize {
    q.iter().filter(|(t, _)| now - *t <= window).count()
}

// ---- Pure helpers. ----

/// Whether a line is mostly uppercase.
pub fn is_shouting(text: &str) -> bool {
    let letters = text.chars().filter(|c| c.is_alphabetic()).count();
    if letters < CAPS_MIN_LETTERS {
        return false;
    }
    let upper = text.chars().filter(|c| c.is_uppercase()).count();
    upper as f32 / letters as f32 >= CAPS_RATIO
}

/// Levenshtein distance, giving up above `max`.
pub fn edit_distance(a: &str, b: &str, max: usize) -> usize {
    let a: Vec<char> = a.to_lowercase().chars().collect();
    let b: Vec<char> = b.to_lowercase().chars().collect();
    if a.len().abs_diff(b.len()) > max {
        return max + 1;
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            cur.push((prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        if cur.iter().all(|d| *d > max) {
            return max + 1;
        }
        prev = cur;
    }
    prev[b.len()]
}

/// IRC wildcard match (`*` and `?`), case-insensitive.
pub fn glob(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let (mut pi, mut ti) = (0, 0);
    let (mut star, mut mark) = (None, 0);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|c| *c == '*')
}

fn has_wildcard(s: &str) -> bool {
    s.contains(['*', '?'])
}

fn text_key(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.trim().to_lowercase().hash(&mut h);
    h.finish()
}

fn hit(category: &'static str, detail: String, meaning: String) -> Hit {
    Hit {
        category,
        severity: severity(category),
        words: vec![(detail, meaning)],
        language: None,
    }
}

/// Cue lists for the grooming pattern.
#[derive(Debug, Default, Clone)]
pub struct Cues {
    /// Per group: token sequence -> meaning.
    groups: Vec<HashMap<Vec<String>, String>>,
    max_len: usize,
}

impl Cues {
    pub fn from_entries(groups: &[Vec<Entry>]) -> Self {
        let mut cues = Self::default();
        for entries in groups {
            let mut map = HashMap::new();
            for e in entries {
                let t = flags::tokens(&e.word);
                if t.is_empty() {
                    continue;
                }
                cues.max_len = cues.max_len.max(t.len());
                map.entry(t).or_insert_with(|| e.meaning.clone());
            }
            cues.groups.push(map);
        }
        cues
    }

    /// Matches in a text: (group index, phrase, meaning).
    pub fn find(&self, text: &str) -> Vec<(usize, String, String)> {
        let words = flags::tokens(text);
        let mut out = Vec::new();
        let mut i = 0;
        while i < words.len() {
            let mut step = 1;
            'len: for len in (1..=self.max_len.min(words.len() - i)).rev() {
                for (g, map) in self.groups.iter().enumerate() {
                    if let Some(m) = map.get(&words[i..i + len]) {
                        out.push((g, words[i..i + len].join(" "), m.clone()));
                        step = len;
                        break 'len;
                    }
                }
            }
            i += step;
        }
        out
    }
}

#[derive(Debug, Clone)]
struct Ban {
    at: i64,
    mask: String,
    nick: String,
    userhost: String,
}

#[derive(Debug, Default)]
struct Channel {
    lines: Events<u64>,
    caps: Events<()>,
    joins: Events<()>,
    groom: Events<usize>,
    bans: VecDeque<Ban>,
    touched: i64,
}

/// Behaviour state for one server.
#[derive(Debug, Default)]
pub struct Tracker {
    channels: HashMap<String, Channel>,
    nicks: Events<()>,
}

impl Tracker {
    fn channel(&mut self, channel: &str, now: i64) -> &mut Channel {
        let key = channel.to_lowercase();
        if !self.channels.contains_key(&key)
            && self.channels.len() >= MAX_CHANNELS
        {
            let oldest = self
                .channels
                .iter()
                .min_by_key(|(_, c)| c.touched)
                .map(|(k, _)| k.clone());
            if let Some(k) = oldest {
                self.channels.remove(&k);
            }
        }
        let c = self.channels.entry(key).or_default();
        c.touched = now;
        c
    }

    /// A channel message: flood, caps and grooming pattern.
    pub fn message(
        &mut self,
        channel: &str,
        nick: &str,
        text: &str,
        now: i64,
        cues: &Cues,
    ) -> Vec<Hit> {
        let nick = nick.to_lowercase();
        let ch = self.channel(channel, now);
        let mut hits = Vec::new();

        let key = text_key(text);
        push(
            &mut ch.lines,
            &nick,
            now,
            FLOOD_REPEAT_WINDOW.max(FLOOD_LINE_WINDOW),
            key,
        );
        if let Some(q) = ch.lines.get(&nick) {
            let same = q
                .iter()
                .filter(|(t, k)| *k == key && now - *t <= FLOOD_REPEAT_WINDOW)
                .count();
            let lines = count_within(q, now, FLOOD_LINE_WINDOW);
            if !text.trim().is_empty() && same >= FLOOD_REPEATS {
                hits.push(hit(
                    FLOOD,
                    format!("{same}x"),
                    format!(
                        "same text {same} times in {} s",
                        FLOOD_REPEAT_WINDOW / SEC
                    ),
                ));
            } else if lines >= FLOOD_LINES {
                hits.push(hit(
                    FLOOD,
                    format!("{lines} lines"),
                    format!("{lines} lines in {} s", FLOOD_LINE_WINDOW / SEC),
                ));
            }
        }

        if is_shouting(text) {
            let n = push(&mut ch.caps, &nick, now, CAPS_WINDOW, ());
            if n >= CAPS_LINES {
                hits.push(hit(
                    CAPS,
                    format!("{n} lines"),
                    format!(
                        "{n} mostly uppercase lines in {} s",
                        CAPS_WINDOW / SEC
                    ),
                ));
            }
        }

        let found = cues.find(text);
        if !found.is_empty() {
            let groups_now = |ch: &Channel| -> HashSet<usize> {
                ch.groom
                    .get(&nick)
                    .map(|q| {
                        q.iter()
                            .filter(|(t, _)| now - *t <= GROOMING_WINDOW)
                            .map(|(_, g)| *g)
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let before = groups_now(ch);
            for (g, _, _) in &found {
                push(&mut ch.groom, &nick, now, GROOMING_WINDOW, *g);
            }
            let after = groups_now(ch);
            if before.len() < GROOMING_GROUPS && after.len() >= GROOMING_GROUPS
            {
                let words = found
                    .into_iter()
                    .map(|(g, phrase, meaning)| {
                        let group = CUE_GROUPS.get(g).copied().unwrap_or("");
                        let group = group.trim_start_matches("pattern-");
                        (phrase, format!("{group}: {meaning}"))
                    })
                    .collect();
                hits.push(Hit {
                    category: PATTERN,
                    severity: severity(PATTERN),
                    words,
                    language: None,
                });
            }
        }
        hits
    }

    /// A nick change anywhere on the server (history follows the user).
    pub fn nick_change(
        &mut self,
        old: &str,
        new: &str,
        now: i64,
    ) -> Option<Hit> {
        let old = old.to_lowercase();
        let mut q = self.nicks.remove(&old).unwrap_or_default();
        while q.front().is_some_and(|(t, _)| now - *t > NICK_WINDOW) {
            q.pop_front();
        }
        q.push_back((now, ()));
        while q.len() > MAX_EVENTS {
            q.pop_front();
        }
        let n = q.len();
        prune(&mut self.nicks, now, NICK_WINDOW);
        if self.nicks.len() < MAX_USERS {
            self.nicks.insert(new.to_lowercase(), q);
        }
        (n >= NICK_CHANGES).then(|| {
            hit(
                NICKSPAM,
                format!("{n}x"),
                format!("{n} nick changes in {} s", NICK_WINDOW / SEC),
            )
        })
    }

    /// A join. `userhost` is `ident@host` when known.
    pub fn join(
        &mut self,
        channel: &str,
        nick: &str,
        userhost: Option<&str>,
        now: i64,
    ) -> Vec<Hit> {
        let ch = self.channel(channel, now);
        let who = userhost.unwrap_or(nick).to_lowercase();
        let n = push(&mut ch.joins, &who, now, JOIN_WINDOW, ());
        let mut hits = Vec::new();
        if n >= JOINS {
            hits.push(hit(
                JOINLOOP,
                format!("{n}x"),
                format!("{n} joins in {} s", JOIN_WINDOW / SEC),
            ));
        }
        while ch.bans.front().is_some_and(|b| now - b.at > BAN_HOST_WINDOW) {
            ch.bans.pop_front();
        }
        for ban in ch.bans.iter().rev() {
            let age = (now - ban.at) / SEC / 60;
            if let Some(uh) = userhost
                && ban_matches_host(&ban.userhost, uh)
            {
                hits.push(hit(
                    BANEVASION,
                    ban.mask.clone(),
                    format!("same host as ban {} ({age} min ago)", ban.mask),
                ));
                break;
            }
            if now - ban.at <= BAN_NICK_WINDOW
                && !has_wildcard(&ban.nick)
                && ban.nick.chars().count() >= BAN_NICK_MIN_LEN
                && nick.chars().count() >= BAN_NICK_MIN_LEN
                && edit_distance(&ban.nick, nick, BAN_NICK_DISTANCE)
                    <= BAN_NICK_DISTANCE
            {
                hits.push(hit(
                    BANEVASION,
                    ban.mask.clone(),
                    format!(
                        "nick similar to banned {} ({age} min ago)",
                        ban.nick
                    ),
                ));
                break;
            }
        }
        hits
    }

    /// `MODE +b mask` or `-b mask`.
    pub fn ban(&mut self, channel: &str, mask: &str, add: bool, now: i64) {
        let ch = self.channel(channel, now);
        let (nick, userhost) = match mask.split_once('!') {
            Some((n, uh)) => (n, uh),
            None if mask.contains('@') => ("", mask),
            None => ("", ""),
        };
        if add {
            if userhost.is_empty() || mask.starts_with('~') {
                return;
            }
            ch.bans.push_back(Ban {
                at: now,
                mask: mask.to_string(),
                nick: nick.to_string(),
                userhost: userhost.to_lowercase(),
            });
            while ch.bans.len() > MAX_BANS {
                ch.bans.pop_front();
            }
        } else {
            ch.bans.retain(|b| !b.mask.eq_ignore_ascii_case(mask));
        }
    }

    /// Drops everything older than any detector needs.
    pub fn prune(&mut self, now: i64) {
        prune(&mut self.nicks, now, NICK_WINDOW);
        self.channels.retain(|_, c| {
            prune(&mut c.lines, now, FLOOD_REPEAT_WINDOW);
            prune(&mut c.caps, now, CAPS_WINDOW);
            prune(&mut c.joins, now, JOIN_WINDOW);
            prune(&mut c.groom, now, GROOMING_WINDOW);
            while c.bans.front().is_some_and(|b| now - b.at > LONGEST) {
                c.bans.pop_front();
            }
            now - c.touched <= LONGEST
        });
    }
}

/// Whether a ban's `user@host` covers a joiner's `ident@host`. A ban on a
/// literal host also catches other idents from that host.
fn ban_matches_host(ban: &str, userhost: &str) -> bool {
    let (_, ban_host) = ban.split_once('@').unwrap_or(("", ban));
    if ban_host.chars().all(|c| matches!(c, '*' | '?' | '.')) {
        return false;
    }
    if glob(ban, userhost) {
        return true;
    }
    let host = userhost.split_once('@').map_or(userhost, |(_, h)| h);
    !has_wildcard(ban_host) && ban_host.eq_ignore_ascii_case(host)
}

// ---- Global state fed by the client. ----

static TRACKERS: Mutex<Option<HashMap<String, Tracker>>> = Mutex::new(None);
static CUES: RwLock<Option<Cues>> = RwLock::new(None);
static ENABLED: RwLock<Option<HashSet<String>>> = RwLock::new(None);
type Notes = (HashMap<u64, Vec<Hit>>, VecDeque<u64>);
static NOTES: Mutex<Option<Notes>> = Mutex::new(None);

/// Which behaviour categories are on (all, until configured).
pub fn configure(enabled: &[String]) {
    if let Ok(mut g) = ENABLED.write() {
        *g = Some(enabled.iter().cloned().collect());
    }
}

pub fn is_enabled(category: &str) -> bool {
    ENABLED
        .read()
        .ok()
        .and_then(|g| g.as_ref().map(|s| s.contains(category)))
        .unwrap_or(true)
}

/// All behaviour categories, for the default setting.
pub fn all() -> Vec<String> {
    CATEGORIES.iter().map(ToString::to_string).collect()
}

/// Loads the grooming cue lists (local files override built-in ones).
pub fn reload_patterns(dir: &Path, languages: &[String]) {
    let groups: Vec<Vec<Entry>> = CUE_GROUPS
        .iter()
        .map(|g| {
            languages
                .iter()
                .flat_map(|l| flags::list(dir, g, l))
                .collect()
        })
        .collect();
    if let Ok(mut g) = CUES.write() {
        *g = Some(Cues::from_entries(&groups));
    }
}

fn with_tracker<R>(
    server: &str,
    f: impl FnOnce(&mut Tracker) -> R,
) -> Option<R> {
    let mut guard = TRACKERS.lock().ok()?;
    let map = guard.get_or_insert_with(HashMap::new);
    if !map.contains_key(server) && map.len() >= MAX_SERVERS {
        map.clear();
    }
    Some(f(map.entry(server.to_string()).or_default()))
}

fn keep_enabled(hits: &mut Vec<Hit>) {
    hits.retain(|h| is_enabled(h.category));
}

fn note_key(channel: &str, nick: &str, text: &str, time_ms: i64) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (channel.to_lowercase(), nick.to_lowercase(), text, time_ms).hash(&mut h);
    h.finish()
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Feeds a channel message. Returns the flags it earned, which the message
/// view finds again with [`annotation`]. Call once per received message.
pub fn observe_message(
    server: &str,
    channel: &str,
    nick: &str,
    text: &str,
    time_ms: i64,
    exempt: bool,
) -> Vec<Hit> {
    if !flags::enabled() || exempt {
        return Vec::new();
    }
    let cues = CUES.read().ok().and_then(|g| g.clone()).unwrap_or_default();
    let Some(mut hits) = with_tracker(server, |t| {
        t.message(channel, nick, text, time_ms, &cues)
    }) else {
        return Vec::new();
    };
    keep_enabled(&mut hits);
    if !hits.is_empty()
        && let Ok(mut g) = NOTES.lock()
    {
        let (map, order) = g.get_or_insert_with(Default::default);
        let key = note_key(channel, nick, text, time_ms);
        if map.insert(key, hits.clone()).is_none() {
            order.push_back(key);
        }
        while order.len() > MAX_ANNOTATIONS {
            if let Some(old) = order.pop_front() {
                map.remove(&old);
            }
        }
    }
    hits
}

/// Behaviour flags found for a message earlier.
pub fn annotation(
    channel: &str,
    nick: &str,
    text: &str,
    time_ms: i64,
) -> Vec<Hit> {
    NOTES
        .lock()
        .ok()
        .and_then(|g| {
            g.as_ref().and_then(|(m, _)| {
                m.get(&note_key(channel, nick, text, time_ms)).cloned()
            })
        })
        .unwrap_or_default()
}

fn event_flags(mut hits: Vec<Hit>) -> Option<Flags> {
    keep_enabled(&mut hits);
    (!hits.is_empty()).then(|| Flags {
        hits,
        spans: Vec::new(),
    })
}

/// Logs an event flag to the Woglog.
pub fn log_event(channel: &str, nick: &str, flags: &Flags) {
    log::info!(
        target: "woggle",
        "Flagg: {nick} i {channel} \u{2013} {}",
        flags
            .hits
            .iter()
            .map(|h| {
                let detail = h
                    .words
                    .iter()
                    .map(|(w, m)| format!("{w}, {m}"))
                    .collect::<Vec<_>>()
                    .join("; ");
                format!("{} ({detail})", h.category)
            })
            .collect::<Vec<_>>()
            .join(", ")
    );
}

/// A user joined a channel.
pub fn observe_join(
    server: &str,
    channel: &str,
    nick: &str,
    userhost: Option<&str>,
    exempt: bool,
) -> Option<Flags> {
    if !flags::enabled() {
        return None;
    }
    let hits =
        with_tracker(server, |t| t.join(channel, nick, userhost, now_ms()))?;
    if exempt {
        return None;
    }
    event_flags(hits)
}

/// A user changed nick.
pub fn observe_nick(
    server: &str,
    old: &str,
    new: &str,
    exempt: bool,
) -> Option<Flags> {
    if !flags::enabled() {
        return None;
    }
    let hit = with_tracker(server, |t| t.nick_change(old, new, now_ms()))?;
    if exempt {
        return None;
    }
    event_flags(hit.into_iter().collect())
}

/// A ban was set (`add`) or lifted in a channel.
pub fn observe_ban(server: &str, channel: &str, mask: &str, add: bool) {
    with_tracker(server, |t| t.ban(channel, mask, add, now_ms()));
}

/// Housekeeping, cheap enough to call now and then.
pub fn prune_all() {
    let now = now_ms();
    if let Ok(mut g) = TRACKERS.lock()
        && let Some(map) = g.as_mut()
    {
        for t in map.values_mut() {
            t.prune(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: i64 = SEC;

    fn cues() -> Cues {
        let e = |w: &str| Entry {
            word: w.to_string(),
            meaning: String::new(),
            severity: 0,
        };
        Cues::from_entries(&[
            vec![e("how old are you"), e("age")],
            vec![e("add me"), e("snap")],
            vec![e("pm me")],
        ])
    }

    fn cats(h: &[Hit]) -> Vec<&'static str> {
        h.iter().map(|h| h.category).collect()
    }

    #[test]
    fn flood_same_text() {
        let mut t = Tracker::default();
        let c = Cues::default();
        assert!(t.message("#a", "x", "buy now", 0, &c).is_empty());
        assert!(t.message("#a", "x", "buy now", 10 * S, &c).is_empty());
        let h = t.message("#a", "x", "Buy now ", 20 * S, &c);
        assert_eq!(cats(&h), [FLOOD]);
    }

    #[test]
    fn flood_same_text_too_slow() {
        let mut t = Tracker::default();
        let c = Cues::default();
        for i in 0..5 {
            assert!(t.message("#a", "x", "hi", i * 40 * S, &c).is_empty());
        }
    }

    #[test]
    fn flood_many_lines() {
        let mut t = Tracker::default();
        let c = Cues::default();
        let mut last = Vec::new();
        for i in 0..6 {
            last = t.message("#a", "x", &format!("line {i}"), i * S, &c);
        }
        assert_eq!(cats(&last), [FLOOD]);
        let mut t = Tracker::default();
        for i in 0..6 {
            last = t.message("#a", "x", &format!("line {i}"), i * 3 * S, &c);
        }
        assert!(last.is_empty());
    }

    #[test]
    fn flood_is_per_user_and_channel() {
        let mut t = Tracker::default();
        let c = Cues::default();
        t.message("#a", "x", "hi", 0, &c);
        t.message("#a", "y", "hi", S, &c);
        assert!(t.message("#b", "x", "hi", 2 * S, &c).is_empty());
    }

    #[test]
    fn caps_burst() {
        assert!(is_shouting("THIS IS VERY LOUD"));
        assert!(!is_shouting("This is fine"));
        assert!(!is_shouting("OK LOL"));
        let mut t = Tracker::default();
        let c = Cues::default();
        assert!(t.message("#a", "x", "STOP DOING THAT NOW", 0, &c).is_empty());
        assert!(
            t.message("#a", "x", "LISTEN TO ME PLEASE", 5 * S, &c)
                .is_empty()
        );
        let h = t.message("#a", "x", "WHY ARE YOU IGNORING", 10 * S, &c);
        assert_eq!(cats(&h), [CAPS]);
        let mut t = Tracker::default();
        for i in 0..4 {
            assert!(
                t.message("#a", "x", "STOP DOING THAT NOW", i * 30 * S, &c)
                    .is_empty()
            );
        }
    }

    #[test]
    fn nick_spam_follows_the_user() {
        let mut t = Tracker::default();
        assert!(t.nick_change("a", "b", 0).is_none());
        assert!(t.nick_change("b", "c", 10 * S).is_none());
        let h = t.nick_change("c", "d", 20 * S).unwrap();
        assert_eq!(h.category, NICKSPAM);
        assert_eq!(h.severity, 2);
        let mut t = Tracker::default();
        t.nick_change("a", "b", 0);
        t.nick_change("b", "c", 40 * S);
        assert!(t.nick_change("c", "d", 80 * S).is_none());
    }

    #[test]
    fn join_loop() {
        let mut t = Tracker::default();
        assert!(t.join("#a", "x", Some("i@h"), 0).is_empty());
        assert!(t.join("#a", "x", Some("i@h"), 30 * S).is_empty());
        let h = t.join("#a", "x2", Some("i@h"), 60 * S);
        assert_eq!(cats(&h), [JOINLOOP]);
        let mut t = Tracker::default();
        for i in 0..4 {
            assert!(t.join("#a", "x", None, i * 70 * S).is_empty());
        }
    }

    #[test]
    fn ban_evasion_by_host() {
        let mut t = Tracker::default();
        t.ban("#a", "bad!bob@1.2.3.4", true, 0);
        let h = t.join("#a", "other", Some("alice@1.2.3.4"), 3600 * S);
        assert_eq!(cats(&h), [BANEVASION]);
        assert_eq!(h[0].severity, 3);
        assert_eq!(h[0].words[0].0, "bad!bob@1.2.3.4");
        assert!(
            t.join("#b", "other", Some("alice@1.2.3.4"), 3600 * S)
                .is_empty()
        );
        assert!(
            t.join("#a", "other", Some("alice@5.6.7.8"), 3600 * S)
                .is_empty()
        );
        let late = BAN_HOST_WINDOW + S;
        assert!(
            t.join("#a", "other", Some("alice@1.2.3.4"), late).is_empty()
        );
    }

    #[test]
    fn ban_evasion_wildcards_and_lifting() {
        let mut t = Tracker::default();
        t.ban("#a", "*!*@*.evil.net", true, 0);
        assert_eq!(
            cats(&t.join("#a", "zed", Some("u@x.evil.net"), S)),
            [BANEVASION]
        );
        t.ban("#a", "*!*@*.evil.net", false, 2 * S);
        assert!(t.join("#a", "zed2", Some("u@y.evil.net"), 3 * S).is_empty());
        t.ban("#a", "*!*@*", true, 4 * S);
        assert!(t.join("#a", "zed3", Some("u@z.net"), 5 * S).is_empty());
    }

    #[test]
    fn ban_evasion_by_similar_nick() {
        let mut t = Tracker::default();
        t.ban("#a", "troll99!*@*.net", true, 0);
        let h = t.join("#a", "tro1l9", Some("u@clean.org"), 600 * S);
        assert_eq!(cats(&h), [BANEVASION]);
        assert!(
            t.join("#a", "trollxyz", Some("u@clean.org"), 600 * S)
                .is_empty()
        );
        assert!(
            t.join("#a", "troll98", Some("u@clean.org"), 3601 * S)
                .is_empty()
        );
    }

    #[test]
    fn edit_distance_and_glob() {
        assert_eq!(edit_distance("kitten", "sitting", 5), 3);
        assert_eq!(edit_distance("abc", "ABC", 2), 0);
        assert_eq!(edit_distance("abcdef", "x", 2), 3);
        assert!(glob("*!*@*.evil.net", "a!b@c.evil.net"));
        assert!(glob("a?c", "ABC"));
        assert!(!glob("a?c", "abbc"));
        assert!(!glob("*.net", "x.org"));
    }

    #[test]
    fn grooming_needs_two_groups() {
        let mut t = Tracker::default();
        let c = cues();
        assert!(t.message("#a", "g", "how old are you", 0, &c).is_empty());
        assert!(
            t.message("#a", "g", "what is your age", 60 * S, &c)
                .is_empty()
        );
        let h = t.message("#a", "g", "add me on snap", 120 * S, &c);
        assert_eq!(cats(&h), [PATTERN]);
        assert_eq!(h[0].severity, 3);
        assert!(t.message("#a", "g", "pm me", 130 * S, &c).is_empty());
    }

    #[test]
    fn grooming_window_and_sender() {
        let c = cues();
        let mut t = Tracker::default();
        t.message("#a", "g", "how old are you", 0, &c);
        assert!(t.message("#a", "g", "add me", 11 * 60 * S, &c).is_empty());
        let mut t = Tracker::default();
        t.message("#a", "g", "how old are you", 0, &c);
        assert!(t.message("#a", "h", "add me", S, &c).is_empty());
        let h = t.message("#a", "k", "how old are you, add me", 2 * S, &c);
        assert_eq!(cats(&h), [PATTERN]);
        assert_eq!(h[0].words.len(), 2);
    }

    #[test]
    fn memory_is_bounded() {
        let mut t = Tracker::default();
        let c = Cues::default();
        for i in 0..2000 {
            t.message("#a", &format!("user{i}"), "hello", i, &c);
            t.join("#a", &format!("user{i}"), None, i);
            t.ban("#a", &format!("n{i}!u@h{i}"), true, i);
            t.nick_change(&format!("a{i}"), &format!("b{i}"), i);
        }
        for i in 0..200 {
            t.message(&format!("#c{i}"), "x", "hi", i, &c);
        }
        assert!(t.channels.len() <= MAX_CHANNELS);
        let ch = t.channels.get("#a").unwrap();
        assert!(ch.lines.len() <= MAX_USERS);
        assert!(ch.joins.len() <= MAX_USERS);
        assert!(ch.bans.len() <= MAX_BANS);
        assert!(t.nicks.len() <= MAX_USERS);
        t.prune(10 * LONGEST);
        assert!(t.channels.is_empty() && t.nicks.is_empty());
    }
}
