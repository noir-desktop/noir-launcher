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
- Floating 54 px pill search field with four 54 px round filter buttons beside it: **Applications** and **Scripts** filter by mode (the other two, **Files** and **Clipboard**, stay dimmed as unavailable in normal mode).
- Grouped results panel (`26 px` radius) with a `TOP HIT` section, an accent-filled top row, and one-line rows with trailing kind/enter hints.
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

The shell plugin is resident, so the first key press is instant with no autostart entry. Running `noir-launcher --background` while the plugin is enabled does nothing.

Type to search. Press Enter to open the selected item. Press Esc to close.

Pipe stdin into `noir-launcher --dmenu` to pick one line through the launcher window: typing filters the lines, Enter prints the selected line to stdout and exits 0, and Enter with no rows prints the typed text instead. Escape, closing the window or losing focus prints nothing and exits 1. `NOIR_LAUNCHER_DMENU_AUTOPICK=1` picks the first row without typing, for scripts. `--placeholder TEXT` sets the search hint, `--prompt TEXT` titles the badge, and `--on-delete CMD` runs `CMD` with the selected line as `$1` on `Del` and removes it from the list when `CMD` exits 0; all three need `--dmenu`. Lines may end with `\0icon\x1f<name>` (`clipboard`, `image`, `link`, `file-text`, `terminal`, `folder`, `globe`, `package`, `settings`, `calculator`) to show a Lucide icon tile on the left:

```sh
printf 'alpha\nbeta\n' | noir-launcher --dmenu --prompt Clipboard --placeholder "Search clipboard"
```

Run `noir-launcher --emoji` (or `noir-launcher-toggle --emoji`) to open with the emoji picker started: the input shows `:` so typing filters emojis and Enter copies the glyph. Bind it to a second shortcut, for example `Mod+Ctrl+E`, for an emoji-only key.

### Scripts

Add a header comment near the top of a script, within its first 40 lines:

```sh
#!/usr/bin/env bash
# @launcher.title Create WebApp
# @launcher.description Install a site as an isolated browser app
# @launcher.category Webapps
# @launcher.keywords ["webapp", "chrome", "site"]
# @launcher.terminal true
```

| Field | Required | Meaning |
|---|---|---|
| `title` | yes | Name shown in the list. A script without a title is not listed. |
| `description` | no | Text shown next to the title. |
| `category` | no | `Install`, `System` or `Scripts` (the default). |
| `keywords` | no | Extra words that match a search. |
| `terminal` | no | `true` runs the script in a terminal. |
| `output` | no | `true` answers inline: typing runs the script and shows stdout in an output block with a copy row. |

An output script answers inline instead of launching once. With `# @launcher.output true`, pressing Enter on the script opens a prompt with the script title in the badge; typing runs the script with the typed text as its argument after a short pause, the whole stdout shows in an output block above a `Copy result` row, and every non-empty line is kept. Press Enter to copy the entire output, Esc to leave the prompt. Run `noir-launcher --script Translate` (or `noir-launcher-toggle --script Translate`) to open straight in the prompt of the output script with that title, which suits a dedicated shortcut. A translator script is the canonical example: it queries an API with the typed phrase and prints the translation, so the launcher lists it for copying.

The script file must be executable. By default the launcher reads `~/.dotfiles/bin/sys`, `~/.dotfiles/bin/utils`, `~/.dotfiles/configs/launcher/scripts` and `~/.local/share/noir-launcher/scripts`. Set `NOIR_LAUNCHER_SCRIPT_DIRS` to a colon-separated list of directories to read others instead.

### Environment

| Variable | Effect |
|---|---|
| `NOIR_LAUNCHER_SCRIPT_DIRS` | Directories to scan for scripts, separated by `:`. |
| `TERMINAL` | Terminal used for scripts with `terminal true`. Defaults to `ghostty`. |
| `GSK_RENDERER=cairo` | Draws on the CPU. Starts faster on the maintainer's machine. |

### Configuration

Optional file `$XDG_CONFIG_HOME/noir-launcher/config.json`, fallback `~/.config/noir-launcher/config.json`. A missing file means defaults with no setup. Type `settings` or `config` in the launcher to create `config.json` with defaults if missing and open it in `$VISUAL` or `$EDITOR` (inside the configured terminal), falling back to `xdg-open`. The running daemon watches the file and applies a save within a moment: theme, window width, top margin, `max_results`, `terminal` and `script_dirs` (the app and script index rebuilds). `--dmenu` windows read the file when they start. Invalid JSON or an invalid value falls back to the default for that key and prints one warning line to stderr. Unknown keys are ignored. Every key is optional.

Precedence is environment variable, then config, then default: `NOIR_LAUNCHER_SCRIPT_DIRS` and `TERMINAL` keep working and win over the file when set (an empty `TERMINAL` counts as unset).

```json
{
  "window": { "width": 640, "top_margin": 280, "max_results": 8 },
  "terminal": "ghostty",
  "script_dirs": ["~/.dotfiles/bin/utils"],
  "theme": {
    "colors": {
      "background": "#0B0B0C", "accent": "#F5A623", "surface": "#121214",
      "selected": "#18181B", "border": "#222226",
      "foreground": "#F4F4F5", "muted": "#A1A1AA"
    },
    "fonts": { "sans": "Inter", "mono": "JetBrains Mono" },
    "radius": 8
  }
}
```

| Key | Default | Range or rule |
|---|---|---|
| `window.width` | `640` | `320` to `1600`; width of the pill and results panel (the normal window adds `256` px for the four round buttons) |
| `window.top_margin` | `280` | `0` to `2000` |
| `window.offset_x` | `0` | `-1000` to `1000`; horizontal shift in pixels from center (`0` keeps compositor centering) |
| `window.max_results` | `8` | `1` to `20`; caps ranking only, the list still scrolls |
| `terminal` | `"ghostty"` | One word of letters, digits, `.`, `_`, `/` or `-` |
| `script_dirs` | The four default directories | Non-empty array of absolute or `~/` paths; `~` expands to `$HOME` |
| `theme.colors.*` | Terminal Noir values above | `#RRGGBB` or `#RRGGBBAA` |
| `theme.fonts.sans`, `theme.fonts.mono` | `"Inter"`, `"JetBrains Mono"` | Letters, digits, spaces, `-` and `_`, up to 64 chars; the CSS keeps `sans-serif` and `monospace` fallbacks |
| `theme.radius` | `8` | `0` to `24`; used by the inline output block, and minus 2 (floor 0) by the badge and glyph tile; the pill, panel and rows read `noir-ui` shape tokens |

A full example lives in [`examples/config.json`](examples/config.json).

The search pill gains an amber border while the input holds keyboard focus.

### Solid background

The search pill and the results panel are always solid `surface`: no translucency, on any compositor. The launcher sets the layer namespace `noir-launcher`; no Umbriel blur rule is needed for it. A stale `window.blur` key in `config.json` reads as an unknown key and is ignored.

## Development

```sh
QT_QPA_PLATFORM=offscreen /usr/lib/qt6/bin/qmltestrunner -input qml/tests
/usr/lib/qt6/bin/qmllint qml/*.qml
sh qml/tests/test_scan_scripts.sh
python3 -m pytest qml/tests/test_plugin_host_contract.py -q
sh scripts/install-test.sh
```

`sh scripts/bench-qml-open.sh` measures the time from IPC toggle to the
first visible frame over 20 runs in a Wayland session. The median was
44 ms after provider integration; above 150 ms fails the task.

The default colors, motion numbers, shape tokens and Lucide icons come
from the [`noir-ui`](https://github.com/noir-desktop/noir-ui) submodule at
`qml/noir-ui`. A clone without `--recurse-submodules` holds an empty
`qml/noir-ui`; run `git submodule update --init` in that case.

### Rust version

The last Rust launcher is the `v0.6.0` tag and the `legacy/rust`
branch. The Rust tree (`src/`, `Cargo.toml`, `Cargo.lock`) was removed at
the QML cutover; the QML module above is the launcher now.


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
