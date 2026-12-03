//! The lists Woggle can edit as plain text, one entry per line: word lists on
//! disk and string lists in config.toml.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config::scoutlink::{AutoReply, channel_name};
use crate::flags;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ListKind {
    /// `flags/<category>-<language>.txt`
    Flag {
        category: String,
        language: String,
    },
    /// `flags/allow.txt`: phrases added to the built-in allow list.
    Allow,
    AutoReplyExempt,
    AutoReplyLines,
    NtfyKeywords,
    AltNicks,
    AutoJoin,
}

impl ListKind {
    /// Word lists have `word # meaning !2` lines and `#` comments.
    pub fn has_syntax(&self) -> bool {
        matches!(self, Self::Flag { .. } | Self::Allow)
    }

    /// The file behind a word list.
    pub fn file(&self, dir: &Path) -> Option<PathBuf> {
        match self {
            Self::Flag { category, language } => {
                Some(flags::local_path(dir, category, language))
            }
            Self::Allow => Some(flags::allow_path(dir)),
            _ => None,
        }
    }

    /// Where the list lives inside config.toml.
    pub fn toml_path(&self, server: &str) -> Option<Vec<String>> {
        let path = |parts: &[&str]| {
            Some(parts.iter().map(|p| (*p).to_string()).collect())
        };
        match self {
            Self::AutoReplyExempt => {
                path(&["scoutlink", "autoreply", "exempt"])
            }
            Self::AutoReplyLines => path(&["scoutlink", "autoreply", "lines"]),
            Self::NtfyKeywords => path(&["scoutlink", "ntfy", "keywords"]),
            Self::AltNicks => path(&["servers", server, "alt_nicks"]),
            Self::AutoJoin => path(&["servers", server, "channels"]),
            Self::Flag { .. } | Self::Allow => None,
        }
    }

    /// The text to edit: the list as it is now.
    pub fn load(&self, config: &Path, server: &str) -> Result<String, String> {
        let dir = config.parent().unwrap_or_else(|| Path::new("."));
        if let Some(file) = self.file(dir) {
            return match std::fs::read_to_string(&file) {
                Ok(text) => Ok(text),
                Err(_) => Ok(match self {
                    Self::Flag { category, language } => {
                        flags::default_text(category, language).to_string()
                    }
                    _ => String::new(),
                }),
            };
        }
        let Some(path) = self.toml_path(server) else {
            return Ok(String::new());
        };
        let text =
            std::fs::read_to_string(config).map_err(|e| e.to_string())?;
        let doc: toml_edit::DocumentMut =
            text.parse().map_err(|e| format!("{e}"))?;
        let mut item = Some(doc.as_item());
        for key in &path {
            item = item.and_then(|i| i.get(key));
        }
        let lines: Vec<String> = match item.and_then(toml_edit::Item::as_array)
        {
            Some(array) => array
                .iter()
                .filter_map(|v| {
                    if matches!(self, Self::AutoJoin) {
                        channel_name(v)
                    } else {
                        v.as_str().map(ToString::to_string)
                    }
                })
                .collect(),
            None => self.default_lines(),
        };
        Ok(lines.join("\n"))
    }

    /// What an unset list holds.
    fn default_lines(&self) -> Vec<String> {
        match self {
            Self::AutoReplyExempt => AutoReply::default().exempt,
            Self::AutoReplyLines => AutoReply::default().lines,
            _ => Vec::new(),
        }
    }

    /// The text "back to default" loads, if the list has a default.
    pub fn default_text(&self) -> Option<String> {
        match self {
            Self::Flag { category, language } => {
                Some(flags::default_text(category, language).to_string())
            }
            Self::Allow | Self::NtfyKeywords | Self::AltNicks => {
                Some(String::new())
            }
            Self::AutoReplyExempt | Self::AutoReplyLines => {
                Some(self.default_lines().join("\n"))
            }
            Self::AutoJoin => None,
        }
    }

    /// Counts entries and finds duplicates and bad regexes.
    pub fn validate(&self, text: &str) -> flags::Issues {
        if self.has_syntax() {
            return flags::validate(text);
        }
        let mut issues = flags::Issues::default();
        let mut seen = HashSet::new();
        for (line, entry) in text.lines().enumerate() {
            let entry = entry.trim();
            if entry.is_empty() {
                continue;
            }
            issues.entries += 1;
            if !seen.insert(entry.to_lowercase()) {
                issues.duplicates.push(line);
            }
        }
        issues
    }

    /// Writes the edited text back.
    pub fn save(
        &self,
        config: &Path,
        server: &str,
        text: &str,
    ) -> Result<(), String> {
        let dir = config.parent().unwrap_or_else(|| Path::new("."));
        if let Some(file) = self.file(dir) {
            std::fs::create_dir_all(file.parent().unwrap_or(dir))
                .map_err(|e| e.to_string())?;
            let text = if text.is_empty() || text.ends_with('\n') {
                text.to_string()
            } else {
                format!("{text}\n")
            };
            return std::fs::write(file, text).map_err(|e| e.to_string());
        }
        let Some(path) = self.toml_path(server) else {
            return Ok(());
        };
        let lines: Vec<&str> = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();

        let source =
            std::fs::read_to_string(config).map_err(|e| e.to_string())?;
        let mut doc: toml_edit::DocumentMut =
            source.parse().map_err(|e| format!("{e}"))?;
        let (last, parents) = path.split_last().ok_or("empty list path")?;
        let mut table = doc.as_table_mut() as &mut dyn toml_edit::TableLike;
        for key in parents {
            if table.get(key).is_none() {
                table.insert(
                    key,
                    toml_edit::Item::Table(toml_edit::Table::new()),
                );
            }
            table = table
                .get_mut(key)
                .and_then(toml_edit::Item::as_table_like_mut)
                .ok_or_else(|| format!("{key} is not a table"))?;
        }

        if lines.is_empty() && matches!(self, Self::AltNicks) {
            table.remove(last);
        } else {
            // Entries that stay in the list keep how they were written
            // (for example a channel that is muted).
            let old: Vec<toml_edit::Value> = table
                .get(last)
                .and_then(toml_edit::Item::as_array)
                .map_or_else(Vec::new, |a| a.iter().cloned().collect());
            let mut array = toml_edit::Array::new();
            for line in lines {
                let kept = old.iter().find(|v| {
                    matches!(self, Self::AutoJoin)
                        && channel_name(v).as_deref() == Some(line)
                });
                match kept {
                    Some(v) => array.push(v.clone()),
                    None => array.push(line),
                }
            }
            table.insert(last, toml_edit::value(array));
        }

        let mut tmp = config.as_os_str().to_owned();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        std::fs::write(&tmp, doc.to_string())
            .and_then(|()| std::fs::rename(&tmp, config))
            .map_err(|e| {
                let _ = std::fs::remove_file(&tmp);
                e.to_string()
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join(format!("woggle-lists-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn toml_list_round_trip_keeps_comments() {
        let dir = temp("toml");
        let config = dir.join("config.toml");
        std::fs::write(
            &config,
            "# mine\n[servers.scoutlink]\nnickname = \"r\"\nchannels = [\"#a\", { name = \"#b\", muted = true }]\n",
        )
        .unwrap();
        let kind = ListKind::AutoJoin;
        assert_eq!(kind.load(&config, "scoutlink").unwrap(), "#a\n#b");
        kind.save(&config, "scoutlink", "#b\n#c\n").unwrap();
        let text = std::fs::read_to_string(&config).unwrap();
        assert!(text.starts_with("# mine"));
        assert!(text.contains("muted = true"));
        assert_eq!(kind.load(&config, "scoutlink").unwrap(), "#b\n#c");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn creates_missing_tables() {
        let dir = temp("new");
        let config = dir.join("config.toml");
        std::fs::write(&config, "").unwrap();
        ListKind::NtfyKeywords
            .save(&config, "scoutlink", "alpha\nbeta")
            .unwrap();
        assert_eq!(
            ListKind::NtfyKeywords.load(&config, "scoutlink").unwrap(),
            "alpha\nbeta"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn word_list_issues() {
        let kind = ListKind::Allow;
        let issues =
            kind.validate("fan of\n# note\nfan of\nre:(\nok # fine !2");
        assert_eq!(issues.entries, 4);
        assert_eq!(issues.duplicates, vec![2]);
        assert_eq!(issues.invalid.len(), 1);
        assert_eq!(issues.invalid[0].0, 3);
    }

    #[test]
    fn plain_list_duplicates_ignore_case() {
        let issues = ListKind::AltNicks.validate("Nora\n\nnora\nbo");
        assert_eq!(issues.entries, 3);
        assert_eq!(issues.duplicates, vec![2]);
    }
}
