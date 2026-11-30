//! Client and local time of users, asked automatically (CTCP VERSION and
//! TIME) when the ScoutLink panel or the WHOIS card is shown. One request
//! per nick, answers kept for ten minutes.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const KEEP: Duration = Duration::from_secs(600);
const WAIT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone)]
struct Info {
    version: Option<String>,
    time: Option<String>,
    asked: Instant,
}

/// What the UI shows.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub version: Option<String>,
    /// Local time, HH:MM when it can be read from the reply.
    pub time: Option<String>,
    /// Still within the waiting time.
    pub waiting: bool,
}

static CACHE: Mutex<Option<HashMap<String, Info>>> = Mutex::new(None);
static QUEUE: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

fn key(server: &str, nick: &str) -> String {
    format!("{server}|{}", nick.to_lowercase())
}

/// Asks for the client and time of a nick, unless it is cached or pending.
pub fn want(server: &str, nick: &str) {
    if nick.to_lowercase().ends_with("serv") {
        return;
    }
    let Ok(mut guard) = CACHE.lock() else { return };
    let map = guard.get_or_insert_with(HashMap::new);
    let k = key(server, nick);
    if map.get(&k).is_some_and(|i| i.asked.elapsed() < KEEP) {
        return;
    }
    map.insert(
        k,
        Info {
            version: None,
            time: None,
            asked: Instant::now(),
        },
    );
    if let Ok(mut q) = QUEUE.lock() {
        q.push((server.to_string(), nick.to_string()));
    }
}

/// Requests waiting to be sent for a server.
pub fn take_queue(server: &str) -> Vec<String> {
    let Ok(mut q) = QUEUE.lock() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    q.retain(|(s, n)| {
        if s == server {
            out.push(n.clone());
            false
        } else {
            true
        }
    });
    out
}

/// Stores a reply to an automatic request.
pub fn record(server: &str, nick: &str, version: bool, value: &str) {
    if let Ok(mut guard) = CACHE.lock()
        && let Some(info) =
            guard.get_or_insert_with(HashMap::new).get_mut(&key(server, nick))
    {
        if version {
            info.version = Some(value.trim().to_string());
        } else {
            info.time = Some(clock(value));
        }
    }
}

pub fn get(server: &str, nick: &str) -> Option<Snapshot> {
    let guard = CACHE.lock().ok()?;
    let info = guard.as_ref()?.get(&key(server, nick))?;
    Some(Snapshot {
        version: info.version.clone(),
        time: info.time.clone(),
        waiting: info.asked.elapsed() < WAIT,
    })
}

/// HH:MM out of a TIME reply, or the whole reply when there is none.
fn clock(reply: &str) -> String {
    let bytes = reply.as_bytes();
    for i in 0..bytes.len().saturating_sub(4) {
        let w = &bytes[i..i + 5];
        if w[0].is_ascii_digit()
            && w[1].is_ascii_digit()
            && w[2] == b':'
            && w[3].is_ascii_digit()
            && w[4].is_ascii_digit()
        {
            return String::from_utf8_lossy(w).into_owned();
        }
    }
    reply.trim().to_string()
}
