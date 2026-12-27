# Security & Integrity Policy

GPUPress Studio is designed to process local media files safely, transparently, and offline—with **zero telemetry, zero accounts, and zero background network calls**.

## Built-In Safety & Integrity Guarantees

1. **Atomic `.partial` Temp Writes**
   - Every encode writes to a unique `.gpupress-<uuid>.partial.<ext>` file inside the target directory instead of overwriting your final destination path directly.
   - Cancelled or failed encodes automatically delete the `.partial` file, preventing half-written or corrupted deliverables.
2. **Post-Encode FFprobe Validation Gate**
   - Before renaming `.partial` to the final output file, GPUPress Studio runs `ffprobe` on the encoded result and enforces:
     - Exact target resolution match (`width × height`).
     - Orientation lock (`Portrait` stays `Portrait`, `Landscape` stays `Landscape`).
     - Aspect-ratio drift within `≤ 2%`.
     - Residual rotation cleared (`~0°`) when the source contained a Display Matrix rotation tag.
     - Expected output codec, preserved audio stream (when source has audio), and duration within tolerance (`max(5%, 2s)`).
3. **Dolby Vision & HDR Safety Guard**
   - Dolby Vision streams are explicitly blocked from naive re-encoding with a clear error message so dynamic metadata is never silently stripped or broken.
   - 10-bit HDR preservation (`PQ` / `HLG`) is only permitted on HDR-capable codecs (`HEVC`, `AV1`, `ProRes`, `DNxHR SQ/HQ`).
4. **Collision-Safe Output Handling**
   - Overwrite protection is **off** by default—existing files receive numbered suffixes (`_1`, `_2`, …) unless you explicitly enable **Overwrite existing files** in **Config**.
5. **Argument Handling & Process Isolation**
   - `ffmpeg`, `ffprobe`, and `nvidia-smi` are invoked directly via Rust `std::process::Command` with discrete argument arrays (never through a shell interpreter like `cmd.exe /c`), preventing command injection from special characters in filenames or folder paths.
   - Windows console windows are suppressed with `CREATE_NO_WINDOW`.
6. **Zero Telemetry & Local-Only Settings**
   - GPUPress Studio never phones home, never embeds analytics, and never uploads media metadata.
   - User preferences are stored locally in `%APPDATA%\GPUPress\settings.json`.

## Supported Versions

| Version | Supported |
| :--- | :--- |
| `v1.0.x` | Yes |

## Reporting a Vulnerability

If you discover a security issue, unsafe FFmpeg argument handling, or a validation-gate bypass:

1. **Do not** open a public issue with exploit details or sensitive media samples.
2. Report privately via [GitHub Security Advisories](https://github.com/Bas1cVisuals/GPUPress-Studio/security/advisories/new) on `Bas1cVisuals/GPUPress-Studio`.
3. Include your GPUPress Studio version, Windows version, FFmpeg version (`ffmpeg -version`), and minimal reproduction steps.

We aim to acknowledge reports within 48 hours and ship a fix as promptly as possible.
