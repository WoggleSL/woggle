# Installing Woggle

Woggle runs on Linux and Windows (x86_64).

## ScoutLink installer

The easiest way is the installer from [Red Scripts for ScoutLink](https://github.com/R3disme/Red-Scripts---Scoutlink).

## Release builds

Download the latest build from the [Woggle releases](https://github.com/R3disme/woggle/releases/latest):

- Linux: `woggle-linux-x86_64.tar.gz` (contains `woggle` and `woggle.png`). Unpack it and run `woggle`.
- Windows: `woggle-windows-x86_64.zip` (contains `woggle.exe` and `woggle.ico`). Unpack it and run `woggle.exe`.

Windows builds are not code-signed, so SmartScreen may show a warning. See the [code signing policy](https://github.com/R3disme/woggle/blob/main/CODE_SIGNING_POLICY.md).

Woggle can update itself from its update window. This needs the [GitHub CLI](https://cli.github.com/) (`gh`) to be installed and logged in.

## Build from source

Requirements: the [Rust toolchain](https://www.rust-lang.org/tools/install), git, and the system packages listed in `.github/linux-deps.txt` on Linux.

```sh
git clone https://github.com/R3disme/woggle.git
cd woggle
python3 tools/build.py
```

The build script runs a memory-capped release build. `cargo build --release` also works.

## Configuration location

Woggle uses Halloy's configuration format and directories, so the config file is `config.toml` in:

* Linux: `$XDG_CONFIG_HOME/halloy` or `~/.config/halloy`
* Windows: `%AppData%\halloy`

See [Configuration](./configuration.md).

Woggle is based on [Halloy](https://github.com/squidowl/halloy). For Halloy's own packages (Homebrew, Flatpak and so on), see the Halloy project.
