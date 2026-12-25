use serde_json::Value;
use std::path::Path;
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    Landscape,
    Portrait,
    Square,
    Unknown,
}

impl Orientation {
    pub fn label(self) -> &'static str {
        match self {
            Orientation::Landscape => "VIDEO",
            Orientation::Portrait => "REEL",
            Orientation::Square => "SQUARE",
            Orientation::Unknown => "UNKNOWN",
        }
    }

    pub fn from_dimensions(width: u32, height: u32) -> Self {
        if width == 0 || height == 0 {
            Orientation::Unknown
        } else if width > height {
            Orientation::Landscape
        } else if width < height {
            Orientation::Portrait
        } else {
            Orientation::Square
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameRateType {
    Cfr,
    Vfr,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HdrKind {
    Sdr,
    Hlg,
    Pq,
    DolbyVision,
    HdrUnknown,
    Unknown,
}

impl HdrKind {
    pub fn is_hdr(self) -> bool {
        matches!(
            self,
            HdrKind::Hlg | HdrKind::Pq | HdrKind::DolbyVision | HdrKind::HdrUnknown
        )
    }

    pub fn badge(self) -> Option<&'static str> {
        match self {
            HdrKind::Hlg => Some("HLG HDR"),
            HdrKind::Pq => Some("HDR10 PQ"),
            HdrKind::DolbyVision => Some("DOLBY VISION"),
            HdrKind::HdrUnknown => Some("HDR"),
            HdrKind::Sdr | HdrKind::Unknown => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AudioInfo {
    pub codec_name: Option<String>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct MediaAnalysis {
    pub width: u32,
    pub height: u32,
    pub coded_width: u32,
    pub coded_height: u32,
    pub rotation_degrees: f64,
    pub orientation: Orientation,
    pub codec_name: Option<String>,
    pub pix_fmt: Option<String>,
    pub bit_depth: Option<u32>,
    pub nominal_fps: Option<f64>,
    pub avg_fps: Option<f64>,
    pub fps_type: FrameRateType,
    pub color_primaries: Option<String>,
    pub color_transfer: Option<String>,
    pub color_space: Option<String>,
    pub color_range: Option<String>,
    pub hdr_kind: HdrKind,
    pub audio: Option<AudioInfo>,
    pub format_name: Option<String>,
    pub duration_secs: Option<f64>,
    pub size_bytes: Option<u64>,
}

impl MediaAnalysis {
    pub fn aspect_label(&self) -> String {
        if self.width == 0 || self.height == 0 {
            return "?".to_string();
        }
        let ratio = self.width as f64 / self.height as f64;
        let common = [
            (16.0 / 9.0, "16:9"),
            (9.0 / 16.0, "9:16"),
            (4.0 / 5.0, "4:5"),
            (4.0 / 3.0, "4:3"),
            (3.0 / 4.0, "3:4"),
            (1.0, "1:1"),
            (21.0 / 9.0, "21:9"),
        ];
        for (target, label) in common {
            if (ratio - target).abs() <= 0.03 {
                return label.to_string();
            }
        }
        format!("{:.2}:1", ratio)
    }

    pub fn display_fps(&self) -> Option<f64> {
        self.avg_fps.or(self.nominal_fps)
    }

    pub fn from_ffprobe_json(json: &Value) -> Result<Self, String> {
        let streams = json
            .get("streams")
            .and_then(|v| v.as_array())
            .ok_or_else(|| "FFprobe output missing streams array.".to_string())?;

        let video = streams
            .iter()
            .find(|s| s.get("codec_type").and_then(|v| v.as_str()) == Some("video"))
            .ok_or_else(|| "No video stream found in file.".to_string())?;

        let coded_width = video.get("width").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        let coded_height = video.get("height").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        if coded_width == 0 || coded_height == 0 {
            return Err("Video stream has invalid zero dimensions.".to_string());
        }

        let rotation_degrees = parse_rotation(video);
        let rot_mod = (rotation_degrees.round() as i64).abs() % 180;
        let (width, height) = if rot_mod == 90 {
            (coded_height, coded_width)
        } else {
            (coded_width, coded_height)
        };
        let orientation = Orientation::from_dimensions(width, height);

        let nominal_fps = video
            .get("r_frame_rate")
            .and_then(|v| v.as_str())
            .and_then(parse_rational_fps);
        let avg_fps = video
            .get("avg_frame_rate")
            .and_then(|v| v.as_str())
            .and_then(parse_rational_fps);
        let fps_type = classify_fps(nominal_fps, avg_fps);

        let pix_fmt = opt_str(video.get("pix_fmt"));
        let bit_depth = infer_bit_depth(pix_fmt.as_deref()).or_else(|| {
            video
                .get("bits_per_raw_sample")
                .and_then(|v| v.as_str())
                .and_then(|s| s.parse::<u32>().ok())
        });

        let hdr_kind = classify_hdr(video);

        let audio = streams
            .iter()
            .find(|s| s.get("codec_type").and_then(|v| v.as_str()) == Some("audio"))
            .map(|a| AudioInfo {
                codec_name: opt_str(a.get("codec_name")),
                sample_rate: a
                    .get("sample_rate")
                    .and_then(|v| v.as_str().and_then(|s| s.parse::<u32>().ok()).or_else(|| v.as_u64().map(|n| n as u32))),
                channels: a.get("channels").and_then(|v| v.as_u64()).map(|n| n as u32),
            });

        let format = json.get("format");
        let format_name = format.and_then(|f| opt_str(f.get("format_name")));
        let duration_secs = format
            .and_then(|f| f.get("duration"))
            .and_then(|v| v.as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| v.as_f64()))
            .filter(|d| d.is_finite() && *d >= 0.0);
        let size_bytes = format
            .and_then(|f| f.get("size"))
            .and_then(|v| v.as_str().and_then(|s| s.parse::<u64>().ok()).or_else(|| v.as_u64()));

        Ok(Self {
            width,
            height,
            coded_width,
            coded_height,
            rotation_degrees,
            orientation,
            codec_name: opt_str(video.get("codec_name")),
            pix_fmt,
            bit_depth,
            nominal_fps,
            avg_fps,
            fps_type,
            color_primaries: opt_str(video.get("color_primaries")),
            color_transfer: opt_str(video.get("color_transfer")),
            color_space: opt_str(video.get("color_space")),
            color_range: opt_str(video.get("color_range")),
            hdr_kind,
            audio,
            format_name,
            duration_secs,
            size_bytes,
        })
    }
}

pub fn probe_media(ffprobe_path: &Path, input_path: &Path) -> Result<MediaAnalysis, String> {
    let mut cmd = Command::new(ffprobe_path);
    cmd.args([
        "-v",
        "error",
        "-show_entries",
        "format=duration,size,format_name",
        "-show_entries",
        "stream=index,codec_name,codec_type,width,height,r_frame_rate,avg_frame_rate,pix_fmt,bits_per_raw_sample,color_space,color_transfer,color_primaries,color_range,sample_rate,channels,duration:stream_tags=rotate:stream_side_data=side_data_type,rotation",
        "-of",
        "json",
    ])
    .arg(input_path);

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd
        .output()
        .map_err(|e| format!("Failed to run FFprobe: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("FFprobe failed: {}", stderr.trim()));
    }
    let json: Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Invalid FFprobe JSON: {e}"))?;
    MediaAnalysis::from_ffprobe_json(&json)
}

fn opt_str(v: Option<&Value>) -> Option<String> {
    v.and_then(|x| x.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn parse_rotation(video: &Value) -> f64 {
    if let Some(side_data) = video.get("side_data_list").and_then(|v| v.as_array()) {
        for item in side_data {
            let dtype = item
                .get("side_data_type")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if dtype.eq_ignore_ascii_case("display matrix") {
                if let Some(rot) = item
                    .get("rotation")
                    .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
                {
                    if rot.is_finite() {
                        return rot;
                    }
                }
            }
        }
    }
    if let Some(rot) = video
        .get("tags")
        .and_then(|t| t.get("rotate"))
        .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
    {
        if rot.is_finite() {
            return rot;
        }
    }
    0.0
}

fn parse_rational_fps(s: &str) -> Option<f64> {
    let s = s.trim();
    if let Some((num, den)) = s.split_once('/') {
        let n: f64 = num.trim().parse().ok()?;
        let d: f64 = den.trim().parse().ok()?;
        if d <= 0.0 || n <= 0.0 {
            return None;
        }
        let val = n / d;
        if val.is_finite() && val > 0.0 {
            Some(val)
        } else {
            None
        }
    } else {
        let val: f64 = s.parse().ok()?;
        if val.is_finite() && val > 0.0 {
            Some(val)
        } else {
            None
        }
    }
}

fn classify_fps(nominal: Option<f64>, avg: Option<f64>) -> FrameRateType {
    match (nominal, avg) {
        (Some(n), Some(a)) => {
            let tol = (n * 0.001).max(0.01);
            if (n - a).abs() <= tol {
                FrameRateType::Cfr
            } else {
                FrameRateType::Vfr
            }
        }
        _ => FrameRateType::Unknown,
    }
}

fn infer_bit_depth(pix_fmt: Option<&str>) -> Option<u32> {
    let name = pix_fmt?.to_ascii_lowercase();
    if name.starts_with("p010") || name.contains("10le") || name.contains("10be") {
        return Some(10);
    }
    if name.contains("12le") || name.contains("12be") {
        return Some(12);
    }
    if matches!(
        name.as_str(),
        "nv12" | "nv21" | "yuv420p" | "yuv422p" | "yuv444p" | "yuvj420p" | "yuvj422p"
    ) {
        return Some(8);
    }
    None
}

fn classify_hdr(video: &Value) -> HdrKind {
    let raw_str = video.to_string().to_ascii_lowercase();
    if raw_str.contains("dolby vision") || raw_str.contains("dovi") {
        return HdrKind::DolbyVision;
    }
    let transfer = video
        .get("color_transfer")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if transfer == "smpte2084" {
        return HdrKind::Pq;
    }
    if transfer == "arib-std-b67" {
        return HdrKind::Hlg;
    }
    if raw_str.contains("mastering display metadata")
        || raw_str.contains("content light level metadata")
    {
        return HdrKind::HdrUnknown;
    }
    let primaries = video
        .get("color_primaries")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if primaries == "bt2020" {
        return HdrKind::HdrUnknown;
    }
    if matches!(
        transfer.as_str(),
        "bt709" | "bt470m" | "bt470bg" | "smpte170m" | "smpte240m" | "iec61966-2-1"
    ) {
        return HdrKind::Sdr;
    }
    HdrKind::Unknown
}
