# Third-Party Licenses & Software Notices

FrameForge incorporates and relies on open-source software libraries, runtimes, and external tools. This document provides attribution, licensing metadata (SPDX identifiers), and source code availability for all components.

---

## 1. External Binaries (Bundled Sidecars)

### FFmpeg & FFprobe
- **Role:** Media inspection, filtergraph processing, and video encoding.
- **Distribution Model:** Bundled as external binary executables (`ffmpeg.exe`, `ffprobe.exe`) invoked via operating system process execution (`std::process::Command`). FrameForge does not link against FFmpeg libraries directly.
- **Build:** Gyan.dev Windows 64-bit git full build.
- **License:** GNU General Public License v3.0 (GPL-3.0-or-later) due to inclusion of enabled external libraries such as `libx264` and `libx265`.
- **Binaries & Hashes:**
  - `ffmpeg.exe`: SHA-256 `3AB4A9C404504EBFF6662D6A48661DB952F88EE7FB7D5949A711CAD7A763B2CF`
  - `ffprobe.exe`: SHA-256 `FF181A5B52664AAE7A9F673C3A718440706B33511E8A3E38064FF4F21F1A7BED`
- **Source Code Offer:**
  In compliance with GPL v3.0, the source code for FFmpeg and build scripts used to create these binaries are available at:
  - Official Project: https://ffmpeg.org/download.html
  - Build Repository: https://github.com/GyanD/codexffmpeg
  - License Text: https://www.gnu.org/licenses/gpl-3.0.en.html

---

## 2. Desktop Shell & Core Engine (Rust)

| Crate / Tool | Version | License (SPDX) | Upstream URL |
|---|---|---|---|
| Tauri (`tauri`, `tauri-build`) | 2.x | MIT OR Apache-2.0 | https://github.com/tauri-apps/tauri |
| Tauri Plugins (`dialog`, `opener`, `fs`) | 2.x | MIT OR Apache-2.0 | https://github.com/tauri-apps/plugins-workspace |
| Tokio (`tokio`, `tokio-util`) | 1.x | MIT | https://github.com/tokio-rs/tokio |
| Serde (`serde`, `serde_json`) | 1.x | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
| Thiserror | 2.x | MIT OR Apache-2.0 | https://github.com/dtolnay/thiserror |
| Tracing (`tracing`, `tracing-subscriber`, `tracing-appender`) | 0.1 / 0.2 / 0.3 | MIT | https://github.com/tokio-rs/tracing |
| UUID | 1.x | MIT OR Apache-2.0 | https://github.com/uuid-rs/uuid |
| Ts-rs | 10.x | MIT | https://github.com/Aleph-Alpha/ts-rs |
| SHA-2 | 0.10.x | MIT OR Apache-2.0 | https://github.com/RustCrypto/hashes |
| Indexmap | 2.x | MIT OR Apache-2.0 | https://github.com/indexmap-rs/indexmap |
| Chrono | 0.4.x | MIT OR Apache-2.0 | https://github.com/chronotope/chrono |
| Win32job | 2.x | MIT | https://github.com/hniksic/win32job |

---

## 3. Frontend Libraries & Runtime (Node / React)

Summary per `license-checker --production`: MIT: 29, Apache-2.0: 2, MPL-2.0: 2, ISC: 1, BSD-3-Clause: 1.

| Package | Role | License (SPDX) | Upstream URL |
|---|---|---|---|
| React & React DOM | UI rendering engine | MIT | https://react.dev |
| Tailwind CSS | Utility CSS design system | MIT | https://tailwindcss.com |
| Zustand | Reactive state management | MIT | https://github.com/pmndrs/zustand |
| Lucide React | Icon set | ISC | https://lucide.dev |
| @tauri-apps/api | IPC communication client | MIT OR Apache-2.0 | https://tauri.app |

---

## 4. Typography & Fonts

| Font Family | Author / Project | License (SPDX) | Upstream URL |
|---|---|---|---|
| Inter | Rasmus Andersson | OFL-1.1 | https://rsms.me/inter/ |
| Inter Tight | Rasmus Andersson | OFL-1.1 | https://rsms.me/inter/ |
| JetBrains Mono | JetBrains s.r.o. | Apache-2.0 | https://www.jetbrains.com/lp/mono/ |

---

## 5. License Terms & Notices

All permissive licenses (MIT, Apache-2.0, ISC, BSD-3-Clause, OFL-1.1) grant permission to use, copy, modify, merge, publish, and distribute copies subject to inclusion of original copyright notices and warranty disclaimers. Complete terms can be accessed at https://spdx.org/licenses/.
