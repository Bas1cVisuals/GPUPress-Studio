use crate::hardware::HardwareCapabilities;
use crate::media::{probe_media, MediaAnalysis, Orientation};
use crate::planner::{create_plan_with_overrides, AudioStrategy};
use crate::presets::{all_presets, Codec, Preset, PresetCategory, ResolutionTier};
use crate::settings::{AppSettings, ManualConfig};
use crate::thumbnail::{extract_thumbnail, ThumbImage};
use crate::worker::{run_batch, JobSpec, WorkerEvent};
use egui::{
    Align, Align2, Color32, ColorImage, CornerRadius, FontData, FontDefinitions, FontFamily,
    FontId, Frame, Layout, Margin, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Vec2,
};
use std::f32::consts::{FRAC_PI_2, TAU};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

// Minimal Premium Monochrome Palette (Apple Pro / Linear inspired)
const BG_CANVAS: Color32 = Color32::from_rgb(13, 14, 17);
const BG_SURFACE: Color32 = Color32::from_rgb(20, 22, 27);
const BG_ELEVATED: Color32 = Color32::from_rgb(27, 30, 37);
const BORDER_HAIRLINE: Color32 = Color32::from_rgb(35, 38, 46);
const BORDER_FOCUS: Color32 = Color32::from_rgb(56, 61, 74);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(245, 245, 247);
const TEXT_SECONDARY: Color32 = Color32::from_rgb(138, 144, 158);
const TEXT_TERTIARY: Color32 = Color32::from_rgb(94, 100, 112);

// Single restrained accent (mint-emerald)
const ACCENT: Color32 = Color32::from_rgb(52, 211, 153);
const ACCENT_REEL: Color32 = Color32::from_rgb(196, 181, 253);
const ACCENT_VIDEO: Color32 = Color32::from_rgb(147, 197, 253);
const ACCENT_AMBER: Color32 = Color32::from_rgb(251, 191, 36);
const ACCENT_RED: Color32 = Color32::from_rgb(248, 113, 113);

const SUPPORTED_EXTS: &[&str] = &["mp4", "mov", "mkv", "m4v", "avi", "webm", "ts", "mts", "m2ts"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavTab {
    Queue,
    Presets,
    Engine,
    Settings,
}

#[derive(Debug, Clone)]
enum JobStatus {
    Ready,
    Encoding { pipeline: String },
    Done {
        elapsed: f32,
        output_size: u64,
        output_path: PathBuf,
    },
    Failed(String),
    Cancelled,
}

struct QueueItem {
    id: usize,
    path: PathBuf,
    media: MediaAnalysis,
    status: JobStatus,
    progress: f32,
    fps: f32,
    speed: String,
    thumb: Option<TextureHandle>,
}

pub struct GpuPressApp {
    caps: HardwareCapabilities,
    presets: Vec<Preset>,
    active_tab: NavTab,
    selected_category: PresetCategory,
    selected_preset_idx: usize,
    queue: Vec<QueueItem>,
    next_id: usize,
    output_dir: PathBuf,
    save_beside_source: bool,
    output_suffix: String,
    open_folder_when_done: bool,
    prefer_gpu: bool,
    force_aac: bool,
    overwrite_existing: bool,
    use_manual_mode: bool,
    manual: ManualConfig,
    is_running: bool,
    cancel_flag: Arc<AtomicBool>,
    rx: Option<Receiver<WorkerEvent>>,
    thumb_tx: Sender<ThumbImage>,
    thumb_rx: Receiver<ThumbImage>,
    logs: Vec<String>,
}

impl GpuPressApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        load_native_fonts(&cc.egui_ctx);
        apply_minimal_theme(&cc.egui_ctx);
        let caps = HardwareCapabilities::detect();
        let presets = all_presets();
        let saved = AppSettings::load();
        let selected_preset_idx = presets
            .iter()
            .position(|p| p.id == saved.selected_preset_id && p.is_available(&caps))
            .or_else(|| presets.iter().position(|p| p.id == "vertical_1080p_fast" && p.is_available(&caps)))
            .or_else(|| presets.iter().position(|p| p.is_available(&caps)))
            .unwrap_or(0);

        let (thumb_tx, thumb_rx) = channel();
        let mut logs = Vec::new();
        logs.push(format!(
            "[INIT] GPUPress v{} · MIT Open Source",
            env!("CARGO_PKG_VERSION")
        ));
        logs.push(format!("[HW] Engine: {}", caps.engine_label()));
        if let Some(ref g) = caps.gpu_name {
            logs.push(format!(
                "[GPU] {g} ({} MB VRAM)",
                caps.gpu_vram_mb.unwrap_or(0)
            ));
        }

        Self {
            caps,
            presets,
            active_tab: NavTab::Queue,
            selected_category: PresetCategory::All,
            selected_preset_idx,
            queue: Vec::new(),
            next_id: 1,
            output_dir: saved.output_dir,
            save_beside_source: saved.save_beside_source,
            output_suffix: saved.output_suffix,
            open_folder_when_done: saved.open_folder_when_done,
            prefer_gpu: saved.prefer_gpu,
            force_aac: saved.force_aac,
            overwrite_existing: saved.overwrite_existing,
            use_manual_mode: saved.use_manual_mode,
            manual: saved.manual,
            is_running: false,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            rx: None,
            thumb_tx,
            thumb_rx,
            logs,
        }
    }

    fn persist_settings(&self) {
        let s = AppSettings {
            output_dir: self.output_dir.clone(),
            save_beside_source: self.save_beside_source,
            output_suffix: self.output_suffix.clone(),
            open_folder_when_done: self.open_folder_when_done,
            prefer_gpu: self.prefer_gpu,
            selected_preset_id: self.selected_preset().id.to_string(),
            force_aac: self.force_aac,
            overwrite_existing: self.overwrite_existing,
            use_manual_mode: self.use_manual_mode,
            manual: self.manual.clone(),
        };
        s.save();
    }

    fn effective_preset(&self) -> Preset {
        if !self.use_manual_mode {
            return self.selected_preset().clone();
        }
        let codec = match self.manual.codec.as_str() {
            "hevc" => Codec::Hevc,
            "av1" => Codec::Av1,
            _ => Codec::H264,
        };
        let resolution = match self.manual.resolution.as_str() {
            "source" => ResolutionTier::Source,
            "720p" => ResolutionTier::P720,
            "1440p" => ResolutionTier::P1440,
            "2160p" => ResolutionTier::P2160,
            _ => ResolutionTier::P1080,
        };
        let nvenc_preset: &'static str = match self.manual.nvenc_preset.as_str() {
            "p1" => "p1",
            "p2" => "p2",
            "p3" => "p3",
            "p4" => "p4",
            "p5" => "p5",
            "p7" => "p7",
            _ => "p6",
        };
        let container: &'static str = match self.manual.container.as_str() {
            "mov" => "mov",
            "mkv" => "mkv",
            _ => "mp4",
        };
        Preset {
            id: "manual_custom",
            name: "Manual Custom",
            subtitle: "Custom user configuration",
            category: PresetCategory::Master,
            codec,
            resolution,
            cq: Some(self.manual.cq.clamp(14, 32)),
            nvenc_preset,
            container,
            prefer_gpu: self.prefer_gpu,
            preserve_hdr: self.manual.preserve_hdr,
            gop_size: None,
            orientation_hint: "auto",
        }
    }

    fn effective_audio(&self) -> (bool, u32) {
        if self.use_manual_mode {
            match self.manual.audio_mode.as_str() {
                "aac_128k" => (true, 128),
                "aac_192k" => (true, 192),
                "aac_320k" => (true, 320),
                _ => (self.force_aac, 192),
            }
        } else {
            (self.force_aac, 192)
        }
    }

    fn effective_fps(&self) -> Option<f64> {
        if !self.use_manual_mode {
            return None;
        }
        match self.manual.fps_mode.as_str() {
            "30" => Some(30.0),
            "60" => Some(60.0),
            _ => None,
        }
    }

    fn selected_preset(&self) -> &Preset {
        &self.presets[self.selected_preset_idx]
    }

    fn add_path(&mut self, path: PathBuf, ctx: &egui::Context) {
        if !path.is_file() {
            return;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        if !SUPPORTED_EXTS.contains(&ext.as_str()) {
            return;
        }
        if self.queue.iter().any(|item| item.path == path) {
            return;
        }
        let Some(ref ffprobe) = self.caps.ffprobe_path else {
            self.logs
                .push("[ERROR] FFprobe not found. Cannot analyze media.".into());
            return;
        };
        match probe_media(ffprobe, &path) {
            Ok(media) => {
                let id = self.next_id;
                self.next_id += 1;
                self.logs.push(format!(
                    "[ADD] {} — {} {}x{} ({})",
                    path.file_name().unwrap_or_default().to_string_lossy(),
                    media.orientation.label(),
                    media.width,
                    media.height,
                    media.aspect_label()
                ));

                if let Some(ffmpeg) = self.caps.ffmpeg_path.clone() {
                    let tx = self.thumb_tx.clone();
                    let path_clone = path.clone();
                    let dur = media.duration_secs.unwrap_or(0.0);
                    let is_portrait = media.orientation == Orientation::Portrait;
                    let ctx_clone = ctx.clone();
                    std::thread::spawn(move || {
                        if let Some(thumb) =
                            extract_thumbnail(&ffmpeg, &path_clone, id, dur, is_portrait)
                        {
                            let _ = tx.send(thumb);
                            ctx_clone.request_repaint();
                        }
                    });
                }

                self.queue.push(QueueItem {
                    id,
                    path,
                    media,
                    status: JobStatus::Ready,
                    progress: 0.0,
                    fps: 0.0,
                    speed: String::new(),
                    thumb: None,
                });
            }
            Err(e) => {
                self.logs.push(format!(
                    "[SKIP] {}: {e}",
                    path.file_name().unwrap_or_default().to_string_lossy()
                ));
            }
        }
    }

    fn add_folder(&mut self, dir: &Path, ctx: &egui::Context) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            let mut paths: Vec<PathBuf> = entries
                .filter_map(|e| e.ok().map(|x| x.path()))
                .filter(|p| p.is_file())
                .collect();
            paths.sort();
            for p in paths {
                let name = p
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_ascii_lowercase();
                if name.starts_with(".gpupress-") || name.contains("_gpupress") {
                    continue;
                }
                self.add_path(p, ctx);
            }
        }
    }

    fn start_batch(&mut self) {
        if self.is_running || self.queue.is_empty() {
            return;
        }
        let preset = self.effective_preset();
        let (force_aac, audio_bitrate_kbps) = self.effective_audio();
        let force_fps = self.effective_fps();
        let jobs: Vec<JobSpec> = self
            .queue
            .iter()
            .filter(|item| !matches!(item.status, JobStatus::Done { .. }))
            .map(|item| {
                let out_dir = if self.save_beside_source {
                    item.path
                        .parent()
                        .map(|p| p.join("Compressed"))
                        .unwrap_or_else(|| self.output_dir.clone())
                } else {
                    self.output_dir.clone()
                };
                JobSpec {
                    job_id: item.id,
                    input_path: item.path.clone(),
                    media: item.media.clone(),
                    preset: preset.clone(),
                    output_dir: out_dir,
                    output_suffix: self.output_suffix.clone(),
                    prefer_gpu: self.prefer_gpu,
                    force_aac,
                    audio_bitrate_kbps,
                    force_fps,
                    overwrite_existing: self.overwrite_existing,
                }
            })
            .collect();

        if jobs.is_empty() {
            return;
        }

        self.cancel_flag = Arc::new(AtomicBool::new(false));
        let cancel = self.cancel_flag.clone();
        let caps = self.caps.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.is_running = true;

        std::thread::spawn(move || {
            run_batch(jobs, caps, cancel, tx);
        });
    }

    fn poll_background(&mut self, ctx: &egui::Context) {
        while let Ok(thumb) = self.thumb_rx.try_recv() {
            if let Some(item) = self.queue.iter_mut().find(|q| q.id == thumb.job_id) {
                let img = ColorImage::from_rgba_unmultiplied(
                    [thumb.width, thumb.height],
                    &thumb.rgba,
                );
                item.thumb = Some(ctx.load_texture(
                    format!("thumb_{}", thumb.job_id),
                    img,
                    TextureOptions::LINEAR,
                ));
            }
        }

        let mut finished = false;
        if let Some(ref rx) = self.rx {
            while let Ok(ev) = rx.try_recv() {
                match ev {
                    WorkerEvent::Log(line) => self.logs.push(line),
                    WorkerEvent::JobStarted {
                        job_id, pipeline, ..
                    } => {
                        if let Some(item) = self.queue.iter_mut().find(|q| q.id == job_id) {
                            item.status = JobStatus::Encoding {
                                pipeline: pipeline.label().to_string(),
                            };
                            item.progress = 0.0;
                        }
                    }
                    WorkerEvent::JobProgress {
                        job_id,
                        percent,
                        fps,
                        speed,
                    } => {
                        if let Some(item) = self.queue.iter_mut().find(|q| q.id == job_id) {
                            item.progress = percent;
                            item.fps = fps;
                            item.speed = speed;
                        }
                    }
                    WorkerEvent::JobDone {
                        job_id,
                        output_path,
                        output_size,
                        elapsed_secs,
                    } => {
                        if let Some(item) = self.queue.iter_mut().find(|q| q.id == job_id) {
                            item.progress = 100.0;
                            item.status = JobStatus::Done {
                                elapsed: elapsed_secs,
                                output_size,
                                output_path,
                            };
                        }
                    }
                    WorkerEvent::JobFailed { job_id, error } => {
                        if let Some(item) = self.queue.iter_mut().find(|q| q.id == job_id) {
                            item.status = JobStatus::Failed(error);
                        }
                    }
                    WorkerEvent::JobCancelled { job_id } => {
                        if let Some(item) = self.queue.iter_mut().find(|q| q.id == job_id) {
                            item.status = JobStatus::Cancelled;
                        }
                    }
                    WorkerEvent::BatchFinished => finished = true,
                }
            }
        }
        if finished {
            self.is_running = false;
            self.rx = None;
            if self.open_folder_when_done && !self.save_beside_source {
                open_in_explorer(&self.output_dir, false);
            }
        }
        if self.is_running {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
    }

    fn overall_progress(&self) -> f32 {
        if self.queue.is_empty() {
            return 0.0;
        }
        let sum: f32 = self
            .queue
            .iter()
            .map(|q| match q.status {
                JobStatus::Done { .. } => 100.0,
                JobStatus::Encoding { .. } => q.progress,
                _ => 0.0,
            })
            .sum();
        (sum / self.queue.len() as f32).clamp(0.0, 100.0)
    }

    fn draw_sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("rail")
            .resizable(false)
            .exact_width(68.0)
            .frame(
                Frame::new()
                    .fill(BG_SURFACE)
                    .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                    .inner_margin(Margin::symmetric(0, 16)),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    // Pure vector Compression Prism brand mark
                    let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                    draw_compression_prism_mark(ui.painter(), logo_rect);

                    ui.add_space(28.0);

                    for (tab, label) in [
                        (NavTab::Queue, "Queue"),
                        (NavTab::Presets, "Presets"),
                        (NavTab::Engine, "GPU"),
                        (NavTab::Settings, "Config"),
                    ] {
                        let active = self.active_tab == tab;
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(52.0, 48.0), Sense::click());
                        let hover = resp.hovered();
                        if active || hover {
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(10),
                                if active {
                                    BG_ELEVATED
                                } else {
                                    Color32::from_white_alpha(8)
                                },
                            );
                        }
                        if active {
                            // Subtle 2px left active bar
                            let bar = Rect::from_min_size(
                                Pos2::new(rect.left() - 6.0, rect.top() + 14.0),
                                Vec2::new(2.5, 20.0),
                            );
                            ui.painter().rect_filled(bar, CornerRadius::same(2), ACCENT);
                        }
                        let col = if active {
                            TEXT_PRIMARY
                        } else if hover {
                            Color32::from_rgb(200, 204, 214)
                        } else {
                            TEXT_TERTIARY
                        };
                        draw_nav_icon(
                            ui.painter(),
                            Pos2::new(rect.center().x, rect.top() + 17.0),
                            tab,
                            col,
                        );
                        ui.painter().text(
                            Pos2::new(rect.center().x, rect.bottom() - 10.0),
                            Align2::CENTER_CENTER,
                            label,
                            FontId::proportional(9.5),
                            col,
                        );
                        if resp.clicked() {
                            self.active_tab = tab;
                        }
                        ui.add_space(6.0);
                    }

                    // Bottom minimal GPU status dot (centered cleanly in 68px rail)
                    ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                        let dot_col = if self.caps.has_nvenc() {
                            ACCENT
                        } else if self.caps.ffmpeg_path.is_some() {
                            ACCENT_AMBER
                        } else {
                            ACCENT_RED
                        };
                        let label = if self.caps.has_nvenc() { "RTX" } else { "CPU" };
                        let (row_rect, _) = ui.allocate_exact_size(Vec2::new(42.0, 16.0), Sense::hover());
                        ui.painter().circle_filled(
                            Pos2::new(row_rect.left() + 8.0, row_rect.center().y),
                            3.2,
                            dot_col,
                        );
                        ui.painter().text(
                            Pos2::new(row_rect.left() + 16.0, row_rect.center().y),
                            Align2::LEFT_CENTER,
                            label,
                            FontId::proportional(9.5),
                            TEXT_TERTIARY,
                        );
                    });
                });
            });
    }

    fn draw_right_inspector(&mut self, ctx: &egui::Context) {
        if self.active_tab != NavTab::Queue {
            return;
        }
        egui::SidePanel::right("inspector")
            .resizable(false)
            .exact_width(256.0)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(BG_CANVAS)
                    .inner_margin(Margin {
                        left: 0,
                        right: 22,
                        top: 22,
                        bottom: 12,
                    }),
            )
            .show(ctx, |ui| {
                // Minimal Orientation Guard card
                Frame::new()
                    .fill(BG_SURFACE)
                    .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (dot, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                            ui.painter().circle_filled(dot.center(), 3.0, ACCENT);
                            ui.label(
                                RichText::new("ORIENTATION LOCK")
                                    .size(10.0)
                                    .strong()
                                    .color(TEXT_SECONDARY),
                            );
                        });
                        ui.add_space(16.0);
                        ui.vertical_centered(|ui| {
                            draw_upright_phone_vector(ui);
                            ui.add_space(12.0);
                            ui.label(
                                RichText::new("Auto-Rotate Upright")
                                    .size(13.0)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(
                                    "Reels stay 9:16 vertical.\nVideos stay 16:9 wide.",
                                )
                                .size(11.5)
                                .color(TEXT_SECONDARY),
                            );
                        });
                    });

                ui.add_space(12.0);

                // Minimal Active Preset card
                let active = self.effective_preset();
                Frame::new()
                    .fill(BG_SURFACE)
                    .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("OUTPUT PRESET")
                                .size(10.0)
                                .strong()
                                .color(TEXT_TERTIARY),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(active.name)
                                .size(13.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!(
                                "{}  /  {}  /  {}",
                                active.codec.display_name(),
                                active.resolution.label(),
                                active.container.to_uppercase()
                            ))
                            .size(11.0)
                            .color(TEXT_SECONDARY),
                        );
                        ui.add_space(14.0);
                        if ui
                            .add_sized(
                                [ui.available_width(), 34.0],
                                egui::Button::new(
                                    RichText::new("Change Preset")
                                        .size(11.5)
                                        .color(TEXT_PRIMARY),
                                )
                                .fill(BG_ELEVATED)
                                .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                                .corner_radius(CornerRadius::same(10)),
                            )
                            .clicked()
                        {
                            self.active_tab = NavTab::Presets;
                        }
                    });

                ui.add_space(12.0);

                // Transparent Save Destination card (always visible!)
                Frame::new()
                    .fill(BG_SURFACE)
                    .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("SAVING TO")
                                .size(10.0)
                                .strong()
                                .color(TEXT_TERTIARY),
                        );
                        ui.add_space(6.0);
                        let folder_str = self.output_dir.to_string_lossy().to_string();
                        let display = if folder_str.len() > 30 {
                            format!("...{}", &folder_str[folder_str.len() - 28..])
                        } else {
                            folder_str.clone()
                        };
                        ui.label(
                            RichText::new(display)
                                .size(11.0)
                                .color(TEXT_PRIMARY),
                        )
                        .on_hover_text(folder_str);
                        ui.add_space(12.0);
                        let half_w = (ui.available_width() - 8.0) * 0.5;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if ui
                                .add_sized(
                                    [half_w, 32.0],
                                    egui::Button::new(
                                        RichText::new("Change").size(11.5).color(TEXT_PRIMARY),
                                    )
                                    .fill(BG_ELEVATED)
                                    .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                                    .corner_radius(CornerRadius::same(9)),
                                )
                                .clicked()
                            {
                                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                    self.output_dir = folder;
                                    self.persist_settings();
                                }
                            }
                            if ui
                                .add_sized(
                                    [half_w, 32.0],
                                    egui::Button::new(
                                        RichText::new("Open").size(11.5).color(ACCENT),
                                    )
                                    .fill(BG_ELEVATED)
                                    .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                                    .corner_radius(CornerRadius::same(9)),
                                )
                                .clicked()
                            {
                                open_in_explorer(&self.output_dir, false);
                            }
                        });
                    });
            });
    }

    fn draw_floating_dock(&mut self, ctx: &egui::Context) {
        let overall = self.overall_progress();
        let count = self.queue.len();
        let preset_name = self.effective_preset().name.to_string();

        egui::TopBottomPanel::bottom("dock")
            .show_separator_line(false)
            .frame(Frame::new().fill(BG_CANVAS).inner_margin(Margin::symmetric(22, 16)))
            .show(ctx, |ui| {
                let dock_w = 508.0_f32.min(ui.available_width());
                let pad_left = ((ui.available_width() - dock_w) * 0.5).max(0.0);
                ui.horizontal(|ui| {
                    ui.add_space(pad_left);
                    let stroke_col = if self.is_running {
                        ACCENT.gamma_multiply(0.50)
                    } else {
                        BORDER_FOCUS
                    };
                    Frame::new()
                        .fill(BG_SURFACE)
                        .stroke(Stroke::new(1.0_f32, stroke_col))
                        .corner_radius(CornerRadius::same(26))
                        .inner_margin(Margin::symmetric(18, 8))
                        .show(ui, |ui| {
                            ui.set_height(34.0);
                            ui.horizontal_centered(|ui| {
                                ui.spacing_mut().item_spacing.x = 12.0;
                                if self.is_running {
                                    draw_radial_progress(ui, overall, 22.0, ACCENT, false);
                                    ui.label(
                                        RichText::new(format!("Encoding {overall:.0}%"))
                                            .size(12.5)
                                            .strong()
                                            .color(TEXT_PRIMARY),
                                    );
                                } else {
                                    ui.label(
                                        RichText::new(format!(
                                            "{count} clip{}  |  Locked",
                                            if count == 1 { "" } else { "s" }
                                        ))
                                        .size(12.0)
                                        .color(TEXT_SECONDARY),
                                    );
                                }

                                egui::ComboBox::from_id_salt("dock_preset_combo")
                                    .selected_text(
                                        RichText::new(preset_name)
                                            .size(12.0)
                                            .color(TEXT_PRIMARY),
                                    )
                                    .width(220.0)
                                    .show_ui(ui, |ui| {
                                        for (i, p) in self.presets.iter().enumerate() {
                                            if !p.is_available(&self.caps) {
                                                continue;
                                            }
                                            if ui
                                                .selectable_value(
                                                    &mut self.selected_preset_idx,
                                                    i,
                                                    p.name,
                                                )
                                                .clicked()
                                            {
                                                self.use_manual_mode = false;
                                                self.persist_settings();
                                            }
                                        }
                                    });

                                if self.is_running {
                                    if ui
                                        .add_sized(
                                            [108.0, 32.0],
                                            egui::Button::new(
                                                RichText::new("Cancel")
                                                    .size(12.0)
                                                    .strong()
                                                    .color(Color32::WHITE),
                                            )
                                            .fill(ACCENT_RED)
                                            .corner_radius(CornerRadius::same(16)),
                                        )
                                        .clicked()
                                    {
                                        self.cancel_flag.store(true, Ordering::Relaxed);
                                    }
                                } else {
                                    let ready = !self.queue.is_empty()
                                        && self.caps.ffmpeg_path.is_some();
                                    let btn = egui::Button::new(
                                        RichText::new("Compress")
                                            .size(12.0)
                                            .strong()
                                            .color(if ready {
                                                BG_CANVAS
                                            } else {
                                                TEXT_TERTIARY
                                            }),
                                    )
                                    .fill(if ready { TEXT_PRIMARY } else { BG_ELEVATED })
                                    .corner_radius(CornerRadius::same(16));
                                    if ui
                                        .add_enabled(ready, btn.min_size(Vec2::new(112.0, 32.0)))
                                        .clicked()
                                    {
                                        self.start_batch();
                                    }
                                }
                            });
                        });
                });
            });
    }

    fn draw_queue_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // Minimal clean header pinned at top with exact vertical centering
        ui.allocate_ui(Vec2::new(ui.available_width(), 34.0), |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(
                    RichText::new("GPUPress")
                        .font(FontId::proportional(21.0))
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(10.0);
                if let Some(ref gpu) = self.caps.gpu_name {
                    let short = gpu.replace("NVIDIA GeForce ", "");
                    ui.label(RichText::new(short).size(11.5).color(TEXT_TERTIARY));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if ui
                        .add_enabled(
                            !self.is_running && !self.queue.is_empty(),
                            egui::Button::new(
                                RichText::new("Clear").size(12.0).color(TEXT_SECONDARY),
                            )
                            .fill(Color32::TRANSPARENT)
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(0.0, 32.0)),
                        )
                        .clicked()
                    {
                        self.queue.clear();
                    }
                    if ui
                        .add_enabled(
                            !self.is_running,
                            egui::Button::new(
                                RichText::new("+ Folder").size(12.0).color(TEXT_PRIMARY),
                            )
                            .fill(BG_SURFACE)
                            .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                            .corner_radius(CornerRadius::same(9))
                            .min_size(Vec2::new(0.0, 32.0)),
                        )
                        .clicked()
                    {
                        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                            self.add_folder(&dir, ctx);
                        }
                    }
                    if ui
                        .add_enabled(
                            !self.is_running,
                            egui::Button::new(
                                RichText::new("+ Add Videos")
                                    .size(12.0)
                                    .strong()
                                    .color(BG_CANVAS),
                            )
                            .fill(TEXT_PRIMARY)
                            .corner_radius(CornerRadius::same(9))
                            .min_size(Vec2::new(0.0, 32.0)),
                        )
                        .clicked()
                    {
                        if let Some(files) = rfd::FileDialog::new()
                            .add_filter("Video files", SUPPORTED_EXTS)
                            .pick_files()
                        {
                            for f in files {
                                self.add_path(f, ctx);
                            }
                        }
                    }
                });
            });
        });

        ui.add_space(16.0);

        if self.queue.is_empty() {
            let avail = ui.available_size();
            Frame::new()
                .fill(BG_SURFACE)
                .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                .corner_radius(CornerRadius::same(20))
                .show(ui, |ui| {
                    ui.set_min_size(Vec2::new(avail.x, avail.y.max(360.0)));
                    let top_pad = ((avail.y - 120.0) * 0.5).max(40.0);
                    ui.vertical_centered(|ui| {
                        ui.add_space(top_pad);
                        ui.label(
                            RichText::new("Drop reels or videos to begin")
                                .size(20.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(
                                "Auto-rotated upright previews with locked 9:16 and 16:9 geometry.",
                            )
                            .size(12.5)
                            .color(TEXT_SECONDARY),
                        );
                        ui.add_space(22.0);
                        if ui
                            .add_sized(
                                [148.0, 38.0],
                                egui::Button::new(
                                    RichText::new("Browse Files")
                                        .size(12.5)
                                        .strong()
                                        .color(BG_CANVAS),
                                )
                                .fill(TEXT_PRIMARY)
                                .corner_radius(CornerRadius::same(19)),
                            )
                            .clicked()
                        {
                            if let Some(files) = rfd::FileDialog::new()
                                .add_filter("Video files", SUPPORTED_EXTS)
                                .pick_files()
                            {
                                for f in files {
                                    self.add_path(f, ctx);
                                }
                            }
                        }
                    });
                });
            return;
        }

        let active_preset = self.effective_preset();
        let (eff_aac, eff_audio_kbps) = self.effective_audio();
        let eff_fps = self.effective_fps();
        let mut remove_id = None;

        ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(16.0, 16.0);
                for item in &self.queue {
                    let is_portrait = item.media.orientation == Orientation::Portrait;
                    let thumb_w = if is_portrait { 184.0 } else { 290.0 };
                    let thumb_h = if is_portrait { 276.0 } else { 164.0 };
                    let plan = create_plan_with_overrides(
                        &item.media,
                        &active_preset,
                        eff_aac,
                        eff_audio_kbps,
                        eff_fps,
                    );
                    let anim_progress = ui.ctx().animate_value_with_time(
                        egui::Id::new(("prog", item.id)),
                        item.progress,
                        0.16,
                    );

                    let orient_color = match item.media.orientation {
                        Orientation::Portrait => ACCENT_REEL,
                        Orientation::Landscape => ACCENT_VIDEO,
                        Orientation::Square => ACCENT_AMBER,
                        Orientation::Unknown => TEXT_SECONDARY,
                    };

                    let is_done = matches!(item.status, JobStatus::Done { .. });
                    let is_err = matches!(item.status, JobStatus::Failed(_));

                    Frame::new()
                        .fill(BG_SURFACE)
                        .stroke(Stroke::new(
                            1.0_f32,
                            if is_done {
                                ACCENT.gamma_multiply(0.55)
                            } else if is_err {
                                ACCENT_RED.gamma_multiply(0.55)
                            } else {
                                BORDER_HAIRLINE
                            },
                        ))
                        .corner_radius(CornerRadius::same(16))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            // Strictly vertical layout: ZERO dead horizontal gap!
                            ui.vertical(|ui| {
                                ui.set_width(thumb_w);

                                // Full-bleed rounded upright thumbnail
                                let (thumb_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(thumb_w, thumb_h),
                                    Sense::hover(),
                                );
                                ui.painter().rect_filled(
                                    thumb_rect,
                                    CornerRadius::same(11),
                                    Color32::from_rgb(10, 11, 14),
                                );
                                if let Some(ref tex) = item.thumb {
                                    let tex_size = tex.size_vec2();
                                    let scale = (thumb_rect.width() / tex_size.x)
                                        .min(thumb_rect.height() / tex_size.y);
                                    let draw_size = tex_size * scale;
                                    let draw_rect =
                                        Rect::from_center_size(thumb_rect.center(), draw_size);
                                    ui.painter().image(
                                        tex.id(),
                                        draw_rect,
                                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                        Color32::WHITE,
                                    );
                                }

                                // Subtle dark pill badge top-left (no box clutter)
                                let tag_text = format!(
                                    "{} {}",
                                    item.media.aspect_label(),
                                    item.media.orientation.label()
                                );
                                let badge_rect = Rect::from_min_size(
                                    Pos2::new(thumb_rect.left() + 8.0, thumb_rect.top() + 8.0),
                                    Vec2::new(76.0, 20.0),
                                );
                                ui.painter().rect_filled(
                                    badge_rect,
                                    CornerRadius::same(10),
                                    Color32::from_black_alpha(190),
                                );
                                ui.painter().text(
                                    badge_rect.center(),
                                    Align2::CENTER_CENTER,
                                    tag_text,
                                    FontId::proportional(9.5),
                                    orient_color,
                                );

                                // Radial progress ring top-right
                                let ring_center = Pos2::new(
                                    thumb_rect.right() - 20.0,
                                    thumb_rect.top() + 20.0,
                                );
                                ui.painter().circle_filled(
                                    ring_center,
                                    14.5,
                                    Color32::from_black_alpha(190),
                                );
                                let ring_col = if is_err { ACCENT_RED } else { ACCENT };
                                draw_ring_at(
                                    ui.painter(),
                                    ring_center,
                                    11.0,
                                    anim_progress,
                                    ring_col,
                                    is_done,
                                );

                                ui.add_space(10.0);

                                // Row 1: filename + clean close button
                                let fname = item
                                    .path
                                    .file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .to_string();
                                let max_chars = if is_portrait { 20 } else { 32 };
                                let short_name = if fname.len() > max_chars {
                                    format!("{}...", &fname[..max_chars - 2])
                                } else {
                                    fname
                                };
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(short_name)
                                            .size(12.0)
                                            .strong()
                                            .color(TEXT_PRIMARY),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if !self.is_running {
                                            let (xr, resp) = ui.allocate_exact_size(
                                                Vec2::splat(16.0),
                                                Sense::click(),
                                            );
                                            let xc = if resp.hovered() {
                                                TEXT_PRIMARY
                                            } else {
                                                TEXT_TERTIARY
                                            };
                                            draw_close_x(ui.painter(), xr.center(), 4.0, xc);
                                            if resp.clicked() {
                                                remove_id = Some(item.id);
                                            }
                                        }
                                    });
                                });

                                ui.add_space(2.0);

                                // Row 2: resolution & codec (ASCII arrow -> zero missing glyph!)
                                match &plan {
                                    Ok(p) => {
                                        let audio = match p.audio_strategy {
                                            AudioStrategy::Copy => "Copy",
                                            AudioStrategy::Aac => "AAC",
                                        };
                                        ui.label(
                                            RichText::new(format!(
                                                "{}x{}  to  {}x{}  |  {}  |  {audio}",
                                                item.media.width,
                                                item.media.height,
                                                p.output_width,
                                                p.output_height,
                                                p.codec.display_name()
                                            ))
                                            .size(10.0)
                                            .color(TEXT_SECONDARY),
                                        );
                                    }
                                    Err(err) => {
                                        ui.label(
                                            RichText::new(err).size(10.0).color(ACCENT_RED),
                                        );
                                    }
                                }

                                ui.add_space(4.0);

                                // Row 3: transparent live status, before/after MB comparison, and actions
                                match &item.status {
                                    JobStatus::Encoding { pipeline } => {
                                        let pipe_short = if item.media.rotation_degrees.abs() % 360.0 > 0.5 {
                                            "NVENC Upright"
                                        } else {
                                            pipeline.as_str()
                                        };
                                        ui.label(
                                            RichText::new(format!(
                                                "{:.0}%  |  {:.0} fps  |  {}  |  {pipe_short}",
                                                item.progress, item.fps, item.speed
                                            ))
                                            .size(10.0)
                                            .strong()
                                            .color(ACCENT),
                                        );
                                    }
                                    JobStatus::Done {
                                        elapsed,
                                        output_size,
                                        output_path,
                                    } => {
                                        let out_mb = *output_size as f64 / (1024.0 * 1024.0);
                                        let cmp_text = if let Some(in_bytes) = item.media.size_bytes {
                                            let in_mb = in_bytes as f64 / (1024.0 * 1024.0);
                                            if in_bytes > 0 {
                                                let pct = (1.0 - (*output_size as f64 / in_bytes as f64)) * 100.0;
                                                format!("{in_mb:.1} -> {out_mb:.1} MB ({pct:+.0}%)  |  {elapsed:.1}s")
                                            } else {
                                                format!("{out_mb:.1} MB  |  {elapsed:.1}s")
                                            }
                                        } else {
                                            format!("{out_mb:.1} MB  |  {elapsed:.1}s")
                                        };
                                        ui.label(
                                            RichText::new(cmp_text)
                                                .size(10.0)
                                                .strong()
                                                .color(ACCENT),
                                        );
                                        ui.add_space(2.0);
                                        ui.horizontal(|ui| {
                                            if ui
                                                .small_button(
                                                    RichText::new("Show in Folder")
                                                        .size(10.0)
                                                        .color(TEXT_PRIMARY),
                                                )
                                                .clicked()
                                            {
                                                open_in_explorer(output_path, true);
                                            }
                                            ui.label(
                                                RichText::new("Verified OK")
                                                    .size(9.5)
                                                    .color(TEXT_TERTIARY),
                                            );
                                        });
                                    }
                                    JobStatus::Failed(err) => {
                                        ui.label(
                                            RichText::new(err).size(10.0).color(ACCENT_RED),
                                        );
                                    }
                                    JobStatus::Cancelled => {
                                        ui.label(
                                            RichText::new("Cancelled (no partial file left)")
                                                .size(10.0)
                                                .color(ACCENT_AMBER),
                                        );
                                    }
                                    JobStatus::Ready => {
                                        let size_hint = item
                                            .media
                                            .size_bytes
                                            .map(|b| format!("{:.1} MB", b as f64 / (1024.0 * 1024.0)))
                                            .unwrap_or_default();
                                        let status_lbl = if let Some(hdr) = item.media.hdr_kind.badge() {
                                            format!("{hdr}  |  {size_hint}")
                                        } else if !size_hint.is_empty() {
                                            format!("Ready  |  {size_hint}")
                                        } else {
                                            "Ready".to_string()
                                        };
                                        ui.label(
                                            RichText::new(status_lbl)
                                                .size(10.0)
                                                .color(if item.media.hdr_kind.is_hdr() {
                                                    ACCENT_AMBER
                                                } else {
                                                    TEXT_TERTIARY
                                                }),
                                        );
                                    }
                                }
                            });
                        });
                }
            });
        });

        if let Some(id) = remove_id {
            self.queue.retain(|q| q.id != id);
        }
    }

    fn draw_presets_view(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(if self.use_manual_mode {
                    "Manual Encoder"
                } else {
                    "Presets"
                })
                .font(FontId::proportional(22.0))
                .strong()
                .color(TEXT_PRIMARY),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for (is_manual, label) in [(true, "Manual"), (false, "Presets")] {
                    let active = self.use_manual_mode == is_manual;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(label)
                                    .size(11.5)
                                    .strong()
                                    .color(if active { BG_CANVAS } else { TEXT_SECONDARY }),
                            )
                            .fill(if active { TEXT_PRIMARY } else { BG_SURFACE })
                            .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                            .corner_radius(CornerRadius::same(14)),
                        )
                        .clicked()
                    {
                        self.use_manual_mode = is_manual;
                        self.persist_settings();
                    }
                }
            });
        });
        ui.add_space(14.0);

        if self.use_manual_mode {
            self.draw_manual_panel(ui);
            return;
        }

        ui.horizontal_wrapped(|ui| {
            for cat in [
                PresetCategory::All,
                PresetCategory::Master,
                PresetCategory::Vertical,
                PresetCategory::Horizontal,
                PresetCategory::Turbo,
                PresetCategory::Editing,
            ] {
                let active = self.selected_category == cat;
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(cat.label())
                                .size(11.5)
                                .strong()
                                .color(if active { BG_CANVAS } else { TEXT_SECONDARY }),
                        )
                        .fill(if active { TEXT_PRIMARY } else { BG_SURFACE })
                        .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                        .corner_radius(CornerRadius::same(14)),
                    )
                    .clicked()
                {
                    self.selected_category = cat;
                }
            }
        });
        ui.add_space(16.0);
        ScrollArea::vertical().show(ui, |ui| {
            for (idx, preset) in self.presets.iter().enumerate() {
                if self.selected_category != PresetCategory::All
                    && preset.category != self.selected_category
                {
                    continue;
                }
                let selected = idx == self.selected_preset_idx;
                let enabled = preset.is_available(&self.caps);
                let resp = Frame::new()
                    .fill(if selected { BG_ELEVATED } else { BG_SURFACE })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if selected { ACCENT } else { BORDER_HAIRLINE },
                    ))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(16, 12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(preset.name)
                                    .size(13.5)
                                    .strong()
                                    .color(if enabled { TEXT_PRIMARY } else { TEXT_TERTIARY }),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(preset.resolution.label())
                                        .size(11.0)
                                        .color(if selected { ACCENT } else { TEXT_TERTIARY }),
                                );
                            });
                        });
                        ui.label(
                            RichText::new(if enabled {
                                preset.subtitle
                            } else {
                                "Encoder unavailable on this system"
                            })
                            .size(11.0)
                            .color(TEXT_SECONDARY),
                        );
                    })
                    .response
                    .interact(Sense::click());
                if enabled && resp.clicked() {
                    self.selected_preset_idx = idx;
                    self.persist_settings();
                }
                ui.add_space(8.0);
            }
        });
    }

    fn draw_manual_panel(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        Frame::new()
            .fill(BG_SURFACE)
            .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(24))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (dot, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                    ui.painter().circle_filled(dot.center(), 3.0, ACCENT);
                    ui.label(
                        RichText::new("Orientation Lock stays active across all manual settings.")
                            .size(11.5)
                            .color(TEXT_SECONDARY),
                    );
                });
                ui.add_space(18.0);

                egui::Grid::new("manual_encoder_grid")
                    .num_columns(2)
                    .min_col_width(124.0)
                    .spacing([18.0, 14.0])
                    .show(ui, |ui| {
                        // Codec
                        ui.label(RichText::new("Codec").size(12.0).color(TEXT_SECONDARY));
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for (val, label, avail) in [
                                ("h264", "H.264", self.caps.h264_nvenc || self.caps.has_encoder("libx264")),
                                ("hevc", "HEVC", self.caps.hevc_nvenc || self.caps.has_encoder("libx265")),
                                ("av1", "AV1", self.caps.av1_nvenc),
                            ] {
                                let active = self.manual.codec == val;
                                if ui
                                    .add_enabled(
                                        avail,
                                        egui::Button::new(
                                            RichText::new(label)
                                                .size(11.5)
                                                .color(if active { BG_CANVAS } else { TEXT_PRIMARY }),
                                        )
                                        .fill(if active { TEXT_PRIMARY } else { BG_ELEVATED })
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(Vec2::new(66.0, 28.0)),
                                    )
                                    .clicked()
                                {
                                    self.manual.codec = val.to_string();
                                    changed = true;
                                }
                            }
                        });
                        ui.end_row();

                        // Max Resolution
                        ui.label(RichText::new("Max Resolution").size(12.0).color(TEXT_SECONDARY));
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for (val, label) in [
                                ("source", "Source"),
                                ("720p", "720p"),
                                ("1080p", "1080p"),
                                ("1440p", "1440p"),
                                ("2160p", "4K"),
                            ] {
                                let active = self.manual.resolution == val;
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(label)
                                                .size(11.5)
                                                .color(if active { BG_CANVAS } else { TEXT_PRIMARY }),
                                        )
                                        .fill(if active { TEXT_PRIMARY } else { BG_ELEVATED })
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(Vec2::new(60.0, 28.0)),
                                    )
                                    .clicked()
                                {
                                    self.manual.resolution = val.to_string();
                                    changed = true;
                                }
                            }
                        });
                        ui.end_row();

                        // Quality / CQ
                        let q_label = match self.manual.cq {
                            14..=17 => "Master",
                            18..=21 => "Balanced",
                            22..=25 => "Compact",
                            _ => "Smallest",
                        };
                        ui.label(
                            RichText::new(format!("Quality  CQ {}", self.manual.cq))
                                .size(12.0)
                                .color(TEXT_SECONDARY),
                        );
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Slider::new(&mut self.manual.cq, 14..=32)
                                        .show_value(false),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            ui.add_space(6.0);
                            ui.label(RichText::new(q_label).size(11.5).color(ACCENT));
                        });
                        ui.end_row();

                        // GPU Speed
                        ui.label(RichText::new("GPU Speed").size(12.0).color(TEXT_SECONDARY));
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for (val, label) in [
                                ("p1", "p1 Turbo"),
                                ("p2", "p2 Fast"),
                                ("p4", "p4 Balanced"),
                                ("p6", "p6 Quality"),
                                ("p7", "p7 Best"),
                            ] {
                                let active = self.manual.nvenc_preset == val;
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(label)
                                                .size(11.0)
                                                .color(if active { BG_CANVAS } else { TEXT_PRIMARY }),
                                        )
                                        .fill(if active { TEXT_PRIMARY } else { BG_ELEVATED })
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(Vec2::new(74.0, 28.0)),
                                    )
                                    .clicked()
                                {
                                    self.manual.nvenc_preset = val.to_string();
                                    changed = true;
                                }
                            }
                        });
                        ui.end_row();

                        // Frame Rate
                        ui.label(RichText::new("Frame Rate").size(12.0).color(TEXT_SECONDARY));
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for (val, label) in [
                                ("source", "Keep Source"),
                                ("30", "30 fps"),
                                ("60", "60 fps"),
                            ] {
                                let active = self.manual.fps_mode == val;
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(label)
                                                .size(11.0)
                                                .color(if active { BG_CANVAS } else { TEXT_PRIMARY }),
                                        )
                                        .fill(if active { TEXT_PRIMARY } else { BG_ELEVATED })
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(Vec2::new(78.0, 28.0)),
                                    )
                                    .clicked()
                                {
                                    self.manual.fps_mode = val.to_string();
                                    changed = true;
                                }
                            }
                        });
                        ui.end_row();

                        // Audio
                        ui.label(RichText::new("Audio").size(12.0).color(TEXT_SECONDARY));
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for (val, label) in [
                                ("auto", "Auto Copy"),
                                ("aac_128k", "AAC 128k"),
                                ("aac_192k", "AAC 192k"),
                                ("aac_320k", "AAC 320k"),
                            ] {
                                let active = self.manual.audio_mode == val;
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(label)
                                                .size(11.0)
                                                .color(if active { BG_CANVAS } else { TEXT_PRIMARY }),
                                        )
                                        .fill(if active { TEXT_PRIMARY } else { BG_ELEVATED })
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(Vec2::new(76.0, 28.0)),
                                    )
                                    .clicked()
                                {
                                    self.manual.audio_mode = val.to_string();
                                    changed = true;
                                }
                            }
                        });
                        ui.end_row();

                        // Container
                        ui.label(RichText::new("Container").size(12.0).color(TEXT_SECONDARY));
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for (val, label) in [("mp4", "MP4"), ("mov", "MOV"), ("mkv", "MKV")] {
                                let active = self.manual.container == val;
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(label)
                                                .size(11.0)
                                                .color(if active { BG_CANVAS } else { TEXT_PRIMARY }),
                                        )
                                        .fill(if active { TEXT_PRIMARY } else { BG_ELEVATED })
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(Vec2::new(60.0, 28.0)),
                                    )
                                    .clicked()
                                {
                                    self.manual.container = val.to_string();
                                    changed = true;
                                }
                            }
                        });
                        ui.end_row();
                    });

                ui.add_space(14.0);
                ui.separator();
                ui.add_space(10.0);
                if ui
                    .checkbox(&mut self.manual.preserve_hdr, "Preserve 10-bit HDR metadata")
                    .changed()
                {
                    changed = true;
                }
            });
        if changed {
            self.persist_settings();
        }
    }

    fn draw_engine_view(&self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("GPU Engine")
                .font(FontId::proportional(22.0))
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.add_space(16.0);
        Frame::new()
            .fill(BG_SURFACE)
            .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(20))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(
                        self.caps
                            .gpu_name
                            .clone()
                            .unwrap_or_else(|| "CPU Software Mode".into()),
                    )
                    .size(17.0)
                    .strong()
                    .color(TEXT_PRIMARY),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "{}  |  {} MB VRAM",
                        self.caps.engine_label(),
                        self.caps.gpu_vram_mb.unwrap_or(0)
                    ))
                    .size(12.0)
                    .color(TEXT_SECONDARY),
                );
                ui.add_space(16.0);
                ui.horizontal_wrapped(|ui| {
                    for (name, ok) in [
                        ("H.264 NVENC", self.caps.h264_nvenc),
                        ("HEVC NVENC", self.caps.hevc_nvenc),
                        ("AV1 NVENC", self.caps.av1_nvenc),
                        ("CUDA", self.caps.cuda),
                        ("scale_cuda", self.caps.scale_cuda),
                        ("NVDEC", self.caps.nvdec_available),
                    ] {
                        Frame::new()
                            .fill(BG_ELEVATED)
                            .stroke(Stroke::new(
                                1.0_f32,
                                if ok {
                                    ACCENT.gamma_multiply(0.45)
                                } else {
                                    BORDER_HAIRLINE
                                },
                            ))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(10, 5))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(name)
                                        .size(11.0)
                                        .color(if ok { TEXT_PRIMARY } else { TEXT_TERTIARY }),
                                );
                            });
                    }
                });
                ui.add_space(14.0);
                ui.label(
                    RichText::new(&self.caps.ffmpeg_version)
                        .size(10.5)
                        .color(TEXT_TERTIARY),
                );
            });
    }

    fn draw_settings_view(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("Settings")
                .font(FontId::proportional(22.0))
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.add_space(16.0);
        Frame::new()
            .fill(BG_SURFACE)
            .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(20))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Output Folder").strong().color(TEXT_PRIMARY));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Browse").clicked() {
                            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                self.output_dir = folder;
                                self.persist_settings();
                            }
                        }
                    });
                });
                ui.label(
                    RichText::new(self.output_dir.to_string_lossy().to_string())
                        .size(11.5)
                        .color(TEXT_SECONDARY),
                );
                ui.add_space(12.0);
                if ui
                    .checkbox(
                        &mut self.save_beside_source,
                        "Save into 'Compressed' subfolder beside each source file",
                    )
                    .changed()
                {
                    self.persist_settings();
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Filename suffix").size(12.0).color(TEXT_SECONDARY));
                    if ui
                        .add(egui::TextEdit::singleline(&mut self.output_suffix).desired_width(140.0))
                        .changed()
                    {
                        self.persist_settings();
                    }
                });
                ui.add_space(6.0);
                if ui
                    .checkbox(&mut self.prefer_gpu, "Prefer GPU acceleration (RTX NVENC)")
                    .changed()
                {
                    self.persist_settings();
                }
                if ui
                    .checkbox(&mut self.open_folder_when_done, "Open output folder when batch finishes")
                    .changed()
                {
                    self.persist_settings();
                }
                if ui.checkbox(&mut self.force_aac, "Force AAC 192 kbps audio").changed() {
                    self.persist_settings();
                }
                if ui
                    .checkbox(&mut self.overwrite_existing, "Overwrite existing output files")
                    .changed()
                {
                    self.persist_settings();
                }
            });

        ui.add_space(16.0);
        ui.label(
            RichText::new("ACTIVITY LOG")
                .size(10.5)
                .strong()
                .color(TEXT_TERTIARY),
        );
        ui.add_space(6.0);
        Frame::new()
            .fill(BG_SURFACE)
            .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .stick_to_bottom(true)
                    .max_height(260.0)
                    .show(ui, |ui| {
                        for line in &self.logs {
                            ui.label(
                                RichText::new(line)
                                    .monospace()
                                    .size(10.5)
                                    .color(TEXT_SECONDARY),
                            );
                        }
                    });
            });
    }
}

impl eframe::App for GpuPressApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background(ctx);

        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for file in dropped {
            if let Some(path) = file.path {
                if path.is_dir() {
                    self.add_folder(&path, ctx);
                } else {
                    self.add_path(path, ctx);
                }
            }
        }

        self.draw_sidebar(ctx);
        self.draw_floating_dock(ctx);
        self.draw_right_inspector(ctx);

        egui::CentralPanel::default()
            .frame(Frame::new().fill(BG_CANVAS).inner_margin(Margin::same(22)))
            .show(ctx, |ui| match self.active_tab {
                NavTab::Queue => self.draw_queue_view(ui, ctx),
                NavTab::Presets => self.draw_presets_view(ui),
                NavTab::Engine => self.draw_engine_view(ui),
                NavTab::Settings => self.draw_settings_view(ui),
            });
    }
}

// =========================================================================
// CRISP VECTOR ICONS (zero missing Unicode glyph boxes!)
// =========================================================================

fn draw_compression_prism_mark(painter: &egui::Painter, rect: Rect) {
    // Matte obsidian squircle
    painter.rect_filled(rect, CornerRadius::same(10), BG_ELEVATED);
    painter.rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0_f32, BORDER_FOCUS),
        StrokeKind::Inside,
    );
    let w = rect.width();
    let h = rect.height();
    let cx = rect.center().x;
    let cy = rect.center().y;

    // Top geometric press plate (white)
    let top = vec![
        Pos2::new(cx - w * 0.28, rect.top() + h * 0.20),
        Pos2::new(cx + w * 0.28, rect.top() + h * 0.20),
        Pos2::new(cx + w * 0.20, rect.top() + h * 0.39),
        Pos2::new(cx - w * 0.20, rect.top() + h * 0.39),
    ];
    painter.add(egui::Shape::convex_polygon(top, TEXT_PRIMARY, Stroke::NONE));

    // Bottom geometric press plate (silver)
    let bot = vec![
        Pos2::new(cx - w * 0.20, rect.top() + h * 0.61),
        Pos2::new(cx + w * 0.20, rect.top() + h * 0.61),
        Pos2::new(cx + w * 0.28, rect.top() + h * 0.80),
        Pos2::new(cx - w * 0.28, rect.top() + h * 0.80),
    ];
    painter.add(egui::Shape::convex_polygon(
        bot,
        Color32::from_rgb(196, 202, 212),
        Stroke::NONE,
    ));

    // Single crisp electric-mint core line
    let core = Rect::from_center_size(Pos2::new(cx, cy), Vec2::new(w * 0.62, 2.4));
    painter.rect_filled(core, CornerRadius::same(1), ACCENT);
}

fn open_in_explorer(path: &Path, select_file: bool) {
    #[cfg(target_os = "windows")]
    {
        let mut cmd = std::process::Command::new("explorer.exe");
        if select_file && path.exists() {
            cmd.arg(format!("/select,{}", path.to_string_lossy()));
        } else {
            let _ = std::fs::create_dir_all(path);
            cmd.arg(path);
        }
        let _ = cmd.spawn();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (path, select_file);
    }
}

fn draw_nav_icon(painter: &egui::Painter, c: Pos2, tab: NavTab, color: Color32) {
    let s = Stroke::new(1.5_f32, color);
    match tab {
        NavTab::Queue => {
            // 2x2 rounded grid
            for dx in [-4.5_f32, 4.5] {
                for dy in [-4.5_f32, 4.5] {
                    let r = Rect::from_center_size(Pos2::new(c.x + dx, c.y + dy), Vec2::splat(6.0));
                    painter.rect_stroke(r, CornerRadius::same(2), s, StrokeKind::Inside);
                }
            }
        }
        NavTab::Presets => {
            // 3 minimal slider lines
            for (dy, knob_x) in [(-5.0_f32, -2.5_f32), (0.0, 3.0), (5.0, -1.0)] {
                painter.line_segment(
                    [Pos2::new(c.x - 7.0, c.y + dy), Pos2::new(c.x + 7.0, c.y + dy)],
                    s,
                );
                painter.circle_filled(Pos2::new(c.x + knob_x, c.y + dy), 2.1, color);
            }
        }
        NavTab::Engine => {
            // Geometric GPU lightning bolt
            let pts = vec![
                Pos2::new(c.x + 1.5, c.y - 7.5),
                Pos2::new(c.x - 4.5, c.y + 0.5),
                Pos2::new(c.x + 0.5, c.y + 0.5),
                Pos2::new(c.x - 1.5, c.y + 7.5),
                Pos2::new(c.x + 4.5, c.y - 0.5),
                Pos2::new(c.x - 0.5, c.y - 0.5),
                Pos2::new(c.x + 1.5, c.y - 7.5),
            ];
            painter.add(egui::Shape::line(pts, s));
        }
        NavTab::Settings => {
            // Minimal ring gear
            painter.circle_stroke(c, 5.5, s);
            painter.circle_filled(c, 2.0, color);
        }
    }
}

fn draw_checkmark(painter: &egui::Painter, c: Pos2, size: f32, color: Color32) {
    let pts = vec![
        Pos2::new(c.x - size * 0.55, c.y + size * 0.05),
        Pos2::new(c.x - size * 0.12, c.y + size * 0.48),
        Pos2::new(c.x + size * 0.60, c.y - size * 0.45),
    ];
    painter.add(egui::Shape::line(pts, Stroke::new(2.0_f32, color)));
}

fn draw_close_x(painter: &egui::Painter, c: Pos2, r: f32, color: Color32) {
    let s = Stroke::new(1.5_f32, color);
    painter.line_segment([Pos2::new(c.x - r, c.y - r), Pos2::new(c.x + r, c.y + r)], s);
    painter.line_segment([Pos2::new(c.x + r, c.y - r), Pos2::new(c.x - r, c.y + r)], s);
}

fn draw_radial_progress(ui: &mut egui::Ui, percent: f32, size: f32, color: Color32, done: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    draw_ring_at(ui.painter(), rect.center(), size * 0.42, percent, color, done);
}

fn draw_ring_at(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    percent: f32,
    color: Color32,
    done: bool,
) {
    painter.circle_stroke(
        center,
        radius,
        Stroke::new(2.2_f32, Color32::from_white_alpha(40)),
    );
    let frac = (percent / 100.0).clamp(0.0, 1.0);
    if frac > 0.005 {
        let steps = (frac * 40.0).ceil() as usize;
        let pts: Vec<Pos2> = (0..=steps)
            .map(|i| {
                let a = -FRAC_PI_2 + (i as f32 / steps as f32) * frac * TAU;
                Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin())
            })
            .collect();
        painter.add(egui::Shape::line(pts, Stroke::new(2.4_f32, color)));
    }
    if done {
        draw_checkmark(painter, center, 7.5, color);
    }
}

fn draw_upright_phone_vector(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(46.0, 74.0), Sense::hover());
    let p = ui.painter();
    p.rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.6_f32, TEXT_PRIMARY.gamma_multiply(0.8)),
        StrokeKind::Inside,
    );
    // Subtle notch pill
    let notch = Rect::from_center_size(Pos2::new(rect.center().x, rect.top() + 8.0), Vec2::new(14.0, 3.0));
    p.rect_filled(notch, CornerRadius::same(2), TEXT_TERTIARY);
    // Crisp vector checkmark
    draw_checkmark(p, Pos2::new(rect.center().x, rect.center().y - 2.0), 11.0, ACCENT);
    p.text(
        Pos2::new(rect.center().x, rect.bottom() - 12.0),
        Align2::CENTER_CENTER,
        "9:16",
        FontId::proportional(9.5),
        TEXT_SECONDARY,
    );
}

fn load_native_fonts(ctx: &egui::Context) {
    let candidates = [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\Inter-Regular.ttf",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = FontDefinitions::default();
            fonts
                .font_data
                .insert("native_ui".to_owned(), FontData::from_owned(bytes).into());
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "native_ui".to_owned());
            ctx.set_fonts(fonts);
            return;
        }
    }
}

fn apply_minimal_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_CANVAS;
    visuals.panel_fill = BG_CANVAS;
    visuals.extreme_bg_color = Color32::from_rgb(16, 17, 21);
    visuals.widgets.noninteractive.bg_fill = BG_SURFACE;
    visuals.widgets.inactive.bg_fill = BG_ELEVATED;
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(35, 39, 49);
    visuals.widgets.active.bg_fill = Color32::from_rgb(44, 48, 60);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);
    visuals.selection.bg_fill = ACCENT.gamma_multiply(0.24);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    ctx.set_visuals(visuals);
}
