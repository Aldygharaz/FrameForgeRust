# FrameForge

> **Precision Video Quality & Platform Compliance Engine for Windows**

FrameForge is a focused Windows desktop utility (Rust + Tauri 2 + React 19) designed to **inspect** video technical specifications and visual quality, **compare** them against target platform requirements (YouTube, TikTok, Instagram, Custom), optionally **enhance** footage using conservative restoration filters, and **export** fully verified upload-ready files.

---

## What FrameForge Is & Is Not

### What FrameForge IS:
- **A Technical Compliance Checker:** Deep inspection of resolution, framerate, chroma subsampling, color primaries, transfer functions, container flags, and audio tracks.
- **A Quality Diagnostic Engine:** Multi-segment sampling detecting noise, compression artifacts, blur, interlacing artifacts, black frames, freeze segments, and unexpected letterbox padding.
- **A Plan Builder & Exporter:** Automatically determines whether footage can be zero-loss remuxed/copied or requires precise hardware/software re-encoding with letterbox padding or audio conformance.
- **A Quality Enhancer:** Conservative filter graph presets (Clean Up, Broadcast Conformance, De-interlace) with instant split-screen comparison preview.
- **A Multi-Target Batch Worker:** Queue multiple files, target multiple platforms simultaneously, track real-time progress, and automatically validate final output against platform profiles.

### What FrameForge IS NOT:
- **NOT a Creative Video Editor:** No multi-track timeline, no creative trimming/splitting, no title overlays, stickers, music tracks, transitions, or manual keyframes.
- **NOT an Uploader / Social Scheduler:** FrameForge does not require logins, accounts, or API keys, and does not upload your videos to external platforms.
- **NOT a Cloud or Telemetry Service:** Everything runs 100% locally on your machine. Your media never leaves your device.

---

## Visual Interface

### 1. File Inspection & Platform Compliance
Deep inspection with clear pass/warning/fail verdicts across all platform constraints:
![Check and Optimize Screen](design/screens/01-check-optimize.png)

### 2. Conservative Enhancement & Split-Screen Preview
Compare original and processed frames with 4 sample picks and an instant 3-second comparison clip:
![Enhance and Preview Screen](design/screens/02-check-enhance-preview.png)

### 3. Queue & Validation Report
Transparent job progress with real-time ETA, speed factor, process metrics, and post-export re-probe validation:
![Queue Report](design/screens/07-queue-report.png)

---

## Installation

### Requirements:
- **Operating System:** Windows 10 (64-bit) or Windows 11.
- **Runtime:** Microsoft Edge WebView2 (pre-installed on Windows 10/11).
- **Architecture:** x86_64.
- **Hardware Acceleration:** Optional NVIDIA NVENC, Intel QSV, or AMD AMF hardware encoder. Software encoding (`libx264` / `libx265`) is always available.

### Installing:
1. Download the latest installer executable: `FrameForge_0.1.0_x64-setup.exe`.
2. Run the installer. It installs in user space (`currentUser` mode) without requiring administrator elevation.
3. Launch **FrameForge** from your Windows Start Menu.

---

## First Run Walkthrough

1. **Launch FrameForge:**
   Upon launch, the application verifies the bundled FFmpeg and FFprobe engines. The status rail displays `FFmpeg 7.1 ready`.
2. **Add Video Files:**
   Drag and drop one or more video files (`.mp4`, `.mov`, `.mkv`, `.webm`) into the window or click **Select Video**.
3. **Choose Target Platform(s):**
   Select one or multiple destinations (YouTube 1080p, YouTube 4K, TikTok, Instagram Reels, Custom). FrameForge immediately inspects the media, tests every platform constraint, and highlights issues or recommendations.
4. **Choose Action (Optimize or Enhance):**
   - **Optimize:** Automatically chooses stream copy (zero re-encoding) when compatible, or encodes using calibrated CRF/CBR rules with letterboxing/padding if aspect ratios differ.
   - **Enhance:** Opens the enhancement drawer to preview noise reduction, deblocking, de-interlacing, or broadcast range clamping.
5. **Export & Verify:**
   Click **Export to Queue**. Track real-time progress in the Queue drawer. Once finished, click **Show in folder** or review the automated validation report.

---

## Privacy & Security

- **100% Local Processing:** FrameForge makes zero outbound internet requests during media inspection, processing, or export.
- **Zero Telemetry:** No analytics, tracking tokens, crash-reporting pings, or usage identifiers.
- **Non-Destructive Guarantee:** FrameForge **never touches, renames, or overwrites** your source video files. All exports are saved to dedicated output paths (defaulting to `Videos\FrameForge\`).
- **Clean Process Isolation:** FFmpeg child processes run strictly inside isolated Windows Job Objects (`KILL_ON_JOB_CLOSE`) with hidden console windows (`CREATE_NO_WINDOW`). Cancelling an export immediately terminates the process tree and purges incomplete files.

---

## License

FrameForge core is licensed under the MIT License. Third-party dependencies and external binaries are attributed in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
