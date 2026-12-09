# H3P

This repository contains H3P, a desktop app in Rust and Slint for configuring the QCY H3 Pro headphones over Bluetooth Low Energy (BLE), with macOS packaging. The app controls ANC, equalization, balance, keys and other settings through JieLi's RCSP protocol with QCY extensions. The project's interface and documentation are in English; Brazilian Portuguese is provided as a UI translation and in `README-ptBR.md`.

## Interface and the Slint skill

Use the `slint:slint` skill when editing or reviewing the interface and its integration with Rust. The entry point is `ui/app.slint`, compiled by `build.rs`. To check an API, consult the version resolved in `Cargo.lock` and use `search` and `fetch` from the Slint Docs.

- `ui/globals.slint` defines the contract between the interface and Rust. Controls read and edit `AppState` and send commands through `Actions`. `Prefs` holds the app preferences (language, theme and menu bar icon), saved by `src/prefs.rs`. The "System" theme comes from winit (`src/main.rs`) and the window applies the scheme to `Palette`; `ColorScheme.unknown` does not go back to the system theme.
- `ui/app.slint` assembles the sidebar and the pages in `ui/pages/`. Components live in `ui/components.slint`, colors and metrics in `ui/theme.slint` (light/dark following the system) and state-derived texts in `ui/labels.slint`. SVG icons live in `ui/icons/`.
- UI texts are written in English with `@tr()`. The PT-BR translation lives in `lang/pt_BR/LC_MESSAGES/h3p.po` and is embedded in the binary. After changing texts, run `./scripts/update-translations.sh` and translate the new entries. The menu bar menu is native and translated in `src/tray/mod.rs`.
- `src/main.rs` registers the callbacks and tracks window focus. `src/ui_bridge.rs` applies controller updates on the UI thread.
- When changing the layout, run `check_slint` with the absolute path of `ui/app.slint` and inspect the affected tab. To validate callbacks, models and synchronization, use the Rust tests or the running app.

## Connection and control state

- The window keeps the BLE session while it has focus and releases the headphones when it loses focus or closes. This lets another controller, such as the phone app, connect.
- Show the local edit immediately. A late read from the headphones must preserve the most recent choice while an edit is pending. Balance and EQ bands batch rapid changes before writing. When the operation finishes, reconcile the controls with the value read from the device.
- Keep the confirmations for operations that restart the headphones or lock the physical buttons. This includes LDAC, dual connection, spatial sound and enabling sleep mode.
- `src/controller.rs` coordinates commands, re-reads and reconnection. `src/ble/` handles transport and session. `src/protocol/` encodes and interprets frames. To change commands, consult the [reverse engineering and protocol specification](docs/reverse-engineering.md) (Part 9 is the specification and Appendix A has the test vectors).

## Development

Run from the repository root.

```bash
SLINT_LIVE_PREVIEW=1 cargo run --features slint/live-preview  # Reloads .slint files on save
cargo test                                                   # Rust tests
cargo clippy --all-targets -- -D warnings                    # Static analysis
```

Publishing a GitHub Release tagged `v` plus the `Cargo.toml` version runs `.github/workflows/release.yml`, which attaches the macOS app, the Windows installer and portable zip, and the Linux `.deb`, `.rpm` and `.tar.gz`. The packaging scripts live in `packaging/`.

To test a Rust change, restart the app with the same command. When testing BLE on macOS, focus the H3P window after saving the edit. The commands for inspecting advertisements and decoding frames are in the [README](README.md).
