# Changelog

## Unreleased (v1.2.0)

- **Own folders:** Woggle keeps its config, data and cache in `woggle` folders (`~/.config/woggle`, `%AppData%\woggle`, `~/Library/Application Support/woggle`) instead of sharing Halloy's. On first start it copies anything missing from the old `halloy` folders once, and leaves them alone after that
- **New app id:** `io.github.WoggleSL.Woggle`. Linux launchers made by hand need `StartupWMClass=io.github.WoggleSL.Woggle` (and `Icon=io.github.WoggleSL.Woggle`) so the taskbar matches the window
- Escape closes the open window or card, including the WHOIS card
- Clicking a channel in the sidebar while an internal pane (Moderation, logs…) is focused replaces it instead of opening a split
- WOGGLE coordination only trusts what the channel itself shows
- Flags: allowed phrases, fewer cross-language false positives, more Danish and Swedish safety phrases
- Logs are named `woggle.<date>.log`, paste files `woggle-paste-…`, and the random default nick is `woggle<digits>`
- The About window links to the issue tracker instead of an e-mail address
- Leftover Halloy artwork removed, Windows resources renamed to `woggle`
- Documentation moved to the [wiki](https://github.com/WoggleSL/woggle/wiki), now in English, Norwegian, Danish and Swedish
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
