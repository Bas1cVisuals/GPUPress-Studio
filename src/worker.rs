use crate::hardware::HardwareCapabilities;
use crate::media::{probe_media, MediaAnalysis};
use crate::planner::{
    build_ffmpeg_args, create_plan_with_overrides, resolve_pipelines, validate_output,
    EncodingPlan, Pipeline,
};
use crate::presets::Preset;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use uuid::Uuid;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
pub enum WorkerEvent {
    Log(String),
    JobStarted {
        job_id: usize,
        pipeline: Pipeline,
        output_path: PathBuf,
    },
    JobProgress {
        job_id: usize,
        percent: f32,
        fps: f32,
        speed: String,
    },
    JobDone {
        job_id: usize,
        output_path: PathBuf,
        output_size: u64,
        elapsed_secs: f32,
    },
    JobFailed {
        job_id: usize,
        error: String,
    },
    JobCancelled {
        job_id: usize,
    },
    BatchFinished,
}

#[derive(Debug, Clone)]
pub struct JobSpec {
    pub job_id: usize,
    pub input_path: PathBuf,
    pub media: MediaAnalysis,
    pub preset: Preset,
    pub output_dir: PathBuf,
    pub output_suffix: String,
    pub prefer_gpu: bool,
    pub force_aac: bool,
    pub audio_bitrate_kbps: u32,
    pub force_fps: Option<f64>,
    pub overwrite_existing: bool,
}

pub fn run_batch(
    jobs: Vec<JobSpec>,
    caps: HardwareCapabilities,
    cancel: Arc<AtomicBool>,
    tx: Sender<WorkerEvent>,
) {
    let ffmpeg = match caps.ffmpeg_path.clone() {
        Some(p) => p,
        None => {
            let _ = tx.send(WorkerEvent::Log("ERROR: FFmpeg not found.".into()));
            let _ = tx.send(WorkerEvent::BatchFinished);
            return;
        }
    };
    let ffprobe = match caps.ffprobe_path.clone() {
        Some(p) => p,
        None => {
            let _ = tx.send(WorkerEvent::Log("ERROR: FFprobe not found.".into()));
            let _ = tx.send(WorkerEvent::BatchFinished);
            return;
        }
    };

    for job in jobs {
        if cancel.load(Ordering::Relaxed) {
            let _ = tx.send(WorkerEvent::JobCancelled { job_id: job.job_id });
            continue;
        }

        let started = std::time::Instant::now();
        let plan = match create_plan_with_overrides(
            &job.media,
            &job.preset,
            job.force_aac,
            job.audio_bitrate_kbps,
            job.force_fps,
        ) {
            Ok(p) => p,
            Err(e) => {
                let _ = tx.send(WorkerEvent::Log(format!("[PLAN ERROR] {e}")));
                let _ = tx.send(WorkerEvent::JobFailed {
                    job_id: job.job_id,
                    error: e,
                });
                continue;
            }
        };

        let pipelines = match resolve_pipelines(&plan, &caps, job.prefer_gpu && job.preset.prefer_gpu) {
            Ok(list) => list,
            Err(e) => {
                let _ = tx.send(WorkerEvent::JobFailed {
                    job_id: job.job_id,
                    error: e,
                });
                continue;
            }
        };

        if let Err(e) = std::fs::create_dir_all(&job.output_dir) {
            let _ = tx.send(WorkerEvent::JobFailed {
                job_id: job.job_id,
                error: format!("Cannot create output folder: {e}"),
            });
            continue;
        }

        let final_path = unique_output_path(
            &job.output_dir,
            &job.input_path,
            &job.output_suffix,
            plan.container,
            job.overwrite_existing,
        );
        let partial_path = job.output_dir.join(format!(
            ".gpupress-{}.partial.{}",
            Uuid::new_v4().simple(),
            plan.container
        ));

        let mut last_err = String::new();
        let mut succeeded = false;
        let mut cancelled = false;

        for pipe in pipelines {
            if cancel.load(Ordering::Relaxed) {
                cancelled = true;
                break;
            }

            let _ = tx.send(WorkerEvent::JobStarted {
                job_id: job.job_id,
                pipeline: pipe,
                output_path: final_path.clone(),
            });
            let _ = tx.send(WorkerEvent::Log(format!(
                "[START] {} -> {}x{} ({}, {})",
                job.input_path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy(),
                plan.output_width,
                plan.output_height,
                plan.output_orientation.label(),
                pipe.label()
            )));

            let result = execute_ffmpeg(
                &ffmpeg,
                &job.input_path,
                &partial_path,
                &plan,
                pipe,
                job.media.duration_secs.unwrap_or(0.0),
                job.job_id,
                &cancel,
                &tx,
            );

            match result {
                Ok(()) => {
                    // Post-encode validation gate (Orientation, AR, Dimensions, Codec, Audio, Duration)
                    match probe_media(&ffprobe, &partial_path) {
                        Ok(out_media) => {
                            if let Err(e) = validate_output(&job.media, &out_media, &plan) {
                                let _ = std::fs::remove_file(&partial_path);
                                last_err = format!("Validation failed: {e}");
                                let _ = tx.send(WorkerEvent::Log(format!("[GUARD] {last_err}")));
                                break;
                            }
                            if job.overwrite_existing && final_path.exists() {
                                let _ = std::fs::remove_file(&final_path);
                            }
                            if let Err(e) = std::fs::rename(&partial_path, &final_path) {
                                let _ = std::fs::remove_file(&partial_path);
                                last_err = format!("Failed to finalize output: {e}");
                                break;
                            }
                            let output_size = std::fs::metadata(&final_path)
                                .map(|m| m.len())
                                .unwrap_or(0);
                            let _ = tx.send(WorkerEvent::Log(format!(
                                "[OK] Saved {} ({:.1} MB) in {:.2}s — Orientation verified: {} {}x{}",
                                final_path
                                    .file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy(),
                                output_size as f64 / (1024.0 * 1024.0),
                                started.elapsed().as_secs_f32(),
                                out_media.orientation.label(),
                                out_media.width,
                                out_media.height,
                            )));
                            let _ = tx.send(WorkerEvent::JobDone {
                                job_id: job.job_id,
                                output_path: final_path.clone(),
                                output_size,
                                elapsed_secs: started.elapsed().as_secs_f32(),
                            });
                            succeeded = true;
                            break;
                        }
                        Err(e) => {
                            let _ = std::fs::remove_file(&partial_path);
                            last_err = format!("Output probe failed: {e}");
                        }
                    }
                }
                Err(e) if e == "CANCELLED" => {
                    let _ = std::fs::remove_file(&partial_path);
                    cancelled = true;
                    break;
                }
                Err(e) => {
                    let _ = std::fs::remove_file(&partial_path);
                    last_err = e;
                    let _ = tx.send(WorkerEvent::Log(format!(
                        "[FALLBACK] {} failed: {last_err}",
                        pipe.label()
                    )));
                }
            }
        }

        if cancelled {
            let _ = tx.send(WorkerEvent::JobCancelled { job_id: job.job_id });
            let _ = tx.send(WorkerEvent::Log("[CANCELLED] Partial file cleaned up.".into()));
            break;
        } else if !succeeded {
            let _ = tx.send(WorkerEvent::JobFailed {
                job_id: job.job_id,
                error: last_err,
            });
        }
    }

    let _ = tx.send(WorkerEvent::BatchFinished);
}

#[allow(clippy::too_many_arguments)]
fn execute_ffmpeg(
    ffmpeg: &Path,
    input: &Path,
    output: &Path,
    plan: &EncodingPlan,
    pipeline: Pipeline,
    duration_secs: f64,
    job_id: usize,
    cancel: &Arc<AtomicBool>,
    tx: &Sender<WorkerEvent>,
) -> Result<(), String> {
    let args = build_ffmpeg_args(input, output, plan, pipeline);
    let mut cmd = Command::new(ffmpeg);
    cmd.args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start FFmpeg: {e}"))?;

    let stderr_handle = child.stderr.take().map(|err| {
        std::thread::spawn(move || {
            let mut buf = String::new();
            let reader = BufReader::new(err);
            for line in reader.lines().map_while(Result::ok) {
                buf.push_str(&line);
                buf.push('\n');
                if buf.len() > 4000 {
                    let drop_to = buf.len() - 3000;
                    buf.drain(..drop_to);
                }
            }
            buf
        })
    });

    let mut cur_fps = 0.0f32;
    let mut cur_speed = String::new();

    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("CANCELLED".to_string());
            }
            if let Some(val) = line.strip_prefix("fps=") {
                if let Ok(f) = val.trim().parse::<f32>() {
                    cur_fps = f;
                }
            } else if let Some(val) = line.strip_prefix("speed=") {
                cur_speed = val.trim().to_string();
            } else if let Some(val) = line
                .strip_prefix("out_time_us=")
                .or_else(|| line.strip_prefix("out_time_ms="))
            {
                if let Ok(us) = val.trim().parse::<f64>() {
                    let secs = us / 1_000_000.0;
                    let pct = if duration_secs > 0.0 {
                        ((secs / duration_secs) * 100.0).clamp(0.0, 99.9) as f32
                    } else {
                        0.0
                    };
                    let _ = tx.send(WorkerEvent::JobProgress {
                        job_id,
                        percent: pct,
                        fps: cur_fps,
                        speed: cur_speed.clone(),
                    });
                }
            }
        }
    }

    let status = child
        .wait()
        .map_err(|e| format!("Failed waiting for FFmpeg: {e}"))?;
    let stderr_tail = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();

    if cancel.load(Ordering::Relaxed) {
        return Err("CANCELLED".to_string());
    }
    if !status.success() {
        let last_line = stderr_tail
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("FFmpeg exited with non-zero status");
        return Err(last_line.trim().to_string());
    }
    Ok(())
}

fn unique_output_path(
    output_dir: &Path,
    input_path: &Path,
    suffix: &str,
    container: &str,
    overwrite: bool,
) -> PathBuf {
    let stem = input_path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    let clean_suffix = if suffix.trim().is_empty() {
        "_gpupress"
    } else {
        suffix.trim()
    };
    let base = output_dir.join(format!("{stem}{clean_suffix}.{container}"));
    if overwrite || !base.exists() {
        return base;
    }
    for i in 1..10_000 {
        let candidate = output_dir.join(format!("{stem}{clean_suffix}_{i}.{container}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    base
}
