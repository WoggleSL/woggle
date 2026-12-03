# Contributing to Woggle

Woggle is R3d's moderation IRC client for ScoutLink, a fork of [Halloy](https://github.com/squidowl/halloy).

## Bugs and ideas

Open an issue on [WoggleSL/woggle](https://github.com/WoggleSL/woggle/issues), or tell R3d directly: IRC on ScoutLink (nick `R3d`) or Discord (`akai_shi.`). Include your platform, the Woggle version (shown in the about window) and the steps to reproduce.

If the bug also happens in plain Halloy, it belongs upstream at [squidowl/halloy](https://github.com/squidowl/halloy/issues).

## Pull requests

Every change goes through a pull request, including R3d's own. GitHub enforces this on `main`:

- Direct pushes, force pushes and deleting `main` are blocked. Nobody has a bypass, admins included.
- A pull request can only be merged when the Linux and Windows builds pass.
- Every review comment thread must be resolved before merging.
- Pull requests are squash-merged, so `main` stays one commit per change.

The only exception is the flag list sorting workflow, which commits to `main` itself after a merge. The stats workflow writes to the wiki, not to the repository. They push with a deploy key that only exists as a repository secret; it is the ruleset's single bypass.

How to work:

1. Branch from the latest `main` and give the branch a short name that says what it does (`fix-ban-timer`, `flags-sv-dating`).
2. Keep one change per pull request. Refactors, new features and flag list updates go in separate pull requests.
3. Build and test locally before opening it (see below), then fill in the checklist in the pull request template.
4. Merging is done by R3d after review. Releases are tagged separately (`vX.Y.Z`) and never as part of a pull request.

Build with:

```sh
python3 tools/build.py
```

Every pull request also runs the automated checks (formatting, clippy, tests, dependency and secret scans and more). [docs/checks.md](docs/checks.md) lists them and how to run each one locally.

Test only against the local test server, never against the real ScoutLink network. Don't join real channels, send panel or quick-chat messages, or trigger bans and kicks there to try something out.

## Code review

The reviewer reads the whole diff, not only the description. A pull request is ready to merge when all of this holds:

**Correctness**
- The change does what the description says, and nothing else is changed along the way.
- Edge cases are handled: users who left the channel, nick changes, lost connections, empty or very long input, servers without ChanServ.
- Nothing blocks the interface or makes exit hang. Network and disk work stays off the UI thread, and quitting still finishes within 5 seconds.
- New logic that can be tested without a window has unit tests (flags, behaviour, moderator coordination, config parsing).

**Moderation and safety**
- Bans, kicks and unbans use the same masks and order as the official ScoutLink scripts. Every timed ban still gets its unban, also after a restart.
- Only ops, half-ops and IRCops can steer other clients through `CTCP WOGGLE`, and every incoming field is validated.
- New flag entries have an English meaning and the right severity, and are checked against ordinary words so they don't cause false positives (add to `allow.txt` when needed).
- Flags stay hints: nothing is hidden, kicked or banned automatically.

**Privacy**
- `PRIVACY.md` still matches exactly what the code sends and stores. If the code changes what leaves the computer (ntfy, `CTCP WOGGLE`, the realname marker, update checks) or what is logged, `PRIVACY.md` is updated in the same pull request.
- No real ScoutLink data in code, tests, screenshots or commits: no chat logs, nicks, hostnames or ban lists.

**Interface and text**
- Every new piece of interface text exists in Norwegian, Danish, Swedish and English.
- Generated files (`scoutlink/panel-*.toml`, `scoutlink/quick.toml`, the wiki's Stats page) are regenerated, not edited by hand.
- Documentation lives in the [wiki](https://github.com/WoggleSL/woggle/wiki). When a change is visible to users, update the wiki page (and its screenshots in the wiki's `images/` folder) after merging.

**Code and history**
- The code follows the style of the files around it, and `cargo clippy` adds no new warnings (CI fails on any).
- Comments explain why something is done, not what the next line does. No decorative banners, leftover debug output or duplicated doc comments.
- IPv6 stays enabled; the IPv4 fallback is the fix for broken IPv6 networks.
- Commits are authored by the person submitting them, with no AI co-author or "generated with" lines (see below).

## AI tools

AI tools are fine to use for drafting code, tests, translations, documentation and suggestions for the flag lists. The rules:

- **You are the author.** Only submit what you understand and have checked yourself. "The AI wrote it" is never an excuse for a bug, a wrong translation or a wrong flag meaning.
- **Human review is required.** Every pull request needs a review and approval from a human maintainer before it is merged. A review done by an AI tool does not count as a review.
- **Extra care for safety and privacy.** Changes to flags, ban/kick logic, moderator coordination, ntfy or anything in `PRIVACY.md` must be checked line by line by a human, and `PRIVACY.md` must still match what the code does.
- **Never paste real ScoutLink data into an AI tool.** No chat logs, nicks, hostnames, ban lists or screenshots of real channels. Use the local test server and made-up examples instead.
- **No AI attribution lines.** Don't add co-author trailers or "generated with" lines for AI tools to commits or pull requests; the human who submits the change is the author and is responsible for it.

## Flag word lists

Lists live in `flags/<category>-<lang>.txt`. Each entry uses the format

```
entry # english meaning !N
```

where `!N` is the optional severity. A workflow sorts the lists and removes duplicates after you push, so you do not need to sort them yourself. See `flags/README.md`.

## Interface text

Every piece of UI text must exist in all four languages: Norwegian (no), Danish (da), Swedish (sv) and English (en).

## Documentation

The configuration reference pages in the [wiki](https://github.com/WoggleSL/woggle/wiki) come from Halloy and describe Halloy's config format, which Woggle still uses. Settings that only Woggle has belong on the wiki's [Features](https://github.com/WoggleSL/woggle/wiki/Features) or [Windows and Menus](https://github.com/WoggleSL/woggle/wiki/Windows-and-Menus) pages.

## Teams and permissions

| Team | Can do |
| --- | --- |
| Coordinators | Everything, in every WoggleSL repository: settings, teams and members |
| Maintainers | Review, approve and merge, releases, repository settings. May merge their own pull requests without a second approval |
| Half-maintainers | Review, approve and merge, manage issues, pull requests and releases. No repository settings |
| IRCop | Advisors: comment, review, label, assign and close issues and pull requests. Their reviews are advice; they can't push code or approve a merge |
| ChanOP | Push branches and open pull requests, review and approve |
| Norwegian, Danish, Swedish | Push branches and open pull requests; automatically asked to review changes to their language's flag lists and panel texts |

Every change to `main` goes through a pull request that needs passing builds and one approval from someone other than the author (`.github/CODEOWNERS` decides who is asked). Found a compromised or broken release? Report it privately through a security advisory (see `SECURITY.md`) or open an issue, and a maintainer will handle it.
