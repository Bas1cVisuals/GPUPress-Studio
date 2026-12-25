use std::path::Path;
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Decoded RGBA thumbnail ready to upload to egui as a TextureHandle.
pub struct ThumbImage {
    pub job_id: usize,
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// Extracts a single upright, auto-rotated thumbnail frame from `input` using FFmpeg.
pub fn extract_thumbnail(
    ffmpeg: &Path,
    input: &Path,
    job_id: usize,
    duration_secs: f64,
    is_portrait: bool,
) -> Option<ThumbImage> {
    let seek = if duration_secs > 1.5 {
        (duration_secs * 0.15).clamp(0.3, 3.0)
    } else {
        0.0
    };
    let scale = if is_portrait {
        "scale=240:426:force_original_aspect_ratio=decrease"
    } else {
        "scale=426:240:force_original_aspect_ratio=decrease"
    };

    let mut cmd = Command::new(ffmpeg);
    cmd.arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-autorotate");
    if seek > 0.0 {
        cmd.arg("-ss").arg(format!("{seek:.2}"));
    }
    cmd.arg("-i")
        .arg(input)
        .args([
            "-frames:v",
            "1",
            "-vf",
            scale,
            "-f",
            "image2pipe",
            "-vcodec",
            "png",
            "pipe:1",
        ]);

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd.output().ok()?;
    if !output.status.success() || output.stdout.is_empty() {
        return None;
    }

    let img = image::load_from_memory_with_format(&output.stdout, image::ImageFormat::Png).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some(ThumbImage {
        job_id,
        width: w as usize,
        height: h as usize,
        rgba: rgba.into_raw(),
    })
}
