# Omarchy 4 Phase 0 findings

Investigated on a real machine. Date: 2026-12-10. Read-only investigation; nothing under `~/.config` was modified.

## 0. Environment

| Item | Value |
|---|---|
| Omarchy package | `omarchy 4.6.0-1` (`/etc/os-release` BUILD_ID=4.6.0) |
| `/usr/share/omarchy/version` | `4.0.0.alpha` (stale; do NOT use for version detection) |
| Release channel | `omarchy channel current` -> `stable` |
| Hyprland | 0.57.2 (SPEC assumed 0.56) |
| Quickshell | 0.3.2 (Omarchy build) |
| Rust | 1.100.1 installed |
| Node | 26.13.1 installed, **npm / pnpm not installed** |
| WebKitGTK | `webkit2gtk-4.1` **not installed** (available in `extra`, 2.54.3) |

**SPEC impact:** SPEC targets 4.0.0; the machine is 4.6.0. Version detection must use `pacman -Q omarchy`
(or `omarchy version`-like CLI if one exists) rather than `/usr/share/omarchy/version`. Re-read release notes 4.0 -> 4.6 before Phase 1.

## 1. CLI (`omarchy --help`)

- `omarchy commands [--all] [--json] [--check]` prints a machine-readable command catalog (route, binary, args, examples, `requires_sudo`). Use it for the constants module instead of hard-coding guesses.
- Relevant groups: `plugin`, `bar`, `shell`, `display`, `theme`, `default`, `menu`, `channel`, `restart`, `hyprland`, `update`.

### 1.1 `omarchy plugin`
`add [git-url] [--enable] [--yes]`, `clone <source-id> [--edit]`, `disable <id>`, `enable <id> [placement]` (e.g. `--section right`),
`list [--json]`, `remove [id] [--yes]`, `update [id] [--yes]`, `validate <plugin-folder>`.

`omarchy plugin list --json` returns per plugin: `id, name, kinds[], enabled, active, canDisable, firstParty, clonedFrom`.
This is the right source for the plugin page and for the bar-widget candidate list (no need to parse manifests ourselves).
Kinds seen: `bar-widget`, `bar`, `service`, `panel`, `overlay`, `menu`.

### 1.2 `omarchy bar`
```
use <id> | reset | defaults
position [top|bottom|left|right]
background [opaque|glassy|none|cycle]
put <id> [placement]            # leaves an existing one where it is
move <id> [placement]           # --section centerBegin --index 0 / --after <id>
set <id> <key> <value> [--json] [placement]
get <id> <key>
```
**Decision candidate:** the CLI covers position/background/put/move/set/get, so the Menu Bar page should prefer the CLI (SPEC 4.1 says CLI first if sufficient).
Open: does the CLI offer `remove`? Not in help. Removal likely needs a direct `shell.json` edit.

### 1.3 Others
- `omarchy theme`: `list`, `set <name>`, `current`, `dir <name>`, `refresh`, `install <git>`, `remove`, `bg set|next|current`.
- `omarchy display text size [size|reset]`. No other `display` subcommands.
- `omarchy default browser|editor|terminal|agent|dictation [value]`. Covers the "default apps" page without touching files.
- `omarchy restart shell|hyprctl|terminal|...`.
- `omarchy shell [-q] <target> <method> [args]` (alias binary `omarchy-shell`): IPC to the running shell. `omarchy shell shell ping` -> `ok`.
- `omarchy menu [toggle|summon|close|refresh|ping] [route]`.

## 2. Config layout

### 2.1 `~/.config/omarchy/`
`shell.json` (mode 0600), `plugins/<id>/`, `themes/` (empty here), `themed/` (templates), `extensions/omarchy-menu.jsonc`, `hooks/*.d/`, `defaults/`, `branding/`, `language`.
**`shell.toml` does not exist by default**; it is an optional user override.

### 2.2 `shell.json`
- Shipped default: **`/usr/share/omarchy/config/omarchy/shell.json`** (answers SPEC 3.1 "default location"). Seed from this file.
- Top-level keys: `version` (1), `idle`, `bar`, `dock`, `plugins` (array).
- `idle`: `screensaver: 150`, `lock: 300`. **Unit looks like seconds** (150 s / 300 s are the stock Omarchy 2.5 / 5 min). Still confirm in `omarchy.idle` plugin source before treating as final.
- `bar`: `position`, `background` (`none|opaque|glassy`), `layout` with sections **`left`, `centerBegin`, `center`, `centerEnd`, `right`, `tray`** (SPEC listed only left/center/right; the real schema has more sections).
- Widget entry: `{ "id": "...", ...per-widget options }` (e.g. clock `format`, `formatAlt`, `verticalFormat`; elsewhen `cities`; power `showPercentage`).
- `dock`: `position`, `background`, `pinned`, `visibility` (user file has `visibility: hidden`). Full key list: still to read from the default file lines 80+.
- Current user file already has all default keys seeded plus customizations, consistent with "the file is the single source of truth".
- Plugin "enabled" = id is referenced anywhere in `shell.json` (see `PluginRegistry.qml` comment), not only in the `plugins` array. So enabling via CLI is safer than hand-editing.

### 2.3 `shell.toml`
- Two layers: per-theme generated `<theme>/shell.toml` (from `/usr/share/omarchy/default/themed/shell.toml.tpl`) and user override **`~/.config/omarchy/shell.toml`**; user keys win (`shell/Commons/Color.qml`). Watched by the shell, so changes apply live.
- Sections in the template: `[bar]`, `[hyprland]`, `[controls]`, `[spacing]`, `[font]`, `[popups]`, `[tooltip]`, `[notifications]`, `[launcher]`, `[menu]`, `[polkit]`, `[lock]`, `[image-picker]`. Fonts: `[font] base-size` plus optional token overrides (`caption`, `body`, `title`, `heading`, ...). Spacing: `[spacing] scale`, `scale-with-font`, token overrides.
- Colors in the template use `{{ color }}` placeholders; a user override should contain only the keys the user changes (it is a layered override, so it is NOT the "seed everything" case as with `shell.json`). Verify by reading `Color.qml` lines ~181-260 before implementing.

### 2.4 Hyprland (Lua)
`~/.config/hypr/`: `hyprland.lua`, `bindings.lua`, `monitors.lua`, `input.lua`, `looknfeel.lua`, `autostart.lua`, `.luarc.json`, plus `hyprsunset.conf`, `xdph.conf`.
- `hyprland.lua` loads defaults via `dofile(.../default/hypr/bootstrap.lua)` + `require("default.hypr.omarchy")`, then user modules via `require("hypr.monitors")`, `hypr.input`, `hypr.bindings`, `hypr.looknfeel`, `hypr.autostart`, then `default.hypr.toggles`.
  **Answers the SPEC question: use `require("hypr.<name>")`.** `omarchy-hub.lua` -> add one line `require("hypr.omarchy-hub")` (module path `hypr.omarchy-hub`; check that a hyphen is fine for `require`, otherwise name it `omarchy_hub.lua`).
- Hyprland reload is automatic for `hypr.*` modules (bootstrap `reload_prefixes`); manual: `omarchy restart hyprctl`.
- Binding API: `o.bind(keys, description, action[, opts])`, where action is a shell string or a table `{ launch=..., panel=..., ipc=..., menu=..., tui=..., webapp=... }`; `o.rebind`, `o.bind_hold`, `o.bind_toggle`, `hl.unbind(keys)`. Defaults live in `/usr/share/omarchy/default/hypr/bindings/*.lua`.
  Override flow: `hl.unbind(keys)` then `o.bind(...)`. Global switches: `omarchy_default_bindings = false`, `omarchy_preinstalled_bindings = false` (set in `hyprland.lua`).
- **Monitors**: the Display panel saves per-monitor choices in `~/.local/state/omarchy/monitors/settings` (file absent here) and these **win over `monitors.lua`** unless `omarchy_monitor_panel_settings = false`. A Lua monitor editor in this app would conflict with the panel -> reinforce the hub approach (open the panel, do not edit).
- Existing user Lua has hand-written content (`monitors.lua`, `input.lua`, etc.), supporting the SPEC rule "managed file only, read-only for everything else".

### 2.5 State: `~/.local/state/omarchy/`
`current/{theme,theme.name,background,...}`, `settings/`, `toggles/`, `monitors/`, etc. Not for writing; read `current/theme.name` for the active theme.

## 3. Themes

- Built-in themes: `/usr/share/omarchy/themes/<slug>/` (slug is kebab-case, e.g. `tokyo-night`); user themes: `~/.config/omarchy/themes/<name>/` (empty on this machine). `omarchy theme dir <name>` resolves, preferring user copies. `omarchy theme current` prints the display name (`Tokyo Night`).
- **`colors.toml` has 24 keys, flat (no tables)**: `mode` ("dark"/"light") plus
  `accent, selection, muted`, `background, dark_background, darker_background, lighter_background`,
  `foreground, dark_foreground, light_foreground, bright_foreground`,
  `red, yellow, orange, green, cyan, blue, magenta, brown`,
  `bright_red, bright_yellow, bright_green, bright_cyan, bright_blue, bright_magenta`.
  That is 23 colors + `mode`. SPEC's "24 colors" is slightly off: 23 colors + 1 mode key. Treat unknown keys as preserved.
- Built-in themes are under `/usr/share` (read-only for us). Editing "an existing theme's colors.toml" (SPEC Phase 1) therefore means **clone to `~/.config/omarchy/themes/<name>/` first**, then edit there. Apply with `omarchy theme set <name>` (regenerates app configs) / `omarchy theme refresh`.
- Themes may ship `shell.toml` (replaces generated one) and `shell.lock.toml`.

## 4. Native panels & IPC

- Panels are opened through the shell IPC: `omarchy-shell shell toggle <panel-id>`. Binding table:

| Page | Panel id | Default key |
|---|---|---|
| Audio | `omarchy.audio` | SUPER+CTRL+A |
| Bluetooth | `omarchy.bluetooth` | SUPER+CTRL+B |
| Display | `omarchy.monitor` | SUPER+CTRL+D |
| Network | `omarchy.network` | SUPER+CTRL+N (not W as in the SPEC) |
| Power | `omarchy.power` | SUPER+CTRL+P |

  Also `omarchy.clock` (calendar), `omarchy.elsewhen`, `omarchy.agents`. There is `togglePanelAt <section> <index>`.
- Command to run from the app: `omarchy-shell shell toggle omarchy.network` (derived from `helpers.lua`; verify live from a normal session before relying on it. A bare probe with the wrong form returned "Function not found").
- Summary state for the hub cards: use CLI (`omarchy network`, `omarchy bluetooth`, `omarchy audio`, `omarchy power*`; need `--help` of each) rather than D-Bus, at least in MVP.

## 5. Plugins

- Manifest (`<user>.pomodoro/manifest.json`): `schemaVersion: 1`, `id`, `name`, `version`, `author`, `description`, `kinds[]`, `entryPoints{barWidget,...}`, `barWidget{displayName, description, category, allowMultiple, defaultSection}`.
- Full `entryPoints` key list: still unknown. Validate with `omarchy plugin validate <dir>`; the schema file was not found on disk.
- Enable/disable state is stored inside `shell.json` (reference by id), not a separate file -> use `omarchy plugin enable|disable`.
- Exclusive `kinds: bar` is exposed by `omarchy bar use <id>` / `omarchy bar reset`.

## 6. Tauri feasibility

- Installed by the user: `webkit2gtk-4.1` 2.54.3, `npm`. Note: `npm` resolves to the mise-managed Node (`~/.local/share/mise/...`, npm 11.20) ahead of `/usr/bin/npm` (12.2.3). `xdotool` is not needed by Tauri 2.
- **Probe result (2026-12-10): works.** A minimal Tauri 2 app (static HTML, no Vite; `npx tauri dev`, `@tauri-apps/cli` as a local npm dependency, no `cargo tauri` installed) built in 2m09s cold (405 crates) and opened under Hyprland 0.57.2:
  - Native Wayland (`xwayland: false`), tiled like any other window (941x1030 on a 1920x1080 panel with the bar reserving 26 px).
  - Window class and title are `probe` (from `productName`); set a real app id for the hub so Hyprland window rules can target it.
  - No client-side decoration visible in the screenshot (content starts at the window edge); no GTK titlebar problems.
  - Fonts: `font-family: system-ui` rendered Latin and Japanese text correctly.
  - `devicePixelRatio=1` (monitor scale is 1, `GDK_SCALE=1`). **HiDPI (scale 1.5/2) not tested**; this machine has only the 1920x1080 panel. Re-check when a scaled monitor is available.
  - Not tested: Wayland `GDK_BACKEND` unset behavior, theme-following via `colors.toml`, and idle/GPU usage.
- Conclusion: Tauri on Omarchy 4 is viable. The Quickshell/Qt alternatives stay unnecessary unless the HiDPI check fails.
- Note: for a bundled-with-Omarchy app, a Quickshell-native approach and a Qt app (`omarchy-make-app` skill: C++/Qt Quick) are what Omarchy itself uses. The SPEC already decided against Quickshell; revisit only if the WebKitGTK test fails.

## 7. Second pass (2026-12-10)

### Confirmed
- **`idle` unit is seconds.** `plugins/services/idle/Service.qml` reads `idle.screensaver` / `idle.lock` as `*TimeoutSeconds`; a value `<= 0` disables that timer. Defaults 150 / 300.
- **`dock` default keys** (`/usr/share/omarchy/config/omarchy/shell.json`): `position` ("bottom"), `background` ("auto"), `pinned` (array of app ids), plus `visibility` (seen in the user file: "hidden"). Full allowed values for `visibility` not yet read.
- **`shell.toml` is a layered override, not "seed everything".** `Color.qml`: theme `shell.toml` is the base, `~/.config/omarchy/shell.toml` is merged on top (user keys win) and is watched live. `omarchy display text size` itself writes `[font] base-size` there. So the app writes only the keys the user changed.
  - The shell's TOML parser is a **line-based regex, not real TOML**: it supports `[section]`, `key = "string"`, bare numbers, bare 2-4 number width lists, bare role names, inline `#` comments. No arrays, no multi-line, no inline tables, section names `[A-Za-z0-9_-]`. The app must write only that subset. Reading with `toml_edit` is fine; writing must stay inside the subset (and must preserve user comments).
- **Plugin manifest.** Across the 36 first-party manifests the top-level keys are `schemaVersion, id, name, version, author, license, description, kinds, activation, entryPoints, barWidget, keepLoaded, omarchy`. `entryPoints` keys: `barWidget`, `service`, `bar`, `overlay`, `panel`, `menu` (match the `kinds` values). `barWidget` object: `displayName, description, category, allowMultiple, defaultSection`. The JSON schema file is not shipped; `omarchy plugin validate <dir>` is the validator.
- **Lua `require` with a hyphen works** (`require("hypr.omarchy-hub")` loads `hypr/omarchy-hub.lua` in plain Lua 5.x). Not tested inside Hyprland itself; if Hyprland's loader differs, fall back to `omarchy_hub.lua`.
- **`omarchy update [-y]`** (alias `omarchy up`); `omarchy update analyze logs [start byte]` checks the update log for known failures. No flag to only check for updates; the bar widget `omarchy.system-update` shows availability (source not yet read). Channel: `omarchy channel current|set <stable|rc|edge|dev>`.

### Hub card status sources (all read-only, worked here)
| Card | Command | Output |
|---|---|---|
| Network | `omarchy network status` | tab-separated `wifi<TAB>SSID<TAB>signal<TAB>freq`; `--verbose` available; `omarchy network ethernet status --json` |
| Bluetooth | `omarchy bluetooth status --json` | `available, powered, controller{...}, devices` |
| Display | `omarchy monitor state` | JSON array: name, size, refreshRate, scale, enabled, availableModes, brightness |
| Power | `omarchy powerprofiles list --active-state` | `power-saver 0 / balanced 0 / performance 1`; battery: `omarchy battery status`, `omarchy battery limit status` |
| Audio | `wpctl status` (PipeWire) | no `omarchy audio` status subcommand for output volume; `omarchy-audio-output-volume` binary exists (args unchecked) |

Write-side commands also exist (`omarchy network band|ethernet ...`, `omarchy bluetooth on|off|toggle`, `omarchy hyprland monitor resolution|scaling|rotate`, `omarchy battery limit ...`), but the SPEC keeps these cards as summary + "open panel".

### Release notes 4.0.x -> 4.6.0 (upstream repo is `omacom/omarchy`, not `basecamp`)
- 4.6.0 (latest, 4 weeks after 4.5.0): **display panel rebuilt around a draggable monitor map**, dock on every workspace with configurable visibility, transparent menu bar by default for new installs, floating Omarchy titlebars (package `omarchy-hyprland-titlebars`), icon sets, Region setup, local models in the agents panel, battery panel additions.
- Impact: (a) the Display card should stay a pure launcher (monitor layout is now a first-class panel feature); (b) `dock` is a real `shell.json` section and deserves a page or at least a "preserve" test; (c) the app window should work with floating titlebars (check whether the titlebar plugin decorates the Tauri window, class name matters); (d) fast release cadence confirms keeping all paths/commands in `paths.rs`.
- The 4.5.0 notes (https://omarchy.org/news/2026/11/omarchy-4-5/) and 4.0.x point releases were not read in detail.

## 8. Still open
- [ ] `dock.visibility` allowed values; `omarchy.system-update` data source.
- [x] `omarchy-shell shell toggle omarchy.network` verified: exit 0, toggles the panel (run twice to close). It reads `$OMARCHY_PATH/shell/shell.qml`, so a child process started with `OMARCHY_PATH` pointing at fixtures fails with exit 1.
- [ ] Does the CLI have a widget remove/`omarchy bar` equivalent? (not in help; likely direct `shell.json` edit)
- [ ] HiDPI (scale > 1) Tauri check; interaction with Omarchy floating titlebars.
- [ ] 4.5.0 and 4.0.x release notes read-through.

## 9. Phase 1 UI verification (2026-12-10, real Tauri app on this machine)

Run against a fake `$HOME` built from `fixtures/`; the real `~/.config/omarchy/shell.json` md5 was identical before and after.

Verified by driving the real window with `wtype` + `grim`:
- Version gate shows "Omarchy 4.6.0-1" (from `pacman -Q omarchy`); colors follow the active theme.
- `Ctrl+K` palette: focus, Japanese input, filtering, Enter to navigate.
- Hub cards: Power shows real output of `omarchy powerprofiles list --active-state`; Network status shows real output; "open panel" works in a normal environment.
- Idle page: reads values; keyboard-only edit, diff review and apply; unknown keys untouched; history entry created.
- Drift: external edit gives "modified outside the app" with adopt / overwrite / cancel; adopt clears it; a refused apply wrote nothing.
- History: restore is byte-identical to the snapshot (`cmp`), and the restore itself is recorded as a new entry.

Bugs found and fixed:
1. After the palette closed or a pressed button was removed, focus dropped to `<body>`, so Tab started in the sidebar (11 stops before the form). `main` now takes focus on navigation and ChangePanel refocuses Review/Apply.
2. The customized-file notice was English in a Japanese UI.
3. Panel-open errors only said "exit status: 1"; they now include stderr.

Second visual pass (same day):
- All five hub cards checked on screen. The first version showed raw command output (Bluetooth JSON cut off on one line, Display with stray lines), so each card now parses its command into labelled rows (`panels::summary`, unit-tested). Audio uses `wpctl get-volume @DEFAULT_AUDIO_SINK@`.
- Failure path checked by putting a failing `wpctl` first in `PATH`: the card shows the command's stderr in red instead of a blank card.
- Bug fixed: an empty `omarchy network status` (no connection) produced an empty "raw" row; it now reads "no connection".
- Contrast: theme `muted` measured 2.35:1 on cards; secondary text now uses 70% foreground mix (4.95:1). `color-scheme` follows the theme's `mode`, which fixed a white, unreadable `<select>`.
- Bar page: select changed with the keyboard, diff shown, focus lands on Apply.

Mouse pass (same day, `cua-driver` + `hyprctl`):
- Mouse-only run through: sidebar click, three-click select in number inputs, typing, "review changes" (hover state visible), Apply (file written, history entry created), History "restore" (byte-identical to the snapshot), opening the palette by clicking the search box and choosing an entry by click.
- The real `~/.config/omarchy/shell.json` md5 was unchanged throughout.

How the GUI was driven on this machine (reusable):
- `cua-driver` cannot see native-Wayland windows (`wayland_enabled: false`) and its background pointer needs a uinput device that it could not create. Launching the app with `GDK_BACKEND=x11` makes it an XWayland window the driver can target.
- XTEST clicks only land if Hyprland's own cursor is over the window, so move it first: `hyprctl dispatch 'hl.dsp.cursor.move({ x = X, y = Y })'` (Hyprland 0.57 dispatch is Lua), then `click` with `delivery_mode: "foreground"`. Window origin + local coordinates = screen coordinates.
- Read the window once with `max_image_dimension: 0` first, otherwise the driver rejects the click (no screenshot frame) and scales coordinates.
- `wtype` garbles digits under XWayland (typed "30" gave "1"); use the driver's `type_text` there. Under native Wayland `wtype` is fine.
- The app has no AT-SPI tree (`NO_AT_BRIDGE=1` in this environment), so pixel clicks only.

Dev-server pitfall (not a product bug): right after `vite` starts, the first request for a component's style can return the raw `.svelte` source as CSS, which swallowed the `.layout` rule and made the sidebar full width. `npm run build` output was correct. Starting vite, requesting the components once, then launching the app avoids it. Starting vite while the old one still holds port 1420 silently leaves nothing running.

Drag and drop + HiDPI pass (same day):
- Menu bar page now edits `bar.layout` (HTML5 drag and drop, Alt+arrows, Delete, add from `omarchy plugin list --json`). The Tauri window needs `dragDropEnabled: false` or the webview swallows HTML5 DnD.
- Real-mouse DnD works under XWayland with `cua-driver drag` only after the Hyprland cursor is placed on the item first (otherwise it selects text). A drag from 左 to 中央 then review and Apply wrote `center:[{id:omarchy.menu}]`, `left:[]`, kept unknown keys, and created a history entry.
- HiDPI: with `eDP-1` at scale 1.5 (native Wayland, 621x670 logical window) text is crisp and the layout holds, which also covers a narrow width. Scale was changed with `hyprctl dispatch 'hl.monitor({ output = "eDP-1", mode = "preferred", position = "auto", scale = 1 })'` (the call prints an error but applies) and restored to 1 (1920x1080@144, 0x0) afterwards.

Light theme (catppuccin-latte `colors.toml` placed in the fake HOME's `current/theme/`): home, palette, menu bar, idle page and diff all follow the theme (`color-scheme` switches, text readable, focus ring visible). Minor: number-input spinners stay white boxes, and diff +/- lines are not colored in either theme.

Still not verified: other light themes (e.g. `white`), drag-and-drop under native Wayland by a real pointer (only XWayland).

## Plugins page (same day)
- `omarchy plugin enable|disable <id>` calls `omarchy-shell shell enablePlugin`, i.e. it talks to the **running shell by IPC**, so a fake `$HOME` does not isolate it: testing it for real would change the user's live config. The page was tested with a PATH shim `omarchy` that handles enable/disable by editing the fake HOME's `shell.json` and forwards everything else (the list is the real, read-only one).
- Core: `Hub::with_external_change` snapshots `shell.json`, runs the CLI, adopts the result as the new baseline (no false drift), and keeps no history entry when nothing changed or the CLI failed. `plugins::set_enabled` validates the id (`[A-Za-z0-9._-]`) and refuses `canDisable: false`.
- Verified in the app (light theme, shim): list of 46 with kind/user/cloned tags, "Bar" greyed out as not disableable, Space toggles, `plugins` array written, history entry `plugin enable omarchy.active-window`. Real `shell.json` md5 unchanged.
- Real CLI check (with the user's go-ahead, on the real config, `omarchy.camera`, backed up first): enabling from the page ran `omarchy plugin enable`, the CLI also added the widget to `bar.layout`, a history entry `plugin enable omarchy.camera` was recorded and the plugin list showed it enabled. Disabling from the page restored `shell.json` byte-identical to the backup, and `plugin disable omarchy.camera` was recorded. No drift was reported between the two calls.
- Note: `enable` places the widget on the bar by itself; the Menu bar page picks that up on its next load.

## Themes page (same day)
- Core `themes`: list (user themes shadow built-in ones, as the CLI does), get, `plan_edit` (user themes only, known keys only, `#rrggbb` only, mode dark/light), `plan_clone` (copies `colors.toml` and other small text files, skips images/video and the `hardware` marker), `activate` = `omarchy theme set`, `refresh` = `omarchy theme refresh`. `Hub::apply_all` writes a clone as one history entry that restores to "nothing".
- Verified in the app (fake HOME, XWayland + mouse, light theme): cloned `anduril-bluechip`, edited `accent` by typing a hex (swatch follows), diff shows exactly that line, applied; the copy differs from the built-in only in `accent`; history has `clone ...` and `theme ...` entries; `/usr/share` untouched; real config md5 unchanged.
- `theme set` and `refresh` were NOT run for real (they restart/retint desktop apps and may prompt for sudo); the page offers them behind explicit buttons. Cloned themes have no wallpapers.

## Phase 1 remainder (same day)
- `omarchy bar background` also runs `sync_glass` (compositor blur) and `omarchy bar use` switches `bar.id`, so the app calls the CLI for those two (snapshot first, no dry-run diff) and edits `bar.position` / `bar.layout` directly (dry run, diff, history). The widget editor writes whole widget objects (`Edits.bar_widgets`) so options such as the clock `format` can be edited and travel with the widget.
- Source jump: `omarchy-launch-editor <file>`; only `shell.json` and a theme's `colors.toml` can be opened.
- History restore now removes the empty folder a clone created (the CLI lists any folder under `themes/` as a theme).
- Keyboard-only pass (fake HOME, shimmed CLI): bar page (Alt+Down move, Enter options, add option, review, apply, Delete, background via CLI, open source), history scope filter, theme clone/edit/review/apply. WebKitGTK does not put `<input type=color>` in the Tab order; the hex inputs cover it. `wtype -M shift -k Tab` was unreliable here; counting forward Tabs from a fresh page works.
- Real `shell.json` md5 unchanged; `~/.config/omarchy/themes` empty; monitor scale 1.
