# Uninstalling Woggle

## Remove the program

- Linux: delete the `woggle` binary (and `woggle.png`) from where you unpacked it. If you used the ScoutLink installer, remove what it installed.
- Windows: delete `woggle.exe` and `woggle.ico`.

## Remove data

Woggle shares Halloy's directories. If you also use Halloy, only delete the files that belong to Woggle.

### History, logs and other state data

* Windows: `%AppData%\Roaming\halloy`
* Linux: `$XDG_DATA_HOME/halloy` or `$HOME/.local/share/halloy`

### Configuration and themes

Configuration (including your flag list additions in `flags/`), sounds and themes:

* Windows: `%AppData%\halloy`
* Linux: `$XDG_CONFIG_HOME/halloy` or `$HOME/.config/halloy`
