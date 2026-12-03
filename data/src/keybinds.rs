//! One registry of every key combination the app reacts to, so the UI can
//! tell the user when a combination is already taken.

use crate::config::keys::Keyboard;
use strum::IntoEnumIterator;

use crate::shortcut::{Command, FocusCommand, KeyBind};

/// Who owns a key combination.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owner {
    /// A built-in action (settings, Taster).
    Builtin(Command),
    /// A message-focus action that has no `Command` of its own.
    Focus(FocusCommand),
    /// A custom text hotkey, identified by its label.
    Hotkey(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub keybind: KeyBind,
    pub owners: Vec<Owner>,
}

/// Every bound key combination of the built-in actions, in action order.
/// Custom hotkeys are added with `with_hotkeys`.
pub fn all_bindings(keyboard: &Keyboard) -> Vec<(KeyBind, Owner)> {
    let mut bindings: Vec<(KeyBind, Owner)> = keyboard
        .bindings()
        .into_iter()
        .map(|(key_bind, command)| (key_bind, Owner::Builtin(command)))
        .collect();

    let extra = [
        (FocusCommand::Activate, &keyboard.focus_activate),
        (FocusCommand::ActivateAlt, &keyboard.focus_activate_alt),
        (FocusCommand::Reply, &keyboard.focus_reply),
        (FocusCommand::React, &keyboard.focus_react),
        (FocusCommand::Redact, &keyboard.focus_redact),
    ];
    for (command, key_binds) in extra {
        bindings.extend(
            key_binds
                .iter()
                .cloned()
                .map(|key_bind| (key_bind, Owner::Focus(command))),
        );
    }

    bindings
}

/// The owner behind a settings action name such as `cycle_next_buffer`.
pub fn owner_for_action(action: &str) -> Option<Owner> {
    if let Some(command) =
        Command::iter().find(|c| action_name(&c.to_string()) == action)
    {
        return Some(Owner::Builtin(command));
    }
    FocusCommand::iter()
        .find(|c| c.to_string() == action)
        .map(Owner::Focus)
}

/// The settings use `toggle_nick_list`, the command is `toggle_nicklist`.
fn action_name(command: &str) -> String {
    if command == "toggle_nicklist" {
        "toggle_nick_list".to_string()
    } else {
        command.to_string()
    }
}

/// The settings action name of a built-in owner.
pub fn action_of(owner: &Owner) -> Option<String> {
    match owner {
        Owner::Builtin(command) => Some(action_name(&command.to_string())),
        Owner::Focus(command) => Some(command.to_string()),
        Owner::Hotkey(_) => None,
    }
}

/// A key combination as config text (`ctrl+shift+up`).
pub fn config_string(key_bind: &KeyBind) -> String {
    // Display uses arrow glyphs, the config parser wants names.
    key_bind
        .as_config_string()
        .replace('\u{2191}', "up")
        .replace('\u{2193}', "down")
        .replace('\u{2190}', "left")
        .replace('\u{2192}', "right")
}

/// Split a comma separated list of combinations. A comma that is itself the
/// key (`,` or `ctrl+,`) stays part of its combination.
pub fn split_list(value: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();

    for c in value.chars() {
        if c == ',' && !current.trim().is_empty() && !current.ends_with('+') {
            parts.push(std::mem::take(&mut current));
        } else {
            current.push(c);
        }
    }
    parts.push(current);

    parts
        .into_iter()
        .map(|part| part.trim().to_string())
        .filter(|part| !part.is_empty())
        .collect()
}

/// The combinations in a comma separated config value. Unbound and
/// unreadable parts are left out.
pub fn parse_list(value: &str) -> Vec<KeyBind> {
    #[derive(serde::Deserialize)]
    struct One {
        k: KeyBind,
    }

    split_list(value)
        .into_iter()
        .filter_map(|part| toml::from_str::<One>(&format!("k = {part:?}")).ok())
        .map(|one| one.k)
        .filter(|key_bind| !matches!(key_bind, KeyBind::Unbind))
        .collect()
}

/// The registry for values being edited: `(action name, comma separated
/// combinations)` per built-in action. Add custom hotkeys with
/// `with_hotkeys`.
pub fn bindings_from_rows<'a>(
    rows: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Vec<(KeyBind, Owner)> {
    rows.into_iter()
        .filter_map(|(action, value)| {
            owner_for_action(action).map(|owner| (owner, value))
        })
        .flat_map(|(owner, value)| {
            parse_list(value)
                .into_iter()
                .map(move |key_bind| (key_bind, owner.clone()))
        })
        .collect()
}

/// A plain character key (or Space), alone or with only Shift. Such a key
/// is also typed into the chat, so the action would fire while writing.
pub fn is_bare_character(key_bind: &KeyBind) -> bool {
    let text = config_string(key_bind);
    let parts: Vec<&str> = text.split('+').collect();
    let Some((key, mods)) = parts.split_last() else {
        return false;
    };
    mods.iter().all(|m| *m == "shift")
        && (key.chars().count() == 1 || *key == "space")
}

/// Add custom hotkeys to a registry.
pub fn with_hotkeys(
    mut bindings: Vec<(KeyBind, Owner)>,
    hotkeys: impl IntoIterator<Item = (KeyBind, String)>,
) -> Vec<(KeyBind, Owner)> {
    bindings.extend(
        hotkeys
            .into_iter()
            .map(|(key_bind, label)| (key_bind, Owner::Hotkey(label))),
    );
    bindings
}

/// Key combinations used by more than one owner. `KeyBind` equality ignores
/// modifier order and letter case, so `ctrl+shift+a` equals `shift+ctrl+a`.
pub fn conflicts(bindings: &[(KeyBind, Owner)]) -> Vec<Conflict> {
    let mut found: Vec<Conflict> = Vec::new();

    for (key_bind, owner) in bindings {
        if matches!(key_bind, KeyBind::Unbind) {
            continue;
        }

        match found.iter_mut().find(|c| c.keybind == *key_bind) {
            Some(conflict) => {
                if !conflict.owners.contains(owner) {
                    conflict.owners.push(owner.clone());
                }
            }
            None => found.push(Conflict {
                keybind: key_bind.clone(),
                owners: vec![owner.clone()],
            }),
        }
    }

    found.retain(|c| c.owners.len() > 1);
    found
}

/// Who already uses `key_bind`, ignoring `except` (the row being edited).
pub fn owner_of(
    bindings: &[(KeyBind, Owner)],
    key_bind: &KeyBind,
    except: Option<&Owner>,
) -> Option<Owner> {
    bindings
        .iter()
        .find(|(bind, owner)| bind == key_bind && Some(owner) != except)
        .map(|(_, owner)| owner.clone())
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    fn bind(s: &str) -> KeyBind {
        #[derive(Deserialize)]
        struct W {
            k: KeyBind,
        }
        toml::from_str::<W>(&format!("k = \"{s}\"")).unwrap().k
    }

    fn keyboard(src: &str) -> Keyboard {
        toml::from_str(src).unwrap()
    }

    #[test]
    fn defaults_have_no_conflicts() {
        let bindings = all_bindings(&Keyboard::default());
        assert!(conflicts(&bindings).is_empty());
    }

    #[test]
    fn modifier_order_and_case_do_not_matter() {
        assert_eq!(bind("ctrl+shift+a"), bind("shift+ctrl+a"));
        assert_eq!(bind("Ctrl+Shift+A"), bind("shift+ctrl+a"));
        assert_eq!(bind("CTRL+TAB"), bind("ctrl+tab"));
    }

    #[test]
    fn duplicate_between_builtins() {
        let kb = keyboard(
            r#"
            toggle_sidebar = "ctrl+shift+a"
            toggle_topic = "Shift+Ctrl+A"
            "#,
        );
        let found = conflicts(&all_bindings(&kb));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].owners.len(), 2);
        assert!(
            found[0]
                .owners
                .contains(&Owner::Builtin(Command::ToggleSidebar))
        );
        assert!(
            found[0]
                .owners
                .contains(&Owner::Builtin(Command::ToggleTopic))
        );
    }

    #[test]
    fn duplicate_between_hotkeys() {
        let all = with_hotkeys(
            all_bindings(&Keyboard::default()),
            [
                (bind("f1"), "Velkommen".to_string()),
                (bind("F1"), "Regler".to_string()),
            ],
        );
        let found = conflicts(&all);
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].owners,
            vec![
                Owner::Hotkey("Velkommen".into()),
                Owner::Hotkey("Regler".into())
            ]
        );
    }

    #[test]
    fn duplicate_across_builtin_and_hotkey() {
        let all = with_hotkeys(
            all_bindings(&Keyboard::default()),
            [(bind("ctrl+k"), "Hei".to_string())],
        );
        let found = conflicts(&all);
        assert_eq!(found.len(), 1);
        assert!(found[0].owners.contains(&Owner::Hotkey("Hei".into())));
        assert!(
            found[0]
                .owners
                .contains(&Owner::Builtin(Command::CommandBar))
        );
        assert_eq!(
            owner_of(&all, &bind("ctrl+k"), Some(&Owner::Hotkey("Hei".into()))),
            Some(Owner::Builtin(Command::CommandBar))
        );
    }

    #[test]
    fn focus_actions_are_part_of_the_registry() {
        let kb = keyboard(
            r#"
            focus_reply = "ctrl+k"
            "#,
        );
        let found = conflicts(&all_bindings(&kb));
        assert_eq!(found.len(), 1);
        assert!(found[0].owners.contains(&Owner::Focus(FocusCommand::Reply)));
    }

    #[test]
    fn rows_become_a_registry() {
        let rows = [
            ("cycle_next_buffer", "ctrl+tab"),
            ("toggle_topic", "shift+ctrl+tab, f2"),
            ("focus_reply", ""),
        ];
        let all = bindings_from_rows(rows);
        assert_eq!(all.len(), 3);
        let found = conflicts(&all);
        assert_eq!(found.len(), 0);

        let rows = [
            ("cycle_next_buffer", "ctrl+tab"),
            ("toggle_topic", "ctrl+tab, f2"),
        ];
        let found = conflicts(&bindings_from_rows(rows));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].keybind, bind("ctrl+tab"));
    }

    #[test]
    fn owner_names_round_trip() {
        for (_, action) in crate::config::scoutlink::KEYBOARD_ACTIONS {
            let owner = owner_for_action(action)
                .unwrap_or_else(|| panic!("no owner for {action}"));
            assert_eq!(action_of(&owner).as_deref(), Some(action));
        }
        assert!(owner_for_action("nope").is_none());
    }

    #[test]
    fn config_text_round_trips() {
        for text in ["shift+ctrl+up", "f11", "alt+left", "ctrl+,", "space"] {
            let parsed = parse_list(text);
            assert_eq!(parsed.len(), 1, "{text}");
            assert_eq!(config_string(&parsed[0]), text);
        }
        assert!(parse_list("none").is_empty());
        assert!(parse_list("nonsense+key").is_empty());
    }

    #[test]
    fn comma_can_be_a_key() {
        assert_eq!(split_list("ctrl+tab, f2"), ["ctrl+tab", "f2"]);
        assert_eq!(split_list("ctrl+,"), ["ctrl+,"]);
        assert_eq!(split_list("ctrl+,, f2"), ["ctrl+,", "f2"]);
        assert_eq!(split_list(","), [","]);
        assert_eq!(parse_list("ctrl+,").len(), 1);
    }

    #[test]
    fn bare_characters_are_found() {
        assert!(is_bare_character(&bind("a")));
        assert!(is_bare_character(&bind("shift+a")));
        assert!(is_bare_character(&bind("space")));
        assert!(!is_bare_character(&bind("ctrl+a")));
        assert!(!is_bare_character(&bind("f1")));
        assert!(!is_bare_character(&bind("pageup")));
        assert!(!is_bare_character(&bind("alt+shift+a")));
    }

    #[test]
    fn unbound_keys_never_conflict() {
        let kb = keyboard(
            r#"
            toggle_sidebar = "none"
            toggle_topic = "none"
            "#,
        );
        assert!(conflicts(&all_bindings(&kb)).is_empty());
    }
}
