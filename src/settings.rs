use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ManualConfig {
    pub codec: String,
    pub resolution: String,
    pub cq: u8,
    pub nvenc_preset: String,
    pub fps_mode: String,
    pub audio_mode: String,
    pub container: String,
    pub preserve_hdr: bool,
}

impl Default for ManualConfig {
    fn default() -> Self {
        Self {
            codec: "h264".to_string(),
            resolution: "1080p".to_string(),
            cq: 19,
            nvenc_preset: "p6".to_string(),
            fps_mode: "source".to_string(),
            audio_mode: "auto".to_string(),
            container: "mp4".to_string(),
            preserve_hdr: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub output_dir: PathBuf,
    pub save_beside_source: bool,
    pub output_suffix: String,
    pub open_folder_when_done: bool,
    pub prefer_gpu: bool,
    pub selected_preset_id: String,
    pub force_aac: bool,
    pub overwrite_existing: bool,
    pub use_manual_mode: bool,
    pub manual: ManualConfig,
}

impl Default for AppSettings {
    fn default() -> Self {
        let default_out = std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Videos")
            .join("GPUPress");
        Self {
            output_dir: default_out,
            save_beside_source: false,
            output_suffix: "_gpupress".to_string(),
            open_folder_when_done: false,
            prefer_gpu: true,
            selected_preset_id: "vertical_1080p_fast".to_string(),
            force_aac: false,
            overwrite_existing: false,
            use_manual_mode: false,
            manual: ManualConfig::default(),
        }
    }
}

impl AppSettings {
    fn config_path() -> Option<PathBuf> {
        let base = std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("USERPROFILE"))?;
        Some(PathBuf::from(base).join("GPUPress").join("settings.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = Self::config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }
}
