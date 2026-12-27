<p align="center">
  <img src="assets/banner.svg" alt="GPUPress Banner" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/Bas1cVisuals/GPUPress-Studio/releases/tag/v1.0.0"><img src="https://img.shields.io/badge/Release-v1.0.0-34D399?style=flat-square" alt="Release v1.0.0" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-F4F5F7?style=flat-square" alt="MIT License" /></a>
  <img src="https://img.shields.io/badge/Built%20with-Rust-F4F5F7?style=flat-square&logo=rust&logoColor=0D0E11" alt="Rust" />
  <img src="https://img.shields.io/badge/Platform-Windows%20x64-38BDF8?style=flat-square&logo=windows&logoColor=white" alt="Windows" />
  <img src="https://img.shields.io/badge/GPU-NVIDIA%20NVENC-76B900?style=flat-square&logo=nvidia&logoColor=white" alt="NVENC" />
  <img src="https://img.shields.io/badge/Telemetry-Zero-14161B?style=flat-square" alt="Zero Telemetry" />
  <a href="https://www.patreon.com/RiteshBera"><img src="https://img.shields.io/badge/Patreon-Support-FF424D?style=flat-square&logo=patreon&logoColor=white" alt="Support on Patreon" /></a>
</p>

<p align="center">
  <strong>Fast, free, open-source native Rust video &amp; reel transcoder</strong> — shrink and master horizontal videos &amp; vertical Reels using your GPU without flipping orientation or losing quality.
</p>

<p align="center">
  <a href="https://bas1cvisuals.online/gpupress-studio"><strong>Website</strong></a> ·
  <a href="https://github.com/Bas1cVisuals/GPUPress-Studio/releases/latest"><strong>Download</strong></a> ·
  <a href="https://www.patreon.com/RiteshBera"><strong>Support on Patreon</strong></a> ·
  <a href="https://github.com/sponsors/Bas1cVisuals"><strong>GitHub Sponsors</strong></a>
</p>

---

## Download (Windows x64)

Grab the latest build from the **[v1.0.0 Release](https://github.com/Bas1cVisuals/GPUPress-Studio/releases/tag/v1.0.0)**:

| Download | Best For | Size |
| :--- | :--- | :--- |
| **[`GPUPress-Setup-v1.0.0.exe`](https://github.com/Bas1cVisuals/GPUPress-Studio/releases/download/v1.0.0/GPUPress-Setup-v1.0.0.exe)** | Standard Windows installer (Start Menu, optional Desktop icon, clean uninstaller) | `3.73 MB` |
| **[`GPUPress-v1.0.0-windows-x64.exe`](https://github.com/Bas1cVisuals/GPUPress-Studio/releases/download/v1.0.0/GPUPress-v1.0.0-windows-x64.exe)** | Single-file standalone executable (no install needed) | `4.89 MB` |

> **One-Time Requirement (FFmpeg):**
> GPUPress uses FFmpeg under the hood. If you don't already have it installed, run once in PowerShell:
> ```powershell
> winget install Gyan.FFmpeg
> ```
> GPUPress automatically finds `ffmpeg` and `ffprobe` on your system `PATH` (or in a `bin\` folder beside `gpupress.exe`).

---

## Quick Start (3 Steps)

1. **Open `GPUPress`** — check the bottom-left dot: `● RTX` means your NVIDIA GPU is ready.
2. **Drag & drop** Reels or Videos into the window (or click **`+ Add Videos`** / **`+ Folder`**). Upright thumbnails load automatically with **`9:16 REEL`** or **`16:9 VIDEO`** badges.
3. **Pick a preset** from the bottom pill bar and click **`Compress`**. Finished cards show **`Before MB -> After MB (% saved)`** and a **`Show in Folder`** button.

---

## Why GPUPress?

- **Smart Orientation Guard (Never Flips Your Reels):** Smartphone Reels store raw pixels sideways with a `-90°` Display Matrix rotation tag. Standard FFmpeg CUDA pipelines (`scale_cuda`) ignore `-autorotate`, causing sideways/squished exports. GPUPress automatically detects rotated clips, routes them through **`NVENC Upright`** (bakes upright pixels, clears the rotation tag, encodes on your GPU), and **verifies orientation & aspect ratio via FFprobe** before finalizing.
- **Native Rust Performance:** Tiny standalone binary (`~4.9 MB`), instant startup, zero Python/Qt runtime, zero accounts, zero ads, zero telemetry.
- **Full Transparency:** Always-visible **`SAVING TO`** destination card (`Change` / `Open`), live pipeline indicator (`NVENC Upright` vs `NVDEC + CUDA + NVENC`), exact before/after file sizes, and atomic `.partial` temp writes.
- **Persistent Settings:** Output folder, save mode, suffix, preset, audio, HDR, and GPU preferences save automatically to `%APPDATA%\GPUPress\settings.json`.

---

## Preset Suite

| Category | Presets | When to Use |
| :--- | :--- | :--- |
| **Adaptive Master** | `Master 1080p — H.264`, `Master 4K — HEVC 10-bit`, `Master 4K — AV1 Next-Gen` | Adapts cleanly to both horizontal & vertical sources with Spatial AQ |
| **Reel 9:16** | `Vertical 1080p — Fast`, `Vertical 1080p — Master`, `Vertical 4K — HEVC`, `Vertical 4K — AV1` | Instagram Reels, YouTube Shorts, TikTok, WhatsApp |
| **Video 16:9** | `Horizontal 1080p — Fast`, `Horizontal 1080p — Master`, `Horizontal 1440p — YouTube`, `Horizontal 4K — YouTube`, `Horizontal 4K — AV1 Archive` | YouTube, client delivery, long-form archive |
| **Turbo GPU** | `Turbo GPU Draft — 1080p (p2)`, `Turbo GPU Draft — 720p (p1)` | Maximum NVENC throughput for quick reviews |
| **Edit / Pro** | `H.264 Proxy 1080p`, `ProRes Proxy/LT/422`, `DNxHR SQ/HQ` | Editing intermediates & short-GOP scrubbing |

---

## Manual Encoder Mode & Config

Switch to **`Presets` → `Manual`** for full custom control (with Orientation Lock still active):
- **Codec:** `H.264` · `HEVC` · `AV1` *(auto-disabled if unsupported)*
- **Max Resolution:** `Source` · `720p` · `1080p` · `1440p` · `4K` *(never upscales)*
- **Quality (CQ 14–32):** smooth slider (`Master`, `Balanced`, `Compact`, `Smallest`)
- **GPU Speed:** `p1 Turbo` → `p7 Best`
- **Frame Rate:** `Keep Source` · `30 fps` · `60 fps`
- **Audio:** `Auto Copy` · `AAC 128k` · `AAC 192k` · `AAC 320k`
- **Container:** `MP4` · `MOV` · `MKV`
- **HDR:** `Preserve 10-bit HDR metadata` *(Dolby Vision re-encoding is safely blocked with a clear message)*

In **`Config`**, configure fixed folder vs `Compressed/` subfolder beside source, custom filename suffix (`_gpupress`), prefer GPU toggle, open folder when done, Force AAC, and overwrite protection.

---

## Build from Source

```powershell
git clone https://github.com/Bas1cVisuals/GPUPress-Studio.git
cd GPUPress-Studio

cargo test
cargo build --release
```

Output binary: `target\release\gpupress.exe`

---

## Support GPUPress Studio

GPUPress Studio is **100% free, native Rust, and ad-free**. Back future GPU encoder presets, codecs, and updates:

- **[♥ Support on Patreon (RiteshBera)](https://www.patreon.com/RiteshBera)**
- **[♥ Sponsor @Bas1cVisuals on GitHub Sponsors](https://github.com/sponsors/Bas1cVisuals)**
- **Star the repo** so more creators discover it

---

## License

Released under the [MIT License](LICENSE). Free and open source forever.
