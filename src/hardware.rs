use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
pub struct HardwareCapabilities {
    pub ffmpeg_path: Option<PathBuf>,
    pub ffprobe_path: Option<PathBuf>,
    pub ffmpeg_version: String,
    pub gpu_name: Option<String>,
    pub gpu_vram_mb: Option<u64>,
    pub h264_nvenc: bool,
    pub hevc_nvenc: bool,
    pub av1_nvenc: bool,
    pub cuda: bool,
    pub scale_cuda: bool,
    pub nvdec_available: bool,
    pub available_encoders: BTreeSet<String>,
}

impl HardwareCapabilities {
    pub fn detect() -> Self {
        let ffmpeg_path = find_executable("ffmpeg.exe", "ffmpeg");
        let ffprobe_path = find_ffprobe(&ffmpeg_path);

        let mut caps = Self {
            ffmpeg_path: ffmpeg_path.clone(),
            ffprobe_path,
            ffmpeg_version: "Not found".to_string(),
            gpu_name: None,
            gpu_vram_mb: None,
            h264_nvenc: false,
            hevc_nvenc: false,
            av1_nvenc: false,
            cuda: false,
            scale_cuda: false,
            nvdec_available: false,
            available_encoders: BTreeSet::new(),
        };

        if let Some(ref ffmpeg) = ffmpeg_path {
            caps.ffmpeg_version = run_quiet(ffmpeg, &["-version"])
                .lines()
                .next()
                .unwrap_or("Unknown")
                .trim()
                .to_string();

            let encoders_out = run_quiet(ffmpeg, &["-hide_banner", "-encoders"]);
            caps.available_encoders = parse_capability_names(&encoders_out);
            caps.h264_nvenc = caps.available_encoders.contains("h264_nvenc");
            caps.hevc_nvenc = caps.available_encoders.contains("hevc_nvenc");
            caps.av1_nvenc = caps.available_encoders.contains("av1_nvenc");

            let hwaccels_out = run_quiet(ffmpeg, &["-hide_banner", "-hwaccels"]);
            caps.cuda = hwaccels_out
                .lines()
                .any(|l| l.trim().eq_ignore_ascii_case("cuda"));

            let decoders_out = run_quiet(ffmpeg, &["-hide_banner", "-decoders"]);
            let decoders = parse_capability_names(&decoders_out);
            caps.nvdec_available = caps.cuda && decoders.iter().any(|d| d.ends_with("_cuvid"));

            let filters_out = run_quiet(ffmpeg, &["-hide_banner", "-filters"]);
            caps.scale_cuda = filters_out
                .lines()
                .any(|l| l.split_whitespace().any(|tok| tok == "scale_cuda"));
        }

        if let Some((name, vram)) = detect_nvidia_gpu() {
            caps.gpu_name = Some(name);
            caps.gpu_vram_mb = vram;
        }

        caps
    }

    pub fn has_nvenc(&self) -> bool {
        self.gpu_name.is_some() && (self.h264_nvenc || self.hevc_nvenc || self.av1_nvenc)
    }

    pub fn has_full_gpu_pipeline(&self) -> bool {
        self.has_nvenc() && self.cuda && self.scale_cuda
    }

    pub fn has_encoder(&self, encoder: &str) -> bool {
        self.available_encoders.contains(encoder)
    }

    pub fn engine_label(&self) -> &'static str {
        if self.has_full_gpu_pipeline() {
            "NVDEC + CUDA + NVENC"
        } else if self.has_nvenc() {
            "CPU DECODE + NVENC"
        } else if self.ffmpeg_path.is_some() {
            "CPU SOFTWARE"
        } else {
            "FFMPEG MISSING"
        }
    }

    pub fn status_badge_text(&self) -> String {
        match (&self.gpu_name, self.has_full_gpu_pipeline(), self.has_nvenc()) {
            (Some(name), true, _) => format!("{}  ·  NVDEC + CUDA + NVENC", short_gpu_name(name)),
            (Some(name), false, true) => format!("{}  ·  NVENC READY", short_gpu_name(name)),
            (_, _, _) if self.ffmpeg_path.is_some() => "CPU SOFTWARE ENGINE".to_string(),
            _ => "FFMPEG NOT FOUND".to_string(),
        }
    }
}

fn short_gpu_name(name: &str) -> String {
    name.replace("NVIDIA GeForce ", "")
        .replace("NVIDIA ", "")
        .trim()
        .to_string()
}

fn find_executable(exe_name: &str, path_name: &str) -> Option<PathBuf> {
    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(dir) = current_exe.parent() {
            for candidate in [dir.join("bin").join(exe_name), dir.join(exe_name)] {
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        let local = cwd.join("bin").join(exe_name);
        if local.is_file() {
            return Some(local);
        }
    }
    which_in_path(exe_name).or_else(|| which_in_path(path_name))
}

fn find_ffprobe(ffmpeg_path: &Option<PathBuf>) -> Option<PathBuf> {
    if let Some(ffmpeg) = ffmpeg_path {
        if let Some(dir) = ffmpeg.parent() {
            let sibling = dir.join("ffprobe.exe");
            if sibling.is_file() {
                return Some(sibling);
            }
            let sibling_unix = dir.join("ffprobe");
            if sibling_unix.is_file() {
                return Some(sibling_unix);
            }
        }
    }
    find_executable("ffprobe.exe", "ffprobe")
}

fn which_in_path(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn parse_capability_names(output: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for line in output.lines() {
        let trimmed = line.trim_start();
        let mut parts = trimmed.split_whitespace();
        if let (Some(flags), Some(name)) = (parts.next(), parts.next()) {
            if flags.len() == 6
                && flags
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c == '.')
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
            {
                names.insert(name.to_string());
            }
        }
    }
    names
}

fn detect_nvidia_gpu() -> Option<(String, Option<u64>)> {
    let smi = which_in_path("nvidia-smi.exe").or_else(|| which_in_path("nvidia-smi"))?;
    let mut cmd = Command::new(smi);
    cmd.args(["--query-gpu=name,memory.total", "--format=csv,noheader,nounits"]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text.lines().find(|l| !l.trim().is_empty())?;
    let mut parts = line.split(',');
    let name = parts.next()?.trim().to_string();
    let vram = parts.next().and_then(|s| s.trim().parse::<u64>().ok());
    Some((name, vram))
}

fn run_quiet(exe: &Path, args: &[&str]) -> String {
    let mut cmd = Command::new(exe);
    cmd.args(args);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    match cmd.output() {
        Ok(out) => {
            let mut s = String::from_utf8_lossy(&out.stdout).to_string();
            if s.trim().is_empty() {
                s = String::from_utf8_lossy(&out.stderr).to_string();
            }
            s
        }
        Err(_) => String::new(),
    }
}
