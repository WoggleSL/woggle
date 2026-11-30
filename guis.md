# Windows and menus

## ScoutLink panel

Moderation panel for chanops. Right-click a user to warn, kick or ban them, pick a time for the ban, or use a wrong-channel chip. It also has a temporary language switch.

Open it by right-clicking a nick in the nick list or in a message.

![ScoutLink panel](docs/images/panel.png)

*ScoutLink right-click panel.*

## Quick chat <img src="assets/scoutlink-bolt.svg" width="16" alt="quick chat">

Ready-made messages sorted into categories. Click one to send it into the current buffer.

Open it with the <img src="assets/scoutlink-bolt.svg" width="16" alt="quick chat"> button in the input bar.

![Quick chat](docs/images/quick-chat.png)

*Quick chat menu with categories.*

## Settings <img src="assets/scoutlink-cog.svg" width="16" alt="settings">

Language (no, da, sv, en), PM autoreply, the <img src="assets/woggle-badge.svg" width="16" alt="Woggle user"> marker setting, and keyboard shortcuts under Tastatur.

Open it with the <img src="assets/scoutlink-cog.svg" width="16" alt="settings"> cog icon.

![Settings](docs/images/settings.png)

*Settings window.*

![Flags settings](docs/images/settings-flags.png)

*Flagg tab: word lists per category and language, with an English meaning per entry.*

![Connection settings](docs/images/settings-connection.png)

*Forbindelse tab: nick, alternative nicks and the channels to join.*

![ntfy settings](docs/images/settings-ntfy.png)

*ntfy tab: push notifications for flags and mentions to your own ntfy topic. Only a short excerpt around the flagged word is ever sent.*

## Flagged messages

Messages that match a flag list get a magenta tint, the matched words are marked, and a small ⚑ tag shows the category (hover for the word and its meaning). The sidebar shows ⚑ and a count for unread flagged messages. It is only a hint for chanops.

![Flagged messages](docs/images/flags.png)

*Flagged lines in chat and the ⚑ count in the sidebar.*

## WHOIS card

Shows what the server knows about a user. Each field has a copy button.

Open it by right-clicking a user and choosing WHOIS, or with `/whois <nick>`.

![WHOIS card](docs/images/whois.png)

*WHOIS card for a user.*

## Chat logs <img src="assets/woggle-logs.svg" width="16" alt="logs">

Lists saved chat sessions. Warns when the log folder gets large, lets you delete old logs, and exports a session to .txt.

Open it with Ctrl+L.

![Chat logs](docs/images/chat-logs.png)

*Chat logs window.*

## Burger menu <img src="assets/woggle-menu.svg" width="16" alt="menu">

Main menu, grouped and translated. Holds the app-level actions.

Open it from the <img src="assets/woggle-menu.svg" width="16" alt="menu"> icon.

![Burger menu](docs/images/menu.png)

*Burger menu.*

## Channel modes <img src="assets/woggle-shield.svg" width="16" alt="channel modes">

Switch channel modes on and off. Apply sends only the changes.

Open it with the <img src="assets/woggle-shield.svg" width="16" alt="channel modes"> shield in the channel title bar (needs +o or +h), or Ctrl+K → Kanalmodus.

![Channel modes](docs/images/channel-modes.png)

*Channel modes window.*

## Woglog

Everything Woggle did this session: automatic CTCP requests, flags, Woggle users found, ntfy sends, bans.

Open it from the <img src="assets/woggle-menu.svg" width="16" alt="menu"> menu or Ctrl+K → Woglog.

![Woglog](docs/images/woglog.png)

*Woglog.*
