## What and why

<!-- What does this change, and why is it needed? Link the issue if there is one. -->

## How it was tested

<!-- Steps on the local test server, the unit tests run, platforms tried. Never the real ScoutLink network. -->

## Checklist

- [ ] One change only, branched from the latest `main`
- [ ] Builds locally (`python3 tools/build.py`) and the CI builds pass
- [ ] Tested on the local test server only
- [ ] New interface text exists in no, da, sv and en
- [ ] `PRIVACY.md` still matches what the code sends and stores
- [ ] Bans, kicks, unbans and `CTCP WOGGLE` handling still follow the review rules in `docs/contributing.md`
- [ ] New flag entries have a meaning, the right severity and no false positives on ordinary words
- [ ] Generated files were regenerated, not edited by hand
- [ ] No real ScoutLink data, no AI co-author or "generated with" lines
