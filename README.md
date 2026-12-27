<p align="center">
  <img src="assets/banner.svg" alt="GPUPress Studio — Native Rust GPU Video &amp; Reel Transcoder" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/Bas1cVisuals/GPUPress-Studio/releases/latest"><img src="https://img.shields.io/github/v/release/Bas1cVisuals/GPUPress-Studio?style=flat-square&color=34D399&label=Release" alt="Latest Release" /></a>
  <a href="https://github.com/Bas1cVisuals/GPUPress-Studio/releases"><img src="https://img.shields.io/github/downloads/Bas1cVisuals/GPUPress-Studio/total?style=flat-square&color=38BDF8&label=Downloads" alt="Total Downloads" /></a>
  <a href="https://github.com/Bas1cVisuals/GPUPress-Studio/stargazers"><img src="https://img.shields.io/github/stars/Bas1cVisuals/GPUPress-Studio?style=flat-square&color=C4B5FD&label=Stars" alt="GitHub Stars" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-F4F5F7?style=flat-square" alt="MIT License" /></a>
  <img src="https://img.shields.io/badge/Built%20with-Rust-F4F5F7?style=flat-square&logo=rust&logoColor=0D0E11" alt="Built with Rust" />
  <img src="https://img.shields.io/badge/Platform-Windows%20x64-38BDF8?style=flat-square&logo=windows&logoColor=white" alt="Windows x64" />
  <img src="https://img.shields.io/badge/GPU-NVIDIA%20NVENC-76B900?style=flat-square&logo=nvidia&logoColor=white" alt="NVIDIA NVENC" />
  <img src="https://img.shields.io/badge/Telemetry-Zero-14161B?style=flat-square" alt="Zero Telemetry" />
  <a href="https://www.patreon.com/RiteshBera"><img src="https://img.shields.io/badge/Patreon-Support-FF424D?style=flat-square&logo=patreon&logoColor=white" alt="Support on Patreon" /></a>
</p>

<h3 align="center">Fast, free, open-source native Rust GPU video &amp; reel transcoder</h3>

<p align="center">
  Shrink and master <strong>4K/1080p horizontal videos</strong> and <strong>9:16 vertical Reels</strong> at hardware speed using NVIDIA NVENC — with a built-in <strong>Smart Orientation Guard</strong> that guarantees your smartphone clips never export sideways, squished, or corrupted.
</p>

<p align="center">
  <a href="https://github.com/Bas1cVisuals/GPUPress-Studio/releases/latest"><strong>⬇ Download Windows</strong></a> ·
  <a href="https://gpupress.bas1cvisuals.online/"><strong>Official Website</strong></a> ·
  <a href="https://bas1cvisuals.online/gpupress-studio"><strong>BAS1C VISUALS Page</strong></a> ·
  <a href="https://www.patreon.com/RiteshBera"><strong>Support on Patreon</strong></a> ·
  <a href="https://github.com/sponsors/Bas1cVisuals"><strong>GitHub Sponsors</strong></a>
</p>

---

## Download (Windows 10 / 11 x64)

Grab the latest build from **[v1.0.0 Releases](https://github.com/Bas1cVisuals/GPUPress-Studio/releases/tag/v1.0.0)**:

| Build | Best For | Size |
| :--- | :--- | :--- |
| **[`GPUPress-Setup-v1.0.0.exe`](https://github.com/Bas1cVisuals/GPUPress-Studio/releases/download/v1.0.0/GPUPress-Setup-v1.0.0.exe)** | Standard Windows installer (Start Menu shortcut, optional Desktop icon, clean uninstaller) | `3.73 MB` |
| **[`GPUPress-v1.0.0-windows-x64.exe`](https://github.com/Bas1cVisuals/GPUPress-Studio/releases/download/v1.0.0/GPUPress-v1.0.0-windows-x64.exe)** | Single-file standalone portable executable — drop anywhere and run | `4.89 MB` |

> **One-Time Requirement (FFmpeg + FFprobe):**
> GPUPress Studio drives your local `ffmpeg` and `ffprobe` binaries directly (zero bundled bloat, always easy to update). If you don't already have them installed, run once in PowerShell:
> ```powershell
> winget install Gyan.FFmpeg
> ```
> GPUPress automatically detects `ffmpeg` and `ffprobe` on your system `PATH` or inside a `bin\` folder next to `gpupress.exe`.

---

## Interface &amp; Pipeline Visuals

> *Note: These 1200×720 showcase visuals faithfully illustrate GPUPress Studio's actual `egui` workspace layout, palette, badges, preset suite, and Smart Orientation Guard pipeline derived directly from `src/app.rs` and `src/planner.rs`.*

<table>
  <tr>
    <td width="50%" align="center">
      <a href="docs/screenshots/01-queue-workflow.png"><img src="docs/screenshots/01-queue-workflow.png" alt="GPUPress Studio Queue Workflow" width="100%" /></a>
      <br /><strong>Queue Workflow</strong> — Drag &amp; drop Reels or Videos, <code>9:16 REEL</code> / <code>16:9 VIDEO</code> badges, live progress, <code>SAVING TO</code> bar &amp; quick preset pills
    </td>
    <td width="50%" align="center">
      <a href="docs/screenshots/02-orientation-guard.png"><img src="docs/screenshots/02-orientation-guard.png" alt="GPUPress Studio Smart Orientation Guard" width="100%" /></a>
      <br /><strong>Smart Orientation Guard</strong> — Why typical <code>scale_cuda</code> pipelines flip smartphone Reels sideways vs. GPUPress's <code>NVENC Upright</code> routing
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <a href="docs/screenshots/03-presets-manual.png"><img src="docs/screenshots/03-presets-manual.png" alt="GPUPress Studio Preset Suite and Manual Encoder" width="100%" /></a>
      <br /><strong>Preset Suite &amp; Manual Mode</strong> — 20 curated creator presets + CQ <code>14–32</code>, <code>p1–p7</code>, resolution cap (no upscale) &amp; HDR metadata controls
    </td>
    <td width="50%" align="center">
      <a href="docs/screenshots/04-config-hardware.png"><img src="docs/screenshots/04-config-hardware.png" alt="GPUPress Studio Hardware Diagnostics and Config" width="100%" /></a>
      <br /><strong>Hardware Diagnostics &amp; Config</strong> — Auto-detected NVENC capabilities, output modes, filename suffix &amp; 4-step post-encode validation gate
    </td>
  </tr>
</table>

---

## Quick Start (3 Steps)

1. **Launch `GPUPress`** — check the bottom-left status dot: a green **`● RTX`** indicator confirms your NVIDIA GPU and NVENC encoders are ready. (CPU software fallback works automatically if no NVIDIA GPU is detected.)
2. **Drag &amp; drop** clips or folders into the Queue window (or click **`+ Add Videos`** / **`+ Folder`**). GPUPress analyzes every file with `ffprobe`, loads upright preview thumbnails, and tags **`9:16 REEL`**, **`16:9 VIDEO`**, or **`HDR`** badges.
3. **Select a preset** from the bottom pill bar (or customize in **`Presets` → `Manual`**) and click **`Compress`**. Completed cards report exact **`Before MB → After MB (% saved)`** plus a one-click **`Show in Folder`** button.

---

## How Smart Orientation Guard Works

Modern iPhone and Android vertical clips frequently store raw sensor pixels sideways (`1920×1080` or `3840×2160`) with a **`-90°` Display Matrix** rotation tag. Standard FFmpeg hardware pipelines (`-hwaccel_output_format cuda` + `scale_cuda`) ignore `-autorotate`, producing sideways or squished exports that break Instagram, Premiere Pro, and DaVinci Resolve.

GPUPress Studio fixes this structurally before and after every encode:

```mermaid
flowchart LR
    A["Input Video\n(MP4 / MOV / MKV / MTS)"] --> B["FFprobe Scan\n(Display Matrix, HDR, FPS, Audio)"]
    B --> C{"Dolby Vision?"}
    C -- Yes --> D["Safely Blocked\n(Prevents metadata loss)"]
    C -- No --> E{"Rotation Tag\n≠ 0°?"}
    E -- "Yes (e.g. -90° Reel)" --> F["NVENC Upright Pipeline\n(-autorotate + Lanczos scale\n+ NVENC GPU encode)"]
    E -- "No (0°)" --> G["Full GPU Pipeline\n(NVDEC + scale_cuda + NVENC)"]
    F --> H["Atomic .partial Temp Write\n(UUID-isolated)"]
    G --> H
    H --> I["Post-Encode FFprobe Gate\n(Size · Orientation · AR ≤ 2%\nRotation · Codec · Audio · Duration)"]
    I -- Pass --> J["Atomic Rename\n→ Final File ✓"]
    I -- Fail --> K["Delete .partial &\nReport Reason"]
```

---

## GPUPress Studio vs. Typical Alternatives

| Feature | GPUPress Studio | Hand-Rolled FFmpeg Scripts | HandBrake |
| :--- | :---: | :---: | :---: |
| **Smart Orientation Guard (rotated Reels)** | Built-in + FFprobe verified | Easy to break with `scale_cuda` | Manual filter tuning |
| **Auto-routes rotated clips off `scale_cuda`** | Yes (automatic) | No | No |
| **Post-encode validation before finalizing** | Yes (atomic `.partial` → rename) | No | No |
| **Tiny native binary size** | **~4.9 MB** (Rust) | Script + memory | Larger runtime |
| **Startup time** | Instant | CLI | Moderate |
| **Dolby Vision accidental-strip protection** | Blocked with clear message | Silent metadata loss | Silent drop |
| **Edit intermediates (`ProRes` / `DNxHR`)** | Built-in (`Proxy`, `LT`, `422`, `SQ`, `HQ`) | CLI flags | Limited |
| **Automatic GPU → CPU encoder fallback** | Yes | No | Manual |
| **Ads, accounts, or telemetry** | **Zero** | Zero | Zero |

---

## Complete Preset Suite (20 Built-In Presets)

All presets enforce **Orientation Lock** and **No Upscaling** (a 720p clip never gets artificially inflated to 4K). Quality presets (`p4–p7`) automatically enable **Spatial AQ** (`-spatial-aq 1 -aq-strength 8`) for cleaner gradients and skin tones; Turbo presets (`p1–p2`) stay lean for peak GPU throughput.

| Category | Preset | Target | Codec / CQ / Speed | HDR Safe |
| :--- | :--- | :--- | :--- | :---: |
| **Adaptive Master** | `Master 1080p — H.264` | H &amp; V auto | H.264 · CQ 17 · `p6` | — |
| **Adaptive Master** | `Master 4K — HEVC 10-bit` | H &amp; V auto | HEVC · CQ 18 · `p6` | Yes |
| **Adaptive Master** | `Master 4K — AV1 Next-Gen` | H &amp; V auto | AV1 · CQ 22 · `p6` | Yes |
| **Reel 9:16** | `Vertical 1080p — Fast (Reels / Shorts)` | 9:16 Native | H.264 · CQ 20 · `p4` | — |
| **Reel 9:16** | `Vertical 1080p — Master` | 9:16 Native | H.264 · CQ 17 · `p6` | — |
| **Reel 9:16** | `Vertical 4K — HEVC Master` | 9:16 Native | HEVC · CQ 18 · `p6` | Yes |
| **Reel 9:16** | `Vertical 4K — AV1 Next-Gen` | 9:16 Native | AV1 · CQ 22 · `p6` | Yes |
| **Video 16:9** | `Horizontal 1080p — Fast` | 16:9 Native | H.264 · CQ 20 · `p4` | — |
| **Video 16:9** | `Horizontal 1080p — Master` | 16:9 Native | H.264 · CQ 17 · `p6` | — |
| **Video 16:9** | `Horizontal 1440p — YouTube (HEVC)` | 16:9 Native | HEVC · CQ 18 · `p6` | Yes |
| **Video 16:9** | `Horizontal 4K — YouTube Master` | 16:9 Native | HEVC · CQ 17 · `p6` | Yes |
| **Video 16:9** | `Horizontal 4K — AV1 Archive` | 16:9 Native | AV1 · CQ 20 · `p6` | Yes |
| **Turbo GPU** | `Turbo GPU Draft — 1080p` | H &amp; V auto | H.264 · CQ 22 · `p2` | — |
| **Turbo GPU** | `Turbo GPU Draft — 720p` | H &amp; V auto | H.264 · CQ 23 · `p1` | — |
| **Edit / Pro** | `H.264 Proxy 1080p` | Short GOP 15 | H.264 · CQ 22 · `p4` | — |
| **Edit / Pro** | `ProRes Proxy (MOV)` | 10-bit 4:2:2 | `prores_ks` · CPU | Yes |
| **Edit / Pro** | `ProRes LT (MOV)` | 10-bit 4:2:2 | `prores_ks` · Source Res | Yes |
| **Edit / Pro** | `ProRes 422 (MOV)` | 10-bit 4:2:2 | `prores_ks` · Source Res | Yes |
| **Edit / Pro** | `DNxHR SQ (MOV)` | Avid / Resolve | `dnxhd` · Source Res | Yes |
| **Edit / Pro** | `DNxHR HQ (MOV)` | Avid / Resolve | `dnxhd` · Source Res | Yes |

> **Automatic VFR → CFR Stabilization:** Variable-frame-rate screen recordings and smartphone captures detected by `ffprobe` are automatically conformed to constant frame rate for smoother timeline editing and audio sync.

---

## Manual Encoder Mode &amp; Config

Switch to **`Presets` → `Manual`** for full custom control (Orientation Lock and post-encode validation remain active):

- **Codec:** `H.264` · `HEVC` · `AV1` *(automatically disabled if your GPU/FFmpeg lacks the encoder)*
- **Max Resolution:** `Source` · `720p` · `1080p` · `1440p` · `4K` *(never upscales smaller footage)*
- **Quality (`CQ 14–32`):** smooth constant-quality VBR slider (`Master`, `Balanced`, `Compact`, `Smallest`)
- **GPU Speed:** `p1 Turbo` → `p7 Best`
- **Frame Rate:** `Keep Source` · `30 fps` · `60 fps`
- **Audio:** `Auto Copy` (remuxes AAC/MP3/AC3/EAC3/ALAC and PCM in MOV losslessly) or `AAC 128k / 192k / 320k`
- **Container:** `MP4` · `MOV` · `MKV` *(with `+faststart` enabled automatically on MP4/MOV)*
- **HDR:** `Preserve 10-bit HDR metadata` *(uses `p010le` / `main10` and preserves color primaries, transfer, space &amp; range)*

In **`Config`**, tailor file behavior — saved automatically to `%APPDATA%\GPUPress\settings.json`:
- Fixed output folder (default `Videos\GPUPress`) or save beside source files
- Custom filename suffix (default `_gpupress`) with automatic collision numbering (`_1`, `_2`, …)
- Prefer NVIDIA GPU acceleration (with automatic CPU fallback)
- Force AAC audio re-encode
- Overwrite existing files (off by default for safety)
- Open output folder automatically when batch finishes

---

## FAQ

<details>
<summary><strong>Does GPUPress Studio work without an NVIDIA GPU?</strong></summary>
<br />
Yes. If no NVIDIA GPU or NVENC encoder is detected, GPUPress Studio automatically falls back to CPU software encoding (<code>libx264</code>, <code>libx265</code>, <code>prores_ks</code>, <code>dnxhd</code>). AV1 hardware encoding requires an AV1-NVENC-capable GPU (e.g., RTX 40/50 series).
</details>

<details>
<summary><strong>Why isn't FFmpeg bundled inside the installer?</strong></summary>
<br />
Keeping FFmpeg external keeps GPUPress Studio at <code>~3.7 MB</code> (installer) / <code>~4.9 MB</code> (portable) and lets you update FFmpeg independently with <code>winget upgrade Gyan.FFmpeg</code>. Alternatively, drop <code>ffmpeg.exe</code> and <code>ffprobe.exe</code> into a <code>bin\</code> folder beside <code>gpupress.exe</code>.
</details>

<details>
<summary><strong>Why does GPUPress block Dolby Vision re-encoding?</strong></summary>
<br />
Re-encoding Dolby Vision without specialized dynamic-metadata mastering tools strips or corrupts the DoVi RPU layer, causing washed-out or magenta/green playback. GPUPress refuses to silently ruin your master and displays a clear notice instead.
</details>

<details>
<summary><strong>What video formats can I drop in?</strong></summary>
<br />
Common creator containers including <code>.mp4</code>, <code>.mov</code>, <code>.mkv</code>, <code>.m4v</code>, <code>.avi</code>, <code>.webm</code>, <code>.ts</code>, <code>.mts</code>, and <code>.m2ts</code> — individually or by dropping entire folders.
</details>

---

## Architecture &amp; Build from Source

<details>
<summary><strong>Expand source layout &amp; Rust build instructions</strong></summary>
<br />

```text
src/
├── main.rs         # Entry point, window icon & eframe bootstrap
├── app.rs          # egui UI (Queue, Presets, GPU, Config tabs)
├── hardware.rs     # FFmpeg/FFprobe locator, nvidia-smi & encoder detection
├── media.rs        # FFprobe JSON parser, Display Matrix rotation & HDR classifier
├── presets.rs      # 20 built-in presets across 5 categories & codec definitions
├── planner.rs      # Smart Orientation Guard, FFmpeg arg builder & validator
├── worker.rs       # Background batch runner, progress parser & atomic .partial writes
├── thumbnail.rs    # Upright preview thumbnail extraction
├── settings.rs     # Persistent JSON settings (%APPDATA%\GPUPress\settings.json)
└── icon.rs         # Procedural application icon generator
```

```powershell
git clone https://github.com/Bas1cVisuals/GPUPress-Studio.git
cd GPUPress-Studio

cargo test
cargo build --release
```

Output binary: `target\release\gpupress.exe` (built with `opt-level = 3`, `lto = true`, `codegen-units = 1`, `strip = true`).

See **[CONTRIBUTING.md](CONTRIBUTING.md)** for development guidelines and **[SECURITY.md](SECURITY.md)** for our safety and integrity guarantees.

</details>

---

## Support GPUPress Studio

GPUPress Studio is **100% free, native Rust, ad-free, and open source forever**. If it speeds up your editing or social publishing workflow, consider supporting future codec presets, hardware backends, and releases:

- **[♥ Support on Patreon (RiteshBera)](https://www.patreon.com/RiteshBera)**
- **[♥ Sponsor @Bas1cVisuals on GitHub Sponsors](https://github.com/sponsors/Bas1cVisuals)**
- **Star this repository** so more creators discover it

More free apps by **BAS1C VISUALS**: [OmniGrab](https://omnigrab.bas1cvisuals.online/) · [Bloom Studio](https://bloomstudio.bas1cvisuals.online/) · [All Apps](https://bas1cvisuals.online/apps)

---

## License

Released under the [MIT License](LICENSE). Built by **BAS1C VISUALS** (Ritesh Bera).
