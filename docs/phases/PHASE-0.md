# PHASE 0 — Environment check (no app code)

**Goal:** know exactly what is installed on Bos's PC before writing anything.
**Time box:** one short session. **Output:** a checklist for Bos + PROGRESS.md entry. No files in `app/` yet.

## Steps

1. Run each command in PowerShell and copy the first line of output:
   ```powershell
   rustc -V
   cargo -V
   rustup show active-toolchain
   node -v
   npm -v
   git --version
   ffmpeg -hide_banner -version | Select-Object -First 1
   ffprobe -hide_banner -version | Select-Object -First 1
   where.exe link.exe
   (Get-ItemProperty 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}' -ErrorAction SilentlyContinue).pv
   [System.Environment]::OSVersion.VersionString
   Get-CimInstance Win32_VideoController | Select-Object Name, DriverVersion
   Get-CimInstance Win32_Processor | Select-Object Name, NumberOfLogicalProcessors
   [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB, 1)
   Get-PSDrive -PSProvider FileSystem | Select-Object Name, @{n='FreeGB';e={[math]::Round($_.Free/1GB,1)}}
   ```
2. Judge each against this table:

   | Item | Needed | If missing / too old (tell Bos, don't install yourself) |
   |---|---|---|
   | Rust | stable ≥ 1.80, toolchain `x86_64-pc-windows-msvc` | https://rustup.rs |
   | MSVC build tools | `link.exe` found | Visual Studio Build Tools → "Desktop development with C++" |
   | Node | ≥ 20 LTS | https://nodejs.org |
   | Git | any recent | https://git-scm.com |
   | WebView2 | version printed | Evergreen Runtime from Microsoft (Win 11 has it) |
   | FFmpeg + FFprobe | ≥ 6.1, Windows x64, GPL build with libx264, libx265, libsvtav1, libzimg | gyan.dev "release full" or BtbN "win64-gpl"; unzip, put `ffmpeg.exe` + `ffprobe.exe` in `app\binaries\` later (Phase 1 creates the folder) or on PATH |
   | Free disk | ≥ 15 GB on the project drive | test media + Rust target dir |

3. If FFmpeg exists, also capture which of our filters/encoders exist (just the names that matter):
   ```powershell
   ffmpeg -hide_banner -filters 2>$null | Select-String -Pattern ' (blurdetect|blockdetect|signalstats|idet|cropdetect|blackdetect|freezedetect|bwdif|hqdn3d|nlmeans|deblock|cas|zscale|tonemap|gblur) '
   ffmpeg -hide_banner -encoders 2>$null | Select-String -Pattern ' (libx264|libx265|libsvtav1|h264_nvenc|hevc_nvenc|h264_amf|hevc_amf|h264_qsv|hevc_qsv) '
   ```
4. Check the project path: the folder name contains `(FFR)`. Note it as a known risk (GEMINI.md §4).
5. Write the report (PLAYBOOK §8) with a ✅/❌ table and, for every ❌, the exact install step for Bos. Append to `docs/PROGRESS.md`, set Phase 0 status, stop.

## Done when
- Every row of the table has a real value or a clear ❌ with the fix.
- Bos has said everything is installed (you wait for this; you don't move on by yourself).
