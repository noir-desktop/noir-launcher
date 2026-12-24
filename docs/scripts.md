# Scripts

List your own scripts in the launcher with header comments.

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
