param (
    [string]$Ffmpeg = "ffmpeg",
    [string]$OutDir = "$PSScriptRoot\..\testdata"
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $OutDir)) {
    New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
}

$OutDir = (Resolve-Path $OutDir).Path
Write-Host "Generating test media in: $OutDir using $Ffmpeg"

function Run-Ffmpeg {
    param([string[]]$Arguments, [string]$OutputFile)
    if (Test-Path $OutputFile) {
        Write-Host "  [SKIP] $(Split-Path -Leaf $OutputFile) already exists."
        return
    }
    Write-Host "  [GEN]  $(Split-Path -Leaf $OutputFile)..."
    & $Ffmpeg -hide_banner -nostdin -y @Arguments $OutputFile
    if ($LASTEXITCODE -ne 0) {
        Write-Warning "Failed to generate $(Split-Path -Leaf $OutputFile)"
    }
}

# 1. h264_1080p30_169.mp4
$f1 = Join-Path $OutDir "h264_1080p30_169.mp4"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=1920x1080:r=30:d=10", "-f", "lavfi", "-i", "sine=f=440:sample_rate=48000:d=10", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "128k", "-ar", "48000", "-ac", "2", "-movflags", "+faststart") $f1

# 2. h264_1080x1920_30_vertical.mp4
$f2 = Join-Path $OutDir "h264_1080x1920_30_vertical.mp4"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=1080x1920:r=30:d=10", "-f", "lavfi", "-i", "sine=f=440:sample_rate=48000:d=10", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "128k", "-movflags", "+faststart") $f2

# 3. h264_720p25.mov
$f3 = Join-Path $OutDir "h264_720p25.mov"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=1280x720:r=25:d=5", "-f", "lavfi", "-i", "sine=f=440:sample_rate=48000:d=5", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac") $f3

# 4. vp9_480p24.webm
$f4 = Join-Path $OutDir "vp9_480p24.webm"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=854x480:r=24:d=5", "-f", "lavfi", "-i", "sine=f=440:sample_rate=48000:d=5", "-c:v", "libvpx-vp9", "-c:a", "libopus") $f4

# 5. hevc_1440p60.mkv
$f5 = Join-Path $OutDir "hevc_1440p60.mkv"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=2560x1440:r=60:d=5", "-f", "lavfi", "-i", "sine=f=440:sample_rate=48000:d=5", "-c:v", "libx265", "-c:a", "aac") $f5

# 6. h264_2160p30.mp4
$f6 = Join-Path $OutDir "h264_2160p30.mp4"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=3840x2160:r=30:d=5", "-f", "lavfi", "-i", "sine=f=440:sample_rate=48000:d=5", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-movflags", "+faststart") $f6

# 7. av1_1080p30.mkv (skip if encoder missing)
$f7 = Join-Path $OutDir "av1_1080p30.mkv"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=1920x1080:r=30:d=5", "-c:v", "libsvtav1", "-c:a", "aac") $f7

# 8. h264_1080x1080_square.mp4
$f8 = Join-Path $OutDir "h264_1080x1080_square.mp4"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=1080x1080:r=30:d=5", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-movflags", "+faststart") $f8

# 9. h264_1080x1350_45.mp4
$f9 = Join-Path $OutDir "h264_1080x1350_45.mp4"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=1080x1350:r=30:d=5", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-movflags", "+faststart") $f9

# 10. h264_50fps.mp4
$f10 = Join-Path $OutDir "h264_50fps.mp4"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=1920x1080:r=50:d=5", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-movflags", "+faststart") $f10

# 11. vfr.mp4
$f11 = Join-Path $OutDir "vfr.mp4"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=1920x1080:r=30:d=5", "-vf", "select='not(between(mod(n\,90)\,30\,59))+not(mod(n\,2))'", "-fps_mode", "vfr", "-c:v", "libx264", "-pix_fmt", "yuv420p") $f11

# 12. interlaced_1080i.mp4
$f12 = Join-Path $OutDir "interlaced_1080i.mp4"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=1920x1080:r=60:d=5", "-vf", "tinterlace=mode=interleave_top", "-flags", "+ildct+ilme", "-x264opts", "tff=1", "-c:v", "libx264", "-pix_fmt", "yuv420p") $f12

# 13. rotated90.mp4
$f13 = Join-Path $OutDir "rotated90.mp4"
if (-not (Test-Path $f13)) {
    if (Test-Path $f1) {
        Write-Host "  [GEN]  rotated90.mp4..."
        & $Ffmpeg -hide_banner -nostdin -y -display_rotation 90 -i $f1 -c copy $f13
    }
} else {
    Write-Host "  [SKIP] rotated90.mp4 already exists."
}

# 14. anamorphic_480p.mp4
$f14 = Join-Path $OutDir "anamorphic_480p.mp4"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=720x480:r=30:d=5", "-vf", "setsar=32/27", "-c:v", "libx264", "-pix_fmt", "yuv420p") $f14

# 15. hdr_pq_tagged.mkv
$f15 = Join-Path $OutDir "hdr_pq_tagged.mkv"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=1920x1080:r=30:d=5", "-c:v", "libx265", "-pix_fmt", "yuv420p10le", "-x265-params", "colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc") $f15

# 16. noisy.mp4
$f16 = Join-Path $OutDir "noisy.mp4"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=1920x1080:r=30:d=5", "-vf", "noise=alls=30:allf=t+u", "-c:v", "libx264", "-pix_fmt", "yuv420p") $f16

# 17. blocky.mp4
$f17 = Join-Path $OutDir "blocky.mp4"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=1920x1080:r=30:d=5", "-b:v", "150k", "-c:v", "libx264", "-pix_fmt", "yuv420p") $f17

# 18. soft.mp4
$f18 = Join-Path $OutDir "soft.mp4"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=1920x1080:r=30:d=5", "-vf", "gblur=sigma=4", "-c:v", "libx264", "-pix_fmt", "yuv420p") $f18

# 19. black_segment.mp4
$f19 = Join-Path $OutDir "black_segment.mp4"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=1920x1080:r=30:d=10", "-vf", "drawbox=c=black:t=fill:enable='between(t,4,6)'", "-c:v", "libx264", "-pix_fmt", "yuv420p") $f19

# 20. freeze_segment.mp4
$f20 = Join-Path $OutDir "freeze_segment.mp4"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=1920x1080:r=30:d=10", "-filter_complex", "[0:v][0:v]freezeframes=first=90:last=180:replace=89", "-c:v", "libx264", "-pix_fmt", "yuv420p") $f20

# 21. letterbox.mp4
$f21 = Join-Path $OutDir "letterbox.mp4"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=1920x800:r=30:d=5", "-vf", "pad=1920:1080:0:140", "-c:v", "libx264", "-pix_fmt", "yuv420p") $f21

# 22. video_only.mp4
$f22 = Join-Path $OutDir "video_only.mp4"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=1920x1080:r=30:d=5", "-an", "-c:v", "libx264", "-pix_fmt", "yuv420p") $f22

# 23. mono_44k.mp4
$f23 = Join-Path $OutDir "mono_44k.mp4"
Run-Ffmpeg @("-f", "lavfi", "-i", "testsrc2=s=1920x1080:r=30:d=5", "-f", "lavfi", "-i", "sine=f=440:sample_rate=44100:d=5", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-ac", "1", "-ar", "44100") $f23

# 24. not_a_video.mp4
$f24 = Join-Path $OutDir "not_a_video.mp4"
if (-not (Test-Path $f24)) {
    Write-Host "  [GEN]  not_a_video.mp4..."
    "This is plain text content renamed as mp4" | Set-Content -Path $f24 -Encoding utf8
} else {
    Write-Host "  [SKIP] not_a_video.mp4 already exists."
}

# 25. corrupt_truncated.mp4 (truncated stream without complete moov box)
$f25 = Join-Path $OutDir "corrupt_truncated.mp4"
if (-not (Test-Path $f25)) {
    if (Test-Path $f1) {
        Write-Host "  [GEN]  corrupt_truncated.mp4..."
        $bytes = [System.IO.File]::ReadAllBytes($f1)
        $len = [Math]::Min(500, $bytes.Length)
        $truncated = New-Object byte[] $len
        [Array]::Copy($bytes, $truncated, $len)
        [System.IO.File]::WriteAllBytes($f25, $truncated)
    }
} else {
    Write-Host "  [SKIP] corrupt_truncated.mp4 already exists."
}

Write-Host "Test media generation finished."
