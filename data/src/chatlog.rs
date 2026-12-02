//! Woggle's log manager on top of the chat history database.
//!
//! All chat history already lives in one SQLite file (`history.sqlite3`),
//! with a timestamp on every message. This module reads that file for the
//! "Logs" window: sizes per channel, deleting old messages and exporting a
//! channel to a plain text file. Session start times are kept in a small
//! JSON file next to it so a single session can be exported.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use chrono::{DateTime, Local, Utc};
use rusqlite::{Connection, OpenFlags, params};
use serde::{Deserialize, Serialize};

use crate::environment;
use crate::message::{Content, Source};

const DB_FILE: &str = "history.sqlite3";
const SETTINGS_FILE: &str = "woggle-logs.json";
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_SESSIONS: usize = 500;

static DB_BYTES: AtomicU64 = AtomicU64::new(0);
static WARN_MB: AtomicU64 = AtomicU64::new(500);
static WATCH: Once = Once::new();

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Sql(#[from] rusqlite::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub fn db_path() -> PathBuf {
    environment::data_dir().join(DB_FILE)
}

/// Size of the history database on disk (including its write-ahead log).
pub fn database_bytes(dir: &Path) -> u64 {
    ["", "-wal", "-shm"]
        .iter()
        .filter_map(|suffix| {
            fs::metadata(dir.join(format!("{DB_FILE}{suffix}"))).ok()
        })
        .map(|meta| meta.len())
        .sum()
}

/// Cached database size, refreshed once a minute in the background, so
/// the sidebar can show a warning without touching the disk every frame.
pub fn cached_bytes() -> u64 {
    WATCH.call_once(|| {
        std::thread::spawn(|| {
            loop {
                DB_BYTES.store(
                    database_bytes(&environment::data_dir()),
                    Ordering::Relaxed,
                );
                std::thread::sleep(Duration::from_secs(60));
            }
        });
    });
    DB_BYTES.load(Ordering::Relaxed)
}

/// True when the history is bigger than the warning limit (cached values,
/// cheap enough to call while drawing).
pub fn is_large_now() -> bool {
    let warn = WARN_MB.load(Ordering::Relaxed);
    warn > 0 && cached_bytes() > warn * 1024 * 1024
}

pub fn refresh_cached_bytes() {
    DB_BYTES.store(database_bytes(&environment::data_dir()), Ordering::Relaxed);
}

// Settings and sessions (woggle-logs.json)

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Warn on the logs button above this many megabytes (0 = never).
    pub warn_mb: u64,
    /// Start of each Woggle session, oldest first (UTC).
    pub sessions: Vec<DateTime<Utc>>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            warn_mb: 500,
            sessions: Vec::new(),
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        Self::load_from(&environment::data_dir())
    }

    pub fn load_from(dir: &Path) -> Self {
        fs::read(dir.join(SETTINGS_FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), Error> {
        self.save_to(&environment::data_dir())
    }

    pub fn save_to(&self, dir: &Path) -> Result<(), Error> {
        WARN_MB.store(self.warn_mb, Ordering::Relaxed);
        fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("{SETTINGS_FILE}.tmp"));
        fs::write(&tmp, serde_json::to_vec_pretty(self).unwrap_or_default())?;
        fs::rename(tmp, dir.join(SETTINGS_FILE))?;
        Ok(())
    }

    /// When the current session started (the last recorded start).
    pub fn current_session(&self) -> Option<DateTime<Utc>> {
        self.sessions.last().copied()
    }

    pub fn is_large(&self, bytes: u64) -> bool {
        self.warn_mb > 0 && bytes > self.warn_mb * 1024 * 1024
    }
}

/// Records that a new session starts now. Called once at startup.
pub fn start_session() {
    let mut settings = Settings::load();
    WARN_MB.store(settings.warn_mb, Ordering::Relaxed);
    settings.sessions.push(Utc::now());
    if settings.sessions.len() > MAX_SESSIONS {
        let extra = settings.sessions.len() - MAX_SESSIONS;
        settings.sessions.drain(..extra);
    }
    if let Err(error) = settings.save() {
        log::warn!("could not record session start: {error}");
    }
}

// Database access

fn open(path: &Path, write: bool) -> Result<Connection, Error> {
    let flags = if write {
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX
    } else {
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX
    };
    let connection = Connection::open_with_flags(path, flags)?;
    connection.busy_timeout(BUSY_TIMEOUT)?;
    Ok(connection)
}

/// One channel, private chat or server buffer in the history.
#[derive(Debug, Clone)]
pub struct Buffer {
    pub history: i64,
    pub kind: String,
    pub server: String,
    pub target: String,
    pub messages: u64,
    pub bytes: u64,
    pub oldest: Option<DateTime<Utc>>,
    pub newest: Option<DateTime<Utc>>,
}

/// History kinds that hold chat (not Halloy's own log or highlights).
const CHAT_KINDS: &str =
    "json_extract(h.kind, '$[0]') IN ('channel', 'query', 'server')";

fn micros(time: Option<i64>) -> Option<DateTime<Utc>> {
    time.and_then(DateTime::from_timestamp_micros)
}

/// Every chat buffer with message count and size, biggest first.
pub fn buffers(path: &Path) -> Result<Vec<Buffer>, Error> {
    let connection = open(path, false)?;
    let mut statement = connection.prepare(&format!(
        "SELECT h.id, json_extract(h.kind, '$[0]'), COALESCE(h.server, ''), COALESCE(h.target, ''),
                COUNT(m.id), COALESCE(SUM(LENGTH(m.content)), 0), MIN(m.time), MAX(m.time)
         FROM history h LEFT JOIN message m ON m.history = h.id
         WHERE {CHAT_KINDS}
         GROUP BY h.id
         HAVING COUNT(m.id) > 0
         ORDER BY SUM(LENGTH(m.content)) DESC"
    ))?;
    let rows = statement.query_map([], |row| {
        Ok(Buffer {
            history: row.get(0)?,
            kind: row.get(1)?,
            server: row.get(2)?,
            target: row.get(3)?,
            messages: u64::try_from(row.get::<_, i64>(4)?).unwrap_or(0),
            bytes: u64::try_from(row.get::<_, i64>(5)?).unwrap_or(0),
            oldest: micros(row.get(6)?),
            newest: micros(row.get(7)?),
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Deletes chat messages older than `before`, in one buffer or in all of
/// them. Search entries are queued for removal the same way Halloy does
/// it, and buffers left empty get their markers reset. Returns the number
/// of deleted messages.
pub fn delete_before(
    path: &Path,
    history: Option<i64>,
    before: DateTime<Utc>,
) -> Result<usize, Error> {
    let mut connection = open(path, true)?;
    let transaction = connection.transaction()?;
    let before = before.timestamp_micros();
    let scope = format!(
        "history IN (SELECT h.id FROM history h WHERE {CHAT_KINDS}) AND (?2 IS NULL OR history = ?2)"
    );
    let indexed: i64 = transaction
        .query_row("SELECT indexed FROM search_state", [], |row| row.get(0))
        .unwrap_or(0);
    transaction.execute(
        &format!(
            "INSERT OR REPLACE INTO search_pending
             SELECT time * 1024 + (id & 1023), id FROM message
             WHERE time < ?1 AND {scope} AND id <= ?3"
        ),
        params![before, history, indexed],
    )?;
    let deleted = transaction.execute(
        &format!("DELETE FROM message WHERE time < ?1 AND {scope}"),
        params![before, history],
    )?;
    transaction.execute(
        "UPDATE history SET read_marker = NULL, latest = NULL, latest_triggers_unread = NULL,
         latest_triggers_highlight = NULL, chathistory_references = NULL
         WHERE (?1 IS NULL OR id = ?1)
           AND NOT EXISTS (SELECT 1 FROM message m WHERE m.history = history.id)",
        params![history],
    )?;
    transaction.commit()?;
    let _ = connection.execute_batch("PRAGMA incremental_vacuum;");
    Ok(deleted)
}

#[derive(Deserialize)]
struct Stored {
    source: Source,
    content: Content,
}

/// One log line, e.g. `[2026-11-30 12:00:03] <Ola> hei`.
pub fn format_line(time: DateTime<Utc>, source: &Source, text: &str) -> Option<String> {
    let text = text.trim_end();
    if text.is_empty() {
        return None;
    }
    let body = match source {
        Source::User(user) => format!("<{}> {text}", user.nickname()),
        Source::Action(_) => format!("* {text}"),
        Source::Server(_) => format!("-- {text}"),
        Source::Internal(_) => return None,
    };
    let time = time.with_timezone(&Local);
    Some(format!("[{}] {body}", time.format("%Y-%m-%d %H:%M:%S")))
}

/// What an export wrote and where.
#[derive(Debug, Clone)]
pub struct Exported {
    pub lines: usize,
    /// Rows that could not be read and are missing from the file.
    pub skipped: usize,
    pub path: PathBuf,
}

/// Opens `out` for writing without replacing an existing file: if the name
/// is taken, `-2`, `-3` and so on is added before the extension.
fn create_unique(out: &Path) -> std::io::Result<(fs::File, PathBuf)> {
    let stem = out
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let extension = out
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let mut path = out.to_path_buf();
    for n in 2..1000 {
        match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((file, path)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                path = out.with_file_name(format!("{stem}-{n}{extension}"));
            }
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "too many exports with the same name",
    ))
}

/// Writes the messages of one buffer between `from` and `to` to `out` as
/// plain text, never replacing an existing file.
pub fn export(
    path: &Path,
    buffer: &Buffer,
    from: Option<DateTime<Utc>>,
    to: Option<DateTime<Utc>>,
    out: &Path,
) -> Result<Exported, Error> {
    let connection = open(path, false)?;
    let mut statement = connection.prepare(
        "SELECT time, content FROM message
         WHERE history = ?1 AND (?2 IS NULL OR time >= ?2) AND (?3 IS NULL OR time < ?3)
         ORDER BY time, id",
    )?;
    let from = from.map(|time| time.timestamp_micros());
    let to = to.map(|time| time.timestamp_micros());
    let mut rows = statement.query(params![buffer.history, from, to])?;

    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent)?;
    }
    let (file, out) = create_unique(out)?;
    let mut file = std::io::BufWriter::new(file);
    writeln!(
        file,
        "# Woggle log · {} · {} · exported {}",
        buffer.server,
        buffer.target,
        Local::now().format("%Y-%m-%d %H:%M")
    )?;
    let mut lines = 0;
    let mut skipped = 0;
    while let Some(row) = rows.next()? {
        let Some(time) = micros(Some(row.get(0)?)) else {
            skipped += 1;
            continue;
        };
        let Ok(blob) = row.get_ref(1)?.as_blob() else {
            skipped += 1;
            continue;
        };
        let Ok(stored) = serde_json::from_slice::<Stored>(blob) else {
            skipped += 1;
            continue;
        };
        if let Some(line) =
            format_line(time, &stored.source, &stored.content.text())
        {
            writeln!(file, "{line}")?;
            lines += 1;
        }
    }
    file.flush()?;
    Ok(Exported {
        lines,
        skipped,
        path: out,
    })
}

/// File name for an export, safe on every platform.
pub fn export_name(buffer: &Buffer, label: &str) -> String {
    let clean = |s: &str| -> String {
        s.chars()
            .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect()
    };
    format!(
        "woggle-{}-{}-{}-{}.txt",
        clean(&buffer.server),
        clean(buffer.target.trim_start_matches('#')),
        clean(label),
        Local::now().format("%Y%m%d-%H%M%S")
    )
}

/// Human readable size, e.g. "12.4 MB".
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{size:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(1536), "1.5 KB");
        assert_eq!(human_size(5 * 1024 * 1024), "5.0 MB");
    }

    #[test]
    fn exports_never_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("log.txt");
        let (_, first) = create_unique(&out).unwrap();
        let (_, second) = create_unique(&out).unwrap();
        assert_eq!(first, out);
        assert_eq!(second, dir.path().join("log-2.txt"));
    }

    #[test]
    fn settings_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let mut settings = Settings::load_from(dir.path());
        assert_eq!(settings.warn_mb, 500);
        settings.sessions.push(Utc::now());
        settings.save_to(dir.path()).unwrap();
        assert_eq!(Settings::load_from(dir.path()).sessions.len(), 1);
    }
}
