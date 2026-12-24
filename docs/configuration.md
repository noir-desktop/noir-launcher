# Configuration

Environment variables, the optional `config.json` file and the solid background.

## Environment

| Variable | Effect |
|---|---|
| `NOIR_LAUNCHER_SCRIPT_DIRS` | Directories to scan for scripts, separated by `:`. |
| `TERMINAL` | Terminal used for scripts with `terminal true`. Defaults to `ghostty`. |
| `GSK_RENDERER=cairo` | Draws on the CPU. Starts faster on the maintainer's machine. |

## Config file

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

A full example lives in [`examples/config.json`](../examples/config.json).

The search pill gains an amber border while the input holds keyboard focus.

## Solid background

The search pill and the results panel are always solid `surface`: no translucency, on any compositor. The launcher sets the layer namespace `noir-launcher`; no Umbriel blur rule is needed for it. A stale `window.blur` key in `config.json` reads as an unknown key and is ignored.
