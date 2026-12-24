# dmenu mode and emoji picker

Use the launcher window as a picker for other programs, or open it on the emoji picker.

Pipe stdin into `noir-launcher --dmenu` to pick one line through the launcher window: typing filters the lines, Enter prints the selected line to stdout and exits 0, and Enter with no rows prints the typed text instead. Escape, closing the window or losing focus prints nothing and exits 1. `NOIR_LAUNCHER_DMENU_AUTOPICK=1` picks the first row without typing, for scripts. `--placeholder TEXT` sets the search hint, `--prompt TEXT` titles the badge, and `--on-delete CMD` runs `CMD` with the selected line as `$1` on `Del` and removes it from the list when `CMD` exits 0; all three need `--dmenu`. Lines may end with `\0icon\x1f<name>` (`clipboard`, `image`, `link`, `file-text`, `terminal`, `folder`, `globe`, `package`, `settings`, `calculator`) to show a Lucide icon tile on the left:

```sh
printf 'alpha\nbeta\n' | noir-launcher --dmenu --prompt Clipboard --placeholder "Search clipboard"
```

Run `noir-launcher --emoji` (or `noir-launcher-toggle --emoji`) to open with the emoji picker started: the input shows `:` so typing filters emojis and Enter copies the glyph. Bind it to a second shortcut, for example `Mod+Ctrl+E`, for an emoji-only key.
