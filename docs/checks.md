# Automated checks

Every pull request runs the `Checks` workflow (`.github/workflows/checks.yml`) and CodeQL (`.github/workflows/codeql.yml`). Each job writes a short summary on its run page with what it checks and how to fix a failure. This page has the same information in one place.

Woggle is used by moderators in channels with children, so the checks are strict: a failing check is a reason to fix the change, not to re-run it.

| Check | What it does | Why | Run it locally |
| --- | --- | --- | --- |
| `fmt` | rustfmt on the lines you changed (nightly, `rustfmt.toml`) | One style, reviews about behaviour | `python3 tools/check_fmt.py --fix` (nightly rustfmt) |
| `clippy` | `cargo clippy` on the whole workspace, warnings are errors | Catches bugs and panics before users do | `cargo clippy --workspace --all-targets --locked -- -D warnings` |
| `test` | All unit tests | Flag matching, ban commands and CTCP rules are tested | `cargo test --workspace --locked` |
| `cargo-deny` | Advisories, licences (GPL-3.0-or-later compatible), sources. Duplicate versions only warn. Also runs weekly | Vulnerable or unexpected dependencies | `cargo install cargo-deny`, then `cargo deny check` |
| `unsafe` | `unsafe` only in files listed in `.github/unsafe-allowlist.txt` | Memory-unsafe code needs a reviewer's attention | `python3 tools/check_unsafe.py` |
| `dependency-review` | Fails on high severity vulnerabilities in dependencies a pull request adds | Stops a risky crate before it lands | Nothing to run, pick another version |
| `secrets` | gitleaks on the commits of the pull request | Tokens and keys in git history stay there | `gitleaks git --log-opts="origin/main..HEAD" --redact` |
| `workflows` | zizmor on `.github/workflows` (config: `.github/zizmor.yml`) | Our workflows hold the deploy key and build releases | `pipx run zizmor .github/workflows` |
| `codeql` | CodeQL for the `actions` and `rust` code, also weekly | Injection and unsafe handling of network input | Alerts show under Security > Code scanning |
| `typos` | Spell check with `_typos.toml`, skipping `flags/*.txt` and `scoutlink/*.toml` | Texts reach real users | `typos` (`cargo install typos-cli`), `typos -w` fixes |
| `translations` | Every interface text exists in no, da, sv and en, keys used in code are defined, panel and quick chat files line up | A missing translation shows an empty button | `python3 tools/check_translations.py` |
| `flag-lists` | Lists in `flags/` have comments first, sorted unique entries | Duplicates hide contradicting entries | `python3 tools/check_flag_lists.py` |

## Notes

- `fmt` only looks at lines you changed, because parts of the tree were never formatted. Formatting needs nightly rustfmt, as in `scripts/format.sh`.
- `clippy` and `test` need the Linux build packages in `.github/linux-deps.txt`.
- `unsafe`: if a change really needs `unsafe`, update `.github/unsafe-allowlist.txt` and explain why in the pull request. Lower the number when you remove some.
- `cargo-deny`: to accept a new licence or source, change `deny.toml` in the same pull request and say why.
- `typos`: add real words that are flagged to `_typos.toml`. Never "fix" words in `flags/` or the translations to please it.
- The weekly `cargo-deny` run fails when a new advisory is published for a dependency, with no code change.

## Which checks run when

A `changes` job looks at the files a PR touches first, so small PRs don't wait for work that can't be affected:

| Changed files | What runs |
|---|---|
| Only `*.md`, `docs/`, `tools/`, `.github/` (scripts, templates, wiki map), `LICENSE` | secrets, typos, and the two required builds, which finish immediately with "No build-relevant files changed" |
| Rust code, `Cargo.toml`, `Cargo.lock` | everything: builds, fmt, clippy, test, unsafe, translations, CodeQL |
| `Cargo.toml`, `Cargo.lock`, `deny.toml` | also cargo-deny and dependency-review |
| `flags/` | also flag-lists |
| `.github/workflows/` | also zizmor (workflows); changes to the build workflow rebuild |

Tags, manual runs and very large PRs always run everything.
