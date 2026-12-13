# Omarchy Hub

[日本語](README.md) | English

A single-window settings app for Omarchy 4. It has a macOS System Settings–style sidebar and follows your Omarchy theme colors.

> **Note** Omarchy 4 (Quattro) only. This is an unofficial app and does not support Omarchy 3.x or earlier.

| Dark (Tokyo Night) | Light (Catppuccin Latte) |
|---|---|
| ![Dark](docs/screenshots/dark-en.png) | ![Light](docs/screenshots/light-en.png) |

The colors come from the Omarchy theme (`colors.toml`), so the app changes with your theme.

## Approach

Omarchy's native panels (network, Bluetooth, sound, display, power) are not reimplemented; the app just opens them. It only takes care of what is missing: things that mean editing config files.

Every change that writes settings goes through the same steps:

1. Build a plan of the change
2. Show the diff for review
3. Save a snapshot of the files before the change
4. Check that no other tool changed the files in the meantime
5. Write atomically and record it in the history

You can use "Restore to this point" in the history at any time. Writes are limited to `~/.config/omarchy`, `~/.config/hypr` and `~/.local/state/omarchy-hub`.

## Features

- **Omarchy panels** Open network / Bluetooth / sound / display / power
- **Menu bar and plugins** Bar items and layout; enable or disable plugins
- **Themes** Switch and refresh
- **Idle / lock** Time until the screensaver and the lock
- **Keybindings** List, and check for conflicts
- **Input and looks (Hyprland)** Written to a managed `omarchy-hub.lua` (hand-written config is never touched)
- **Appearance** Font size and similar
- **Default apps** Browser, editor and so on
- **Menu extensions** Add items to the Omarchy menu (only a managed block is edited)
- **Update** Run `omarchy update` and switch channels in a dedicated terminal
- **Profiles** Export and import your settings as one file (review the diff first)
- **History and restore**
- Search across all settings (`Ctrl+K`), light and dark
- **Languages** Japanese and English, switchable in the sidebar (the default follows your system language)

## Install

Build the package from source on Arch / Omarchy:

```bash
git clone https://github.com/PENKUN-0286/omarchy-hub.git
cd omarchy-hub/packaging
makepkg -si
```

Requires `rust`, `cargo`, `nodejs`, `npm` (build) and `omarchy`, `webkit2gtk-4.1`, `gtk3` (runtime).

## Development

```bash
npm ci
npm run tauri dev        # development
npm run check            # type check
npm test                 # frontend tests
cargo test               # Rust tests (crates/core)
```

Build the release binary with `cargo build --release -p omarchy-hub --features custom-protocol`. Without `custom-protocol` the binary tries to load the dev server (localhost:1420).

## Translating

The UI text lives in `src/lib/locales/en.ts`: the Japanese source text is the key and the value is the English text. To add a language, add a locale file in the same shape and register it in `src/lib/i18n.svelte.ts`. `npm test` fails if a string in the UI has no translation.

## Layout

- `crates/core` The core that reads and writes settings (plan, diff, snapshot, history)
- `src-tauri` The Tauri 2 app
- `src` The Svelte 5 + TypeScript UI
- `packaging` PKGBUILD, `.desktop`, icon
- `SPEC.md` Spec and verification results (Japanese), `docs/omarchy4-findings.md` Notes from testing on a real machine (Japanese)

## License

MIT (see `LICENSE`)
