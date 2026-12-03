"""Liten IRC-server for å teste scriptene lokalt / Tiny IRC server for testing the scripts locally.

NO: Starter en server på 127.0.0.1:6667 med kanalene #scandinavia, #norge, #english osv., noen
    "brukere" (Kari, Per, Ola, Nora, Sven) og en enkel ChanServ/NickServ som forstår det scriptene
    sender (KICK, OP, DEOP, VOICE, DEVOICE, INFO, TOPIC, SET). Du får op av ChanServ når du joiner.
    Alt klientene sender, logges til terminalen og til --log.
EN: Starts a server on 127.0.0.1:6667 with #scandinavia, #norge, #english etc., a few fake users
    and a small ChanServ/NickServ that understands what the scripts send. You get op on join.
    Everything clients send is logged to the terminal and to --log.

Styr brukerne / control the fake users (nc 127.0.0.1 6668):
    say Ola #scandinavia HEI ALLE SAMMEN!!!
    notice Kari Mats hei
    join Ola #norge      part Ola #norge      nick Ola Ola_      quit Ola
    rejoin               (alle brukerne tilbake / everyone back where they started)

    python tools/testircd.py [--port 6667] [--control 6668] [--log testircd.log] [--seed]

--seed: when the first real client joins #scandinavia, the bots say a fixed set of lines
    (used by `woggle --screenshot`, see tools/wiki-scenes.toml).

TLS (HexChat/ZoiteChat): lag et selvsignert sertifikat / make a self-signed certificate:
    openssl req -x509 -newkey rsa:2048 -nodes -days 30 -subj /CN=localhost -keyout key.pem -out cert.pem
    cat key.pem cert.pem > test.pem
    python tools/testircd.py --tls-port 6697 --tls-cert test.pem
    then in HexChat: /server -insecure 127.0.0.1 6697
"""

import argparse
import asyncio
import time

SERVER = "test.scoutlink.local"
NETWORK = "ScoutLink-Test"
CHANNELS = {
    "#scandinavia": "Velkommen til #scandinavia! Regler: https://www.scoutlink.net/rules",
    "#norge": "Norsk kanal",
    "#danmark": "Dansk kanal",
    "#sverige": "Svensk kanal",
    "#english": "English channel",
    "#help": "Help channel",
}
BOTS = {
    "Kari": ("kari", "speidar.no", ["#scandinavia", "#norge"], "o"),
    "Per": ("per", "scout.se", ["#scandinavia", "#sverige"], "v"),
    "Ola": ("ola", "ti-0-12-34.bb.example.net", ["#scandinavia"], ""),
    "Nora": ("nora", "user-77.example.dk", ["#scandinavia", "#danmark"], ""),
    "Sven": ("sven", "c-88.example.se", ["#scandinavia"], ""),
}
SEED = [
    ("Kari", "Velkommen alle sammen, hyggelig \u00e5 se s\u00e5 mange her!"),
    ("Per", "Hei Kari! Noen som vil ha hjelp med leiren?"),
    ("Nora", "vil du bli kj\u00e6reste med meg?"),
    ("Sven", "Husk reglene p\u00e5 scoutlink.net/rules"),
    ("Kari", "Klart det, Ola. Hva lurer du p\u00e5?"),
    ("Nora", "dritt, vil du bli kj\u00e6reste med meg?"),
    ("Nora", "hello everyone how are you doing today my friend and the others"),
]
SERVICES = {"ChanServ": "services", "NickServ": "services", "OperServ": "services"}


class User:
    def __init__(self, nick, ident, host, writer=None):
        self.nick, self.ident, self.host, self.writer = nick, ident, host, writer
        self.real = writer is not None
        self.registered = not self.real
        self.oper = False

    @property
    def mask(self):
        return "{}!{}@{}".format(self.nick, self.ident, self.host)

    def send(self, line):
        if self.writer and not self.writer.is_closing():
            self.writer.write((line + "\r\n").encode("utf-8", "replace"))


class Channel:
    def __init__(self, name, topic=""):
        self.name, self.topic = name, topic
        self.members = {}  # nick.lower() -> (User, prefix)
        self.bans = []
        self.modes = "nt"

    def prefix(self, user):
        return self.members.get(user.nick.lower(), (None, ""))[1]

    def names(self):
        sym = {"o": "@", "v": "+", "": ""}
        return " ".join(sym[p] + u.nick for u, p in self.members.values())


class Server:
    def __init__(self, log_path):
        self.users = {}
        self.channels = {n: Channel(n, t) for n, t in CHANNELS.items()}
        self.log_file = open(log_path, "a", encoding="utf-8") if log_path else None
        self.seed = False
        self.seeded = False
        self.reset_bots()

    def run_seed(self):
        for nick, line in SEED:
            self.message(self.users[nick.lower()], "PRIVMSG", "#scandinavia", line)

    def log(self, who, text):
        line = "{} {:<10} {}".format(time.strftime("%H:%M:%S"), who, text)
        print(line, flush=True)
        if self.log_file:
            self.log_file.write(line + "\n")
            self.log_file.flush()

    def reset_bots(self):
        for nick, (ident, host, chans, mode) in BOTS.items():
            old = self.users.get(nick.lower())
            if old and old.real:
                continue
            if old:
                self.quit(old, "Reset")
            u = User(nick, ident, host)
            self.users[nick.lower()] = u
            for c in chans:
                self.join(u, c, mode)
        for nick, host in SERVICES.items():
            self.users.setdefault(nick.lower(), User(nick, nick.lower(), host))

    def numeric(self, user, num, text):
        user.send(":{} {} {} {}".format(SERVER, num, user.nick, text))

    def to_channel(self, chan, line, skip=None):
        for u, _ in chan.members.values():
            if u is not skip:
                u.send(line)

    def common(self, user):
        seen = {user}
        for chan in self.channels.values():
            if user.nick.lower() in chan.members:
                seen.update(u for u, _ in chan.members.values())
        return seen

    def join(self, user, name, mode=""):
        chan = self.channels.setdefault(name.lower(), Channel(name.lower()))
        if user.nick.lower() in chan.members:
            return
        chan.members[user.nick.lower()] = (user, "")
        self.to_channel(chan, ":{} JOIN {}".format(user.mask, chan.name))
        if mode:
            self.set_mode(chan, mode, user.nick, "ChanServ!services@services")
        if user.real:
            if chan.topic:
                self.numeric(user, "332", "{} :{}".format(chan.name, chan.topic))
            self.numeric(user, "353", "= {} :{}".format(chan.name, chan.names()))
            self.numeric(user, "366", "{} :End of /NAMES list.".format(chan.name))
            self.set_mode(chan, "o", user.nick, "ChanServ!services@services")
            if self.seed and not self.seeded and chan.name == "#scandinavia":
                self.seeded = True
                asyncio.get_running_loop().call_later(1.5, self.run_seed)

    def set_mode(self, chan, mode, nick, by, on=True):
        entry = chan.members.get(nick.lower())
        if not entry:
            return
        chan.members[nick.lower()] = (entry[0], mode if on else "")
        self.to_channel(chan, ":{} MODE {} {}{} {}".format(by, chan.name, "+" if on else "-", mode, entry[0].nick))

    def part(self, user, name, msg="", kicked_by=None):
        chan = self.channels.get(name.lower())
        if not chan or user.nick.lower() not in chan.members:
            return
        if kicked_by:
            self.to_channel(chan, ":{} KICK {} {} :{}".format(kicked_by, chan.name, user.nick, msg))
        else:
            self.to_channel(chan, ":{} PART {} :{}".format(user.mask, chan.name, msg))
        del chan.members[user.nick.lower()]

    def quit(self, user, msg):
        for u in self.common(user) - {user}:
            u.send(":{} QUIT :{}".format(user.mask, msg))
        for chan in self.channels.values():
            chan.members.pop(user.nick.lower(), None)
        self.users.pop(user.nick.lower(), None)

    def rename(self, user, new):
        for u in self.common(user):
            u.send(":{} NICK :{}".format(user.mask, new))
        old = user.nick.lower()
        for chan in self.channels.values():
            if old in chan.members:
                chan.members[new.lower()] = chan.members.pop(old)
        self.users.pop(old, None)
        user.nick = new
        self.users[new.lower()] = user

    def message(self, user, cmd, target, text):
        if target.startswith("#"):
            chan = self.channels.get(target.lower())
            if chan:
                self.to_channel(chan, ":{} {} {} :{}".format(user.mask, cmd, chan.name, text), skip=user)
            return
        dest = self.users.get(target.lower())
        if dest is None:
            self.numeric(user, "401", "{} :No such nick/channel".format(target))
            return
        if dest.nick == "ChanServ" and user.real:
            self.chanserv(user, text)
        elif dest.nick in SERVICES and user.real:
            self.notice_from(dest, user, "{} received: {}".format(dest.nick, text))
        elif dest.real:
            dest.send(":{} {} {} :{}".format(user.mask, cmd, dest.nick, text))
        elif text.startswith("\x01VERSION") and cmd == "PRIVMSG":
            ver = "Woggle (based on Halloy 2026.10)" if dest.nick == "Ola" else "testircd bot"
            user.send(":{} NOTICE {} :\x01VERSION {}\x01".format(dest.mask, user.nick, ver))
        elif text.startswith("\x01TIME") and cmd == "PRIVMSG":
            user.send(":{} NOTICE {} :\x01TIME Mon Nov 30 12:00:00 2026\x01".format(dest.mask, user.nick))

    def notice_from(self, svc, user, text):
        user.send(":{} NOTICE {} :{}".format(svc.mask, user.nick, text))

    def chanserv(self, user, text):
        cs = self.users["chanserv"]
        parts = text.split(" ", 3)
        cmd = parts[0].upper()
        chan = self.channels.get(parts[1].lower()) if len(parts) > 1 else None
        if cmd in ("KICK", "OP", "DEOP", "VOICE", "DEVOICE") and chan and len(parts) > 2:
            if chan.prefix(user) != "o":
                return self.notice_from(cs, user, "Access denied.")
            if parts[2].lower() not in chan.members:
                return self.notice_from(cs, user, "{} is not on {}.".format(parts[2], chan.name))
            target = chan.members[parts[2].lower()][0]
            if cmd == "KICK":
                reason = parts[3] if len(parts) > 3 else "Requested"
                self.part(target, chan.name, "{} ({})".format(reason, user.nick), kicked_by=cs.mask)
            else:
                self.set_mode(chan, "o" if "OP" in cmd else "v", target.nick, cs.mask, not cmd.startswith("DE"))
            return
        self.notice_from(cs, user, "ChanServ: {} OK".format(" ".join(parts[:2])))

    def mode(self, user, args):
        target = args[0] if args else ""
        chan = self.channels.get(target.lower())
        if not chan:
            if target.lower() == user.nick.lower():
                self.numeric(user, "221", "+i")
            return
        if len(args) == 1:
            return self.numeric(user, "324", "{} +{}".format(chan.name, chan.modes))
        if args[1] in ("b", "+b") and len(args) == 2:
            for b in chan.bans:
                self.numeric(user, "367", "{} {}".format(chan.name, b))
            return self.numeric(user, "368", "{} :End of Channel Ban List".format(chan.name))
        if chan.prefix(user) != "o":
            return self.numeric(user, "482", "{} :You're not channel operator".format(chan.name))
        modes, params, sign = args[1], list(args[2:]), "+"
        for m in modes:
            if m in "+-":
                sign = m
            elif m == "b" and params:
                mask = params.pop(0)
                if sign == "+" and mask not in chan.bans:
                    chan.bans.append(mask)
                elif sign == "-" and mask in chan.bans:
                    chan.bans.remove(mask)
            elif m in "ov" and params:
                nick = params.pop(0)
                if nick.lower() in chan.members:
                    chan.members[nick.lower()] = (chan.members[nick.lower()][0], m if sign == "+" else "")
            elif m in "fkl" and sign == "+" and params:
                params.pop(0)
        self.to_channel(chan, ":{} MODE {} {}".format(user.mask, chan.name, " ".join(args[1:])))

    def handle(self, user, line):
        if not line.strip():
            return
        prefix_free = line[1:].split(" ", 1)[1] if line.startswith(":") else line
        head, sep, trailing = prefix_free.partition(" :")
        args = head.split()
        if not args:
            return
        if sep:
            args.append(trailing)
        cmd = args.pop(0).upper()
        if cmd not in ("PING", "PONG"):
            self.log(user.nick or "?", line)
        if cmd == "CAP":
            if args and args[0].upper() == "LS":
                user.send(":{} CAP * LS :".format(SERVER))
            return
        if cmd == "NICK" and args:
            new = args[0]
            if new.lower() in self.users and self.users[new.lower()] is not user:
                return user.send(":{} 433 {} {} :Nickname is already in use".format(SERVER, user.nick or "*", new))
            if user.registered:
                return self.rename(user, new)
            user.nick = new
        elif cmd == "USER" and args:
            user.ident = args[0][:10]
        elif cmd == "PING":
            return user.send(":{} PONG {} :{}".format(SERVER, SERVER, args[-1] if args else ""))
        elif cmd == "QUIT":
            raise ConnectionResetError
        if not user.registered:
            if user.nick and user.ident:
                self.welcome(user)
            return
        if cmd == "JOIN" and args:
            for c in args[0].split(","):
                if c.startswith("#"):
                    self.join(user, c)
        elif cmd == "PART" and args:
            for c in args[0].split(","):
                self.part(user, c, args[1] if len(args) > 1 else "")
        elif cmd in ("PRIVMSG", "NOTICE") and len(args) > 1:
            self.message(user, cmd, args[0], args[1])
        elif cmd == "MODE":
            self.mode(user, args)
        elif cmd == "KICK" and len(args) > 1:
            chan = self.channels.get(args[0].lower())
            target = chan and chan.members.get(args[1].lower())
            if chan and target and chan.prefix(user) == "o":
                self.part(target[0], chan.name, args[2] if len(args) > 2 else user.nick, kicked_by=user.mask)
        elif cmd == "TOPIC" and args:
            chan = self.channels.get(args[0].lower())
            if chan and len(args) > 1:
                chan.topic = args[1]
                self.to_channel(chan, ":{} TOPIC {} :{}".format(user.mask, chan.name, args[1]))
            elif chan:
                self.numeric(user, "332", "{} :{}".format(chan.name, chan.topic))
        elif cmd == "NAMES" and args:
            chan = self.channels.get(args[0].lower())
            if chan:
                self.numeric(user, "353", "= {} :{}".format(chan.name, chan.names()))
            self.numeric(user, "366", "{} :End of /NAMES list.".format(args[0]))
        elif cmd == "WHO" and args:
            chan = self.channels.get(args[0].lower())
            members = [u for u, _ in chan.members.values()] if chan else [self.users.get(args[0].lower())]
            for u in filter(None, members):
                pfx = {"o": "@", "v": "+"}.get(chan.prefix(u) if chan else "", "")
                self.numeric(user, "352", "{} {} {} {} {} H{}{} :0 {}".format(
                    args[0], u.ident, u.host, SERVER, u.nick, "*" if u.nick == "Sven" else "", pfx, u.nick + (" \u00b7woggle" if u.nick in ("Kari", "Per") else "")))
            self.numeric(user, "315", "{} :End of /WHO list.".format(args[0]))
        elif cmd == "USERHOST":
            found = [self.users.get(n.lower()) for n in args[:5]]
            reply = " ".join("{}=+{}@{}".format(u.nick, u.ident, u.host) for u in found if u)
            self.numeric(user, "302", ":" + reply)
        elif cmd == "WHOIS" and args:
            u = self.users.get(args[-1].lower())
            if u:
                self.numeric(user, "311", "{} {} {} * :{}".format(u.nick, u.ident, u.host, u.nick))
                self.numeric(user, "312", "{} {} :{}".format(u.nick, SERVER, NETWORK))
            self.numeric(user, "318", "{} :End of /WHOIS list.".format(args[-1]))
        elif cmd == "ISON":
            on = [self.users[n.lower()].nick for n in " ".join(args).split() if n.lower() in self.users]
            self.numeric(user, "303", ":" + " ".join(on))
        elif cmd == "OPER":
            user.oper = True
            self.numeric(user, "381", ":You are now an IRC operator")
        elif cmd in ("SAPART", "KILL") and args:
            target = self.users.get(args[0].lower())
            if target and cmd == "SAPART" and len(args) > 1:
                self.part(target, args[1], args[2] if len(args) > 2 else "")
            elif target and not target.real:
                self.quit(target, "Killed ({} ({}))".format(user.nick, args[-1]))
        elif cmd in ("AWAY", "PONG", "USER", "NICK", "PROTOCTL", "LUSERS", "MOTD", "LIST"):
            pass
        else:
            self.log("server", "ignored " + cmd)

    def welcome(self, user):
        if user.nick.lower() in self.users:
            user.send(":{} 433 * {} :Nickname is already in use".format(SERVER, user.nick))
            user.nick = None
            return
        user.registered = True
        self.users[user.nick.lower()] = user
        self.numeric(user, "001", ":Welcome to the {} IRC Network {}".format(NETWORK, user.mask))
        self.numeric(user, "002", ":Your host is {}, running testircd".format(SERVER))
        self.numeric(user, "003", ":This server was created today")
        self.numeric(user, "004", "{} testircd iow bklmnopstvf".format(SERVER))
        self.numeric(user, "005", "NETWORK={} PREFIX=(ov)@+ CHANTYPES=# CHANMODES=b,k,fl,imnpst NICKLEN=30 "
                     ":are supported by this server".format(NETWORK))
        self.numeric(user, "375", ":- {} Message of the Day -".format(SERVER))
        self.numeric(user, "372", ":- Testserver for Red scripts - ScoutLink. Ingenting her er ekte.")
        self.numeric(user, "376", ":End of /MOTD command.")
        self.log("server", "{} connected".format(user.mask))

    async def client(self, reader, writer):
        user = User(None, None, "127.0.0.1", writer)
        try:
            while True:
                data = await reader.readline()
                if not data:
                    break
                self.handle(user, data.decode("utf-8", "replace").rstrip("\r\n"))
                await writer.drain()
        except (ConnectionResetError, BrokenPipeError):
            pass
        finally:
            if user.registered:
                self.log("server", "{} disconnected".format(user.nick))
                self.quit(user, "Client quit")
            writer.close()

    async def control(self, reader, writer):
        while True:
            data = await reader.readline()
            if not data:
                break
            parts = data.decode("utf-8", "replace").strip().split(" ", 3)
            out = self.run_control(parts)
            writer.write((out + "\n").encode())
            await writer.drain()
        writer.close()

    def run_control(self, p):
        cmd = p[0].lower() if p and p[0] else ""
        if cmd == "rejoin":
            self.reset_bots()
            return "ok"
        bot = self.users.get(p[1].lower()) if len(p) > 1 else None
        if bot is None or bot.real:
            return "error: unknown bot"
        if cmd in ("say", "notice") and len(p) > 3:
            self.message(bot, "PRIVMSG" if cmd == "say" else "NOTICE", p[2], p[3])
        elif cmd == "join" and len(p) > 2:
            self.join(bot, p[2])
        elif cmd == "part" and len(p) > 2:
            self.part(bot, p[2])
        elif cmd == "nick" and len(p) > 2:
            self.rename(bot, p[2])
        elif cmd == "quit":
            self.quit(bot, " ".join(p[2:]) or "Bye")
        else:
            return "error: say|notice|join|part|nick|quit|rejoin"
        self.log("control", " ".join(p))
        return "ok"


async def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--host", default="127.0.0.1")
    ap.add_argument("--port", type=int, default=6667)
    ap.add_argument("--control", type=int, default=6668)
    ap.add_argument("--log", default=None)
    ap.add_argument("--seed", action="store_true")
    ap.add_argument("--tls-port", type=int, default=None,
                    help="also listen with TLS (HexChat/ZoiteChat use TLS by default), e.g. 6697")
    ap.add_argument("--tls-cert", default=None, help="certificate + key in one PEM file (self-signed is fine)")
    a = ap.parse_args()
    srv = Server(a.log)
    srv.seed = a.seed
    servers = [await asyncio.start_server(srv.client, a.host, a.port),
               await asyncio.start_server(srv.control, a.host, a.control)]
    if a.tls_port:
        import ssl
        ctx = ssl.create_default_context(ssl.Purpose.CLIENT_AUTH)
        ctx.load_cert_chain(a.tls_cert)
        servers.append(await asyncio.start_server(srv.client, a.host, a.tls_port, ssl=ctx))
    srv.log("server", "listening on {}:{} (control {}{})".format(
        a.host, a.port, a.control, ", tls {}".format(a.tls_port) if a.tls_port else ""))
    await asyncio.gather(*(s.serve_forever() for s in servers))


if __name__ == "__main__":
    try:
        asyncio.run(main())
    except KeyboardInterrupt:
        pass
