<p align="center">
  <img src="assets/banner.svg" alt="GPUPress Banner" width="100%" />
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-34D399?style=flat-square" alt="MIT License" /></a>
  <img src="https://img.shields.io/badge/Built%20with-Rust-F4F5F7?style=flat-square&logo=rust&logoColor=0D0E11" alt="Rust" />
  <img src="https://img.shields.io/badge/Platform-Windows-38BDF8?style=flat-square&logo=windows&logoColor=white" alt="Windows" />
  <img src="https://img.shields.io/badge/GPU-NVIDIA%20NVENC-76B900?style=flat-square&logo=nvidia&logoColor=white" alt="NVENC" />
  <img src="https://img.shields.io/badge/Telemetry-Zero-14161B?style=flat-square" alt="Zero Telemetry" />
</p>

<p align="center">
  <strong>Fast, free, open-source native Rust video &amp; reel transcoder</strong> built for creators who need reliable GPU-accelerated exports without flipping vertical Reels or losing quality.
</p>

---

## Why GPUPress?

- **Smart Orientation Guard (Reel ↔ Video Protection):** Smartphone Reels store raw pixels sideways with a `-90°` Display Matrix rotation tag. FFmpeg's `-autorotate` does not apply to CUDA hardware frames (`scale_cuda`), which causes sideways/squished exports in many tools. GPUPress automatically detects rotated clips, routes them through `NVENC` with upright auto-rotation baked in, and **verifies orientation & aspect ratio via FFprobe** before atomically renaming the output.
- **Native Rust Performance:** Single standalone executable (`~4.6 MB`), instant startup, zero Python/Qt runtime dependencies, zero telemetry, no accounts or paywalls.
- **Full Transparency:** Always-visible destination folder (`Change` / `Open`), live active pipeline indicator (`NVENC Upright` vs `NVDEC + CUDA + NVENC`), exact **before → after file size & % saved**, and one-click `Show in Folder`.
- **Automatic FFmpeg & FFprobe Discovery:** Checks bundled `bin/` first, then automatically falls back to system `PATH` (WinGet, Chocolatey, Scoop).
- **Atomic Safe Writes:** Every encode writes to a unique `.gpupress-<uuid>.partial.<ext>` temp file and only moves to the final filename after passing FFprobe validation.

## Preset Suite

| Category | Presets | Purpose |
| :--- | :--- | :--- |
| **Adaptive Master** | `Master 1080p H.264`, `Master 4K HEVC`, `Master 4K AV1` | Auto-adapts cleanly to both horizontal & vertical sources with Spatial AQ |
| **Reel 9:16** | `Vertical 1080p Fast`, `Vertical 1080p Master`, `Vertical 4K HEVC`, `Vertical 4K AV1` | Instagram Reels, YouTube Shorts, TikTok |
| **Video 16:9** | `Horizontal 1080p Fast`, `Horizontal 1080p Master`, `Horizontal 1440p YouTube`, `Horizontal 4K YouTube`, `Horizontal 4K AV1` | YouTube, client delivery, long-form archive |
| **Turbo GPU** | `Turbo GPU Draft 1080p (p2)`, `Turbo GPU Draft 720p (p1)` | Maximum NVENC throughput for quick reviews |
| **Edit / Pro** | `H.264 Proxy 1080p`, `ProRes Proxy/LT/422`, `DNxHR SQ/HQ` | Editing intermediates & short-GOP scrubbing |

## Manual Encoder Mode & Settings

Switch to **Presets → Manual** anytime for fine-grained control while keeping Orientation Lock active:
- **Codec:** `H.264`, `HEVC`, `AV1` (capability-gated to your hardware)
- **Max Resolution:** `Source`, `720p`, `1080p`, `1440p`, `4K` (never upscales)
- **Quality (CQ 14–32):** live label (`Master`, `Balanced`, `Compact`, `Smallest`)
- **GPU Speed:** `p1 Turbo` → `p7 Best`
- **Frame Rate:** `Keep Source`, `30 fps`, `60 fps`
- **Audio:** `Auto Copy`, `AAC 128k / 192k / 320k`
- **Container:** `MP4`, `MOV`, `MKV`
- **HDR:** `Preserve 10-bit HDR metadata`

All preferences persist automatically to `%APPDATA%\GPUPress\settings.json`.

## Build from Source

Requires [Rust](https://rustup.rs/) and `ffmpeg` + `ffprobe` (either in `bin/` beside the executable or on your system `PATH`):

```powershell
git clone https://github.com/Bas1cVisuals/GPUPress-Studio.git
cd GPUPress-Studio

cargo test
cargo build --release
```

The standalone binary is produced at:

```text
target\release\gpupress.exe
```

## License

Released under the [MIT License](LICENSE). Free and open source forever.
