//! One registry of every key combination the app reacts to, so the UI can
//! tell the user when a combination is already taken.

use crate::config::keys::Keyboard;
use crate::shortcut::{Command, KeyBind};

/// Who owns a key combination.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owner {
    /// A built-in action (settings, Taster).
    Builtin(Command),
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
    keyboard
        .bindings()
        .into_iter()
        .map(|(key_bind, command)| (key_bind, Owner::Builtin(command)))
        .collect()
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
