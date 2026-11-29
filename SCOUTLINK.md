# halloy-scoutlink

A private test version of [Halloy](https://github.com/squidowl/halloy) (GPL-3.0) with ScoutLink built in, made by R3d for the ScoutLink Scandinavia chanops.

> This is a private test version of Halloy. If you want access to try it, send R3d a message on either IRC (ScoutLink, nick `R3d`) or Discord (`akai_shi.`).

## What's added

- ScoutLink panel when you right-click a nick: warn, kick, ban for 10 minutes (ban before kick, removed automatically), and send people to the right channel.
- ⚡ button next to the message box with conversation starters.
- ScoutLink settings behind the cog next to the sidebar menu: language (no/da/sv/en), auto reply, and keyboard shortcuts.
- Auto reply to private messages, never to ops, IRCops or services (configurable).
- Nick list split into IRCop, ops, voice and users.
- Sidebar split into channels and users, with collapsible sections, and mention counts (2★) per buffer and per section.
- WHOIS shown in a small window.
- CTCP VERSION/TIME answers show up in the channel you asked from.
- Falls back to IPv4 when IPv6 doesn't work.

The panels and starters in `scoutlink/` are generated from the [Red Scripts](https://github.com/R3disme/Red-Scripts---Scoutlink) `scripts.yaml`.

## Build

```sh
cargo build --release
```

Linux needs the packages in `.github/linux-deps.txt`. Every push to `main` builds Linux and Windows in GitHub Actions; a `v*` tag publishes a release with `halloy-scoutlink-linux-x86_64.tar.gz` and `halloy-scoutlink-windows-x86_64.zip`.

Local helpers: `python3 tools/build.py` (capped release build with status) and `python3 tools/status_server.py` (build status page on port 6767).
