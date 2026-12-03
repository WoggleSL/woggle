//! Custom CTCP `WOGGLE`: Woggle clients tell each other their name colour.
//! `WOGGLE colour=#rrggbb`. Older clients may also send `v=` and `lang=`,
//! which are still parsed.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const COMMAND: &str = "WOGGLE";

#[derive(Debug, Clone, Default)]
pub struct Info {
    pub version: Option<String>,
    pub colour: Option<String>,
    pub lang: Option<String>,
}

struct Entry {
    info: Info,
    at: Instant,
}

#[derive(Default)]
struct State {
    /// (server, lowercased nick) -> what that user shared
    info: HashMap<(String, String), Entry>,
    /// Our own settings
    own_colour: String,
    show: bool,
    /// Lowercased own nick per server
    own_nicks: HashMap<String, String>,
    /// Local overrides, lowercased nick -> `#rrggbb`
    nick_colours: HashMap<String, String>,
}

/// Bumped whenever our own shared info changes
static GENERATION: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

pub fn generation() -> u64 {
    GENERATION.load(std::sync::atomic::Ordering::Relaxed)
}

const MAX_STORED: usize = 5000;
const MAX_AGE: Duration = Duration::from_secs(7 * 24 * 3600);

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    let mut guard = STATE.lock().ok()?;
    Some(f(guard.get_or_insert_with(State::default)))
}

/// `#rrggbb` (lowercase) from user input, `None` if invalid
pub fn normalize_hex(value: &str) -> Option<String> {
    let v = value.trim().trim_start_matches('#');
    let v = if v.len() == 3 {
        v.chars().flat_map(|c| [c, c]).collect::<String>()
    } else {
        v.to_string()
    };
    (v.len() == 6 && v.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| format!("#{}", v.to_lowercase()))
}

pub fn parse_rgb(hex: &str) -> Option<[u8; 3]> {
    let hex = normalize_hex(hex)?;
    let n = u32::from_str_radix(&hex[1..], 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

/// Apply the settings (call on load and after saving)
pub fn configure(
    name_colour: &str,
    _lang: &str,
    show: bool,
    nick_colours: &BTreeMap<String, String>,
) {
    with(|s| {
        let colour = normalize_hex(name_colour).unwrap_or_default();
        if s.own_colour != colour {
            GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        s.own_colour = colour;
        s.show = show;
        s.nick_colours = nick_colours
            .iter()
            .filter_map(|(nick, hex)| {
                Some((nick.to_lowercase(), normalize_hex(hex)?))
            })
            .collect();
    });
}

pub fn set_own_nick(server: &str, nick: &str) {
    with(|s| {
        let nick = nick.to_lowercase();
        if s.own_nicks.get(server) != Some(&nick) {
            s.own_nicks.insert(server.to_string(), nick);
        }
    });
}

/// Parameters of our own reply: only the colour is shared
pub fn reply() -> String {
    with(|s| format!("colour={}", s.own_colour)).unwrap_or_default()
}

/// Store a reply from `nick` on `server`
pub fn record(server: &str, nick: &str, params: &str) {
    let mut info = Info::default();
    for part in params.split_whitespace() {
        let Some((key, value)) = part.split_once('=') else {
            continue;
        };
        match key {
            "v" => info.version = Some(value.chars().take(32).collect()),
            "colour" => info.colour = normalize_hex(value),
            "lang" => info.lang = Some(value.chars().take(4).collect()),
            _ => {}
        }
    }
    if nick.is_empty() || nick.len() > 64 {
        return;
    }
    log::info!(
        target: "woggle",
        "WOGGLE fra {nick}: {}",
        params.chars().take(120).collect::<String>()
    );
    with(|s| insert(s, server, nick, info, Instant::now()));
}

fn insert(s: &mut State, server: &str, nick: &str, info: Info, now: Instant) {
    let key = (server.to_string(), nick.to_lowercase());
    s.info.retain(|_, e| now.duration_since(e.at) < MAX_AGE);
    if s.info.len() >= MAX_STORED
        && !s.info.contains_key(&key)
        && let Some(oldest) = s
            .info
            .iter()
            .min_by_key(|(_, e)| e.at)
            .map(|(k, _)| k.clone())
    {
        s.info.remove(&oldest);
    }
    s.info.insert(key, Entry { info, at: now });
}

pub fn rename(server: &str, old: &str, new: &str) {
    with(|s| {
        if let Some(entry) =
            s.info.remove(&(server.to_string(), old.to_lowercase()))
        {
            s.info.insert((server.to_string(), new.to_lowercase()), entry);
        }
    });
}

/// Newest entry for `nick` on any server
fn newest<'a>(s: &'a State, nick: &str) -> Option<&'a Entry> {
    s.info
        .iter()
        .filter(|((_, n), _)| n == nick)
        .map(|(_, e)| e)
        .max_by_key(|e| e.at)
}

pub fn info(nick: &str) -> Option<Info> {
    with(|s| newest(s, &nick.to_lowercase()).map(|e| e.info.clone())).flatten()
}

/// Colour a nick should be drawn with, `#rrggbb`. With a server only that
/// server's entry is used, without one the newest entry on any server is.
pub fn colour_for(server: Option<&str>, nick: &str) -> Option<String> {
    with(|s| {
        let nick = nick.to_lowercase();
        if let Some(hex) = s.nick_colours.get(&nick) {
            return Some(hex.clone());
        }
        if !s.show {
            return None;
        }
        let is_own = match server {
            Some(server) => s.own_nicks.get(server) == Some(&nick),
            None => s.own_nicks.values().any(|own| *own == nick),
        };
        if is_own {
            return (!s.own_colour.is_empty()).then(|| s.own_colour.clone());
        }
        let entry = match server {
            Some(server) => s.info.get(&(server.to_string(), nick)),
            None => newest(s, &nick),
        };
        entry.and_then(|e| e.info.colour.clone())
    })
    .flatten()
}

fn luminance(rgb: [f32; 3]) -> f32 {
    let lin = |c: f32| {
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])
}

/// Lighten or darken `colour` until it has a contrast ratio of at least 3
/// against `background` (both 0..1 RGB).
pub fn ensure_contrast(colour: [f32; 3], background: [f32; 3]) -> [f32; 3] {
    let bg = luminance(background);
    let ratio = |c: [f32; 3]| {
        let l = luminance(c);
        (l.max(bg) + 0.05) / (l.min(bg) + 0.05)
    };
    let target = if bg < 0.4 { 1.0 } else { 0.0 };
    let mut out = colour;
    for step in 0..=10 {
        if ratio(out) >= 3.0 {
            break;
        }
        let t = step as f32 / 10.0;
        out = [
            colour[0] + (target - colour[0]) * t,
            colour[1] + (target - colour[1]) * t,
            colour[2] + (target - colour[2]) * t,
        ];
    }
    out
}

/// Swatches for the colour picker: navy-safe (readable on ScoutLink navy and
/// on light themes) colours first.
pub const SWATCHES: [&str; 12] = [
    "#ffcc00", "#99cc00", "#ff6699", "#33ccff", "#ff9933", "#cc99ff",
    "#66ddaa", "#ff5555", "#3399ff", "#009688", "#c2185b", "#7e57c2",
];

pub fn tr(lang: &str, key: &str) -> &'static str {
    let i = match lang {
        "da" => 1,
        "sv" => 2,
        "en" => 3,
        _ => 0,
    };
    let row: [&'static str; 4] = match key {
        "name_colour" => ["Navnefarge", "Navnefarve", "Namnfärg", "Name colour"],
        "name_colour_hint" => [
            "Vises for andre Woggle-brukere",
            "Vises for andre Woggle-brugere",
            "Visas för andra Woggle-användare",
            "Shown to other Woggle users",
        ],
        "no_colour" => ["Ingen", "Ingen", "Ingen", "None"],
        "show_colours" => [
            "Vis Woggle-farger",
            "Vis Woggle-farver",
            "Visa Woggle-färger",
            "Show Woggle colours",
        ],
        _ => ["", "", "", ""],
    };
    row[i]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_store_evicts_oldest() {
        let mut s = State::default();
        let start = Instant::now();
        for i in 0..MAX_STORED {
            insert(&mut s, "srv", &format!("n{i}"), Info::default(), start);
        }
        let later = start + Duration::from_secs(5);
        insert(&mut s, "srv", "fresh", Info::default(), later);
        assert_eq!(s.info.len(), MAX_STORED);
        assert!(s.info.contains_key(&("srv".into(), "fresh".into())));
    }

    #[test]
    fn colour_is_looked_up_per_server() {
        let mut s = State {
            show: true,
            ..State::default()
        };
        let red = Info {
            colour: Some("#ff0000".into()),
            ..Info::default()
        };
        insert(&mut s, "a", "Bob", red, Instant::now());
        assert!(s.info.contains_key(&("a".to_string(), "bob".to_string())));
        assert!(!s.info.contains_key(&("b".to_string(), "bob".to_string())));
    }

    #[test]
    fn same_nick_on_two_servers_is_kept_apart() {
        let mut s = State::default();
        let now = Instant::now();
        insert(&mut s, "a", "Bob", Info::default(), now);
        insert(&mut s, "b", "bob", Info::default(), now);
        assert_eq!(s.info.len(), 2);
    }
}
