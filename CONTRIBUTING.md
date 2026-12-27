# Contributing to GPUPress Studio

Thanks for helping make **GPUPress Studio** faster, safer, and more reliable for creators.

## Development Setup

### Prerequisites
- **Windows 10/11 (x64)** (primary target)
- **Rust toolchain** (stable, edition 2021) via [rustup.rs](https://rustup.rs)
- **FFmpeg + FFprobe** on `PATH` (or placed in a local `bin\` folder):
  ```powershell
  winget install Gyan.FFmpeg
  ```
- Optional for building the Windows installer: **Inno Setup 6**

### Build & Test

```powershell
git clone https://github.com/Bas1cVisuals/GPUPress-Studio.git
cd GPUPress-Studio

# Run unit tests (Orientation Guard, rotation routing, AQ flags, no-upscale rules)
cargo test

# Build optimized release binary (target\release\gpupress.exe)
cargo build --release
```

## Project Layout

```text
src/
├── main.rs         # Entry point, window icon & eframe bootstrap
├── app.rs          # egui UI (Queue, Presets, GPU, Config tabs & queue orchestration)
├── hardware.rs     # FFmpeg/FFprobe locator, nvidia-smi & encoder capability detection
├── media.rs        # FFprobe JSON parser, Display Matrix rotation & HDR classification
├── presets.rs      # 20 built-in presets across 5 categories & codec definitions
├── planner.rs      # Smart Orientation Guard, FFmpeg arg builder & post-encode validator
├── worker.rs       # Background batch runner, progress parser & atomic .partial writes
├── thumbnail.rs    # Upright preview thumbnail extraction
├── settings.rs     # Persistent JSON settings (%APPDATA%\GPUPress\settings.json)
└── icon.rs         # Procedural application icon generator
```

## Contribution Guidelines

- **Protect orientation & integrity invariants:** Never bypass `resolve_dimensions_locked`, `Pipeline::Nvenc` routing for rotated clips, or `validate_output`.
- **Add tests for planner/media changes:** Any change to rotation handling, HDR rules, or FFmpeg flags should include unit tests in `src/planner.rs`.
- **Keep arguments shell-free:** Always pass arguments as separate elements via `std::process::Command`.
- **Keep commits focused:** One logical improvement or bug fix per pull request, with clear before/after context.
- **UI consistency:** Match the low-glare obsidian/slate palette (`#0D0E11` / `#14161B` / `#1B1E25`, mint `#34D399`, Reel violet `#C4B5FD`, Video sky `#93C5FD`).

## Reporting Bugs & Requesting Features

Use the structured templates in [Issues](https://github.com/Bas1cVisuals/GPUPress-Studio/issues/new/choose). When reporting an encoding issue, please attach the output of `ffmpeg -version` and any `[GUARD]` / `[FALLBACK]` / `[PLAN ERROR]` log lines.

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).
