# noir-launcher

One Wayland shortcut for apps, quick math and your own dotfiles scripts.

## Why

If you open apps, do quick math and run shell scripts throughout the day, Vicinae adds extensions and background features to maintain and trust. A lighter launcher such as Fuzzel opens apps. Calculations and custom scripts still take a trip to the terminal. noir-launcher combines these three jobs and reads script metadata from header comments.

![noir-launcher open over the desktop with the query "spot": a floating search pill with an amber border and three round buttons, above a results panel with a Top hit row for Spotify, a Scripts group and an Apps group, each row with an icon on the left and its kind on the right](screenshots/app-search.jpg)

**Status:** alpha. The supported setups are CachyOS with Umbriel and CachyOS with Niri, both tested.

## Features

- Open any installed app by typing part of its name, generic name or keywords.
- Type `2+2*10` and see `22`; press Enter to copy the result.
- Run your own scripts, listed by the title you give them in a header comment.
- Filter by mode with the round buttons beside the search pill: **Applications** and **Scripts**.
- See results grouped under a top hit, with each row's kind at the right.
- Stay resident, so the shortcut only shows or hides the window.
- Close with Esc, or by clicking another window.

## Install

Requirements:

- A Wayland compositor that supports the layer-shell protocol.
- [Quickshell](https://quickshell.org) and `wl-clipboard`.
- App and script launching uses `setsid`, and the dmenu transport uses `python3`. Both are available on the supported setup.

```sh
git clone --recurse-submodules https://github.com/noir-desktop/noir-launcher.git
cd noir-launcher
sh scripts/install.sh
```

The installer copies two files into `~/.local/bin` (`noir-launcher` and `noir-launcher-toggle`) and the `qml/` tree (without tests) into the shell plugin directory as `noir-launcher`. The plugin is the only supported mode: there is no standalone install. Pass `--prefix DIR` to install the binaries under another directory, or `--plugin-dir DIR` for another plugin directory. Run `sh scripts/install.sh --uninstall` to remove the files and the plugin copy, or `sh scripts/install.sh --dry-run` to preview the install.

After installing, enable "Launcher" in the shell Settings under Plugins and press Rescan.

Run `noir-launcher-toggle` to show the window. Run it again to hide the window.

## Usage

Bind a shortcut to `noir-launcher-toggle`. It toggles the launcher through the shell IPC.

For Umbriel, add this binding to `[keybinds]`:

```toml
"Mod+D" = { action = "spawn $HOME/.local/bin/noir-launcher-toggle", repeat = false }
```

For niri, add this binding inside `binds { ... }`:

```kdl
Mod+D repeat=false { spawn "sh" "-c" "$HOME/.local/bin/noir-launcher-toggle"; }
```

The shell plugin is resident, so the first key press is instant with no autostart entry. Type to search, press Enter to open the selected item and Esc to close.

| Topic | Guide |
|---|---|
| Show your own scripts with `# @launcher.*` header comments | [docs/scripts.md](docs/scripts.md) |
| Pick one line for another program, or open the emoji picker | [docs/dmenu-and-emoji.md](docs/dmenu-and-emoji.md) |
| Environment variables, `config.json`, theme and window options | [docs/configuration.md](docs/configuration.md) |
| Tests, the open-time benchmark, the noir-ui submodule | [docs/development.md](docs/development.md) |

## Security

The launcher uses Quickshell IPC and a mode-700 directory
under `$XDG_RUNTIME_DIR/noir-launcher` for dmenu input, flags and result FIFOs.
The shim removes its request files on exit. Enabled launcher plugins execute
as trusted user-owned adapters through the shell's plugin host protocol.
When the shell is up but the Launcher plugin is off, the shim refuses to
run instead of starting a standalone instance.

- **Network:** none. The program has no network code and no telemetry.
- **Theme tokens:** the `noir-ui` submodule ships color and motion constants plus the Lucide icon set only.
- **Clipboard:** Enter on a calculator result sends that value to `wl-copy` on the local Wayland clipboard.
- **Commands:** the launcher uses `setsid -f` to start apps and scripts as your user. Quickshell launches a `.desktop` entry with its field codes stripped, through an argument array that is never built into a shell string. Entries that request a terminal run through `TERMINAL`, which defaults to `ghostty`.
- **Scripts:** the launcher resolves script paths and configured directories during indexing and again before launch. It checks that the resolved script is inside a configured directory. Use directories and scripts you trust. Launched scripts have the same permissions as your user.
- **Config file:** `config.json` is local and read-only; the launcher never writes it. Every value is validated before use and anything invalid falls back to the default. `script_dirs` widens what the launcher may execute, so only point it at directories you trust.
- **Usage data:** local launch counts record app commands and script paths in `$XDG_STATE_HOME/noir-launcher/usage.tsv`. The fallback is `~/.local/state/noir-launcher/usage.tsv`. The launcher uses this file to break search ties.
- **Reporting:** see [SECURITY.md](SECURITY.md).

## Contributing

Issues are welcome. The maintainer prioritizes contributions that fit the three core jobs and the supported setup.

## Acknowledgements

- [Vicinae](https://github.com/vicinaehq/vicinae), the launcher this one replaces for the author, and the reference for the layout.
- [Walker](https://github.com/abenz1267/walker), [Fuzzel](https://codeberg.org/dnkl/fuzzel) and [omarchy-tiny-launcher](https://github.com/omacom/omarchy-tiny-launcher) for showing how small a launcher can be.
- [Terminal Noir](https://terminalnoir.web.app), the color theme.
- [Lucide](https://lucide.dev), the icon set, shipped with the `noir-ui` submodule.

## License

MIT, copyright Fernando Moreira. See [`LICENSE`](LICENSE).
