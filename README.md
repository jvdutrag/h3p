![H3P sound settings](docs/screenshot.png)

# H3P

🇧🇷 [Leia em português](README-ptBR.md)

**H3P** is a desktop app, in Rust and [Slint](https://slint.dev), for configuring the **QCY H3 Pro** headphones over Bluetooth Low Energy (BLE), without
the official QCY app. It speaks JieLi's RCSP protocol (AC697x chip) with QCY's extensions, discovered through reverse
engineering and documented in [docs/reverse-engineering.md](docs/reverse-engineering.md).

> Independent project, **not affiliated with QCY or JieLi**. It was made for a single model (QCY H3 Pro, firmware 2.4.0).
> Use at your own risk: the app writes settings to the headphones' memory.

## Install

Download the file for your system from the [latest release](../../releases/latest).

| System                                     | File                                                      | Tested with the headphones |
| ------------------------------------------ | --------------------------------------------------------- | :------------------------: |
| 🍎 **macOS** 11+ (Apple silicon and Intel) | `H3P-<version>-macos-universal.dmg`                       |             ✅             |
| 🪟 **Windows** 10+ 64-bit                  | `H3P-<version>-windows-x64-setup.exe` or `…-portable.zip` |       ⚠️ Not tested        |
| 🐧 **Linux** x86_64 / aarch64              | `.deb`, `.rpm` or `.tar.gz`                               |       ⚠️ Not tested        |

- **macOS:** open the `.dmg` and drag `H3P.app` to Applications. The app is not notarized: on first launch, right-click → **Open** (or System Settings → Privacy & Security → **Open Anyway**). Allow Bluetooth access when asked.
- **Windows:** run the setup, or unzip the portable zip and run `h3p.exe`. If SmartScreen warns: **More info → Run anyway**.
- **Linux:** `sudo apt install ./h3p_<version>-1_<arch>.deb` (Debian/Ubuntu) or `sudo dnf install ./h3p-<version>-1.<arch>.rpm` (Fedora). On Arch and others, unpack the `.tar.gz`, install `bluez` and run `./h3p`.

Requires Bluetooth with BLE. Linux packages target Ubuntu 22.04+, Debian 12+ and Fedora 36+. The tray icon on GNOME needs the AppIndicator extension.

## What it does

| Page                 | Feature                                                                           | Supported |
| -------------------- | --------------------------------------------------------------------------------- | :-------: |
| 🎧 **Sound**         | Listening mode: noise cancellation, transparency, off                             |    ✅     |
|                      | Noise cancellation type: adaptive, noisy places, commute, indoors, wind reduction |    ✅     |
|                      | Cancellation intensity (low, medium, high)                                        |    ✅     |
|                      | Game mode (low latency)                                                           |    ✅     |
| 🎚️ **Equalizer**     | Presets: Default, Popular, Heavy Bass, Rock, Soft, Classical, Spatial Sound       |    ✅     |
|                      | Custom 10-band EQ (−8…+8 dB) with master gain                                     |    ✅     |
| 🕹️ **Controls**      | Remap the multifunction, volume + and volume − buttons                            |    ✅     |
| ⚙️ **Settings**      | Left/right balance                                                                |    ✅     |
|                      | Voice prompt volume and language (English, Chinese)                               |    ✅     |
|                      | Auto power off and sleep timer                                                    |    ✅     |
|                      | Headset name (BLE)                                                                |    ✅     |
|                      | Battery, firmware and Bluetooth address                                           |    ✅     |
| ⚠️ **Advanced**      | LDAC high-resolution audio 🔄                                                     |    ✅     |
|                      | Dual connection 🔄                                                                |    ✅     |
|                      | Sleep mode 🔒                                                                     |    ✅     |
| 🖥️ **App**           | Menu bar / system tray to switch the listening mode                               |    ✅     |
|                      | Language (English, Português), light/dark theme                                   |    ✅     |
|                      | Follows changes made with the headset buttons                                     |    ✅     |
| 🚫 **Not supported** | Firmware update (OTA)                                                             |    ❌     |
|                      | Factory reset / restore defaults                                                  |    ❌     |
|                      | Clearing pairings                                                                 |    ❌     |

🔄 Restarts the headphones (they come back in 10–20 s and the app reconnects). Spatial Sound also restarts them.
🔒 Locks every button, including power. Turn it off in the app, or plug in and unplug the charging cable.
All of these ask for confirmation. The ❌ items are left out on purpose: they can brick the headphones and are not needed to configure them.

## Releases

Create and publish a GitHub Release whose tag is `v` plus the version in `Cargo.toml` (this tree is `v0.1.0`). That runs
[`.github/workflows/release.yml`](.github/workflows/release.yml), which compiles every artifact above and attaches it to the
release. A draft does not start the build. The workflow can also be run by hand from the Actions tab; that run stores the
files as artifacts and does not publish a release.

## How the app uses Bluetooth

- **The window only holds the connection while it has focus.** When it loses focus or closes, it releases the headphones. They accept one
  BLE controller at a time, so this lets the phone app connect. While this app is connected, the phone cannot.
- Audio (Classic Bluetooth) is independent: the headphones keep playing on any device while the app configures them over BLE.
- If the headphones do not show up, close the QCY app on the phone and check that they are on.
- An idle BLE connection caused a slight crackle on the right side of the unit tested. That is why the app does not stay connected in the background.
- The screen shows your edit right away. If a read from the headphones arrives late, it does not undo your most recent choice. Balance and
  EQ bands batch rapid changes before writing and, when done, the screen is reconciled with the value read from the headphones.

## Diagnostic command line

```bash
cargo run -- --scan                      # scans for 10 s and shows battery and MAC from the advertisement
cargo run -- --frames                    # prints the generated frames and TLVs (JSON)
cargo run -- --parse <hex> [--chunks N]  # decodes whole frames or frames reassembled from N chunks
RUST_LOG=h3p=debug cargo run             # shows TX/RX on stderr
QCY_CHUNK=1 cargo run                    # limits each write to 20 bytes (diagnostics)
```

## Code layout

```
src/protocol/       frame encoding and decoding, TLVs, EQ and keys (pure, no I/O)
src/ble/            BLE transport and session (btleplug)
src/controller.rs   commands, re-reads and reconnection
src/tray/           tray icon (macOS, Windows, Linux)
src/ui_bridge.rs    applies controller updates on the UI thread
ui/                 Slint interface (app.slint, globals.slint, pages/, components.slint)
lang/               translations (.po) embedded in the binary
docs/               reverse engineering and protocol specification
packaging/          release bundles built by GitHub Actions
.github/workflows/  release workflow
scripts/            translation catalog update
```

Building from source needs Rust 1.85 or newer (`cargo run --release` opens the app). On Linux, install `pkg-config`,
`libdbus-1-dev`, `libwayland-dev`, `libfontconfig1-dev` and `libxkbcommon-dev`. On macOS, a build started from the
terminal needs the Bluetooth permission on that terminal.

To develop the interface with reload on save, and to validate the code:

```bash
SLINT_LIVE_PREVIEW=1 cargo run --features slint/live-preview
cargo test
cargo clippy --all-targets -- -D warnings
```

## Protocol documentation

Everything discovered about the headphones is in [docs/reverse-engineering.md](docs/reverse-engineering.md): hardware
identification, GATT, frame format, command table, events, the specification for implementing a client on any
platform (Part 9) and test vectors with bytes validated on the headphones (Appendix A). It is also useful for anyone who wants to support
other QCY models with a JieLi chip.

## License

GPL-3.0-only, as per `Cargo.toml`.
