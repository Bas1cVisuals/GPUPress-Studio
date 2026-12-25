use crate::hardware::HardwareCapabilities;
use crate::media::{FrameRateType, HdrKind, MediaAnalysis, Orientation};
use crate::presets::{Codec, Preset, ResolutionTier};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pipeline {
    Gpu,
    Nvenc,
    Cpu,
}

impl Pipeline {
    pub fn label(self) -> &'static str {
        match self {
            Pipeline::Gpu => "NVDEC + CUDA + NVENC",
            Pipeline::Nvenc => "CPU Decode + NVENC",
            Pipeline::Cpu => "CPU Software",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioStrategy {
    Copy,
    Aac,
}

#[derive(Debug, Clone)]
pub struct EncodingPlan {
    pub codec: Codec,
    pub output_width: u32,
    pub output_height: u32,
    pub source_orientation: Orientation,
    pub output_orientation: Orientation,
    pub source_has_rotation: bool,
    pub preset_auto_adapted: bool,
    pub cfr_fps: Option<f64>,
    pub audio_strategy: AudioStrategy,
    pub audio_bitrate_kbps: u32,
    pub container: &'static str,
    pub cq: Option<u8>,
    pub nvenc_preset: &'static str,
    pub gop_size: Option<u32>,
    pub hdr_preserve: bool,
    pub source_hdr: HdrKind,
    pub color_primaries: Option<String>,
    pub color_transfer: Option<String>,
    pub color_space: Option<String>,
    pub color_range: Option<String>,
}

/// Resolves target dimensions while HARD-LOCKING orientation and aspect ratio.
/// A Portrait Reel can NEVER become a Landscape Video, and vice versa.
pub fn resolve_dimensions_locked(
    src_w: u32,
    src_h: u32,
    tier: ResolutionTier,
) -> Result<(u32, u32), String> {
    if src_w == 0 || src_h == 0 {
        return Err("Source dimensions must be positive.".to_string());
    }
    let src_orient = Orientation::from_dimensions(src_w, src_h);

    let (raw_w, raw_h) = match tier.landscape_canvas() {
        None => (src_w, src_h),
        Some((cap_long, cap_short)) => {
            // Always orient the bounding box to match the source orientation!
            let (box_w, box_h) = if src_w < src_h {
                (cap_short, cap_long)
            } else {
                (cap_long, cap_short)
            };
            let scale = (box_w as f64 / src_w as f64)
                .min(box_h as f64 / src_h as f64)
                .min(1.0); // Never upscale by default
            let w = ((src_w as f64 * scale).round() as u32).max(2);
            let h = ((src_h as f64 * scale).round() as u32).max(2);
            (w, h)
        }
    };

    // Force even dimensions (required by yuv420p / NVENC / H.264 / HEVC / AV1)
    let out_w = (raw_w - (raw_w % 2)).max(2);
    let out_h = (raw_h - (raw_h % 2)).max(2);

    // Smart Orientation Guard: hard block any flip
    let out_orient = Orientation::from_dimensions(out_w, out_h);
    if src_orient != out_orient {
        return Err(format!(
            "Orientation Guard blocked transform: source is {} ({src_w}x{src_h}), output would be {} ({out_w}x{out_h}).",
            src_orient.label(),
            out_orient.label()
        ));
    }
    Ok((out_w, out_h))
}

pub fn create_plan(
    media: &MediaAnalysis,
    preset: &Preset,
    force_aac: bool,
) -> Result<EncodingPlan, String> {
    create_plan_with_overrides(media, preset, force_aac, 192, None)
}

pub fn create_plan_with_overrides(
    media: &MediaAnalysis,
    preset: &Preset,
    force_aac: bool,
    audio_bitrate_kbps: u32,
    force_fps: Option<f64>,
) -> Result<EncodingPlan, String> {
    if media.hdr_kind == HdrKind::DolbyVision {
        return Err(
            "Dolby Vision dynamic metadata cannot be preserved during re-encoding.".to_string(),
        );
    }

    let hdr_preserve = media.hdr_kind.is_hdr() && preset.preserve_hdr;
    if hdr_preserve && !preset.codec.is_hdr_capable() {
        return Err(format!(
            "{} cannot safely preserve 10-bit HDR. Choose HEVC, AV1, ProRes, or DNxHR SQ/HQ.",
            preset.codec.display_name()
        ));
    }

    let (output_width, output_height) =
        resolve_dimensions_locked(media.width, media.height, preset.resolution)?;
    let output_orientation = Orientation::from_dimensions(output_width, output_height);

    let preset_auto_adapted = (preset.orientation_hint == "vertical"
        && media.orientation == Orientation::Landscape)
        || (preset.orientation_hint == "horizontal"
            && media.orientation == Orientation::Portrait);

    let cfr_fps = if let Some(fps) = force_fps {
        Some(fps)
    } else {
        match media.fps_type {
            FrameRateType::Vfr => media.display_fps(),
            _ => None,
        }
    };

    let audio_strategy = if force_aac {
        AudioStrategy::Aac
    } else if let Some(ref audio) = media.audio {
        let codec = audio.codec_name.as_deref().unwrap_or("").to_ascii_lowercase();
        let copy_ok = match preset.container {
            "mp4" | "m4v" => matches!(codec.as_str(), "aac" | "mp3" | "ac3" | "eac3" | "alac"),
            "mov" => matches!(
                codec.as_str(),
                "aac" | "mp3" | "ac3" | "eac3" | "alac" | "pcm_s16le" | "pcm_s24le" | "pcm_s32le" | "pcm_f32le"
            ),
            _ => false,
        };
        if copy_ok {
            AudioStrategy::Copy
        } else {
            AudioStrategy::Aac
        }
    } else {
        AudioStrategy::Copy
    };

    let source_has_rotation = {
        let r = media.rotation_degrees.abs() % 360.0;
        r > 0.5 && (360.0 - r) > 0.5
    };

    Ok(EncodingPlan {
        codec: preset.codec,
        output_width,
        output_height,
        source_orientation: media.orientation,
        output_orientation,
        source_has_rotation,
        preset_auto_adapted,
        cfr_fps,
        audio_strategy,
        audio_bitrate_kbps,
        container: preset.container,
        cq: preset.cq,
        nvenc_preset: preset.nvenc_preset,
        gop_size: preset.gop_size,
        hdr_preserve,
        source_hdr: media.hdr_kind,
        color_primaries: media.color_primaries.clone(),
        color_transfer: media.color_transfer.clone(),
        color_space: media.color_space.clone(),
        color_range: media.color_range.clone(),
    })
}

pub fn resolve_pipelines(
    plan: &EncodingPlan,
    caps: &HardwareCapabilities,
    prefer_gpu: bool,
) -> Result<Vec<Pipeline>, String> {
    let mut list = Vec::new();

    if prefer_gpu {
        if let Some(enc) = plan.codec.nvenc_encoder() {
            if caps.has_nvenc() && caps.has_encoder(enc) {
                // CRITICAL: FFmpeg's -autorotate does NOT apply to CUDA hardware
                // frames (-hwaccel_output_format cuda + scale_cuda), which leaves
                // smartphone Reels sideways and squished inside a vertical box.
                // Route rotated clips through Pipeline::Nvenc so -autorotate
                // bakes pixels upright before NVENC GPU encoding.
                if caps.has_full_gpu_pipeline() && !plan.source_has_rotation {
                    list.push(Pipeline::Gpu);
                }
                list.push(Pipeline::Nvenc);
            }
        }
    }

    if let Some(enc) = plan.codec.software_encoder() {
        if caps.has_encoder(enc) {
            list.push(Pipeline::Cpu);
        }
    }

    if list.is_empty() {
        return Err(format!(
            "No available FFmpeg encoder found for {}.",
            plan.codec.display_name()
        ));
    }
    Ok(list)
}

pub fn build_ffmpeg_args(
    input: &Path,
    output: &Path,
    plan: &EncodingPlan,
    pipeline: Pipeline,
) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "-hide_banner".into(),
        "-nostats".into(),
        "-progress".into(),
        "pipe:1".into(),
        "-y".into(),
        "-autorotate".into(),
    ];

    if pipeline == Pipeline::Gpu {
        args.extend([
            "-hwaccel".into(),
            "cuda".into(),
            "-hwaccel_output_format".into(),
            "cuda".into(),
        ]);
    }

    args.extend([
        "-i".into(),
        input.to_string_lossy().to_string(),
        "-map".into(),
        "0:v:0".into(),
        "-map".into(),
        "0:a:0?".into(),
    ]);

    let vf = if pipeline == Pipeline::Gpu {
        format!("scale_cuda=w={}:h={}", plan.output_width, plan.output_height)
    } else {
        format!(
            "scale=w={}:h={}:flags=lanczos",
            plan.output_width, plan.output_height
        )
    };
    args.extend(["-vf".into(), vf]);

    match pipeline {
        Pipeline::Gpu | Pipeline::Nvenc => {
            let enc = plan.codec.nvenc_encoder().unwrap_or("h264_nvenc");
            args.extend([
                "-c:v".into(),
                enc.into(),
                "-preset".into(),
                plan.nvenc_preset.into(),
                "-tune".into(),
                "hq".into(),
                "-rc".into(),
                "vbr".into(),
                "-cq".into(),
                plan.cq.unwrap_or(18).to_string(),
                "-b:v".into(),
                "0".into(),
            ]);

            // Spatial AQ boosts gradients/skin tones on quality presets (p4-p7);
            // turbo presets (p1-p3) stay lean for maximum GPU throughput.
            if matches!(plan.nvenc_preset, "p4" | "p5" | "p6" | "p7") {
                args.extend(["-spatial-aq".into(), "1".into(), "-aq-strength".into(), "8".into()]);
            }

            match plan.codec {
                Codec::H264 => args.extend(["-profile:v".into(), "high".into()]),
                Codec::Hevc => {
                    let prof = if plan.hdr_preserve { "main10" } else { "main" };
                    args.extend(["-profile:v".into(), prof.into()]);
                }
                _ => {}
            }

            if plan.hdr_preserve {
                args.extend(["-pix_fmt".into(), "p010le".into()]);
            }
        }
        Pipeline::Cpu => {
            let enc = plan.codec.software_encoder().unwrap_or("libx264");
            args.extend(["-c:v".into(), enc.into()]);
            match plan.codec {
                Codec::H264 => {
                    args.extend([
                        "-preset".into(),
                        "medium".into(),
                        "-crf".into(),
                        plan.cq.unwrap_or(18).to_string(),
                        "-profile:v".into(),
                        "high".into(),
                        "-pix_fmt".into(),
                        "yuv420p".into(),
                    ]);
                }
                Codec::Hevc => {
                    args.extend([
                        "-preset".into(),
                        "medium".into(),
                        "-crf".into(),
                        plan.cq.unwrap_or(18).to_string(),
                    ]);
                    if plan.hdr_preserve {
                        args.extend(["-pix_fmt".into(), "yuv420p10le".into()]);
                    }
                }
                Codec::ProResProxy => args.extend([
                    "-profile:v".into(),
                    "0".into(),
                    "-pix_fmt".into(),
                    "yuv422p10le".into(),
                ]),
                Codec::ProResLt => args.extend([
                    "-profile:v".into(),
                    "1".into(),
                    "-pix_fmt".into(),
                    "yuv422p10le".into(),
                ]),
                Codec::ProRes422 => args.extend([
                    "-profile:v".into(),
                    "2".into(),
                    "-pix_fmt".into(),
                    "yuv422p10le".into(),
                ]),
                Codec::DnxHrLb => args.extend([
                    "-profile:v".into(),
                    "dnxhr_lb".into(),
                    "-pix_fmt".into(),
                    "yuv422p".into(),
                ]),
                Codec::DnxHrSq => args.extend([
                    "-profile:v".into(),
                    "dnxhr_sq".into(),
                    "-pix_fmt".into(),
                    "yuv422p10le".into(),
                ]),
                Codec::DnxHrHq => args.extend([
                    "-profile:v".into(),
                    "dnxhr_hq".into(),
                    "-pix_fmt".into(),
                    "yuv422p10le".into(),
                ]),
                Codec::Av1 => {}
            }
        }
    }

    if let Some(gop) = plan.gop_size {
        if !plan.codec.is_intermediate() {
            args.extend(["-g".into(), gop.to_string()]);
        }
    }

    if plan.hdr_preserve {
        if let Some(ref p) = plan.color_primaries {
            args.extend(["-color_primaries".into(), p.clone()]);
        }
        if let Some(ref t) = plan.color_transfer {
            args.extend(["-color_trc".into(), t.clone()]);
        }
        if let Some(ref s) = plan.color_space {
            args.extend(["-colorspace".into(), s.clone()]);
        }
        if let Some(ref r) = plan.color_range {
            args.extend(["-color_range".into(), r.clone()]);
        }
    }

    if let Some(fps) = plan.cfr_fps {
        args.extend([
            "-r".into(),
            format!("{fps:.6}").trim_end_matches('0').trim_end_matches('.').to_string(),
            "-fps_mode".into(),
            "cfr".into(),
        ]);
    } else {
        args.extend(["-fps_mode".into(), "passthrough".into()]);
    }

    match plan.audio_strategy {
        AudioStrategy::Copy => args.extend(["-c:a".into(), "copy".into()]),
        AudioStrategy::Aac => args.extend([
            "-c:a".into(),
            "aac".into(),
            "-b:a".into(),
            format!("{}k", plan.audio_bitrate_kbps),
            "-ar".into(),
            "48000".into(),
            "-ac".into(),
            "2".into(),
        ]),
    }

    args.extend(["-map_metadata".into(), "0".into()]);
    if matches!(plan.container, "mp4" | "m4v" | "mov") {
        args.extend(["-movflags".into(), "+faststart".into()]);
    }

    args.push(output.to_string_lossy().to_string());
    args
}

/// Post-encode validation gate run before atomically renaming .partial to final output.
pub fn validate_output(
    source: &MediaAnalysis,
    output: &MediaAnalysis,
    plan: &EncodingPlan,
) -> Result<(), String> {
    if output.width != plan.output_width || output.height != plan.output_height {
        return Err(format!(
            "Output size mismatch: expected {}x{}, got {}x{}.",
            plan.output_width, plan.output_height, output.width, output.height
        ));
    }

    // Smart Orientation & Aspect-Ratio Guard: never allow a Reel to become a Video!
    if source.orientation != output.orientation {
        return Err(format!(
            "Orientation Guard rejected output: source is {} ({}x{}), output is {} ({}x{}).",
            source.orientation.label(),
            source.width,
            source.height,
            output.orientation.label(),
            output.width,
            output.height
        ));
    }
    let src_ar = source.width as f64 / source.height as f64;
    let out_ar = output.width as f64 / output.height as f64;
    if (src_ar - out_ar).abs() / src_ar > 0.02 {
        return Err(format!(
            "Aspect-Ratio Guard rejected output: source {src_ar:.3} vs output {out_ar:.3}."
        ));
    }

    let out_rot = output.rotation_degrees.abs() % 360.0;
    if plan.source_has_rotation && out_rot > 0.5 && (360.0 - out_rot) > 0.5 {
        return Err(format!(
            "Rotation Guard rejected output: source rotation was not baked upright (remaining rotation: {:.1}°).",
            output.rotation_degrees
        ));
    }

    let expected_codec = plan.codec.expected_ffprobe_name();
    if let Some(ref actual) = output.codec_name {
        if actual != expected_codec {
            return Err(format!(
                "Codec mismatch: expected {expected_codec}, got {actual}."
            ));
        }
    }

    if source.audio.is_some() && output.audio.is_none() {
        return Err("Source has audio, but output lost its audio stream.".to_string());
    }

    if let (Some(src_d), Some(out_d)) = (source.duration_secs, output.duration_secs) {
        let tol = (src_d * 0.05).max(2.0);
        if (src_d - out_d).abs() > tol {
            return Err(format!(
                "Duration mismatch: source {src_d:.2}s vs output {out_d:.2}s."
            ));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::{AudioInfo, FrameRateType, HdrKind};
    use crate::presets::all_presets;

    fn sample_media(w: u32, h: u32, rot: f64) -> MediaAnalysis {
        let orient = Orientation::from_dimensions(w, h);
        MediaAnalysis {
            width: w,
            height: h,
            coded_width: w,
            coded_height: h,
            rotation_degrees: rot,
            orientation: orient,
            codec_name: Some("hevc".into()),
            pix_fmt: Some("yuv420p".into()),
            bit_depth: Some(8),
            nominal_fps: Some(30.0),
            avg_fps: Some(30.0),
            fps_type: FrameRateType::Cfr,
            color_primaries: None,
            color_transfer: None,
            color_space: None,
            color_range: None,
            hdr_kind: HdrKind::Sdr,
            audio: Some(AudioInfo {
                codec_name: Some("aac".into()),
                sample_rate: Some(48000),
                channels: Some(2),
            }),
            format_name: Some("mov,mp4".into()),
            duration_secs: Some(10.0),
            size_bytes: Some(1_000_000),
        }
    }

    #[test]
    fn portrait_reel_never_flips_to_landscape() {
        let reel_4k = sample_media(2160, 3840, -90.0);
        for preset in all_presets() {
            if preset.codec.is_intermediate() {
                continue;
            }
            let plan = create_plan(&reel_4k, &preset, false).unwrap();
            assert_eq!(plan.output_orientation, Orientation::Portrait, "{}", preset.id);
            assert!(plan.output_height > plan.output_width, "{}", preset.id);
        }
    }

    #[test]
    fn landscape_video_never_flips_to_portrait() {
        let vid_4k = sample_media(3840, 2160, 0.0);
        for preset in all_presets() {
            if preset.codec.is_intermediate() {
                continue;
            }
            let plan = create_plan(&vid_4k, &preset, false).unwrap();
            assert_eq!(plan.output_orientation, Orientation::Landscape, "{}", preset.id);
            assert!(plan.output_width > plan.output_height, "{}", preset.id);
        }
    }

    #[test]
    fn validation_rejects_orientation_flip() {
        let reel = sample_media(1080, 1920, 0.0);
        let flipped = sample_media(1920, 1080, 0.0);
        let preset = all_presets().into_iter().find(|p| p.id == "master_1080p_h264").unwrap();
        let plan = create_plan(&reel, &preset, false).unwrap();
        assert!(validate_output(&reel, &flipped, &plan).is_err());
    }

    #[test]
    fn aq_enabled_on_quality_presets_and_omitted_on_turbo() {
        let vid = sample_media(1920, 1080, 0.0);
        let presets = all_presets();
        let quality = presets.iter().find(|p| p.id == "master_1080p_h264").unwrap();
        let turbo = presets.iter().find(|p| p.id == "gpu_turbo_1080p").unwrap();

        let q_args = build_ffmpeg_args(
            Path::new("in.mp4"),
            Path::new("out.mp4"),
            &create_plan(&vid, quality, false).unwrap(),
            Pipeline::Gpu,
        );
        assert!(q_args.iter().any(|a| a == "-spatial-aq"));

        let t_args = build_ffmpeg_args(
            Path::new("in.mp4"),
            Path::new("out.mp4"),
            &create_plan(&vid, turbo, false).unwrap(),
            Pipeline::Gpu,
        );
        assert!(!t_args.iter().any(|a| a == "-spatial-aq"));
    }

    #[test]
    fn no_upscaling_smaller_source() {
        let (w, h) = resolve_dimensions_locked(720, 1280, ResolutionTier::P2160).unwrap();
        assert_eq!((w, h), (720, 1280));
    }

    #[test]
    fn rotated_smartphone_reel_skips_cuda_hwframes_to_prevent_sideways_squish() {
        let mut encoders = std::collections::BTreeSet::new();
        encoders.insert("h264_nvenc".to_string());
        let caps = HardwareCapabilities {
            ffmpeg_path: None,
            ffprobe_path: None,
            ffmpeg_version: "test".into(),
            gpu_name: Some("RTX 5060".into()),
            gpu_vram_mb: Some(8192),
            h264_nvenc: true,
            hevc_nvenc: false,
            av1_nvenc: false,
            cuda: true,
            scale_cuda: true,
            nvdec_available: true,
            available_encoders: encoders,
        };
        let preset = all_presets()
            .into_iter()
            .find(|p| p.id == "vertical_1080p_fast")
            .unwrap();

        // Rotated -90 deg smartphone Reel must NOT use Pipeline::Gpu (scale_cuda)
        let rotated_reel = sample_media(1080, 1920, -90.0);
        let plan_rot = create_plan(&rotated_reel, &preset, false).unwrap();
        assert!(plan_rot.source_has_rotation);
        let pipes_rot = resolve_pipelines(&plan_rot, &caps, true).unwrap();
        assert!(!pipes_rot.contains(&Pipeline::Gpu));
        assert_eq!(pipes_rot[0], Pipeline::Nvenc);

        // Non-rotated clip still uses the full Pipeline::Gpu
        let normal_reel = sample_media(1080, 1920, 0.0);
        let plan_norm = create_plan(&normal_reel, &preset, false).unwrap();
        assert!(!plan_norm.source_has_rotation);
        let pipes_norm = resolve_pipelines(&plan_norm, &caps, true).unwrap();
        assert_eq!(pipes_norm[0], Pipeline::Gpu);
    }
}
