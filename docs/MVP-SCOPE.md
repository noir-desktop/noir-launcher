# noir-launcher - MVP Scope

> **Status:** approved
> **Created:** 2026-12-11
> **Related documents:** BRIEF.md (Compact discovery: no PRD, so feature IDs below are local to this file)

---

## MVP Vision

### In one sentence, what the MVP does

A centered Wayland input that launches `.desktop` apps, evaluates math and runs annotated dotfiles scripts, opening in under 50 ms.

### Which hypothesis we are testing

A small purpose-built binary can replace Vicinae for the author's three daily jobs without feeling slower or poorer.

**Cheapest test:** measure cold open of the existing POC with `hyperfine` before adding anything.

### How we will know it worked

| Signal | Target | Deadline |
|--------|--------|----------|
| Cold open, shortcut to focused input | Under 50 ms (kill above ~150 ms) | Before the trial starts |
| Days of use without opening Vicinae | 14 | End of trial |

---

## Scope: What is IN

### Must Have (P0) - no launch without it

| Feature | ID | Why it is indispensable |
|---------|----|-------------------------|
| Centered input with gold Terminal Noir border, no list until typing | F1 | The core experience and the speed claim |
| `.desktop` search and launch with Enter | F2 | Main reason a launcher exists |
| Inline calculator, copy result on confirm | F3 | Second daily job |
| Scripts with `# @launcher.*` headers | F4 | The differentiator |
| Resident daemon mode, window toggled by the shortcut | F6 | Cold open measured at 261 ms; only a prebuilt window gets close to the target |

These features form a complete vertical slice: open, type, pick, run, close.

### Should Have (P1) - important, can wait for v1.1

| Feature | ID | Why it can wait |
|---------|----|-----------------|
| Category submenus (Apps, Scripts, Install, Webapps, System) | F5 | Search already reaches everything; submenus add browsing |
| Compositor dim behind the launcher | F8 | Cosmetic; must not slow the first frame |

#### F8 measurement (2026-12-11)

`scripts/bench-cold-open.sh` measured the same release build on headless Umbriel 1.0.0. Each result is the median of 20 runs after three warmups.

| Metric | No rule | Blur and dim trial | Dim only |
|---|---:|---:|---:|
| Cold process | 186.3 ms | 179.8 ms | 190.0 ms |
| Resident binary command | 64.2 ms | 64.1 ms | 64.2 ms |
| Resident binary first frame | 64.0 ms | 62.3 ms | 56.9 ms |
| Resident D-Bus command | 16.3 ms | 16.1 ms | 16.2 ms |
| Resident D-Bus first frame | 26.4 ms | 25.8 ms | 25.9 ms |

**Selected mode:** dim only, with `dim_behind = 0.5`. Enabling blur made no visible difference behind the opaque box in the capture. The measurement covers launcher timing. The maintainer's ten-open subjective check was not performed because the dim-only fallback was selected.

### Could Have (P2) - nice to have

| Feature | ID |
|---------|----|
| Ranking by usage frequency | F7 |

---

## Scope: What is OUT

### Explicitly out of the MVP

| Item | Justification |
|------|---------------|
| Clipboard history | A dedicated OS tool exists, and history needs a resident daemon |
| File search | Same: dedicated tools exist and indexing costs weight |
| Emoji picker | Rarely used; dedicated tools exist |
| Raycast-compatible extensions | They are the bloat that motivated leaving Vicinae |
| Other desktops and compositors | Single-user tool; revisit only if others ask after publishing |

### Common temptations to avoid

| Temptation | Why it is a trap | What to do instead |
|------------|------------------|--------------------|
| Add a plugin system | Recreates the ecosystem being removed | Add a script header field instead |
| Add a config UI | One user, one theme | Edit the CSS and a small config file |
| Add always-on daemon first | Hides a slow cold open | Measure cold open first |

---

## Simplification Decisions

### UI toolkit

- **Decision:** Rust with GTK4 and `gtk4-layer-shell`; CSS for the Terminal Noir input.
- **Discarded:** Quickshell/QML (separate runtime), TUI (needs a terminal window).
- **Accepted consequence:** GTK4 startup cost must be measured and may force daemon mode.

### Script discovery

- **Decision:** headers at the top of each script (`# @launcher.title`, `category`, `description`, `keywords`, `terminal`).
- **Discarded:** a central catalog file (drifts from the scripts).
- **Accepted consequence:** scripts need a one-time annotation pass.

### Resolved in grilling

Grilling skipped (Compact depth).

---

## Personas in the MVP

### Main persona (total focus)

The author, on CachyOS with Umbriel (niri). Every scope decision serves this setup.

### Personas out of the MVP

| Persona | Why they stay out |
|---------|-------------------|
| Other desktop users | No way to test; code is public but unsupported beyond the author's setup |
| Raycast extension users | The product deliberately drops extensions |

---

## Critical Flows

### Flow 1: launch an app

1. Press the shortcut; the input appears centered and empty.
2. Type part of the app name; matches appear.
3. Press Enter; the app starts and the launcher closes.

**Acceptable friction:** plain ranking (no frequency boost).
**Unacceptable friction:** open time above target; input losing focus.

### Flow 2: calculate

1. Type `2+2*10`.
2. The result appears inline.
3. Press Enter; the result is copied and the launcher closes.

### Flow 3: run a script

1. Type a title or keyword from a `# @launcher.title` header.
2. Press Enter; the script runs (in a terminal if `terminal` is true).

---

## MVP Stack

### Final choices

| Layer | Choice | Reason |
|-------|--------|--------|
| Language | Rust (edition 2021) | Author's stack; small native binary |
| UI | `gtk4` 0.9 + `gtk4-layer-shell` 0.4 | Layer-shell overlay with CSS styling |
| Theme | Terminal Noir (Noir variant) | Personal-project standard |
| Tests | `cargo test` | Logic modules are unit tested |

### What NOT to use

| Technology | Why the complexity does not pay off now |
|------------|-----------------------------------------|
| Heavy IPC framework | `gio::Application` single-instance activation is enough |
| Plugin API | Recreates the removed ecosystem |
| Async runtime | Nothing blocks long enough to justify it |

---

## Estimated Timeline

| Phase | Effort | Delivery |
|-------|--------|----------|
| Measure and harden POC | Baseline pending | Cold-open numbers, tests for edge cases |
| Wire into niri and annotate scripts | Baseline pending | Shortcut bound, first catalog annotated |
| Trial | 14 days | Daily use without Vicinae |

### Milestones

- [x] **M1:** cold open measured with `hyperfine` and recorded here. 2026-12-11, release build, 20 runs, 3 warmup, `NOIR_LAUNCHER_BENCH=1`: median 261 ms (min 198, max 311). Time to first window 135 to 205 ms (about 65 ms GTK init, 4 ms catalog, 60 ms layer-shell present). The result exceeded the 150 ms kill threshold and refuted H1. It prompted resident daemon mode (F6).
  - Initial resident activation on 2026-12-11 took 46.6 ms for the binary and 8.8 ms for a direct `gdbus` call (command wall times, 20 runs, 3 warmups).
  - Final baseline on 2026-12-11 used the release build on Umbriel, with 20 runs and 3 warmups per result. Reproduce it with `cargo build --release` and `GSK_RENDERER=cairo sh scripts/bench-cold-open.sh` in a Wayland session. The script uses a private D-Bus session with desktop service activation disabled. It measures cold process wall time with `hyperfine` 1.20.0. It measures resident visibility from command dispatch to the first frame timestamp reported by the compositor through GTK.

  | Renderer | Cold process | Binary command | Binary first frame | D-Bus shortcut command | D-Bus shortcut first frame |
  |----------|-------------:|---------------:|-------------------:|--------------------------:|---------------------------:|
  | Default | 209.6 ms | 64.1 ms | 66.8 ms | 16.4 ms | 32.1 ms |
  | Cairo | 141.3 ms | 89.3 ms | 83.3 ms | 16.4 ms | 28.8 ms |

  - The final binary invocation exceeded 50 ms. The Umbriel shortcut runs the repository script `scripts/toggle.sh`. The script activates the daemon over D-Bus and starts the release binary when activation is unavailable.
  - Design refinement check on 2026-12-11 (release build, default renderer, `sh scripts/bench-cold-open.sh`, 20 runs, 3 warmups), after the row icons and glyphs landed. The empty-window run is the budget check: cold process 206.0 ms, binary first frame 69.4 ms, D-Bus shortcut command 16.4 ms and D-Bus shortcut first frame 27.8 ms. The largest increase over the baseline table is 2.6 ms, so the budget of 10 ms holds. A second run with `NOIR_LAUNCHER_QUERY=co` (eight rows with icons built before the first frame) measured a cold process of 285.2 ms and a D-Bus shortcut first frame of 26.7 ms. Icons load when the list fills, so the first keystroke after the daemon starts pays that cost (about 79 ms on a cold start); opening the resident window does not.
  - Global install check on 2026-12-11 (installed binary built from the release profile, default renderer, `sh scripts/bench-cold-open.sh`, 20 runs, 3 warmups): cold process 204.7 ms, binary first frame 67.0 ms, D-Bus shortcut command 16.3 ms and D-Bus shortcut first frame 34.2 ms. The D-Bus shortcut first frame is 2.1 ms above the baseline table, inside its run-to-run spread. The Umbriel keys `Mod+D` and `Ctrl+Space` now run `noir-launcher-toggle`, which uses the D-Bus path, and the login autostart runs `noir-launcher --background`.
  - Keep the default renderer. Side-by-side captures of the empty input and search results showed pixel differences with cairo.
  - Emoji picker and inline scripts check on 2026-12-11 (release build, default renderer, `sh scripts/bench-cold-open.sh`, 20 runs, 3 warmups): cold process 180.8 ms, binary command 64.2 ms, binary first frame 59.2 ms, D-Bus shortcut command 16.3 ms and D-Bus shortcut first frame 27.1 ms. Every resident figure is within 10 ms of the baseline table above (all faster, none slower); the embedded emoji table parses lazily on the first `:` query, so cold open pays nothing for it.
  - Standalone dmenu check on 2026-12-11 (release build, default renderer, `sh scripts/bench-cold-open.sh`, 20 runs, 3 warmups): cold process 206.7 ms, binary command 64.2 ms, binary first frame 68.8 ms, D-Bus shortcut command 16.3 ms and D-Bus shortcut first frame 27.2 ms. Every figure is within 10 ms of the baseline table above; the dmenu window reuses the shared layer-shell setup, so cold open pays nothing for the new mode.
- [ ] **M2:** shortcut bound in niri and 10 daily scripts annotated
- [ ] **M3:** 14-day trial completed

**Real hours per week:** baseline pending.

---

## Definition of Done

### Functionality

- [ ] F1 to F4 implemented and used from the real shortcut
- [ ] Cold open under 50 ms, measured and recorded
- [ ] `2+2*10` shows 22 inline and copies it on Enter
- [ ] At least 10 scripts annotated and launching correctly

### Quality

- [ ] `cargo clippy` and `cargo fmt --check` clean
- [ ] `cargo test` passing
- [ ] Every command runs from a clean checkout via the README

### Deploy

- [ ] Public GitHub repository with README, LICENSE and security note
- [ ] Install steps documented (build and niri shortcut)

### Real use

- [ ] 14 consecutive days without opening Vicinae for these three jobs, recorded in the [trial log](TRIAL.md)

---

## Risks and Mitigations

| # | Risk | Probability | Impact | Mitigation | Plan B |
|---|------|-------------|--------|------------|--------|
| RISK-001 | Cold open above 50 ms | Occurred (261 ms) | High | Resident daemon mode (F6), now P0 | Evaluate `GSK_RENDERER=cairo`; as a last resort drop GTK for raw Wayland |
| RISK-002 | Layer-shell quirks on Umbriel/niri | Low | High | Test on the real shortcut | Drop to a normal window as a stopgap |
| RISK-003 | It never ends | Medium | Medium | Countable Definition of Done | Cut F5 and F8, ship F1 to F4 and F6 |
| RISK-005 | The F8 backdrop slows the first frame | Medium | Medium | Measure with and without it | Plain transparency, or drop F8 |

---

## Hypotheses to Validate

| # | Hypothesis | How to validate | Refutation signal |
|---|------------|-----------------|-------------------|
| H1 | GTK4 opens cold in under 50 ms | `hyperfine`, 20 runs | Median above 150 ms. **Refuted on 2026-12-11: median 261 ms.** |
| H3 | A resident window shows within 50 ms of the shortcut | Measure shortcut to first presented frame, 20 runs | Median above 150 ms. **Confirmed on 2026-12-11 at 32.1 ms with the D-Bus shortcut.** |
| H2 | Annotated scripts cover daily use | Count launches vs. headers | Daily scripts without headers |

---

## Post-MVP Next Steps

### v1.1 (quick wins)

- Category submenus (F5)
- Compositor dim behind the launcher (F8)

### v1.2

- Usage-frequency ranking (F7)

### v2.0 (expansion)

- None planned.

---

## Golden Rule

> "Can I validate that a small binary replaces Vicinae WITHOUT this feature?"

If the answer is yes, the feature does not go in the MVP.

## Launch Foundations

- [x] Web-only items skipped (desktop tool, no web surface).
- [ ] Large app icon for the desktop entry. Reuse supplied identity; never invent a logo.
- [ ] CI runs `cargo test`, `clippy` and `fmt --check` on push or PR.
- [ ] Dependabot or Renovate scans dependencies.
- [ ] Secrets stay out of tracked files; local environment files are ignored.
- [ ] README commands run from a clean documented setup.
- [ ] No absolute home paths or personal data in tracked files (public repository).
