# Privacy policy

Woggle has no telemetry and no analytics. It does not send anything to the Woggle author. The only network connections it makes are the ones listed below.

## IRC servers

Woggle connects to the IRC servers you configure. Information needed for IRC (server address, nickname, username, messages, channel joins and related protocol data) is sent to those servers. Woggle does not control what an IRC network does with it.

## CTCP requests to other users

- **VERSION and TIME.** When you open the ScoutLink right-click panel or the WHOIS window for a user, Woggle automatically sends that user a CTCP VERSION and a CTCP TIME request (once per nick every ten minutes, never to services whose nick ends in "serv" or to yourself). The answers (client name and the user's local time) are shown in the panel and kept in memory only. Those requests are visible to the other user's client.
- **WOGGLE.** Woggle clients exchange a custom CTCP message, `WOGGLE`, that carries the Woggle version, the name colour you chose and your interface language. It is sent only on the servers listed in `scoutlink.servers`, only while the "show Woggle" setting is on, and only to users who appear to run Woggle (they answered a VERSION request with "woggle" in it, or sent a WOGGLE message themselves). Woggle also answers WOGGLE requests the same way. Other Woggle users can see this information. Turning the setting off stops Woggle from sending or answering it.

## ntfy notifications

Off by default. Only when you enable ntfy and set a topic does Woggle send HTTP requests to the ntfy server you configure (default `https://ntfy.sh`), using your topic and your optional access token. What is sent:

- for flagged messages and your own watch words: a text with the channel name, the sender's nick, the flag category (or "keyword") and a short excerpt of the message around the matched word;
- for mentions: a text with the sender's nick and the channel name.

Nothing is sent from private messages or from secret/private (+s/+p) channels, and notifications are rate limited. Your chosen ntfy server and anyone with access to the topic can read these notifications.

## Update checks

When you open the update window, Woggle runs the GitHub CLI (`gh release list -R R3disme/woggle`) to read the latest release tag and date from GitHub. It does not check by itself in the background. This needs `gh` to be installed, and the request is made by `gh` with your GitHub login, so GitHub's own privacy policy applies. Installing an update downloads the release through `gh` as well.

## Local data

Settings, chat logs and flag lists stay on your computer, in Halloy's configuration and data directories (`~/.config/halloy` and `~/.local/share/halloy` on Linux, `%APPDATA%\halloy` on Windows).
