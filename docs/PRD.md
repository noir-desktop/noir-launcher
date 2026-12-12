# noir-launcher - PRD

> **Status:** draft
> **Created:** 2026-12-11
> **Updated:** 2026-12-11
> **Related documents:** BRIEF.md, MVP-SCOPE.md, PRODUCT.md, DESIGN.md

---

## Overview

### Vision

A minimal Wayland launcher that opens instantly, launches apps, calculates and runs dotfiles scripts, and does nothing else.

### Problem Statement

The author uses Vicinae daily on CachyOS with Umbriel (niri). Only three jobs matter: open an installed app, evaluate quick math and run scripts from the dotfiles. Vicinae also ships an extension ecosystem, a resident daemon and modules that go unused.

Keeping that dependency surface for three features leaves launcher behavior outside the dotfiles' control. The workaround so far is to keep Vicinae and ignore most of it. Lighter launchers (Fuzzel, omarchy-tiny-launcher) cover apps but do not read script metadata, and Walker is GPL-3.0 with its own daemon architecture.

noir-launcher is a single small binary built for one setup. The code is public, but support is not promised beyond that setup.

### Goals

| # | Goal | How to measure |
|---|------|----------------|
| G1 | Cold open feels instant | Shortcut to focused input; target under 50 ms, baseline pending (`hyperfine`, 20 runs) |
| G2 | Replace Vicinae for the three jobs | 14 consecutive days without opening Vicinae |
| G3 | Scripts become launchable with one header block | At least 10 daily scripts annotated with `# @launcher.*` |

### Non-Goals

- Clipboard history: a dedicated OS tool exists, and history needs a resident daemon.
- File search: dedicated tools exist and indexing costs weight.
- Emoji picker: rarely used, and dedicated tools exist.
- Raycast-compatible extensions or any plugin API: they are the bloat that motivated leaving Vicinae.
- Other desktops and compositors: single-user tool; revisit only if others ask after publishing.
- Config UI: one user, one theme; a small config file and CSS are enough.

### Invariants

| ID | Invariant | Why it holds |
|----|-----------|--------------|
| INV1 | Nothing runs unless it comes from an installed `.desktop` entry or a script inside a configured scripts directory | The launcher executes user input; path validation stops arbitrary execution |
| INV2 | Every feature is operable with the keyboard only, and Escape always closes the launcher | The product exists for keyboard-first use |
| INV3 | No network access and no telemetry | The three jobs never need the network |
| INV4 | The only resident process is the launcher daemon (F6); it holds no network, no extra services and no background work | Cold open measured at 261 ms (142 ms with the cairo renderer), so the window must be prebuilt; the author accepts one idle process |
| INV5 | Extension happens through script headers, never through an API | Prevents rebuilding the removed ecosystem |

### Not claimed

- This PRD does not claim the cold open target is reachable with GTK4; it is hypothesis H1.
- It does not claim support for any setup other than the author's.
- It does not claim a license or release schedule; both are open questions.

---

## User Personas

### Persona 1: The author - software engineer on niri

| Field | Value |
|-------|-------|
| Context | CachyOS with Umbriel (niri), Terminal Noir theme, working from the keyboard |
| Technical level | Senior; reads and edits the Rust source and the CSS |
| Job to be done | Open an app, run a calculation or trigger an OS script in under a second |
| Current frustration | Vicinae carries an ecosystem and a daemon that go unused |
| Defines success as | Opens in under 50 ms, and Vicinae is never needed for these three jobs |
| Expected usage frequency | Many times a day, in short bursts |

### Persona 2: Other Wayland users (out of the MVP)

Out of scope. The code is public, but no support is promised and nothing is tested outside the author's setup.

---

## User Stories

### The author

**US-001**: As the author, I want a centered input that appears empty on a shortcut so that I can start typing at once.

- **Priority:** P0
- **Feature:** F1
- **Acceptance criteria:**
  - [ ] The input is focused when the window appears
  - [ ] No result list is shown until the first character is typed
  - [ ] Escape closes the launcher from any state

**US-002**: As the author, I want to type part of an app name and press Enter so that the app starts.

- **Priority:** P0
- **Feature:** F2
- **Acceptance criteria:**
  - [ ] Installed `.desktop` apps match by name, keywords and generic name
  - [ ] Enter launches the selected app and closes the launcher
  - [ ] Entries with `NoDisplay=true` or `Hidden=true` never appear

**US-003**: As the author, I want to type `2+2*10` and see 22 so that I do not open a separate calculator.

- **Priority:** P0
- **Feature:** F3
- **Acceptance criteria:**
  - [ ] The result appears inline while typing
  - [ ] Enter copies the result to the clipboard and closes the launcher
  - [ ] An invalid expression shows no result and no error dialog

**US-004**: As the author, I want my dotfiles scripts to show up by title and keyword so that I run them without remembering paths.

- **Priority:** P0
- **Feature:** F4
- **Acceptance criteria:**
  - [ ] A script with `# @launcher.title` is listed under that title
  - [ ] Enter runs it, in a terminal when `# @launcher.terminal` is true
  - [ ] A script without a title header is not listed

**US-005**: As the author, I want category submenus so that I can browse when I do not remember a name.

- **Priority:** P1
- **Feature:** F5
- **Acceptance criteria:**
  - [ ] Apps, Scripts, Install, Webapps and System open a filtered list
  - [ ] A badge shows the active submenu; Escape or Backspace on an empty input leaves it

**US-006**: As the author, I want the launcher to stay resident so that the shortcut shows the window almost instantly.

- **Priority:** P1
- **Feature:** F6
- **Acceptance criteria:**
  - [ ] The shortcut shows or hides an already-running window
  - [ ] A first invocation with no daemon running starts it
  - [ ] When on, the shortcut shows an already-running window within the G1 target

**US-008**: As the author, I want a dimmed, lightly blurred backdrop behind the box so that the launcher stands out from the windows underneath.

- **Priority:** P1
- **Feature:** F8
- **Acceptance criteria:**
  - [ ] The backdrop covers the screen behind the box and never takes focus away from the input
  - [ ] The backdrop uses compositor dimming alone when blur is disabled
  - [ ] Cold open with the backdrop is measured and recorded against cold open without it

**US-007**: As the author, I want frequently used entries to rank higher so that the first match is usually the right one.

- **Priority:** P2
- **Feature:** F7
- **Acceptance criteria:**
  - [ ] Launch counts persist between runs in a local file
  - [ ] A tie in match quality is broken by launch count

---

## Features

### F1: Centered input

- **Priority:** P0
- **Persona:** The author
- **Depends on:** none
- **User stories:** US-001

**Description**

A layer-shell overlay with one centered input styled in Terminal Noir. It shows no list until the user types.

**Functional requirements**

| # | Requirement |
|---|-------------|
| F1.1 | WHEN the launcher starts THEN the system SHALL show a centered window with a focused, empty input |
| F1.2 | WHEN the input is empty THEN the system SHALL show no result list |
| F1.3 | WHEN the user presses Escape THEN the system SHALL close the launcher |
| F1.4 | WHEN the window loses focus THEN the system SHALL close the launcher |
| F1.5 | WHEN the user presses Up or Down THEN the system SHALL move the selection through the results |

**Acceptance criteria**

- [x] Cold open measured with `hyperfine` and recorded in MVP-SCOPE.md
- [x] The real Umbriel shortcut reopens the resident layer-shell window and gives it keyboard focus
- [x] The input opens centered, empty and focused, with the results hidden (F1.1, F1.2)
- [x] Escape hides the window and Up and Down move the selection (F1.3, F1.5)
- [x] Typing keeps the window open and focusing another window hides it on Umbriel (F1.4)

The keyboard and layout checks used nested niri with two fixture apps. The shortcut and focus-loss checks used the Umbriel session.

**Out of scope for this feature**

- Mouse interaction beyond what GTK provides by default: the product is keyboard only.
- Multiple monitors layout choices: the compositor places the overlay.

### F2: Desktop app search and launch

- **Priority:** P0
- **Persona:** The author
- **Depends on:** F1
- **User stories:** US-002

**Description**

Index installed `.desktop` entries once at startup and filter them as the user types.

**Functional requirements**

| # | Requirement |
|---|-------------|
| F2.1 | WHEN the launcher starts THEN the system SHALL index `.desktop` files from the XDG application directories |
| F2.2 | WHEN the user types THEN the system SHALL match name, generic name and keywords, case-insensitively |
| F2.3 | WHEN the user presses Enter on an app THEN the system SHALL launch it with field codes stripped and close |
| F2.4 | WHEN an entry has `NoDisplay=true` or `Hidden=true` THEN the system SHALL NOT list it |

**Acceptance criteria**

- [ ] Typing a partial name lists the app within the same keystroke frame
- [ ] Apps launch from the shortcut with the right environment

**Out of scope for this feature**

- Desktop actions (`Actions=` entries): not needed for the three jobs.

### F3: Inline calculator

- **Priority:** P0
- **Persona:** The author
- **Depends on:** F1
- **User stories:** US-003

**Description**

Evaluate a typed math expression and show the result as the first row. Enter copies it.

**Functional requirements**

| # | Requirement |
|---|-------------|
| F3.1 | WHEN the input parses as a math expression THEN the system SHALL show the result as a row |
| F3.2 | WHEN the user presses Enter on a result row THEN the system SHALL copy the value to the Wayland clipboard and close |
| F3.3 | WHEN the input is not a valid expression THEN the system SHALL show no calculator row |

**Acceptance criteria**

- [ ] `2+2*10` shows 22 and copies it
- [ ] Division by zero and malformed input never panic

**Out of scope for this feature**

- Unit and currency conversion: each needs data sources and grows the binary.

### F4: Dotfiles scripts with headers

- **Priority:** P0
- **Persona:** The author
- **Depends on:** F1
- **User stories:** US-004

**Description**

Scan the configured scripts directories for files with `# @launcher.*` headers and list them by title.

**Functional requirements**

| # | Requirement |
|---|-------------|
| F4.1 | WHEN the launcher starts THEN the system SHALL read the header block of each file in the configured scripts directories |
| F4.2 | WHEN a file has `# @launcher.title` THEN the system SHALL list it with its description, category and keywords |
| F4.3 | WHEN the user presses Enter on a script THEN the system SHALL run it, inside a terminal when `# @launcher.terminal` is true |
| F4.4 | WHEN a script path resolves outside a configured directory THEN the system SHALL NOT list or run it |

**Acceptance criteria**

- [ ] At least 10 daily scripts annotated and launching correctly
- [ ] A symlink pointing outside the scripts directories is rejected

**Out of scope for this feature**

- Passing arguments from the input: a script that needs input prompts for it.

### F5: Category submenus

- **Priority:** P1
- **Persona:** The author
- **Depends on:** F2, F4
- **User stories:** US-005

**Description**

Five browsable categories: Apps, Scripts, Install, Webapps, System. Entering one filters the list and shows a badge.

**Functional requirements**

| # | Requirement |
|---|-------------|
| F5.1 | WHEN the input is empty and the user opens the list THEN the system SHALL show the five category entries |
| F5.2 | WHEN the user enters a category THEN the system SHALL show only its items and a badge with its name |
| F5.3 | WHEN the user presses Escape inside a category THEN the system SHALL return to the top level |

**Acceptance criteria**

- [ ] Each category lists only items tagged with it

**Out of scope for this feature**

- User-defined categories beyond the `# @launcher.category` header value.

### F6: Resident daemon mode

- **Priority:** P0
- **Persona:** The author
- **Depends on:** F1
- **User stories:** US-006

**Description**

Keep one process resident and toggle its window from the shortcut. Decided on 2026-12-11 after H1 was refuted (cold open 261 ms); the author accepts an always-running process.

**Functional requirements**

| # | Requirement |
|---|-------------|
| F6.1 | WHEN the launcher runs THEN the system SHALL keep a single resident instance and toggle its window on each invocation |
| F6.2 | WHEN the window closes THEN the system SHALL keep the process alive and reset the input and results |
| F6.3 | WHEN the process starts with `--background` THEN the system SHALL keep the window hidden, and a second `--background` run SHALL exit without toggling the window |

**Acceptance criteria**

- [x] The shortcut starts the launcher when absent. Further activations toggle the same process and reset the input on hide.

**Out of scope for this feature**

- Any IPC beyond toggling the window.
- Starting the process at login: the compositor autostart list runs `noir-launcher --background`; the program installs no service of its own.

### F7: Usage-frequency ranking

- **Priority:** P2
- **Persona:** The author
- **Depends on:** F2, F4
- **User stories:** US-007

**Description**

Break ties between equal matches using how often each entry was launched.

**Functional requirements**

| # | Requirement |
|---|-------------|
| F7.1 | WHEN an entry is launched THEN the system SHALL increment its count in a local file |
| F7.2 | WHEN two matches have equal quality THEN the system SHALL rank the more used one first |

**Acceptance criteria**

- [ ] Counts survive restarts and never grow the startup cost noticeably

**Out of scope for this feature**

- Time decay and sync: complexity without a proven need.

### F8: Compositor backdrop

- **Priority:** P1
- **Persona:** The author
- **Depends on:** F1
- **User stories:** US-008

**Description**

An Umbriel layer rule matches the launcher's existing `noir-launcher` namespace. It dims the output below the launcher with `dim_behind = 0.5`. Umbriel can apply blur within the layer surface. The trial showed no visible blur behind the opaque box, so the active rule uses dim only.

**Functional requirements**

| # | Requirement |
|---|-------------|
| F8.1 | WHEN the launcher maps THEN Umbriel SHALL dim the output beneath the matching layer |
| F8.2 | WHEN the layer rule enables blur THEN Umbriel SHALL apply blur to the eligible area of the launcher layer |
| F8.3 | WHEN the layer rule omits blur THEN Umbriel SHALL apply dimming alone and clear it when the layer unmaps |
| F8.4 | WHEN the launcher loses focus, for example after a click on another window, THEN the launcher SHALL hide |

**Acceptance criteria**

- [ ] Shortcut-to-visible time with and without the backdrop is measured and recorded
- [ ] Input focus and keyboard behavior are identical with and without the backdrop

**Out of scope for this feature**

- User-adjustable blur strength: one user, one value in the CSS or config.
- Animated fade: costs time on the startup path.

---

## Technical Stack

| Layer | Technology | Version | Justification |
|-------|------------|---------|---------------|
| Language | Rust | edition 2021 | Author's stack; small native binary |
| UI | `gtk4` | 0.9 (latest 0.11.5) | Layer-shell overlay with CSS styling; upgrade is an open question |
| Layer shell | `gtk4-layer-shell` | 0.4 (latest 0.9.0) | Overlay on niri; upgrade is an open question |
| Styling | GTK CSS | n/a | Terminal Noir tokens, see DESIGN.md |
| Tests | `cargo test` | n/a | Logic modules are unit tested |
| Lint | `cargo fmt`, `cargo clippy` | n/a | Required before completion |
| Deploy | Local build plus niri shortcut | n/a | Single user |

**Versions verified on:** 2026-12-11 via `cargo search` (crates.io index).

Both GTK crates are behind their latest releases (0.9 vs 0.11.5 and 0.4 vs 0.9.0). Pinned versions work in the POC; an upgrade is deferred until the cold open is measured.

### What NOT to use

- Heavy IPC framework: single-instance activation through GTK (`gio::Application`) is enough to toggle the window.
- Plugin API: recreates the removed ecosystem.
- Async runtime: nothing blocks long enough to justify it.
- Quickshell/QML and TUI: a separate runtime and a needed terminal window respectively.

---

## Data Models

### Script header block

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `# @launcher.title` | string | yes | Name shown in the list; no title means not listed |
| `# @launcher.category` | string | no | One of Apps, Scripts, Install, Webapps, System |
| `# @launcher.description` | string | no | Subtitle shown under the title |
| `# @launcher.keywords` | space-separated strings | no | Extra match terms |
| `# @launcher.terminal` | bool | no | Run inside a terminal when true |

**Access rules:** read from the first lines of each script in the configured directories; never written by the launcher.

### Usage counts (F7)

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| entry id | string | yes | `app:` followed by the Exec command, or `script:` followed by the script path |
| count | integer | yes | Launches since the file was created |

**Access rules:** the launcher reads `noir-launcher/usage.tsv` under the XDG state directory at startup. It stores updates locally when it starts a launch process.

---

## User Flows

### Flow 1: launch an app

1. Press the shortcut; the input appears centered and empty.
2. Type part of the app name; matches appear.
3. Press Enter; the app starts and the launcher closes.

**Unhappy path:** no match shows an empty list; the launcher stays open until Escape.

### Flow 2: calculate

1. Type `2+2*10`.
2. The result row shows 22.
3. Press Enter; the value is copied and the launcher closes.

**Unhappy path:** a malformed expression shows no calculator row.

### Flow 3: run a script

1. Type a title or keyword from a `# @launcher.title` header.
2. Press Enter; the script runs (in a terminal if `terminal` is true).

**Unhappy path:** a script that fails to start closes the launcher and reports the error on stderr only.

---

## Non-Functional Requirements

### Performance

- Under 50 ms from shortcut to focused input with the resident window. The kill threshold is about 150 ms. The D-Bus shortcut reached the first presented frame in 32.1 ms median on 2026-12-11. The release cold-process median was 209.6 ms.
- Indexing apps and scripts must not delay the first frame noticeably.

### Security

- Run only `.desktop` entries and scripts under the configured directories (INV1); canonicalize paths and reject symlinks that leave them.
- Never build a shell string from user input; launch with an argument vector.
- No network access and no telemetry (INV3).
- No secret or absolute home path in tracked files (public repository).

### Accessibility

- Full keyboard operation with visible selection; Escape always closes.
- Text contrast follows the Noir palette.
- Screen reader behavior relies on GTK defaults (to verify).

### Scalability

- Sized for one user: a few hundred apps and scripts. Beyond that, indexing time is the limit.

### Support

- Compositor: niri (Umbriel). Other compositors are untested.
- Interface language: English.

---

## Integrations

### Wayland clipboard

- **Use:** copy the calculator result (F3).
- **Authentication:** none.
- **Limits:** none.
- **Failure mode:** if the copy fails, close anyway and report on stderr.

### Terminal emulator

- **Use:** run scripts with `# @launcher.terminal`.
- **Authentication:** none.
- **Limits:** none.
- **Failure mode:** if no terminal is configured, report on stderr and keep the launcher open.

---

## Edge Cases

| # | Scenario | Expected behavior |
|---|----------|-------------------|
| EC-001 | Empty input | No list; Enter does nothing |
| EC-002 | No match | Empty list; Enter does nothing |
| EC-003 | Invalid math such as `2+` | No calculator row, no crash |
| EC-004 | Script with a malformed header | Skip the unknown field; list it only if a title exists |
| EC-005 | Symlink in the scripts directory points outside it | Rejected; not listed and not run |
| EC-006 | `.desktop` entry with `Exec` field codes (`%u`, `%F`) | Field codes stripped before launch |
| EC-007 | Layer-shell unsupported by the compositor | Fail with a clear stderr message |

---

## Hypotheses and Tests

| # | Hypothesis | Cheapest test | Confirmed if | Refuted if |
|---|------------|---------------|--------------|------------|
| H1 | A GTK4 binary opens cold in under 50 ms | `hyperfine`, 20 runs on the real shortcut | Median under 50 ms | Median above 150 ms. **Refuted on 2026-12-11: 261 ms (142 ms with the cairo renderer)** |
| H3 | A resident window shows within 50 ms of the shortcut | Measure shortcut to first presented frame, 20 runs | Median under 50 ms. **Confirmed on 2026-12-11 at 32.1 ms via D-Bus.** | Median above 150 ms |
| H2 | Annotated scripts cover the author's daily script use | Count scripts launched per day vs. annotated | Every daily script has a header | Frequently launched scripts have none |

---

## Success Metrics

### North Star

**Time to visible:** under 50 ms from shortcut to focused input. The resident D-Bus shortcut reached the first presented frame in 32.1 ms median.

### Per feature

| Feature | Metric | Target |
|---------|--------|--------|
| F1 | Cold process median | Measured at 209.6 ms with the default renderer |
| F2 | Apps launched through the launcher instead of Vicinae | All, over the 14-day trial |
| F3 | Calculations done outside the launcher | None, over the 14-day trial |
| F4 | Annotated daily scripts | At least 10 |
| F6 | Shortcut-to-visible time, resident window | Under 50 ms, measured at 32.1 ms with the D-Bus shortcut |
| F8 | Added time vs. no backdrop | Under 10 ms. Resident D-Bus first frame measured at 26.4 ms without the rule and 25.9 ms with dim only |

---

## Open Questions

| # | Question | Origin | Blocks | Owner |
|---|----------|--------|--------|-------|
| Q2 | When should `gtk4` and `gtk4-layer-shell` be upgraded? Dependabot will propose updates. Measure cold-open time before merging each upgrade. | Verified versions | F1 | Author |
| Q3 | Which terminal command runs `terminal` scripts, and where is it configured? | F4 | F4 | Author |
| Q4 | Where does the small config file live and what does it hold (scripts directories, terminal)? | F4 | F4 | Author |
| Q5 | **Resolved 2026-12-11:** the box uses a 2px border and an 8px radius, as in DESIGN.md and the Paper screens. The POC values (3px and 14px) are gone. | DESIGN.md draft | F1 | Author |

### Resolved in grilling

| # | Decision | Origin | Resolution | Rationale |
|---|----------|--------|------------|-----------|
| 1 | Grilling | Compact depth | Skipped | Single user, one-day POC already built |
| Q1 | Public repository license | Public GitHub release | MIT | Matches the maintainer's public projects |
| Q6 | F8 backdrop | Umbriel layer trial | Dim only at `dim_behind = 0.5` | Radius 3 and `blur_ignore_alpha = 0.5` produced no visible blur behind the opaque box |

---

## References

- Competitor analysis: `docs/RESEARCH.md` (Walker, omarchy-tiny-launcher, fsel)
- Research and interviews: none; the author is the only user
- Design references: Terminal Noir palette 0.4.0 ([`palette/palette.json`](https://github.com/noir-desktop/noir-palette/blob/main/palette/palette.json) in `noir-desktop/noir-palette`)
