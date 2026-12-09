![H3P sound settings](docs/screenshot.png)

# H3P

🇧🇷 [Leia em português](README-ptBR.md)

**H3P** is a desktop app, in Rust and [Slint](https://slint.dev), for configuring the **QCY H3 Pro** headphones over Bluetooth Low Energy (BLE), without
the official QCY app. It speaks JieLi's RCSP protocol (AC697x chip) with QCY's extensions, discovered through reverse
engineering and documented in [docs/reverse-engineering.md](docs/reverse-engineering.md).

> Independent project, **not affiliated with QCY or JieLi**. It was made for a single model (QCY H3 Pro, firmware 2.4.0).
> Use at your own risk: the app writes settings to the headphones' memory.

## What it does

| Tab / location | Function                                                                                                                                                                               |
| -------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **ANC**        | Mode (normal, transparency, noise cancellation, adaptive) and level (noise, travel, indoor)                                                                                            |
| **EQ**         | Headphone presets (Default, Popular, Heavy Bass, Rock, Soft, Classical, Spatial Sound) and a manual 10-band EQ (−8…+8 dB), with the master gain computed the way the official app does |
| **Keys**       | Remaps the keys: volume −/+ (single press and hold) and multifunction (1 to 4 presses and hold)                                                                                        |
| **General**    | Game mode, left/right balance, BLE name, prompt volume, power off after disconnect, scheduled power off, prompt language                                                               |
| **Advanced ⚠** | LDAC, dual connection and sleep mode (all ask for confirmation)                                                                                                                        |
| **Tray icon**  | Switches the ANC mode without opening the window (menu bar on macOS, notification area on Windows and Linux)                                                                           |

It also shows the battery level and follows changes made with the headphones' physical button (ANC and game mode).

### Operations that ask for confirmation

LDAC, dual connection and Spatial Sound **restart the headphones** (they come back in 10–20 s and the app reconnects). Sleep mode
**locks all buttons**, including the power button. The way out is to disable it in the app or plug in the charging cable and unplug it.

### What it deliberately does not do

Firmware update (OTA), factory reset, restore defaults and clearing pairings. These operations can brick the headphones,
and none of them is needed to configure them.

## Supported systems

| System                                          | Release file                                               | Status                                                    |
| ----------------------------------------------- | ---------------------------------------------------------- | --------------------------------------------------------- |
| **macOS** 11 or newer (Apple silicon and Intel) | `H3P-<version>-macos-universal.dmg`                        | Developed and tested with the real headphones             |
| **Windows** 10 or newer, 64-bit                 | `H3P-<version>-windows-x64-setup.exe` and `…-portable.zip` | Built and packaged. **Not tested** with the headphones    |
| **Linux** x86_64 and aarch64                    | `.deb`, `.rpm` and `.tar.gz`                               | Built on Ubuntu 22.04. **Not tested** with the headphones |

The Linux packages run on Ubuntu 22.04 or newer, Debian 12 or newer, Fedora 36 or newer, and current Arch (from the `.tar.gz`).
Requirements: Bluetooth with BLE support. On macOS, the app needs permission under System Settings → Privacy & Security →
Bluetooth. Without it, the app shows "no Bluetooth access" after 10 s.

## Install

Download the files from the GitHub release. Publishing a release builds them and attaches them; the assets show up when the
Release workflow finishes.

**macOS.** Open the `.dmg` and drag `H3P.app` to Applications. The app is signed ad hoc and is not notarized, so the first
launch is confirmed from the context menu (Open), or afterwards under Privacy & Security → Open Anyway.

**Windows.** Run the setup exe, or unzip the portable zip and run `h3p.exe`. SmartScreen warns because the exe is not
signed with a Microsoft certificate: More info → Run anyway. The portable zip needs no installer and no extra runtime.

**Linux.** On Debian, Ubuntu and derivatives:

```bash
sudo apt install ./h3p_<version>-1_<arch>.deb
```

On Fedora:

```bash
sudo dnf install ./h3p-<version>-1.<arch>.rpm
```

`<arch>` is `amd64` / `x86_64` or `arm64` / `aarch64`. The package installs `h3p` and pulls in BlueZ plus the desktop
libraries. For Arch and other distributions, unpack the `.tar.gz` and run `./h3p` after installing BlueZ (`bluez`),
D-Bus, Wayland, fontconfig, libxkbcommon, the X11 client libraries and libglvnd. The tray icon uses StatusNotifierItem
(KDE has it; GNOME usually needs the AppIndicator extension).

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
