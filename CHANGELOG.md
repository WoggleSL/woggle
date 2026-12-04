# Changelog

## Unreleased (v2.0.0)

Major version because the folders, the app id and the binary name change. Read **Moving from v1** first.

### Moving from v1

- **Own folders:** Woggle keeps its config, data and cache in `woggle` folders (`~/.config/woggle`, `%AppData%\woggle`, `~/Library/Application Support/woggle`) instead of sharing Halloy's. On first start it copies anything missing from the old `halloy` folders once (one marker per old folder), and leaves them alone after that
- **New app id:** `io.github.WoggleSL.Woggle`. Linux launchers made by hand need `StartupWMClass=io.github.WoggleSL.Woggle` (and `Icon=io.github.WoggleSL.Woggle`) so the taskbar matches the window
- **Binary name:** the program is `woggle` / `woggle.exe` everywhere (builds, Flatpak, `.desktop` `Exec=`)
- **Tor removed:** the unused Tor proxy is gone. `proxy = "tor"` or `[proxy.tor]` in an old config logs a warning and connects without a proxy
- New installs start with the `woggle-night` theme; existing themes are kept

### New interface

- **Settings window** regrouped by task into seven tabs (Utseende, Moderasjon, Flagging, Varsler, Autosvar, Tilkobling, Taster) with a search box. Switches with a one-line hint and the default value replace the checkboxes, badges mark settings that affect every ban or need a reconnect, and unsaved changes are counted and asked about before closing
- **Theme picker** with live preview: `woggle-night`, `scoutlink-dark`, `scoutlink-light`, ferra and your own themes, separately for dark and light mode
- **Keyboard (Taster):** click a key and press the combination instead of typing key names. One key, one action: a key that is already taken shows which action uses it and offers to move it
- **Lists are edited as text** in the same pane as the config editor (flag words, local allow list, autoreply exempt nicks and lines, ntfy keywords, alternative nicks, auto-join channels), with highlighting, duplicate and bad-regex warnings, find and reset to default
- **Word lists window:** browse every flag list by category and language, search, filter by severity and test a message against the lists
- **ntfy setup** as a four-step checklist with a random secret channel name and a test button
- Icon buttons have tooltips with their keyboard shortcut, icons follow the theme, and the Woggle and ScoutLink logos are sharp at any scale
- Escape closes the open window or card, including the WHOIS card, and a WHOIS card no longer replaces a window that is already open
- Clicking a channel in the sidebar while an internal pane (Moderation, logs…) is focused replaces it instead of opening a split
- Channel modes window waits for the modes before showing switches and follows mode changes while open
- Duplicate key bindings in a hand-edited config no longer stop it loading: a warning is logged and the first binding wins

### Moderation and flags

- Flagging, behaviour tracking and ntfy pushes only run on ScoutLink servers
- Only the real service nicks (ChanServ, NickServ, OperServ, MemoServ, HostServ, BotServ, Global) are exempt from flags, not every nick ending in "serv"
- Flag meanings are shown in your interface language, and the hour abbreviation follows it too
- Flags: allowed phrases, fewer false positives (dating words, "fan", phone-like numbers, cross-language words), more Danish and Swedish safety phrases, duplicate entries removed
- A local `flags/allow.txt` adds to the built-in allow list instead of replacing it
- Shared bans: WOGGLE coordination only trusts what the channel itself shows, a ban is verified by its setter, and timed unbans are kept until the unban is seen
- Panel bans are recorded only after they were sent; `/slban` caps the time at one year and warns when only a nick mask is available
- CTCP WOGGLE shares only the name colour, answers only nicks in a shared channel at most every 30 seconds, and colours are looked up per server
- ntfy: whitelist mode also requires known channel modes, each kind of push has its own rate limit, and an access token is never sent over plain http

### Updates and builds

- **macOS (experimental)** universal `Woggle.app` in a `.dmg`, not signed: the first start needs right-click → Open. Not tested by the maintainers yet
- **Flatpak** bundle `woggle-linux-x86_64.flatpak`
- Releases include `SHA256SUMS`. The updater downloads over HTTPS without `gh`, into a private temporary folder, and refuses a file whose checksum does not match
- The updater picks the file for your OS (macOS only links to the release page), runs one install at a time, cleans up after a failed install and waits for the old copy to exit before restarting

### Fixes

- Saving the settings window keeps a custom `[context_menu.panel]`, comments and unknown keys, writes safely and refuses values config.toml would not load
- The Chat logs window no longer freezes during big exports or deletes, never overwrites an export and reports rows it could not read
- The list editor highlights duplicates and invalid lines on the right lines after an edit
- Logs are named `woggle.<date>.log`, paste files `woggle-paste-…`, and the random default nick is `woggle<digits>`
- The About window links to the issue tracker instead of an e-mail address
- Leftover Halloy artwork removed, Windows resources renamed to `woggle`
- Dependencies updated for security advisories

### Project

- Documentation moved to the [wiki](https://github.com/WoggleSL/woggle/wiki), in English, Norwegian, Danish and Swedish, with screenshots taken from the app itself and a [Stats](https://github.com/WoggleSL/woggle/wiki/Stats) page
- The project lives at [WoggleSL/woggle](https://github.com/WoggleSL/woggle); see [wogglesl.github.io](https://wogglesl.github.io)

## v1.1.0

- Flags see through tricks: stretched letters (`faaaen`), letters split by dots or spaces (`f.a.e.n`), leetspeak (`f4en`), lookalike letters from other alphabets and invisible characters; highlights still mark the original text
- Flag lists support `word*` (starts with), `*word` (ends with) and `re:` regular expressions; phone numbers are flagged as personal info, and more ways of asking someone's age count toward the grooming pattern
- Wrong-language detection uses letter patterns instead of word counts, so Norwegian, Danish and Swedish are told apart better and shorter lines are checked
- Flag results are cached, so busy channels scroll smoothly
- "ass" is no longer flagged (it means "altså" in Scandinavian chat); "asshole" and the like still are
- The menu opens Woggle's documentation, release links point to Woggle, and the CTCP SOURCE reply names Woggle
- Halloy's own update check on launch is off; Woggle checks for its releases from the update window
- Contributing guide: rules for AI tools and human review

## v1.0.0

- Moderator coordination between Woggle users: "Kari is handling Ola", a shared list of timed bans, automatic takeover of overdue unbans, and moderation stats (Moderation window)
- Timed unbans are saved and survive a restart
- Behaviour flags: flood, CAPS bursts, nick-change spam, join/part loops, ban evasion and a grooming pattern across messages
- Old flagged history loads again, and quitting never hangs for more than 5 seconds
- Documentation, privacy policy and contributing guide written for Woggle
- First normal (non-test) release

- ntfy notifications, set up in a new settings tab
- `/slban` uses the same ban mask as the ScoutLink scripts, and an option to use ChanServ for everything
- Flag badges wrap onto the next line
- Several flags per message, with severity colours and a wrong-language flag
- Panel from a flag and for users who have left
- Channel mode window
- Automatic client and time lookup (CTCP VERSION and TIME) in the panel and WHOIS
- WOGGLE CTCP between Woggle users, with name colours, and the Woglog
- Flag list editing in settings
- Update window
- Woggle shown on the command line
- Keybinding search
- New screenshots: quick chat, channel modes, connection, ntfy and general settings
- Dependency updates

## v0.2.0

- Version text shows Woggle
- New Woggle logo
- Chat logs, Woggle icons and logo, keyboard and connection settings, ghost completion
- Flag word lists and documentation

## v0.1.0

- First Woggle release, based on Halloy 2026.10 with the ScoutLink panel, settings, starters, WHOIS window and Linux/Windows builds
- Own name and logo, new menu, client info and Woggle badge in the nick list, copy in WHOIS
- Quick chat with categories, optional ban time, new panel and WHOIS design, ScoutLink icons and app icon
- Quick chat in Halloy style and a temporary language choice in the ScoutLink panel

## Halloy

Woggle is based on Halloy 2026.10. See [Halloy's changelog](https://github.com/squidowl/halloy/blob/main/CHANGELOG.md) for everything in the base.
