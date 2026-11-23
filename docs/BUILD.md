# Building FrameForge from Source

This guide covers building, testing, and packaging FrameForge on Windows.

---

## 1. Prerequisites

Before building FrameForge, ensure your Windows development environment has:

1. **Rust Toolchain:**
   - Rust 1.80+ (Stable `x86_64-pc-windows-msvc`).
   - Install via `rustup`: `rustup default stable-x86_64-pc-windows-msvc`.
2. **C++ Build Tools:**
   - Microsoft Visual Studio 2022 C++ Build Tools (with Windows 10/11 SDK).
3. **Node.js & Package Manager:**
   - Node.js 20.x or 22.x LTS.
   - npm 10+.
4. **WebView2 Runtime:**
   - Included natively on Windows 10 and 11.
5. **NSIS (Nullsoft Scriptable Install System):**
   - Automatically managed or downloaded by Tauri during the bundle phase.

---

## 2. Repository Structure

```
FrameForgeRust(FFR)/
├─ docs/                  Technical specifications and project guides
├─ profiles/              Platform profile JSON files (YouTube, TikTok, etc.)
└─ app/                   Main application directory
   ├─ Cargo.toml          Cargo workspace root
   ├─ package.json        NPM scripts and frontend dependencies
   ├─ crates/ff-core/     Pure Rust domain engine (inspection, compat, planning, jobs)
   ├─ src-tauri/          Tauri 2 desktop shell and IPC bridge
   │  ├─ binaries/        Bundled FFmpeg and FFprobe sidecar binaries
   │  └─ tauri.conf.json  Tauri application and bundling configuration
   └─ src/                React 19 + TypeScript + Tailwind CSS frontend
```

---

## 3. Bundling FFmpeg & FFprobe Sidecars

FrameForge requires `ffmpeg.exe` and `ffprobe.exe` placed in `app/src-tauri/binaries/` with Tauri's target-triple suffix:

1. Obtain a 64-bit Windows build of FFmpeg (Gyan.dev full build recommended).
2. Copy and rename the executables:
   - `ffmpeg.exe` -> `app/src-tauri/binaries/ffmpeg-x86_64-pc-windows-msvc.exe`
   - `ffprobe.exe` -> `app/src-tauri/binaries/ffprobe-x86_64-pc-windows-msvc.exe`
3. Verify SHA-256 integrity:
   ```powershell
   Get-FileHash app/src-tauri/binaries/*.exe
   ```

*Note: These sidecar binaries are gitignored to keep repository sizes small.*

---

## 4. Development Workflow

### Step 1: Install Frontend Dependencies
From the repository root:
```powershell
cd app
npm install
```

### Step 2: Run in Development Mode
To launch the application with hot module replacement (HMR) and Rust debug builds:
```powershell
npm run tauri dev
```

### Step 3: Run Frontend in Browser (Fixtures Mode)
To test the React UI directly in your default browser using mock media data:
```powershell
npm run dev:fixtures
```

---

## 5. Running Tests

### Rust Unit & Integration Tests:
```powershell
# Run pure unit tests
cargo test --manifest-path app/Cargo.toml --workspace

# Run full integration and calibration tests (requires FFmpeg sidecars in testdata)
cargo test --manifest-path app/Cargo.toml -p ff-core -- --ignored
```

### Frontend Vitest Suite:
```powershell
npm --prefix app test
```

### Rust Linter & Formatter:
```powershell
cargo fmt --manifest-path app/Cargo.toml --all --check
cargo clippy --manifest-path app/Cargo.toml --workspace -- -D warnings
```

---

## 6. Building the Production Installer

To compile the release binaries and package the standalone NSIS installer:

```powershell
cd app
npm run tauri build
```

The resulting standalone NSIS installer executable is generated under:
`app/src-tauri/target/release/bundle/nsis/FrameForge_0.1.0_x64-setup.exe`

---

## 7. Troubleshooting & Common Issues

### Issue: Parentheses in Workspace Directory Path
If the root directory contains parentheses (e.g. `FrameForgeRust(FFR)`), certain older Windows command-line tools or custom batch scripts may misinterpret the brackets.
- **Solution:** Rust, Cargo, npm, and Tauri 2 handle parentheses natively. If any third-party build tool encounters issues, clone or move the workspace to a plain path (e.g., `C:\dev\FrameForge`).

### Issue: Missing Target Triple in Sidecars
- **Error:** `Sidecar target binary not found: ffmpeg-x86_64-pc-windows-msvc.exe`.
- **Solution:** Ensure the executables in `app/src-tauri/binaries/` include the exact `-x86_64-pc-windows-msvc.exe` suffix. Tauri strips this suffix automatically when producing the final installer.

### Issue: NSIS Installer Signing
During local non-production development, Windows SmartScreen may show an untrusted binary warning because the executable is not code-signed with an EV certificate. Click **More info -> Run anyway** to proceed with local testing.
