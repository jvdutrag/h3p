# Reverse engineering — QCY H3 Pro

Record of the reverse engineering of the **QCY H3 Pro** headphones: how QCY's official app talks to them, how that was
confirmed on the device, and the bytes of each function. This document describes what has **already been done and verified**.
It exists so that anyone, or another agent, can build their own client on any platform
(Android, iOS, Windows, Linux, Web…) without redoing the research and without depending on the official app.

## Research scope

| Item | Value |
| --- | --- |
| Device | QCY H3 Pro (over-ear headset with ANC), QCY model `0x4177`, firmware 2.4.0 |
| Chip | JieLi AC697x |
| Official app analyzed | Android `com.qcymall.googleearphonesetup` 4.0.7 (build 720). The iPhone app was used only for comparison |
| Host used in tests | macOS (Python/bleak, CoreBluetooth and IOBluetooth) |
| Period | 2026-12-08 and 2026-12-09 |

**Only macOS was tested.** The notes for other platforms (Part 9 §13) come from each API's documentation and from the
protocol's behavior, not from testing on those platforms.

## What was confirmed

- The headphones are configured over **BLE (GATT)**, not Classic Bluetooth. The service is `0000A002-…`, with write-without-response on
  characteristic `0001` and notify on `0002`.
- **JieLi's RCSP** (`FE DC BA … EF`) runs on top of GATT. QCY adds its own TLVs inside the
  custom command `0xFF`.
- **There is no authentication or BLE pairing.** The headphones answer any host, even with audio connected to another device.
- **All functions of the official app were mapped and tested on the headphones**: ANC, preset and manual EQ, spatial audio, keys,
  balance, game mode, sleep mode, name, LDAC, dual connection, prompt volume, timers and language. Each test read the value,
  wrote, re-read to confirm and restored the original. The settings persist after power cycling.
- The headphones **notify on their own** when ANC or game mode change through the physical button.
- Some commands **restart the headphones** (LDAC, dual connection, spatial audio) and sleep mode **locks all buttons**.
- The headphones accept **one controller at a time**, over BLE or SPP. With a host connected, the phone app cannot connect.
- The same protocol works over **SPP (RFCOMM 1)** when Classic audio is on the host.
- An idle BLE connection came with an audible crackle on the right side of the unit tested (Part 8 §6).

## What was not done

- OTA (firmware update): requires the cipher in `libjl_auth.so` and can brick the headphones.
- Factory reset, restore defaults and clear pairings: destructive, and nothing in the configuration needs them.
- Holding the multifunction button long enough to power the headphones off.
- Other QCY models with a JieLi chip. They probably use the same transport and framing, but were not tested.

## How to read this document

| If you want to… | Read |
| --- | --- |
| Implement a client | [Part 9](#part-9) (consolidated specification), then [Part 6](#part-6) for each function and [Appendix A](#appendix-a--test-vectors) to validate the bytes |
| Know how the research was conducted | [How the reverse engineering was done](#how-the-reverse-engineering-was-done) |
| Check the evidence for a finding | Parts 1–4 (hardware, SDP, BLE, protocol), [Part 7](#part-7) (APK) and [Part 8](#part-8) (events and coexistence) |

| Part | Contents |
| --- | --- |
| [1](#part-1) | Device identification and BLE advertisement decoding |
| [2](#part-2) | Classic Bluetooth services (SDP) and the SPP |
| [3](#part-3) | BLE/GATT transport |
| [4](#part-4) | RCSP frame and QCY TLV format |
| [5](#part-5) | Recommendations derived from the findings and questions investigated |
| [6](#part-6) | Command table by function |
| [7](#part-7) | Analysis of the official app's APK |
| [8](#part-8) | Unsolicited events, synchronization, coexistence with other apps and persistence |
| [9](#part-9) | Implementation specification for any platform |
| [A](#appendix-a--test-vectors) | Test vectors with validated bytes |

The raw research material (captures, APK, scripts) is not distributed. The findings that depended on it are transcribed here.
The repository also includes a Rust client (`src/protocol/`, `src/ble/`) that implements this specification.

Legend used throughout the document:

- **[OBS]** observed on the headphones (the author's raw captures are not distributed; the result is transcribed)
- **[APK]** read in the decompiled code of QCY's official app (the APK is not redistributed; Part 7 identifies it)
- **[INF]** inference, not confirmed by testing
- **[?]** not investigated or open

## How the reverse engineering was done

Method, in the order it was applied. Use it to repeat the research on another model or to check a finding.

1. **Identify the hardware (Part 1, Part 2).** `system_profiler SPBluetoothDataType` and an SDP query
   (`IOBluetoothDevice.performSDPQuery`) on macOS gave the name, address, Device ID (VID/PID/version) and the Classic
   services. The only generic data channel was the SPP (`JL_SPP`, RFCOMM 1).
2. **Scan and enumerate BLE (Part 3).** A BLE scan (Python/bleak and native CoreBluetooth) showed the name
   `<name>-APP`, the service UUID `0xFEE8` and the manufacturer data of company `0x521C`. Enumerating GATT revealed the
   `A002` service with characteristics `0001` (write) and `0002` (notify).
3. **Read the official app (Part 7).** QCY's Android APK was decompiled with jadx (`--show-bad-code`).
   From the UUIDs `A002/0001/0002` we got to `JLDeviceImpl`, `ParseHelper` (RCSP framing) and `DataBean`
   (QCY ID table). The model's panel JSON (`POST /product/findControlPanels`) gave the values of each
   function (`cmdid`, `eventID`, EQ presets).
4. **Reimplement the framing (Part 4).** A minimal Python/bleak client enabled notify, wrote `FE DC BA … EF`
   frames and printed the notifications. We found by trial that, without `GetTargetInfo` first, the
   headphones do not answer anything else.
5. **Test each function on the headphones (Part 6).** For every function: read the current value, write, re-read to confirm and
   restore the original. "Status 0" in the response proves nothing (`1D 01 v` is accepted and ignored), so the re-read is
   mandatory. Persistence was verified by powering the headphones off and on.
6. **Sweep the IDs (Part 6).** Reading `FE 01 <id>` from `0x01` to `0xFD` showed which IDs the firmware implements
   (`14 17 19 1D 1F 22 23 24 2D`). `2D` (spatial audio) is not in the panel and only showed up here.
7. **Listen for events (Part 8).** A monitor listened to notify with timestamps while the physical buttons were pressed,
   which revealed the unsolicited events (`0xFF` for ANC, `0xC4` for game mode, `0x09` for playback).
8. **Detect restarts (Part 6).** A script sent a TLV and watched the BLE connection. This proved that every LDAC
   toggle restarts the headphones, correcting an earlier test that did not watch the connection.
9. **Cross-validation with the iPhone (Part 8 §3–4).** The official iPhone app read the EQ written by the Mac and wrote
   its own, which confirmed the manual EQ format and the master gain formula.
10. **Alternative transport (Part 2, Part 9 §3.1).** An RFCOMM client in Swift (IOBluetooth) confirmed that the
    SPP accepts the same RCSP, but blocks BLE.
11. **Write fragmentation (Part 9 §3).** Writes of the same preset in 20- and 7-byte chunks, with and without a pause,
    found the safe limit (a burst of 12 writes without a pause brought the headphones down).

Bench tools used: RCSP client and CLI in Python/bleak, event monitor, ID sweep, restart watcher, fragmented-write test,
CoreBluetooth scan and SDP dump/RFCOMM client in Swift. All of them can be redone in a few
dozen lines with Part 9.

To reproduce on macOS, the terminal or the app needs Bluetooth permission (System Settings → Privacy &
Security → Bluetooth). If the headphones do not show up in the scan, close the QCY app on the phone, which occupies the headphones' single BLE connection.

---

<a id="part-1"></a>

## Part 1 — Device identification

### Sources

- `system_profiler SPBluetoothDataType` and the SDP Device ID record
- RCSP `GetTargetInfo` response
- BLE advertisement (scan with bleak/CoreBluetooth)

### Classic Bluetooth **[OBS]**

| Field | Value |
| --- | --- |
| Name | `QCY H3 Pro` |
| BD_ADDR (Classic) | `AA:BB:CC:DD:EE:FF` |
| Device ID | VID `0x05D6` (Zhuhai Jieli, SIG origin), PID `0x000A`, version `0x0240` = **2.4.0** |

### BLE **[OBS]**

| Field | Value |
| --- | --- |
| Advertised name | `QCY H3 Pro-APP` |
| BLE address (via RCSP) | `AA:BB:CC:11:22:33`. On macOS it appears as a random UUID |
| Advertised service UUID | `0xFEE8` |
| Manufacturer data | company `0x521C` (QCY), `41 77 b2 a0 2a 64 00 00 ff ee dd bb aa cc ff ee dd b8 00…` |

Manufacturer data decoding, per `Devicebind.refreshInfoFromAVData` **[APK]**:

| Bytes | Meaning | Value |
| --- | --- | --- |
| 0–1 | **vendorId / QCY model** (big-endian) | `0x4177` = 16759 |
| 3 | bits 1–3 = color index | 0 |
| 5 / 6 / 7 | battery left / right / case (bit7 = charging) | `0x64` = 100 % / 0 / 0 |
| 11,12,13,14,15,16 | scrambled Classic MAC: `[12]:[11]:[13]:[16]:[15]:[14]` | `AA:BB:CC:DD:EE:FF` |
| 18–23 | MAC of the "other side" (TWS), zero = same as the main one | — |

The app classifies the chip by bits 4–7 of the vendorId **[APK]**: `0x1x` = Qualcomm (QCC), `0x4x` = WQ,
`0x7x` = **JieLi**, `0x9x` = ZR, `0xCx` = Realtek, `0xDx` = BES. `0x4177` falls under **JieLi**.
The `isNewJLDevice` test (`vendorId & 0x80F0 == 0x8070`) gives **false** for this model, which determines the
command dialect (see Part 4).

### RCSP `GetTargetInfo` **[OBS]**

| TLV | Field | Value |
| --- | --- | --- |
| 0x00 | RCSP protocol version | V2.0 |
| 0x02 | EDR address + profile/state | `AA:BB:CC:DD:EE:FF`, profile `0x8E`, connected |
| 0x04 | function mask / current function | `0x00000009` / 0 |
| 0x05 | RCSP firmware version | `0x0533` |
| 0x06 | sdkType | 10 |
| 0x08 | OTA | dual backup = yes, way 1 |
| 0x0A | VID / PID | `0x1C52` / `0x4177`. QCY's company `0x521C` appears reversed |
| 0x0B | authKey | `<16 ASCII characters>` (the app does not use it) |
| 0x0C | project code | **`jl_sdk_ac697_publish`**, i.e. the **JieLi AC697x** SoC |
| 0x0D | communication MTU | 272 / 540 |
| 0x11 | bleOnly / BLE address | no / `AA:BB:CC:11:22:33` |
| 0x13 | flags | `0x42`: supports game mode, no MD5 |

---

<a id="part-2"></a>

## Part 2 — Classic Bluetooth: SDP records

Collected with IOBluetooth (`performSDPQuery`) on macOS. **[OBS]**

| Handle | Name | Service Class | Protocol / channel | Profile (version) | Probable role |
| --- | --- | --- | --- | --- | --- |
| 0x10001 | `JL_A2DP` | `0x110B` Audio Sink | L2CAP PSM 25 (AVDTP 1.3) | A2DP `0x110D` v1.4 | Audio |
| 0x10002 | — | `0x110E` / `0x110F` AVRCP Controller | L2CAP PSM 23 (AVCTP 1.4) | AVRCP v1.6 | Media control |
| 0x10005 | — | `0x110C` AVRCP Target | L2CAP PSM 23 (AVCTP 1.4) | AVRCP v1.6 | Absolute volume |
| 0x10003 | `JL_HFP` | `0x111E` Handsfree (+ `0x1203` Generic Audio) | RFCOMM **channel 4** | HFP v1.8 | Calls |
| **0x10004** | **`JL_SPP`** | **`0x1101` Serial Port** | **RFCOMM channel 1** | SPP v1.2 | **Data/control channel** |
| 0x10006 | `JL_HID` | `0x1124` HID ("hid key") | L2CAP PSM 17/19 | HID v1.0 | Keys (volume/camera shutter) |
| 0x1000A | — | `0x1200` Device ID | — | DI v1.3 | VID/PID/version |

### Notes

- **[OBS]** The only generic data channel is `JL_SPP` on RFCOMM 1. JieLi's standard SPP is
  precisely the transport of RCSP when the phone is on Classic Bluetooth.
- **[OBS]** There is no custom 128-bit UUID in SDP. The proprietary channel, if it exists on Classic,
  is the standard SPP (`0x1101`).
- **[OBS]** The HID record has a consumer control report descriptor (you can see the usages
  `0xE9`/`0xEA` volume up/down and `0xCD` play/pause in the blob of attribute `0x0206`). This is the
  "camera shutter"/keys, not usable for configuration.

### Conclusion

- **[APK]** The official app **does not use** Classic Bluetooth to configure this model. It uses BLE (Part 3). **[OBS]** The commands worked over BLE.
- **[OBS]** On 2026-12-08, with the headphones connected to the iPhone, the Mac's `openConnection()` gave `0xE00002D6`
  (`kIOReturnTimeout`). Even so, the headphones remained reachable over BLE.
- **[OBS]** `JL_SPP` (RFCOMM channel 1) **accepts exactly the same RCSP** as BLE: same frames, same responses
  (`GetTargetInfo` and ANC read identical; RFCOMM MTU 673). See Part 9 §3.1.
- **[OBS]** Requirement: **Classic audio must be connected to the Mac** (with audio on the iPhone, the channel did not open).
- **[OBS]** While the SPP is open, **the headphones stop advertising on BLE**: only one controller at a time,
  over any transport.

---

<a id="part-3"></a>

## Part 3 — BLE (GATT)

### Advertisement **[OBS]**

- Name `QCY H3 Pro-APP`, service UUID `0xFEE8`, manufacturer data in company `0x521C` (details in Part 1).
- **[OBS]** The headphones advertised even with audio connected to another device (the Mac was not connected
  on Classic). In a first 15 s scan they did **not** show up, and in a second, 20 s one they did.
  **[INF]** Most likely, during the first scan, the QCY app on the iPhone was connected over BLE.
  A BLE peripheral usually stops advertising while connected.
- The app identifies the headphones by the manufacturer data, not by the name.
- **[OBS]** A CoreBluetooth scan filtered by `FEE8` works.

### GATT **[OBS]**

```
[S] 0000a002-0000-1000-8000-00805f9b34fb   (JieLi/QCY service)
   [C] 00000001-0000-1000-8000-00805f9b34fb  write-without-response   handle 5   ← commands
   [C] 00000002-0000-1000-8000-00805f9b34fb  notify                   handle 7   ← responses/events
      [D] 2902 (CCCD)                                                handle 9
MTU negotiated by macOS: 247
```

Matches the code **[APK]** (`JLDeviceImpl`):

```java
UUID_SERVICE      = "0000A002-0000-1000-8000-00805f9b34fb"
UUID_WRITE        = "00000001-0000-1000-8000-00805f9b34fb"
UUID_NOTIFICATION = "00000002-0000-1000-8000-00805f9b34fb"
```

### Important notes

- **[OBS]** **Only one BLE controller at a time.** With the Mac connected, the iPhone app cannot connect; the reverse is probable but was not confirmed (Part 8 §3).
- **[OBS]** No BLE pairing, bonding or link encryption required. Just connect, enable notify
  on `0002` and write to `0001`.
- **[OBS]** No RCSP authentication required (see Part 4). Commands were accepted right after `GetTargetInfo`.
- **[APK]** The app's other paths (service `A001` with characteristics `1001`/`1002`/`000B`/`000D`…)
  are for non-JieLi chips (Bluetrum/Airoha/etc.) and **do not exist** on these headphones.
- **[OBS]** The `JL_SPP` channel (RFCOMM 1) accepts the same RCSP. It is an alternative transport, but exclusive with BLE (Part 2 and Part 9 §3.1).

---

<a id="part-4"></a>

## Part 4 — Protocol: RCSP (JieLi) + QCY TLVs

Everything in this document was **read in the APK and confirmed on the headphones**, unless stated otherwise.

### 1. RCSP frame

Source **[APK]**: `com.jieli.jl_bt_rcsp.tool.ParseHelper.packSendBasePacket`.

```
FE DC BA | flags | opcode | len (u16 big-endian) | payload (len bytes) | EF

flags: bit7 = 1 command / 0 response
       bit6 = 1 "expects response"
       → app commands use 0xC0

COMMAND payload : [sn] [parameters…]          sn = sender's 8-bit counter
RESPONSE payload: [status] [sn] [data…]       status 0 = OK
```

Example **[OBS]**: `GetTargetInfo` with mask `FFFFFFFF` and platform 0:

```
→ FE DC BA C0 03 00 06 01 FF FF FF FF 00 EF
← FE DC BA 00 03 00 78 00 01 <118 bytes of TLV> EF
```

A frame can arrive split across several notifications, or several frames in one. The parser must
join the buffer and search for `FE DC BA`.

#### Initialization

**[APK]** Right after connecting, the SDK sends `GetTargetInfo` (`0x03`, mask `0xFFFFFFFF`).
**[OBS]** Without that command, `GetADVInfo`/`GetSysInfo` **went unanswered**. With it, everything responds.
Always send `GetTargetInfo` first.

#### Authentication

- **[APK]** The OTA SDK (`com.jieli.jl_bt_ota.impl.RcspAuth`) has an out-of-frame handshake:
  `00 + 16 random bytes` ↔ `01 + 16 encrypted bytes` and then `02 'p' 'a' 's' 's'`. The cipher lives
  in `libjl_auth.so`.
- **[APK]** The SDK used for settings (`jl_bt_rcsp`, class `BtRcspOpImpl`) does **not** perform this handshake.
- **[OBS]** The headphones accepted reads and writes without authentication.
- **[?]** OTA was not investigated and probably requires this authentication. Out of scope.

### 2. RCSP opcodes used by the app on this model

| Opcode | SDK name | Parameters | Use |
| --- | --- | --- | --- |
| `0x03` | GetTargetInfo | `mask u32 BE` + `platform u8` | Device info (Part 1) |
| `0x07` | GetSysInfo | `function u8` + `mask u32 BE` | Sys info. `function 0xFF` = public (battery…) |
| `0x08` | SetSysInfo | `function u8` + attributes `[len][type][data]` | — (native EQ, not used here) |
| `0x09` | (headphones→app) UpdateSysInfo | same | Change notification |
| `0xC0` | SetADVInfo | LTV `[len][type][data]` | **Keys, name, balance, game mode** |
| `0xC1` | GetADVInfo | `mask u32 BE` (bit _n_ = type _n_) | Reads the ADV types |
| `0xC2` | (headphones→app) NotifyADVInfo | LTVs | State change on the headphones |
| `0xC4` | (headphones→app) RequestAdvOp | `op` | 0 = app must re-read ADV; 1 = reboot; 2 = sync time |
| `0xC5` | ADVSysOp | `op u8` | 1 = restore defaults; 2 = clear pairings; 3 = reset |
| `0xE7` | Reboot | — | ⚠️ |
| `0xFF` | Custom (QCY) | **QCY TLVs** (section 3) | **ANC, EQ, LDAC, dual connection, timers…** |

#### ADV types (`0xC0`/`0xC1`), per `ParseHelper.parseADVInfo` **[APK]**

| Type | Field | Format |
| --- | --- | --- |
| 0 | battery | `[left][right][case]`, bit7 = charging |
| 1 | device name | UTF-8 |
| 2 | keys | triples `[key][action][function]` |
| 3 | LEDs | pairs |
| 4 | microphone channel | u8 |
| 5 | working mode | 1 = normal, **2 = game** |
| 6 | VID/UID/PID | 3× u16 BE |
| 8 | wear detection | 1 = on, 2 = off |
| 9 | language | string |
| 10 | sleep mode | 1 = on, 2 = off |
| 11 | NoiseMode (native ANC) | `[mode][len][min s16][max s16][current s16]`. **Not implemented on these headphones** |
| 12 | volume balance | 0–100 (50 = center) |

**[OBS]** The headphones returned types 0, 1, 2, 4, 5, 6, 10 and 12. They did **not** return 11, which is why the ANC
of this model goes through QCY's custom command.

### 3. QCY TLVs inside the custom `0xFF`

**[APK]** `JLDeviceImpl.sendCustomCMD(bytes)` → `CustomCmd(CustomParam(bytes))` → opcode `0xFF`.
The bytes use the same TLV format as QCY's generic library (`qcylibrary`):

```
QCY TLV:  [id] [len] [data…]

Write : FE DC BA C0 FF <len> [sn] [id] [len] [data] EF
        ← OK response: FE DC BA 00 FF 00 02 00 <sn> EF
Read  : FE DC BA C0 FF 00 04 [sn] FE 01 [id] EF       ("request data", id 0xFE)
        ← FE DC BA 00 FF <len> 00 <sn> [id] [len] [data] EF
```

Real example **[OBS]** (ANC → Normal):

```
→ fedcbac0ff000603 17 03 02 00 00 ef
← fedcba00ff0002 00 03 ef
→ fedcbac0ff000404 fe 01 17 ef
← fedcba00ff0007 00 04 17 03 02 00 00 ef
```

The headphones also send `0xFF` **commands** on their own (flags `0x80`) with these TLVs when a
state changes. **[OBS]** Confirmed for ANC (`17 03 …`) changed through the physical button. Details, along with
`0xC4` (game mode) and `0x09`, in Part 8.

The full list of QCY IDs is in `DataBean.CMDID_*` (the APK's `DataBean` class). The
IDs used by the H3 Pro are in Part 6.

### 4. The two JieLi dialects in the app (context)

`JLDeviceImpl` chooses between two paths **[APK]**:

| Function | "New JL" (`isNewJLDevice`) | **"Old JL" (H3 Pro)** |
| --- | --- | --- |
| Keys | custom `2B 02 <id> <fn>` | **ADV type 2** `[key][action][fn]` |
| Game mode | custom `09 01 01/02` | **ADV type 5** `2`/`1` |
| Sleep | custom `10 01 …` | ADV type 10 |
| Balance | custom `16 01 v` | **ADV type 12** |
| Name | custom `18 …` | **ADV type 1** |
| ANC | custom `17 03 …` | **custom `17 03 …`** (same in both) |
| Multiband EQ | custom `22 …` | **custom `22 …`** (same in both) |
| Others (LDAC, timers…) | custom | **custom** |

---

<a id="part-5"></a>

## Part 5 — Recommendations and questions investigated

### Recommendations derived from the findings

| Recommendation | Why |
| --- | --- |
| BLE as the default transport; SPP (RFCOMM 1) as an alternative | Both speak the same protocol. BLE works with audio on any device, while SPP requires audio on the host. Both block other controllers (Part 9 §3.1) |
| Discover by manufacturer data `0x521C` with model `0x4177` | As the official app does. The BLE peripheral identifier changes between machines |
| `GetTargetInfo` right after connecting | Without it the headphones do not answer ADV/SysInfo (Part 4) |
| Read everything on connect and on every reconnect | Changes made by another app only become visible this way (Part 8) |
| Handle the `0xFF` (ANC), `0xC4` (reply and re-read ADV) and `0x09` events | The headphones announce changes made through the physical button (Part 8) |
| Do not keep BLE connected while idle | An idle connection made the RF crackle faster and audible on the right side (Part 8 §6) |
| Do not monopolize BLE | The headphones accept one BLE controller at a time. Holding the connection blocks the phone app (Part 8 §3) |
| Warn and reconnect when LDAC, dual connection or spatial restart the headphones | Tested: the connection drops and comes back in ~10–20 s (Part 6) |
| Compute the manual EQ master gain as the official app does | Formula replicated and validated (Part 6) |
| Retry unanswered reads (up to 3×) | Right after a restart, the 1st `GetADVInfo` may go unanswered |
| Use the `0x4177` panel (embedded or from `findControlPanels`) | EQ presets and ranges come from it |
| An MTU of 247 is enough | The largest frame, the EQ, is 84 bytes |
| One frame at a time, waiting for the callback | The official app queues writes (`JLDeviceImpl.writeData`) |
| _Debounce_ ANC and the EQ sliders | The official app limits ANC frequency with `checkCanANCSet` |

### Questions investigated

| # | Question | Result |
| --- | --- | --- |
| 1 | Do the headphones announce changes made through the physical button? | ✅ Yes for ANC and game mode (Part 8) |
| 2 | Index of the app's manual EQ | ✅ `0xFF` + type `0xFF` + computed master |
| 3 | Do the settings persist? | ✅ Yes, after power cycling |
| 4 | Semantics of Q `0x14` | ✅ `[configured][remaining]` in minutes |
| 5 | LDAC / dual connection | ✅ Mutually exclusive, restart (table in Part 6) |
| 6 | Coexistence with the iPhone app | ✅ One BLE at a time; formats compatible in both directions |
| 7 | Spatial audio | ✅ On/off via EQ preset 10 (restarts) |
| 8 | EQ/key events changed live by the iPhone | ❌ Not observable with a single BLE. The re-read on reconnect solves it |
| 9 | Call slots `0x81`–`0x85` | ✅ Accept writes, firmware ignores them (a click during a call always hangs up) |
| 10 | Effect of sleep mode (ADV 10) | ✅ Locks all buttons, including power off; exits over BLE or the charging cable |
| 11 | Does the Classic name change? | ✅ No. Only the BLE name changes, even after a restart |
| 12 | Does LDAC on without conflict restart? | ✅ Yes. Every LDAC change restarts |
| 13 | Hidden key slots | ✅ "Hold" (action 5) works and is remappable; vol± 2×–4× do not work |
| 14 | Fragmented write (MTU 23) | ✅ Works with spaced chunks. A burst of 12 writes without a pause brought the headphones down |
| 15 | CoreBluetooth scan filtered by `FEE8` | ✅ Works; manufacturer data comes with the `1C 52` prefix |

### Out of scope

- OTA/firmware update (needs the cipher in `libjl_auth.so` and can brick the headphones).
- Factory reset and clearing pairings (destructive and unnecessary for configuring the headphones).

---

<a id="part-6"></a>

## Part 6 — QCY H3 Pro command table

Sources: the official panel of model `0x4177` (JSON from `findControlPanels`, see Part 7), the app's
code (Part 7) and tests on the headphones (**[OBS]**, see "How the reverse engineering was done").

Notation: **Q** = QCY TLV inside the custom RCSP `0xFF` (Part 4 §3); read = `FE 01 <id>`. **ADV** = RCSP
`0xC0` (write, LTV `[len][type][data]`) / `0xC1` (read with mask `1 << type`). Values in hex.

**Tested** column:

- ✅ write done, confirmed by reading and reverted
- 📖 read only
- 📄 only in the code/panel

**Restarts?** indicates whether the headphones restart by themselves when applying (the BLE connection drops; reconnect after ~10–20 s).

### Summary

| Function | Channel | Tested | Restarts? | Persists? |
| --- | --- | --- | --- | --- |
| ANC (modes and levels) | Q `17` | ✅ (Mac and iPhone app) | no | ✅ |
| Preset EQ | Q `22` | ✅ | no (except spatial) | ✅ |
| Manual EQ (10 bands) | Q `22` | ✅ (Mac and iPhone app) | no | ✅ |
| Spatial audio | EQ preset id 10 (read in Q `2D`) | ✅ | **yes** | — |
| Keys (includes "hold", hidden in the app) | ADV 2 | ✅ | no | ✅ |
| Balance | ADV 12 | ✅ | no | ✅ |
| Game mode | ADV 5 | ✅ (and via the button) | no | — |
| Sleep mode (hidden in the app) ⚠️ locks all buttons | ADV 10 | ✅ | no | — (cleared on charge) |
| **BLE** name (does not change the Classic name) | ADV 1 | ✅ | no | ✅ |
| LDAC | Q `23` | ✅ | **yes, always** | ✅ |
| Dual connection | Q `24` | ✅ | **yes** | ✅ |
| Prompt volume | Q `1D` | ✅ | no | ✅ |
| Power off after disconnect | Q `1F` | ✅ | no | ✅ |
| Scheduled power off | Q `14` | ✅ | no | — |
| Prompt language | Q `19` | ✅ | no | ✅ |
| Battery | ADV 0 | 📖 | — | — |
| Music metadata | SysInfo function 0 | 📖 | — | — |
| Restore defaults / clear pairings | ADVSysOp `C5` 01/02 | 📄 ⚠️ destructive | — | — |
| OTA | `jl_bt_ota` + RcspAuth | ⛔ out of scope | — | — |

"Persists?" = confirmed after powering off and on with the button (Part 8 §5). "—" = not specifically verified.

---

### ANC — Q `0x17` ✅

Write `17 03 <mode> <scene> <level>` · read `FE 01 17` → `17 03 <mode> <scene> <level>`.
The headphones also **send this on their own** when ANC changes through the physical button (Part 8).

| Option (panel) | cmdid = mode<<16 \| scene<<8 \| level | Bytes |
| --- | --- | --- |
| Noise cancellation → Adaptive | `0x010500` | `17 03 01 05 00` |
| Noise cancellation → Noise (level 0–2, default 2) | `0x010100`–`0x010102` | `17 03 01 01 0n` |
| Noise cancellation → Daily travel (0–2) | `0x010200`–`0x010202` | `17 03 01 02 0n` |
| Noise cancellation → Indoor (0–2) | `0x010300`–`0x010302` | `17 03 01 03 0n` |
| Noise cancellation → Wind noise | `0x010400` | `17 03 01 04 00` |
| Transparency | `0x030104` | `17 03 03 01 04` |
| Normal (ANC off) | `0x020000` | `17 03 02 00 00` |

Physical button cycle (1 click) **[OBS]**: Normal → Transparency → ANC noise/2 → … 2 clicks (with ANC
on) → Adaptive.

### Equalizer — Q `0x22` (MULTIEQ2) ✅

```
22 <len> <index u8> <master×100 s16 LE> { <freq u16 LE> <gain×100 s16 LE> <Q×100 u16 LE> <type u8> } × 10
len = 3 + 7×N (N = 10 → 0x49); gain limited to ±12.70 dB
```

Read `FE 01 22` → same format. The TLV generated by the CLI for Rock is **byte-for-byte identical** to the one read.

#### Presets (panel `sys_eq`; master −4 dB; freqs `30,45,120,220,900,1300,2800,6000,7500,11000`; types `0,2,2,…`)

| Index | Name | Gains (dB) | Q |
| --- | --- | --- | --- |
| 1 | Default | 0,−3,−7,−13,2,−5,3,2,−15,−4 | .7,.7,1,.7,1.5,2,1.8,2,3,2.5 |
| 2 | Popular | 0,−8,−9,−15,2,−5,3,2,−12,−2 | .5,.5,1,.7,1.5,2,1.8,1,3,2.5 |
| 3 | Heavy Bass | 0,3,−5,−10,2,−7,0,−2,−15,−6 | .8,.7,1,.7,1.5,1.5,1.8,.7,3,1.5 |
| 4 | Rock | 0,2,−5,−12,−3,−7,5,2,−10,−2 | .7,.7,1,.7,.5,1.8,1,1,3,2.5 |
| 5 | Soft | 0,−5,−7,−15,2,−5,3,1,−15,−4 | .7,.5,1,.5,1.5,2,1.8,2,2,2 |
| 6 | Classical | 0,1,−3,−8,2,−5,3,2,−15,−4 | .7,.7,1,.7,1,2,1.8,2,3,2.5 |
| 10 | **Spatial Sound** ⚠️ | same as Default | same |

#### Manual EQ ✅ (iOS app behavior, captured on the headphones)

- **Index `0xFF`.** The Android app uses `0x80` when a saved EQ is in use (`QCYConnectManager`).
  **[OBS]** Index `0x7E` is also accepted, and the iPhone app shows it as "Custom".
- Bands: `32,64,125,250,500,1000,2000,4000,8000,16000` Hz, Q `0.4,1.2,1.5,1.5,1.2,0.8,1.2,1.2,1.2,1.2`,
  UI range **−8…+8 dB**.
- **Type `0xFF`** on the changed bands (the app uses 255 when the panel's `iitType` has ≤ 10 items).
  Unchanged ones keep the previous type. Type 2 is also accepted.
- **Master gain** (exact replica of `QCYConnectManager.getMaxGain`, validated: the app wrote −2.38 dB and the
  formula gives −2.38 dB):
  ```
  response(f) = Σ bands  peakingRBJ(f0, Q, gain, fs=44100) in dB, f = 20..20000 Hz step 5
  peak, f_peak = max(response);  d = peak + 0.5;  V = panel volumelevel (4)
  if d > V   and f_peak < 1500 → master = base + (V − d)
  if d > V+4 and f_peak ≥ 1500 → master = base + (V + 4 − d)
  else                         → master = base
  base = last known master gain (0 after an EQ with master 0)
  ```
  Implemented in `src/protocol/eq.rs` (`master_gain`).

#### Spatial audio ✅ ⚠️ restarts

- Q `0x2D` (SPACE_AUDIO), read `2D 01 <0/1>`. It is **not in the panel** and was found by the ID sweep.
- **Writing `2D 01 01` directly does not work**: the headphones restart and come back with `00`.
- **What actually turns it on:** applying **EQ preset index 10** ("Spatial Sound"). The headphones restart and come back with
  `2D 01 01`. Applying another preset (e.g. Rock) restarts again and comes back with `2D 01 00`.
- The app only shows the panel's warning ("incompatibility between Spatial Audio and EQ… the headphones will be
  restarted") and sends the EQ normally.

### Keys — ADV type 2 ✅

Write `C0: 04 02 <key> <action> <function>` · read `C1` mask `00000004` (triples `[key][action][function]`).

| Event (panel) | eventID | key / action | Factory default | Current value |
| --- | --- | --- | --- | --- |
| Volume− 1× | `0x0301` | 3 / 1 | Volume− (6) | 6 |
| Volume+ 1× | `0x0501` | 5 / 1 | Volume+ (5) | 5 |
| Multifunction 1× | `0x0701` | 7 / 1 | Play/Pause (1) | 1 |
| Multifunction 2× | `0x0702` | 7 / 2 | Game mode (7) | 7 |
| Multifunction 3× | `0x0703` | 7 / 3 | Assistant (4) | `7F` (nothing) |
| Multifunction 4× | `0x0704` | 7 / 4 | Nothing (0) | `00` |

Functions: 0 nothing · 1 play/pause · 2 previous · 3 next · 4 assistant · 5 volume+ · 6 volume− · 7 game mode ·
11 ANC (only Multi in the panel, but works in any functional slot). The app sends function 0 as **`0x7F`**
(`changeQCY2JL`) and reads `0x7F` as 0.

#### Full slot map (all read in ADV 2) **[OBS]**

Actions: 1 = 1 click · 2 = 2 clicks · 3 = 3 clicks · 4 = 4 clicks · **5 = press and hold** ·
`0x8n` = same action during a call.

| Slot | In the panel? | Works? | Factory value | Test |
| --- | --- | --- | --- | --- |
| Vol− / Vol+ 1× (`03 01`, `05 01`) | yes | ✅ | Vol− (6) / Vol+ (5) | — |
| **Vol− / Vol+ hold** (`03 05`, `05 05`) | **no** | ✅ | **previous (2) / next (3)** | holding changes track |
| Vol± 2×/3×/4× (`03 02..04`, `05 02..04`) | no | ❌ firmware ignores | 0 | `05 02 → 0B`: 2 clicks only changed the volume |
| Multi 1×–4× (`07 01..04`) | yes | ✅ | 1 / 7 / 4 / 0 | — |
| **Multi hold** (`07 05`) | **no** | ✅ | 0 (nothing) | `07 05 → 0B`: holding ~2 s switched ANC |
| Call slots (`03/05/07 81..85`) | no | ❌ firmware ignores | `0x80` | `07 81 → 04`: during a call, 1 click still **hung up** |

**[INF]** `0x80` = "default system behavior" (answer/hang up via HFP), fixed in the firmware.
⚠️ Holding the multifunction button longer (~3 s+) probably powers the headphones off. Not tested.

### Balance — ADV 12 ✅

`C0: 02 0C <0–100>` (50 = center).

### Game mode — ADV 5 ✅

`C0: 02 05 02` (on) / `02 05 01` (off). Via the button (Multi 2×), the headphones announce it with `0xC4` (Part 8).

### Sleep mode — ADV 10 ✅ ⚠️ (not exposed in the H3 Pro panel)

`C0: 02 0A 01` (on) / `02 0A 02` (off). Current value: off.
Panels of other QCY JieLi models (JSON of other `modelId`s from the same API) describe: "Touch control will be disabled
after enabling Sleep Mode… put the headphones back in the case to exit".
**[OBS]** On the H3 Pro, when on, it **locks ALL buttons: ANC, volume, multifunction and even power off**.
The headphones keep playing, and the BLE connection and `0x09` events continue.
Exits tested:

1. `C0: 02 0A 02` over BLE: buttons come back immediately.
2. **Plugging in the charging cable**: the headphones turn Bluetooth off while charging and, **when the cable is removed, turn on by themselves with
   sleep mode cleared** (`02 0A 02`).
   A client that offers this function must warn clearly and explain the exit via the cable.

### Name — ADV 1 ✅ (only the **BLE** name)

`C0: <len+1> 01 <UTF-8>` (max 20, per the panel). It is the same command as the official app (`configDeviceName`).
**[OBS]** It changes the BLE name **immediately** (the advertisement becomes `<name>-APP`) and persists across restarts.
**[OBS]** The **Classic Bluetooth name** (the one in the iPhone/Mac device lists) **does not change**, even after
power cycling. It was read straight from the headphones with `remoteNameRequest` after the restart, without cache.

### LDAC — Q `0x23` ✅ ⚠️ and Dual connection — Q `0x24` ✅ ⚠️

`23 01 01/00` and `24 01 01/00`. Read `23 01 <v>` / `24 01 <v>`. **The two are mutually exclusive** and the
firmware enforces this by itself:

| Action | State before | Result **[OBS]** |
| --- | --- | --- |
| LDAC on | dual off | **restarts** ("power on" heard; BLE dropped immediately), LDAC=1 |
| Dual on | LDAC on | **restarts**, dual=1, **LDAC=0** |
| LDAC on | dual on | **restarts**, LDAC=1, **dual=0** |
| LDAC off | dual off | **restarts**, LDAC=0 |

**Every LDAC change restarts the headphones**, with or without a conflict (measured with a script that sends the TLV and watches the BLE connection). An earlier test that seemed to show "no restart" used a script that did not
watch the connection. A client must warn about the restart and reconnect BLE afterwards (~10–20 s).

### Prompt volume — Q `0x1D` ✅

Write **`1D 02 <v> 00`** (v = 3 minimum, 5 medium, 8 maximum). Read `1D 02 <current> <max>` → `03 08`.
⚠️ The `ToneVolumeDataBean`'s `1D 01 <v>` is accepted (status OK) but **changes nothing**. For models ≠ 16737,
the app uses the 2-byte format (`ToneVolumeManagerActivity`).

### Power off after disconnect — Q `0x1F` ✅

`1F 02 <minutes u16 LE>`: `0500` 5 min, `0A00` 10, `1E00` 30, `3C00` 60, `FFFF` never. Current: 5 min.

### Scheduled power off — Q `0x14` ✅

Write `14 04 <minutes u16 LE> 00 00`. Read `14 04 <configured u16 LE> <remaining u16 LE>`.
Test: wrote 30 → read `1E00 1E00`; `FFFF 0000` = disabled (current).

### Prompt language — Q `0x19` ✅

`19 04 "JL00"` (English) / `"JL01"` (Chinese).

### Battery — ADV 0 📖

`04 00 <left> <right> <case>`, bit7 = charging. On a headset only the 1st byte matters.

### Music metadata — SysInfo function 0 📖 (not used by the app)

`07: 00 FFFFFFFF` → attributes `[len][type][data]` with type = AVRCP attribute ID − 1:
0 title, 1 artist, 2 album, 3 track number, 4 total tracks, 5 genre, 6 duration (u16 BE in seconds: `014B` = 331 s = 5:31),
7 playback state (0/1), 8 position (u32). Example read: "Enter Sandman" / "Metallica" / "Metallica (Remastered)" / "Metal".

### Other RCSP reads 📖

- `0xD5` GetLowLatencySettings → `00 14 00 00 00 64`: MTU 20, delay 100 ms.
- SysInfo function `0xFF` (public): battery 100 + attributes 2, 6, 9, 0A, 0D, 0E, 0F (no EQ or volume).
- SysInfo functions 1, 2, 4, 0x16: empty. Function 3: `02 00 00`.

### QCY ID sweep (read `FE 01 <id>`, 0x01–0xFD) **[OBS]**

These respond: `14 17 19 1D 1F 22 23 24 2D`. The other 244 did not respond.

### Restore defaults / clear pairings 📄 ⚠️

`C5: 01` (restore settings) · `C5: 02` (clear pairings). Destructive; deliberately not tested.

### Find the headphones 📄

Only a map/location on the phone. There is no "play sound" command for this model.

---

<a id="part-7"></a>

## Part 7 — Static analysis of the app (APK)

### Artifact

| Field | Value |
| --- | --- |
| Package | `com.qcymall.googleearphonesetup` (Google Play version of the "QCY" app) |
| Version | 4.0.7 (build 720), minAPI 26 |
| File | Google Play APK (not redistributed) |
| SHA-256 | `27fe7666a77436ac80ff6ff73bbec315adf20f2eceeeed87672d8b20639765ba` |
| Decompiler | jadx 1.5.7 (`--show-bad-code`). 115 errors, none in the classes used here |

The iOS app is a different binary, but talks to the same firmware. **[INF]** The protocol is the same. The
real behavior on the headphones was confirmed from the Mac, without going through the app.

### App architecture

The same app serves several chip vendors. It embeds SDKs from `com.jieli`, `com.airoha`,
`com.bluetrum`, `com.qualcomm`, `com.realsil` (Realtek) and others (BES, WQ, Actions…), each with its own
OTA path in `earphonesetup/ota/*`.

```
UI (v2ui / v3ui)  →  QCYConnectManager  ─┬─ isJLDevice  → JLDeviceImpl  (extends jl_bt_rcsp.BtRcspOpImpl)
                                          │                  BLE A002 / 0001 (write) / 0002 (notify)
                                          ├─ isZRDevice  → ZRDeviceImpl
                                          └─ others      → qcylibrary.QCYHeadsetClient
                                                             BLE A001 / 1001 (cmd) / 1002 (notify) / 000B (EQ) …
```

- **Path selection:** `Devicebind.isJLDevice()` looks at `vendorId & 0xF0 == 0x70`. The vendorId comes from the
  BLE advertisement's manufacturer data (company `0x521C`, `BuildConfig.CompanyID = 21020`).
- **Per-model UI:** the app downloads the panel JSON from `POST https://api.watch.qcy.com/product/findControlPanels`
  (`modelId`, `firmwareVersion`). Offline, it uses `res/raw/controlpan_jl.json`. This JSON defines which
  functions appear and their values (`cmdid`, `cmd`, `eventID`, EQ presets).
  The H3 Pro panel (`modelId` 16759) was downloaded from this API and is the source of the presets and `cmdid`s in Part 6.

### Key classes

| Class | Role |
| --- | --- |
| `com.qcymall.earphonesetup.manager.JLDeviceImpl` | All the semantics of JieLi headphones: keys, EQ, ANC, custom CMD |
| `com.qcymall.earphonesetup.manager.QCYConnectManager` | Dispatches each UI action to the right path |
| `com.qcymall.earphonesetup.v2ui.view.SingleSwitchItemView` | Panel switches (game, LDAC, dual connection) |
| `com.qcymall.earphonesetup.model.Devicebind` | BLE advertisement parsing and chip classification |
| `com.qcymall.earphonesetup.model.ControlerPanl` | UUIDs of the generic QCY path |
| `com.qcymall.qcylibrary.dataBean.DataBean` | **QCY TLV ID table** (`CMDID_*`) |
| `com.qcymall.qcylibrary.dataBean.DataAnalyse` | Generic QCY frame `FF <len> TLV…` (non-JL path) |
| `com.jieli.jl_bt_rcsp.tool.ParseHelper` | RCSP packing and TargetInfo/ADV parsers |
| `com.jieli.jl_bt_rcsp.util.CommandBuilder` | RCSP command construction |
| `com.jieli.jl_bt_rcsp.constant.Command` | RCSP opcodes |
| `com.jieli.jl_bt_rcsp.impl.BtRcspOpImpl` | Connection sequence, native EQ/ADV/NoiseMode |
| `com.jieli.jl_bt_ota.impl.RcspAuth` | Authentication handshake (OTA only) |

### QCY TLV IDs (`DataBean.CMDID_*`), full list

```
01 RESET_DEFAULT   02 CLEAR_PAIR     03 FACTORY_RESET  04 MUSICACTION   05 LIGHT
06 RUER(in-ear)    07 NOISE          08 VOICE(volume)  09 DIYANSHI(game) 0A JIANTING
0C NOISEMODE       0D TESTMODE       10 SLEEPMODE      11 COMPACTNESS   12 LEDMODE
14 POWERMANAGER    16 BALANCE        17 ANCSETTING     18 PAIRNAME      19 VOICENAME
1D TONEVOLUME      1E TAKEPHOTO      1F STANDBY        20 MULTIEQ       22 MULTIEQ2
23 LDAC            24 MOREDEVICE     27 AEQ            28 ANC_RESULT    29 ANC_WEAR
2B KEYFUN          2C PEIDAI(wear)   2D SPACE_AUDIO    2E MUSIC_MODE    2F BATTERY
30 VERSION         32 ENV_ADAPTATION 34 TWS_ENABLE     35 LED_SWITCH    36 LED_EFFECT
37 PLAY_MODE       39 FOCUS_MODE     3A MUSIC_STATE    3B MUSIC_INFO    3D TONE_PLAY
3E SYNC_TIME       3F ALARM          43 AI             44 MAXEQ_COUNT   45 CUSTOM_EQ_TEST
46 MULTIEQ_LEFT    47 MULTIEQ_RIGHT  48 INEAR_SENS     4A GAME_CONFIG   4D PHONE_INFO
4F PHONE_STATUS    50 HEAD_ACTION    51 SENSOR_CONFIG  52 SENSOR_TEST   54 AI_ANC
55 AI_ANC_CFG      56 AI_ANC_CFG2    58 HEAR_HEALTH    5A AI_ANC_PREVIEW 5B SPACE_AUDIO_MODE
FE REQUESTDATA (read: FE 01 <id>)
```

**[OBS]** The H3 Pro answered the read of `14 17 19 1D 1F 22 23 24`. It did not answer
`09 10 16 18 20 2B 2F 30 44`. For this model, those functions go through native RCSP or do not exist.

---

<a id="part-8"></a>

## Part 8 — Unsolicited events, synchronization and coexistence with other apps

Goal: a client needs to know when something changes **outside it** (physical button, iPhone app, restart).
Everything here is **[OBS]**: logs from a monitor that listens to notify with timestamps.

### 1. What the headphones announce on their own

| Trigger | Frame received (notify on `0002`) | Meaning |
| --- | --- | --- |
| ANC button (1 click: next mode) | `FE DC BA 80 FF 00 06 <sn> 17 03 <mode> <scene> <level> EF` | **QCY ANC TLV**, same format as the read |
| ANC button (2 clicks: adaptive) | same, with `17 03 01 05 00` | Adaptive ANC |
| Multifunction button 2× (game mode) | `FE DC BA C0 C4 00 02 <sn> 00 EF` | **RequestAdvOp op=0**: "app, re-read the ADV" |
| Audio device switch / reconnection | `FE DC BA 80 09 00 05 <sn> 00 02 07 0x EF` | **UpdateSysInfo**, function 0 (BT), attribute 7 = playback state (0/1) |
| Volume±, play/pause | — | Nothing: they go via AVRCP to the audio device |
| Taking the headphones off/putting them on | — | Nothing: the H3 Pro has no wear sensor |

Sequence observed with the ANC button (22:31 log):

```
22:31:28  17 03 02 00 00   Normal
22:31:35  17 03 03 01 04   Transparency
22:31:44  17 03 01 01 02   ANC (noise/2)
22:31:51  17 03 01 05 00   Adaptive ANC
```

Each press generates **exactly one** event.

#### Event flags

- `0x80` (command, **no** response expected): `0xFF` and `0x09` events. Just process them.
- `0xC0` (command, **with** response expected): `0xC4`. Without a response, the headphones **repeat 3×** (every ~2 s).

#### Replying to `0xC4` **[OBS]**

```
headphones → FE DC BA C0 C4 00 02 0E 00 EF          (sn = 0x0E, op = 0)
app        → FE DC BA 00 C4 00 02 00 0E EF          (response: status 0, same sn)
app        → FE DC BA C0 C1 00 05 <sn> FF FF FF FF EF   (GetADVInfo of everything)
```

With this reply the headphones **stopped repeating**. The official app **does not reply**: it only calls `getAdvInfo(-1)`
(`JLDeviceImpl.onDeviceCommand` id 196 → `updateSetting`). Replying is optional, but avoids the repeated traffic.

`op` values in `0xC4` (`BtRcspOpImpl.handleCommand` **[APK]**): `0` = re-read ADV, `1` = the headphones will
restart, `2` = sync time.

#### Events the app handles but these headphones did not emit

**[APK]** `JLDeviceImpl.checkCustomCMDInfo` handles `0xFF` events with IDs 9, 16, 17, 20, 22, 23, 24, 29,
30, 31, 32, 34, 43, 47, 48, 74, 77, 79, 81, 84–86 and 88. **[OBS]** On this firmware we only saw 23 (ANC).
EQ changes made by the iPhone app could **not** be observed live (see §3).

### 2. Recommended synchronization strategy

1. On connect: `GetTargetInfo` and then a full read (ADV `0xFFFFFFFF` + Q 17/22/23/24/1D/1F/14/19/2D).
2. `0xFF` event with a known TLV: update the state directly (today, ANC).
3. `0xC4 op=0`: reply and re-read the ADV (game mode, keys, balance, sleep, name, battery).
4. `0x09`: update the playback state (optional).
5. **Reconnection** (after a restart or when the iPhone releases BLE): redo step 1. EQ, LDAC, dual
   connection and spatial only change outside the app via another app or a restart, so one full re-read is enough.
6. Right after a restart, the first `GetADVInfo` is sometimes unanswered **[OBS]**: try again
   (up to 3×, ~2 s each).

### 3. Only one BLE controller at a time **[OBS]**

- With the Mac connected over BLE, the QCY iPhone app **could not connect** (author's report, 2026-12-08).
- Audio (Classic Bluetooth) is independent: BLE stays with the Mac even with audio on the iPhone
  (the initial tests were done this way).
- As soon as the Mac released BLE, the iPhone app connected and worked normally.

Consequence for a client:

- **Do not hold BLE all the time**, or offer a "release to phone" button.
- Options: connect on demand (open menu → connect → read → act → disconnect after N s idle), or
  stay connected with a manual "yield" mode.
- To avoid missing changes made by the iPhone in the meantime, **re-read everything on every reconnect**.

**[OBS]** The same holds for SPP: while RFCOMM channel 1 was open, the headphones were invisible on BLE
for ~60 s and reappeared as soon as the SPP closed. Switching transport does **not** solve coexistence with the iPhone.

### 4. iPhone app × settings made by the Mac **[OBS]**

- The iPhone app **read** the EQ written by the Mac (index `0x7E`, gains `3,2,0,0,0,0,0,1,2,3`) and showed it
  as **"Custom"** with the same values. The format is fully compatible.
- After changing the manual EQ on the iPhone, the headphones ended up with **index `0xFF`**, master **−2.38 dB** and the
  changed band with **type `0xFF`** (details and formula in Part 6).
- ANC changed by the iPhone (Transparency) was read correctly by the Mac afterwards.

### 5. Persistence **[OBS]**

After powering the headphones off and on with the button, **everything was kept**: ANC (Transparency), manual EQ (+6/+4/+1,
master −5.16), LDAC, dual, timers, keys and name. The settings live in the headphones' flash; the app does not
need to reapply them.

### 6. Audible noise caused by BLE activity **[OBS]** (2026-12-09)

Reported symptom: slight crackle/"tick" **only in the right ear**, audible in silence (worse with ANC on Normal).

| Condition | Result |
| --- | --- |
| Headphones off | no noise |
| Right after power on | goes away for a while and then returns |
| No audio device connected (A2DP disconnected from the Mac) | **continues**, so it does not come from the audio stream |
| **BLE connected to the Mac and idle** (60 s) | **frequent/fast** crackle |
| BLE disconnected (headphones only advertising) | **more spaced out** crackle |

**[INF]** The rhythm follows BLE radio activity (short connection interval × ~0.4 s advertising interval): it is
**RF coupling into the right-side amplifier**, where the electronics and antenna probably sit. No
protocol command changes firmware or radio. The phenomenon seems to be hardware or design, and it was not possible to tell whether
it already existed before the tests (the user only noticed it after hours of testing in silence).

**Consequences for the app:**

- It **MUST NOT keep the BLE connection idle**: while connected, the noise gets faster and more audible. Connect, do the
  operation or the read, and disconnect (for example, after 5–10 s idle). Unsolicited events only arrive while
  connected, so this can be compensated by re-reading everything on reconnect (§2).
- The full re-read on every connection is already necessary because of the one-controller-at-a-time rule (§3).

**[OBS]** With **ANC on** (noise, level 2) the crackle **goes away** (the user no longer hears it). On Normal (ANC off) it is
audible. Firmware 2.4.0 is the latest offered by the official app on 2026-12-09 (no update available).

Note: the **factory reset done by the official app** restores LDAC **on**, EQ "Default" (index 1),
prompt volume 5 and "assistant" on triple click. It did not fix the noise.

---

<a id="part-9"></a>

## Part 9 — Implementation specification (for any platform)

This document is enough to implement a complete QCY H3 Pro client. Details of each command are in
Part 6, the events in Part 8 and the example bytes in [`test-vectors.json`](#appendix-a--test-vectors),
generated and validated against the headphones. The executable reference implementation is the Rust app in this repository
(`src/protocol/`, `src/ble/`); `cargo run -- --frames` regenerates the same frames.

Conventions: hex in uppercase in the text; "u16 LE" = 16-bit little-endian integer; "s16" = signed.
**MUST**, **MUST NOT**, **SHOULD** and **MAY** have the usual specification meaning.

---

### 1. Scope and compatibility

| Item | Validated value |
| --- | --- |
| Product | QCY H3 Pro (over-ear headset with ANC) |
| QCY model (vendorId) | `0x4177` |
| Firmware | 2.4.0 (Device ID `0x0240`), RCSP `0x0533`, SDK `jl_sdk_ac697_publish` |
| Chip | JieLi AC697x |
| Hosts tested | macOS (bleak/CoreBluetooth) and the official iOS app (cross-compatibility) |

Other QCY models with a JieLi chip (`vendorId & 0x00F0 == 0x0070`) probably use the same transport and
framing, with their own panel (Part 7). **Not tested.**

---

### 2. Discovery (BLE scan)

The headphones advertise with:

- local name `QCY H3 Pro-APP`. The `-APP` suffix is fixed, and the prefix is the configurable BLE name (ADV 1);
- 16-bit service UUID `0xFEE8` (not every advertisement packet carries it);
- **manufacturer data** with company ID **`0x521C`** and data:

```
offset  0   1   2   3   4   5   6   7   8   9  10  11  12  13  14  15  16  17 ...
       41  77  b2  a0  2a  64  00  00  ff  ee  dd  bb  aa  cc  ff  ee  dd  b8 ...
       └model┘      │       └L┘ └R┘ └case┘          └──── scrambled Classic MAC ────┘
       (BE 0x4177)  └ bits 1–3: color
```

- model = `d[0]<<8 | d[1]` → `0x4177`;
- battery: `d[5]`, `d[6]`, `d[7]` = left, right, case. bit7 = charging, bits 0–6 = %. On a headset only `d[5]` matters;
- Classic MAC = `d[12]:d[11]:d[13]:d[16]:d[15]:d[14]` → `AA:BB:CC:DD:EE:FF`. Used to associate the
  BLE peripheral with the already-paired audio device.

**Identification rule:** company `0x521C` **and** `d[0..1] == 41 77`. The name is only a fallback, because
it can be changed.

> ⚠️ **Platform pitfall:** some APIs deliver the data **without** the 2 company ID bytes
> (Android `getManufacturerSpecificData(0x521C)`, Windows `ManufacturerData.Data`, bleak, flutter_blue_plus).
> Others deliver it **with** the `1C 52` prefix (CoreBluetooth `kCBAdvManufacturerDataKey`, react-native-ble-plx).
> Normalize before applying the offsets above (section 13).

**[OBS]** While a controller is connected over BLE, the headphones **stop advertising**.

---

### 3. GATT

| Role | UUID (Bluetooth SIG base) | Properties | Use |
| --- | --- | --- | --- |
| Service | `0000A002-0000-1000-8000-00805F9B34FB` | — | — |
| TX (host → headphones) | `00000001-0000-1000-8000-00805F9B34FB` | **write without response** | commands |
| RX (headphones → host) | `00000002-0000-1000-8000-00805F9B34FB` | notify (CCCD `0x2902`) | responses and events |

- **No pairing, bonding or encryption.** **No** application-level authentication.
- The client **MUST** enable notify on RX **before** the first command.
- MTU: macOS negotiated 247. The largest frame (preset/manual EQ) is **84 bytes**, so an MTU ≥ 87 fits in a single write.
  It **SHOULD** request the MTU (Android `requestMtu(247)`), as the official app does.
- **Write fragmentation [OBS]**:
  the headphones **reassemble** an RCSP frame written in several chunks, i.e. it works with MTU 23.

  | Chunks | Pause between writes | Writes | Result |
  | --- | --- | --- | --- |
  | 20 B | 50 ms | 5 | ✅ applied |
  | 20 B | 0 ms | 5 | ✅ applied |
  | 7 B | 50 ms | 12 | ✅ applied |
  | 7 B | **0 ms** | **12** | ❌ **no response, the headphones vanished from BLE and had to be powered on again manually** |

  The same preset in a single write worked, so the cause is the **burst of writes without response**, not the content.
  **Rule:** when fragmenting, it **MUST** respect the platform's flow control (`canSendWriteWithoutResponse` /
  `peripheralIsReady`, `onCharacteristicWrite` on Android) **and** space the chunks by ≥ 20–50 ms.
  It **MUST NOT** fire dozens of write-without-responses in a row.
  The minimum safe pause between 0 and 50 ms was not measured; 50 ms was tested.

- **One BLE controller at a time** (Part 8 §3). Another app (the iPhone's QCY, for example) cannot connect while this one is
  connected.

#### 3.1 Alternative transport: SPP (Classic Bluetooth) **[OBS]**

The **same** protocol (framing, opcodes, TLVs, events) works on **RFCOMM channel 1** (`JL_SPP`, SPP UUID `0x1101`),
with RFCOMM MTU 673.

| | BLE (`A002`) | SPP (RFCOMM 1) |
| --- | --- | --- |
| Needs Classic audio connected to this host | no | **yes** (failed with audio on the iPhone) |
| Blocks other controllers | yes | **yes**: the headphones stop advertising on BLE while the SPP is open |
| Available on | all platforms | macOS (IOBluetooth `openRFCOMMChannelAsync`), Windows (RFCOMM), Linux (BlueZ), Android (`createRfcommSocketToServiceRecord`). **Not** on iOS without MFi nor on the Web |
| Used by the official app | yes | no (for this model) |

Recommendation: **BLE as the default**, because it works with audio on any device. SPP serves as an alternative on
macOS/Windows/Linux when the headphones are already playing on the computer itself. In both, do the same INIT (`GetTargetInfo`).
It was tested with a minimal RFCOMM client in Swift (IOBluetooth).

---

### 4. RCSP framing

```
+----+----+----+-------+--------+-----------+------------------+----+
| FE | DC | BA | flags | opcode | len (u16BE)| payload (len B)  | EF |
+----+----+----+-------+--------+-----------+------------------+----+
flags: bit7 = 1 command / 0 response;  bit6 = 1 expects response;  other bits = 0
COMMAND payload : [sn][parameters…]
RESPONSE payload: [status][sn][data…]      status 0 = success
```

#### Encoding (pseudocode)

```
encodeCommand(op, params, sn, needResp=true):
    payload = [sn] + params
    flags   = 0x80 | (needResp ? 0x40 : 0)
    return [FE DC BA flags op] + u16be(len(payload)) + payload + [EF]

encodeResponse(op, sn, status=0, data=[]):          # to reply to the headphones' commands (0xC4)
    payload = [status, sn] + data
    return [FE DC BA 00 op] + u16be(len(payload)) + payload + [EF]
```

#### Decoding

- Notifications can carry **one frame in pieces or several frames together**. Keep a buffer: search for
  `FE DC BA`, read `len` at `[5..6]`, wait for `8 + len` bytes and check for `EF` at the end. If it does not match, discard up to the
  next `FE DC BA`.
- Classify by bit7 of `flags`: **command from the headphones** (event) or **response** to a command of yours.

#### Sequence number (sn)

- 8-bit host counter, incremented on every command (the headphones echo the `sn` in the response).
- Match each response to the pending request by **(opcode, sn)**.
- The headphones' commands use **their own** `sn`. Reply with that same `sn`.

---

### 5. Session: state machine

```
            ┌────────┐ scan ok   ┌───────────┐ GATT ok + notify on ┌────────┐
 [start]───▶│SCANNING├──────────▶│CONNECTING ├────────────────────▶│  INIT  │
            └───┬────┘           └─────┬─────┘                     └───┬────┘
                │ timeout              │ failure                       │ GetTargetInfo ok
                ▼                      ▼                               ▼
            (retry / "headphones busy or off")                     ┌────────┐
                                                                   │SYNCING │ full read (§6)
                                                                   └───┬────┘
                                                                       ▼
          unexpected disconnect                                   ┌────────┐ user commands
   ┌─────────────────────────────────────────────────────────────┤ READY  │◀─┐ headphone events
   ▼                                                              └───┬────┘──┘
┌──────────────┐ restarting command (LDAC/dual/spatial)               │ idle N s / "yield to phone"
│ RECONNECTING │◀─────────────────────────────────────────────────────┤
└──────┬───────┘                                                      ▼
       │ wait 5–10 s, scan again (up to ~30 s)                   ┌────────────┐
       └──────────────────────────▶ SCANNING                      │ RELEASED   │ (BLE free for another app)
                                                                  └────────────┘
```

Rules:

1. **INIT:** send `GetTargetInfo` (`03`, params `FF FF FF FF 00`). **Without it the headphones do not answer** ADV/SysInfo.
   Use the response to confirm the model (TLV `0x0A`: VID `0x1C52`, PID `0x4177`).
2. **Serial queue:** at most **one pending command** at a time. Write the next one only after the response or the
   timeout (the official app also queues, in `JLDeviceImpl.writeData`). If a frame needs several writes
   (small MTU), space the chunks (§3). A burst without a pause **brought the headphones down** in a test.
3. **Response timeout:** 2 s. **Retry:** up to 3× for reads. Writes: 1 retry, then
   re-read the value to confirm.
4. **Right after connecting or restarting,** the first `GetADVInfo` may go unanswered **[OBS]**: apply rule 3.
5. **Debounce** continuous controls (EQ/balance sliders) at ~150–300 ms. The official app limits ANC frequency.

---

### 6. Full read (SYNCING)

After INIT, read in this order. Each row is a command in the serial queue:

| # | Command | Frame (sn=01) | Response → field |
| --- | --- | --- | --- |
| 1 | GetADVInfo (all) | `FEDCBAC0C1000501FFFFFFFFEF` | name, battery, keys, balance, game, sleep, VID/PID (§8.2) |
| 2 | Q read ANC | `…FF0004 01 FE0117 EF` | `17 03 mode scene level` |
| 3 | Q read EQ | `FE 01 22` | TLV `22` (§9) |
| 4 | Q read LDAC | `FE 01 23` | `23 01 v` |
| 5 | Q read dual | `FE 01 24` | `24 01 v` |
| 6 | Q read spatial | `FE 01 2D` | `2D 01 v` |
| 7 | Q read prompt volume | `FE 01 1D` | `1D 02 current max` |
| 8 | Q read auto-off | `FE 01 1F` | `1F 02 u16LE` |
| 9 | Q read scheduled power off | `FE 01 14` | `14 04 conf u16LE remaining u16LE` |
| 10 | Q read language | `FE 01 19` | `19 04 "JL0x"` |

"Q" = custom `0xFF`: frame `FE DC BA C0 FF <len> <sn> <TLV> EF` (§7). The exact frames are in `test-vectors.json → tlv_qcy`.

---

### 7. QCY custom channel (opcode `0xFF`)

```
QCY TLV: [id][len][data…]
Write:      FE DC BA C0 FF <1+n> <sn> <id> <len> <data> EF
  ← OK:     FE DC BA 00 FF 00 02 00 <sn> EF                 (status 0, no data)
Read:       FE DC BA C0 FF 00 04 <sn> FE 01 <id> EF          ("request data")
  ← data:   FE DC BA 00 FF <len> 00 <sn> <id> <len> <data> EF
Event:      FE DC BA 80 FF <len> <sn_headphones> <id> <len> <data> EF   (do not reply)
```

**Note:** "status 0" on a write does **not guarantee** the value was applied. Example: `1D 01 v` is accepted and
ignored. For critical values, **re-read**.

IDs implemented by the H3 Pro (full sweep): `14 17 19 1D 1F 22 23 24 2D`.

---

### 8. Parsing the native RCSP responses

#### 8.1 GetTargetInfo (`03`): sequence of `[len][type][value(len−1)]`

| Type | Field | Format |
| --- | --- | --- |
| 00 | RCSP version | `0xMN` → V_M.N |
| 01 | quantity/volume | ignore |
| 02 | EDR MAC + profile + state | 6 B MAC, profile, state (1 = audio connected) |
| 04 | function mask / current function | u32 BE + u8 |
| 05 | RCSP firmware version | u16 BE |
| 06 | sdkType | u8 |
| 08 | OTA (dual backup, …) | 3 B |
| 0A | VID / PID (/UID) | u16 BE × 2–3 → `1C52` / `4177` |
| 0B | authKey | ASCII (unused) |
| 0C | project code | ASCII `jl_sdk_ac697_publish` |
| 0D | communication MTU | u16 BE × 2 |
| 11 | bleOnly + BLE MAC | u8 + 6 B |
| 13 | flags | bit1 = supports game mode |

#### 8.2 GetADVInfo (`C1`): params `mask u32 BE` (bit _n_ = type _n_); response = `[len][type][data]…`

| Type | Field | Format |
| --- | --- | --- |
| 0 | battery | `[left][right][case]`, bit7 charging |
| 1 | BLE name | UTF-8 |
| 2 | keys | triples `[key][action][function]` (§10) |
| 4 | microphone channel | u8 |
| 5 | working mode | 1 normal / 2 game |
| 6 | VID / UID / PID | 3× u16 BE → `05D6 1C52 4177` |
| 10 | sleep mode | 1 on / 2 off |
| 12 | balance | 0–100 |

#### 8.3 SetADVInfo (`C0`)

Params = `[1+n][type][data(n)]`. Response: `status 0` + data `00` = OK.

---

### 9. Equalizer

#### 9.1 Format (QCY TLV `0x22`, read and write)

```
22 <len=3+7N> <index u8> <master×100 s16LE> { <freq u16LE> <gain×100 s16LE> <Q×100 u16LE> <type u8> } × N   (N=10)
```

Gain limited to ±12.70 dB. The app UI uses −8…+8 dB on the manual EQ.

#### 9.2 Presets

Indices 1–6 and 10. Full table in Part 6 and ready-made bytes in `test-vectors.json → eq.presets`.
⚠️ **Index 10 = "Spatial Sound":** turns on spatial audio and **restarts** the headphones. Leaving it (applying another preset)
also restarts.

#### 9.3 Manual EQ (official iOS app behavior)

- Index **`0xFF`**. Freqs `32,64,125,250,500,1000,2000,4000,8000,16000`. Q `0.4,1.2,1.5,1.5,1.2,0.8,1.2,1.2,1.2,1.2`.
  Type **`0xFF`** on the bands.
- **Master gain** (anti-clipping), validated against the app:

```
peakDb(f0, Q, G, f):                    # RBJ peaking biquad, fs = 44100
    w = 2π f0/fs; α = sin(w)/(2Q); A = 10^(G/40)
    b = [1+αA, −2cos w, 1−αA];  a = [1+α/A, −2cos w, 1−α/A]
    z = e^(−j2πf/fs);  return 20·log10 |(b0+b1z+b2z²)/(a0+a1z+a2z²)|

masterGain(bands, base=0, V=4):          # V = panel "volumelevel"
    peak, fpeak = max over f in 20..20000 step 5 of Σ peakDb(band, f)
    d = peak + 0.5
    if d > V   and fpeak < 1500: return base + (V − d)
    if d > V+4 and fpeak ≥ 1500: return base + (V + 4 − d)
    return base
```

`base` = last master gain applied by the app (the app stores it; use 0 if unknown).
Vectors: `[5,2,0,0,0,0,0,1,2,3] → −2.38`, `[6,4,1,0,…] → −5.16`, `[0…0,8,8] → −1.11`, `[0]*10 → 0`.

#### 9.4 Display

On read: index 1–6/10 = preset, `0xFF`/`0x7E`/`0x80` = manual/custom, 129–239 = EQ saved in the app.
The iOS app shows a manual EQ written by another client as "Custom".

---

### 10. Keys

`C0: 04 02 <key> <action> <function>`. Keys: **3** = Volume−, **5** = Volume+, **7** = Multifunction.
Actions: 1–4 = 1 to 4 clicks, **5 = hold**. Functions: 0 nothing (**send `7F`**), 1 play/pause, 2 previous,
3 next, 4 assistant, 5 vol+, 6 vol−, 7 game mode, 11 ANC. On read, `7F` → 0.

Functional slots: `03 01`, `05 01`, `03 05`, `05 05`, `07 01`–`07 05`. **Non-functional** (accepted and ignored):
`03/05 02–04` and all `0x81–0x85` (call mode: a click during a call always hangs up).

---

### 11. Messages initiated by the headphones

| Received | Client action |
| --- | --- |
| `80 FF …` with TLV `17 03 m c n` | update the ANC state (physical button) |
| `80 FF …` with another known TLV | update the corresponding field (read format) |
| `C0 C4 … <sn> 00` | **reply** `FE DC BA 00 C4 00 02 00 <sn> EF` and re-read ADV (game mode/keys changed) |
| `C0 C4 … <sn> 01` | reply; the headphones will restart → RECONNECTING |
| `C0 C4 … <sn> 02` | reply; time sync request (may ignore) |
| `80 09 … 00 02 07 v` | playback state (v = 0/1); optional |
| any unhandled command with bit6 = 1 | reply `status 0` with the same `sn` |

Without a reply to `C4`, the headphones repeat 3× at ~2 s intervals.

---

### 12. Side effects and dangerous operations

| Operation | Effect |
| --- | --- |
| LDAC on/off (Q `23`) | **always restarts**. Turning it on turns dual connection off |
| Dual connection on/off (Q `24`) | **restarts**. Turning it on turns LDAC off |
| EQ index 10 / leaving it | **restarts**; turns spatial audio on/off |
| Sleep mode (ADV 10 = 1) | **locks all buttons, including power off**. Exit: ADV 10 = 2, or plug in and unplug the charging cable |
| ADVSysOp `C5 01/02/03` | restore defaults / clear pairings / reset. **MUST NOT** be exposed without double confirmation |
| OTA (`E7`, `jl_bt_ota`) | **MUST NOT** be implemented (risk of bricking the headphones) |

After a restart, the headphones come back in ~10–20 s and the state persists. Do a new full read.

---

### 13. Platform notes

> Only macOS was tested with the headphones. The other notes follow each API's documentation and the protocol's behavior, and **have not been verified** on those platforms.

#### macOS / iOS — CoreBluetooth (Swift)

- Scan **[OBS]**:
  `scanForPeripherals(withServices: [CBUUID(string: "FEE8")])` **works** (32 advertisements in 15 s) and allows scanning in the
  background. Without a filter it also works, but some packets come without the UUID.
- `kCBAdvDataManufacturerData` **includes** the company ID **[OBS]**: `1c524177b2a02a64…`. Strip the first 2 bytes.
- Write: `writeValue(_:for:type: .withoutResponse)`. Respect `canSendWriteWithoutResponse` /
  `peripheralIsReady(toSendWriteWithoutResponse:)`. `maximumWriteValueLength(for: .withoutResponse)` = MTU − 3.
- Notify: `setNotifyValue(true, for: rx)`.
- The peripheral UUID is **per machine**. Store it for `retrievePeripherals(withIdentifiers:)`, but always
  with a scan fallback.
- Info.plist: `NSBluetoothAlwaysUsageDescription`. Sandbox: `com.apple.security.device.bluetooth`.
- iOS: same code. Only one app at a time (the QCY app itself competes for BLE).

#### Windows — WinRT (`Windows.Devices.Bluetooth`)

- `BluetoothLEAdvertisementWatcher`. Filter `Advertisement.ManufacturerData` with `CompanyId == 0x521C`.
  `Data` does **not** include the company ID.
- `BluetoothLEDevice.FromBluetoothAddressAsync` → `GetGattServicesForUuidAsync(A002)`.
- Notify: `WriteClientCharacteristicConfigurationDescriptorAsync(Notify)` + `ValueChanged`.
- Write: `WriteValueAsync(buf, GattWriteOption.WriteWithoutResponse)`.

#### Linux — BlueZ (D-Bus) / bleak

- `ManufacturerData` is a dictionary `{0x521C: bytes}` **without** the company ID.
- Write: `WriteValue(…, {"type": "command"})`. Notify: `StartNotify`. With bleak: `write_gatt_char(..., response=False)`.

#### Android — `android.bluetooth.le`

- `ScanRecord.getManufacturerSpecificData(0x521C)` **without** the company ID.
- Permissions: API 31+ `BLUETOOTH_SCAN` + `BLUETOOTH_CONNECT`; below that `ACCESS_FINE_LOCATION`.
- **`requestMtu(247)`** before the commands. Android's GATT stack accepts **one operation at a time**: queue them.
- Notify: `setCharacteristicNotification(rx, true)` + write `01 00` to descriptor `0x2902`.
- Write: `WRITE_TYPE_NO_RESPONSE`.

#### Flutter — flutter_blue_plus

- `advertisementData.manufacturerData[0x521C]` **without** the company ID.
- `device.requestMtu(247)` (Android), `rx.setNotifyValue(true)`, `tx.write(bytes, withoutResponse: true)`.

#### React Native — react-native-ble-plx

- `device.manufacturerData` is **base64 with** the company ID (`1C 52 …`) at the start.
- `writeCharacteristicWithoutResponseForDevice(id, svc, tx, base64)`, `monitorCharacteristicForDevice`. On Android, `requestMTUForDevice`.

#### Web Bluetooth (Chrome/Edge desktop, Electron)

```js
const dev = await navigator.bluetooth.requestDevice({
  filters: [
    {
      manufacturerData: [
        { companyIdentifier: 0x521c, dataPrefix: new Uint8Array([0x41, 0x77]) },
      ],
    },
  ],
  optionalServices: [0xa002],
});
const svc = await (await dev.gatt.connect()).getPrimaryService(0xa002);
const tx = await svc.getCharacteristic(0x0001),
  rx = await svc.getCharacteristic(0x0002);
await rx.startNotifications();
rx.addEventListener("characteristicvaluechanged", (e) =>
  onBytes(e.target.value),
);
await tx.writeValueWithoutResponse(frameBytes);
```

- `optionalServices` is **mandatory**; without it the service is inaccessible.
- In Electron, handle the `select-bluetooth-device` event to choose the device.
- Safari does not support Web Bluetooth.

---

### 14. Suggested state model

```json
{
  "connection": "ready",
  "model": "0x4177",
  "rcsp_firmware": "0x0533",
  "classic_mac": "AA:BB:CC:DD:EE:FF",
  "ble_name": "QCY H3 Pro",
  "battery": { "pct": 100, "charging": false },
  "anc": { "mode": 1, "scene": 1, "level": 2 },
  "eq": {
    "index": 4,
    "master_db": -4.0,
    "bands": [{ "f": 30, "g": 0.0, "q": 0.7, "type": 0 }]
  },
  "spatial_audio": false,
  "ldac": false,
  "dual_connection": false,
  "game_mode": false,
  "sleep_mode": false,
  "balance": 50,
  "keys": {
    "3/1": 6,
    "5/1": 5,
    "3/5": 2,
    "5/5": 3,
    "7/1": 1,
    "7/2": 7,
    "7/3": 0,
    "7/4": 0,
    "7/5": 0
  },
  "prompt_volume": { "current": 3, "max": 8 },
  "auto_off_min": 5,
  "scheduled_power_off": { "min": null, "remaining": null },
  "language": "en"
}
```

---

### 15. Conformance checklist

A client is complete when it:

- [ ] finds the headphones by `0x521C` + `41 77`, normalizing the company ID prefix;
- [ ] enables notify before writing and does `GetTargetInfo` first;
- [ ] has a buffered decoder (fragments and multiple frames) and matches responses by (opcode, sn);
- [ ] serializes commands, with a 2 s timeout and retry;
- [ ] requests a large MTU and, if it must fragment, respects flow control and spaces the chunks (≥ 20–50 ms);
- [ ] does the full read on connect and on every reconnect;
- [ ] handles `0xFF` events (ANC), replies to `0xC4` and re-reads ADV;
- [ ] warns and reconnects on commands that restart the headphones;
- [ ] computes the manual EQ master gain (vectors in §9.3);
- [ ] does not monopolize BLE: **on-demand connection with disconnect on idle** (an idle connection causes audible noise in the headphones, Part 8 §6);
- [ ] protects sleep mode and does not expose reset/OTA;
- [ ] passes the vectors in `test-vectors.json` (frame encoding, TLVs, presets and master gain).

---

### 16. Known limitations

- There is no event for changes made by another app while it holds BLE. That is why you should re-read on reconnect.
- The Classic Bluetooth name cannot be changed (only the BLE one).
- The official app reads some values that this firmware ignores (vol± 2–4 clicks, call slots).
- Write fragmentation works, but requires spacing between the chunks (§3). Fragmentation of the headphones'
  **notifications** with MTU 23 could not be tested (macOS always negotiates 247). The buffered decoder (§4) already covers that case.
- A single controller at a time, **over any transport** (BLE or SPP).
- BLE radio activity causes **audible crackle on the right side** of this unit, and when connected it gets faster (Part 8 §6).
  So keep connections short.

---

## Appendix A — Test vectors

Contents of `docs/test-vectors.json` (generated and validated against the headphones; `cargo run -- --frames` produces the same format): frame bytes, TLVs, EQ presets and master gain.

```json
{
  "_info": {
    "description": "QCY H3 Pro protocol test vectors (JieLi RCSP + QCY TLV). Lowercase hex, no spaces.",
    "sn_convention": "command frames use sn=0x01; in a real session sn is an incrementing 8-bit counter",
    "source": "items with origin 'captured' are real bytes from the headphones; the others are generated by the encoder"
  },
  "command_frames": {
    "GetTargetInfo": {
      "hex": "fedcbac003000601ffffffff00ef",
      "note": "mask FFFFFFFF + platform 0; send right after connecting"
    },
    "GetADVInfo_all": {
      "hex": "fedcbac0c1000501ffffffffef"
    },
    "GetADVInfo_keys": {
      "hex": "fedcbac0c100050100000004ef"
    },
    "GetADVInfo_battery": {
      "hex": "fedcbac0c100050100000001ef"
    },
    "GetSysInfo_music_metadata": {
      "hex": "fedcbac00700060100ffffffffef"
    },
    "GetLowLatencySettings": {
      "hex": "fedcbac0d5000101ef"
    },
    "ADV_balance_50": {
      "hex": "fedcbac0c0000401020c32ef"
    },
    "ADV_game_mode_on": {
      "hex": "fedcbac0c0000401020502ef"
    },
    "ADV_game_mode_off": {
      "hex": "fedcbac0c0000401020501ef"
    },
    "ADV_sleep_mode_on_DANGEROUS": {
      "hex": "fedcbac0c0000401020a01ef",
      "note": "locks all of the headphones' buttons"
    },
    "ADV_sleep_mode_off": {
      "hex": "fedcbac0c0000401020a02ef"
    },
    "ADV_name_QCY_H3_Pro": {
      "hex": "fedcbac0c0000d010b015143592048332050726fef"
    },
    "ADV_key_multi_2x_game": {
      "hex": "fedcbac0c00006010402070207ef"
    },
    "ADV_key_multi_3x_nothing": {
      "hex": "fedcbac0c0000601040207037fef",
      "note": "function 0 is sent as 0x7F"
    },
    "ADV_key_multi_hold_anc": {
      "hex": "fedcbac0c0000601040207050bef"
    },
    "ADV_key_volplus_hold_next": {
      "hex": "fedcbac0c00006010402050503ef"
    }
  },
  "tlv_qcy": {
    "anc_normal": {
      "tlv": "1703020000",
      "frame": "fedcbac0ff0006011703020000ef"
    },
    "anc_transparency": {
      "tlv": "1703030104",
      "frame": "fedcbac0ff0006011703030104ef"
    },
    "anc_adaptive": {
      "tlv": "1703010500",
      "frame": "fedcbac0ff0006011703010500ef"
    },
    "anc_noise_l2": {
      "tlv": "1703010102",
      "frame": "fedcbac0ff0006011703010102ef"
    },
    "anc_travel_l2": {
      "tlv": "1703010202",
      "frame": "fedcbac0ff0006011703010202ef"
    },
    "anc_indoor_l2": {
      "tlv": "1703010302",
      "frame": "fedcbac0ff0006011703010302ef"
    },
    "anc_wind": {
      "tlv": "1703010400",
      "frame": "fedcbac0ff0006011703010400ef"
    },
    "read_anc": {
      "tlv": "fe0117",
      "frame": "fedcbac0ff000401fe0117ef"
    },
    "read_eq": {
      "tlv": "fe0122",
      "frame": "fedcbac0ff000401fe0122ef"
    },
    "read_ldac": {
      "tlv": "fe0123",
      "frame": "fedcbac0ff000401fe0123ef"
    },
    "read_dual": {
      "tlv": "fe0124",
      "frame": "fedcbac0ff000401fe0124ef"
    },
    "read_prompt_volume": {
      "tlv": "fe011d",
      "frame": "fedcbac0ff000401fe011def"
    },
    "read_auto_off": {
      "tlv": "fe011f",
      "frame": "fedcbac0ff000401fe011fef"
    },
    "read_scheduled_power_off": {
      "tlv": "fe0114",
      "frame": "fedcbac0ff000401fe0114ef"
    },
    "read_language": {
      "tlv": "fe0119",
      "frame": "fedcbac0ff000401fe0119ef"
    },
    "read_spatial_audio": {
      "tlv": "fe012d",
      "frame": "fedcbac0ff000401fe012def"
    },
    "ldac_on_RESTARTS": {
      "tlv": "230101",
      "frame": "fedcbac0ff000401230101ef"
    },
    "ldac_off_RESTARTS": {
      "tlv": "230100",
      "frame": "fedcbac0ff000401230100ef"
    },
    "dual_on_RESTARTS": {
      "tlv": "240101",
      "frame": "fedcbac0ff000401240101ef"
    },
    "dual_off_RESTARTS": {
      "tlv": "240100",
      "frame": "fedcbac0ff000401240100ef"
    },
    "prompt_volume_5": {
      "tlv": "1d020500",
      "frame": "fedcbac0ff0005011d020500ef",
      "note": "2-byte format; '1d0105' is accepted but ignored"
    },
    "auto_off_10min": {
      "tlv": "1f020a00",
      "frame": "fedcbac0ff0005011f020a00ef"
    },
    "auto_off_never": {
      "tlv": "1f02ffff",
      "frame": "fedcbac0ff0005011f02ffffef"
    },
    "scheduled_power_off_30min": {
      "tlv": "14041e000000",
      "frame": "fedcbac0ff00070114041e000000ef"
    },
    "scheduled_power_off_off": {
      "tlv": "1404ffff0000",
      "frame": "fedcbac0ff0007011404ffff0000ef"
    },
    "language_english": {
      "tlv": "19044a4c3030",
      "frame": "fedcbac0ff00070119044a4c3030ef"
    },
    "language_chinese": {
      "tlv": "19044a4c3031",
      "frame": "fedcbac0ff00070119044a4c3031ef"
    }
  },
  "eq": {
    "presets": {
      "spatial": {
        "index": 10,
        "tlv": "22490a70fe1e0000004600002d00d4fe460002780044fd640002dc000afb4600028403c80096000214050cfec80002f00a2c01b400027017c800c800024c1d0afb2c0102f82a70fefa0002",
        "frame": "fedcbac0ff004c0122490a70fe1e0000004600002d00d4fe460002780044fd640002dc000afb4600028403c80096000214050cfec80002f00a2c01b400027017c800c800024c1d0afb2c0102f82a70fefa0002ef",
        "note": "turns on spatial audio and RESTARTS the headphones"
      },
      "default": {
        "index": 1,
        "tlv": "22490170fe1e0000004600002d00d4fe460002780044fd640002dc000afb4600028403c80096000214050cfec80002f00a2c01b400027017c800c800024c1d0afb2c0102f82a70fefa0002",
        "frame": "fedcbac0ff004c0122490170fe1e0000004600002d00d4fe460002780044fd640002dc000afb4600028403c80096000214050cfec80002f00a2c01b400027017c800c800024c1d0afb2c0102f82a70fefa0002ef"
      },
      "popular": {
        "index": 2,
        "tlv": "22490270fe1e0000003200002d00e0fc32000278007cfc640002dc000afb4600028403c80096000214050cfec80002f00a2c01b400027017c8006400024c1d50fb2c0102f82a38fffa0002",
        "frame": "fedcbac0ff004c0122490270fe1e0000003200002d00e0fc32000278007cfc640002dc000afb4600028403c80096000214050cfec80002f00a2c01b400027017c8006400024c1d50fb2c0102f82a38fffa0002ef"
      },
      "bass": {
        "index": 3,
        "tlv": "22490370fe1e0000005000002d002c0146000278000cfe640002dc0018fc4600028403c800960002140544fd960002f00a0000b40002701738ff4600024c1d0afb2c0102f82aa8fd960002",
        "frame": "fedcbac0ff004c0122490370fe1e0000005000002d002c0146000278000cfe640002dc0018fc4600028403c800960002140544fd960002f00a0000b40002701738ff4600024c1d0afb2c0102f82aa8fd960002ef"
      },
      "rock": {
        "index": 4,
        "tlv": "22490470fe1e0000004600002d00c80046000278000cfe640002dc0050fb4600028403d4fe320002140544fdb40002f00af4016400027017c8006400024c1d18fc2c0102f82a38fffa0002",
        "frame": "fedcbac0ff004c0122490470fe1e0000004600002d00c80046000278000cfe640002dc0050fb4600028403d4fe320002140544fdb40002f00af4016400027017c8006400024c1d18fc2c0102f82a38fffa0002ef"
      },
      "soft": {
        "index": 5,
        "tlv": "22490570fe1e0000004600002d000cfe320002780044fd640002dc000afb3200028403c80096000214050cfec80002f00a2c01b4000270176400c800024c1d0afbc80002f82a70fec80002",
        "frame": "fedcbac0ff004c0122490570fe1e0000004600002d000cfe320002780044fd640002dc000afb3200028403c80096000214050cfec80002f00a2c01b4000270176400c800024c1d0afbc80002f82a70fec80002ef"
      },
      "classical": {
        "index": 6,
        "tlv": "22490670fe1e0000004600002d0064004600027800d4fe640002dc00e0fc4600028403c80064000214050cfec80002f00a2c01b400027017c800c800024c1d0afb2c0102f82a70fefa0002",
        "frame": "fedcbac0ff004c0122490670fe1e0000004600002d0064004600027800d4fe640002dc00e0fc4600028403c80064000214050cfec80002f00a2c01b400027017c800c800024c1d0afb2c0102f82a70fefa0002ef"
      }
    },
    "master_gain": [
      {
        "gains_db": [5, 2, 0, 0, 0, 0, 0, 1, 2, 3],
        "base": 0,
        "master_db": -2.38,
        "tlv_manual": "2249ff12ff2000f4012800ff4000c8007800ff7d0000009600fffa0000009600fff40100007800ffe80300005000ffd00700007800ffa00f64007800ff401fc8007800ff803e2c017800ff"
      },
      {
        "gains_db": [6, 4, 1, 0, 0, 0, 0, 0, 0, 0],
        "base": 0,
        "master_db": -5.16,
        "tlv_manual": "2249fffcfd200058022800ff400090017800ff7d0064009600fffa0000009600fff40100007800ffe80300005000ffd00700007800ffa00f00007800ff401f00007800ff803e00007800ff"
      },
      {
        "gains_db": [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        "base": 0,
        "master_db": 0,
        "tlv_manual": "2249ff0000200000002800ff400000007800ff7d0000009600fffa0000009600fff40100007800ffe80300005000ffd00700007800ffa00f00007800ff401f00007800ff803e00007800ff"
      },
      {
        "gains_db": [0, 0, 0, 0, 0, 0, 0, 0, 8, 8],
        "base": 0,
        "master_db": -1.11,
        "tlv_manual": "2249ff91ff200000002800ff400000007800ff7d0000009600fffa0000009600fff40100007800ffe80300005000ffd00700007800ffa00f00007800ff401f20037800ff803e20037800ff"
      },
      {
        "gains_db": [-8, -8, -8, -8, -8, -8, -8, -8, -8, -8],
        "base": 0,
        "master_db": 0,
        "tlv_manual": "2249ff00002000e0fc2800ff4000e0fc7800ff7d00e0fc9600fffa00e0fc9600fff401e0fc7800ffe803e0fc5000ffd007e0fc7800ffa00fe0fc7800ff401fe0fc7800ff803ee0fc7800ff"
      }
    ],
    "_validation": {
      "rock_generated_equals_read_from_headphones": true,
      "manual_5_2_..._equals_written_by_ios_app": true
    }
  },
  "captured_responses": {
    "GetTargetInfo": {
      "origin": "captured",
      "hex": "fedcba0003007800010200200501000000010902aabbccddeeff8e0107040000000900000305053302060a04080100010409000000050a1c524177110b30313233343536373839414243444546150c6a6c5f73646b5f61633639375f7075626c697368050d0110021c081100aabbcc11223302120003134200051500000000ef"
    },
    "GetADVInfo_all": {
      "origin": "captured",
      "hex": "fedcba00c1008300020b015143592048332050726f020a02020c320205015b0203010603020003030003040003050203810603828003838003848003858005010505020005030005040005050305810505828005838005848005858007010107020707037f0704000705000781800782800783800784800785800400640000020402070605d61c524177ef"
    },
    "read_anc": {
      "origin": "captured",
      "hex": "fedcba00ff000700021703010102ef"
    },
    "qcy_write_ok": {
      "origin": "captured",
      "hex": "fedcba00ff00020003ef",
      "note": "status 0, sn 3, no data"
    },
    "adv_write_ok": {
      "origin": "captured",
      "hex": "fedcba00c00003000300ef",
      "note": "status 0, sn 3, result 00"
    },
    "read_eq_rock": {
      "origin": "captured",
      "tlv": "22490470fe1e0000004600002d00c80046000278000cfe640002dc0050fb4600028403d4fe320002140544fdb40002f00af4016400027017c8006400024c1d18fc2c0102f82a38fffa0002"
    },
    "read_eq_manual_ios_app": {
      "origin": "captured",
      "tlv": "2249ff12ff2000f4012800ff4000c8007800027d000000960002fa000000960002f4010000780002e8030000500002d0070000780002a00f6400780002401fc800780002803e2c01780002",
      "note": "iOS app, 1st band +5 over an EQ 3,2,0,0,0,0,0,1,2,3 (master −2.38, type FF on the changed band)"
    },
    "GetLowLatencySettings": {
      "origin": "captured",
      "data": "001400000064",
      "note": "MTU 20, delay 100 ms"
    }
  },
  "captured_events": {
    "anc_changed_by_button_to_normal": {
      "origin": "captured",
      "hex": "fedcba80ff0006061703020000ef"
    },
    "anc_changed_to_adaptive": {
      "origin": "captured",
      "hex": "fedcba80ff0006091703010500ef"
    },
    "request_reread_adv_c4": {
      "origin": "captured",
      "hex": "fedcbac0c400020e00ef",
      "note": "flags C0: needs a response; repeats 3x without one"
    },
    "playback_state_0x09": {
      "origin": "captured",
      "hex": "fedcba800900051200020701ef",
      "note": "function 0, attribute 7 = 1 (playing)"
    }
  },
  "app_responses_to_events": {
    "response_to_c4_sn_0e": {
      "hex": "fedcba00c40002000eef",
      "origin": "tested on the headphones (stopped the repetition)"
    }
  }
}
```
