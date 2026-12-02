# Privacy policy

Woggle has no telemetry and no analytics. It does not send anything to the Woggle author. The only network connections it makes are the ones listed below.

## IRC servers

Woggle connects to the IRC servers you configure. Information needed for IRC (server address, nickname, username, messages, channel joins and related protocol data) is sent to those servers. Woggle does not control what an IRC network does with it.

## CTCP requests to other users

- **VERSION and TIME.** When you open the ScoutLink right-click panel or the WHOIS window for a user, Woggle automatically sends that user a CTCP VERSION and a CTCP TIME request (once per nick every ten minutes, never to services whose nick ends in "serv" or to yourself). The answers (client name and the user's local time) are shown in the panel and kept in memory only. Those requests are visible to the other user's client.
- **WOGGLE.** Woggle clients exchange a custom CTCP message, `WOGGLE`, that carries only the name colour you chose. It is sent only on the servers listed in `scoutlink.servers`, only while the "show Woggle" setting is on, and only to users who appear to run Woggle (they answered a VERSION request with "woggle" in it, or sent a WOGGLE message themselves). Woggle also answers WOGGLE requests, but only for users who share a channel with you and at most once every 30 seconds per nick. Woggle only stores a colour from a user it has sent a request to. Other Woggle users can see this information. Turning the setting off stops Woggle from sending or answering it.
- **Moderator coordination.** With the same setting on, Woggle sends coordination messages over `WOGGLE` to the other Woggle users who are op or halfop in the channel concerned (at most 12 per message):
  - `CLAIM`/`RELEASE` with the channel and the nick you are handling, so others see "Kari is handling Ola";
  - `BAN`/`UNBAN`/`TAKEOVER` with a ban id, the channel, the ban mask (for example `*!ident@host`), the expiry time and the nick of the op who set it, so a timed ban can be lifted by another op if yours is not;
  - `STATS` with your counts of warnings, kicks, bans and flags and the date counting started, only when another Woggle op asks. No message text or nicks are included in stats.

  Woggle only acts on these messages from users who are op or halfop in that channel, and only answers a stats request from a user who is op or halfop in a channel you share. Another op's timed ban is only lifted by your client if your client saw that ban being set in the channel by that op (or by ChanServ), and a ban only counts as lifted once the unban is seen in the channel, so nobody can make Woggle lift or forget bans by sending messages. Your own timed bans and counts are stored locally in `woggle_bans.json` and `woggle_stats.json` in the data directory.

## ntfy notifications

Off by default. Only when you enable ntfy and set a topic does Woggle send HTTP requests to the ntfy server you configure (default `https://ntfy.sh`), using your topic and your optional access token. What is sent:

- for flagged messages and your own watch words: a text with the channel name, the sender's nick, the flag category (or "keyword") and a short excerpt of the message around the matched word;
- for mentions: a text with the sender's nick and the channel name.

Nothing is sent from private messages or from secret/private (+s/+p) channels, and notifications are rate limited. Your chosen ntfy server and anyone with access to the topic can read these notifications.

## Update checks

When you open the update window, Woggle runs the GitHub CLI (`gh release list -R WoggleSL/woggle`) to read the latest release tag and date from GitHub. It does not check by itself in the background. This needs `gh` to be installed, and the request is made by `gh` with your GitHub login, so GitHub's own privacy policy applies. Installing an update downloads the release through `gh` as well.

## Local data

Settings, chat logs and flag lists stay on your computer, in Woggle's configuration and data folders (`~/.config/woggle` and `~/.local/share/woggle` on Linux, `%APPDATA%\woggle` on Windows). On the first start after updating, Woggle copies what it finds in the old `halloy` folders into these; the old folders are not changed or deleted.
