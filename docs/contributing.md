# Contributing to Woggle

Woggle is R3d's moderation IRC client for ScoutLink, a fork of [Halloy](https://github.com/squidowl/halloy).

## Bugs and ideas

Open an issue on [R3disme/woggle](https://github.com/R3disme/woggle/issues), or tell R3d directly: IRC on ScoutLink (nick `R3d`) or Discord (`akai_shi.`). Include your platform, the Woggle version (shown in the about window) and the steps to reproduce.

If the bug also happens in plain Halloy, it belongs upstream at [squidowl/halloy](https://github.com/squidowl/halloy/issues).

## Pull requests

Work on a branch and open a pull request. Never push straight to `main`.

Build with:

```sh
python3 tools/build.py
```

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

The configuration reference pages in `docs/configuration/` come from Halloy and describe Halloy's config format, which Woggle still uses. Settings that only Woggle has belong in `functionalities.md` or `guis.md`.
