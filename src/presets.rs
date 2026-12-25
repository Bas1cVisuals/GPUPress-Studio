use crate::hardware::HardwareCapabilities;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    H264,
    Hevc,
    Av1,
    ProResProxy,
    ProResLt,
    ProRes422,
    DnxHrLb,
    DnxHrSq,
    DnxHrHq,
}

impl Codec {
    pub fn display_name(self) -> &'static str {
        match self {
            Codec::H264 => "H.264",
            Codec::Hevc => "HEVC",
            Codec::Av1 => "AV1",
            Codec::ProResProxy => "ProRes Proxy",
            Codec::ProResLt => "ProRes LT",
            Codec::ProRes422 => "ProRes 422",
            Codec::DnxHrLb => "DNxHR LB",
            Codec::DnxHrSq => "DNxHR SQ",
            Codec::DnxHrHq => "DNxHR HQ",
        }
    }

    pub fn expected_ffprobe_name(self) -> &'static str {
        match self {
            Codec::H264 => "h264",
            Codec::Hevc => "hevc",
            Codec::Av1 => "av1",
            Codec::ProResProxy | Codec::ProResLt | Codec::ProRes422 => "prores",
            Codec::DnxHrLb | Codec::DnxHrSq | Codec::DnxHrHq => "dnxhd",
        }
    }

    pub fn nvenc_encoder(self) -> Option<&'static str> {
        match self {
            Codec::H264 => Some("h264_nvenc"),
            Codec::Hevc => Some("hevc_nvenc"),
            Codec::Av1 => Some("av1_nvenc"),
            _ => None,
        }
    }

    pub fn software_encoder(self) -> Option<&'static str> {
        match self {
            Codec::H264 => Some("libx264"),
            Codec::Hevc => Some("libx265"),
            Codec::Av1 => None,
            Codec::ProResProxy | Codec::ProResLt | Codec::ProRes422 => Some("prores_ks"),
            Codec::DnxHrLb | Codec::DnxHrSq | Codec::DnxHrHq => Some("dnxhd"),
        }
    }

    pub fn is_hdr_capable(self) -> bool {
        !matches!(self, Codec::H264 | Codec::DnxHrLb)
    }

    pub fn is_intermediate(self) -> bool {
        matches!(
            self,
            Codec::ProResProxy
                | Codec::ProResLt
                | Codec::ProRes422
                | Codec::DnxHrLb
                | Codec::DnxHrSq
                | Codec::DnxHrHq
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolutionTier {
    Source,
    P720,
    P1080,
    P1440,
    P2160,
}

impl ResolutionTier {
    pub fn landscape_canvas(self) -> Option<(u32, u32)> {
        match self {
            ResolutionTier::Source => None,
            ResolutionTier::P720 => Some((1280, 720)),
            ResolutionTier::P1080 => Some((1920, 1080)),
            ResolutionTier::P1440 => Some((2560, 1440)),
            ResolutionTier::P2160 => Some((3840, 2160)),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ResolutionTier::Source => "Source",
            ResolutionTier::P720 => "720p",
            ResolutionTier::P1080 => "1080p",
            ResolutionTier::P1440 => "1440p",
            ResolutionTier::P2160 => "4K",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetCategory {
    All,
    Master,
    Vertical,
    Horizontal,
    Turbo,
    Editing,
}

impl PresetCategory {
    pub fn label(self) -> &'static str {
        match self {
            PresetCategory::All => "All",
            PresetCategory::Master => "Master",
            PresetCategory::Vertical => "Reel 9:16",
            PresetCategory::Horizontal => "Video 16:9",
            PresetCategory::Turbo => "Turbo GPU",
            PresetCategory::Editing => "Edit / Pro",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub category: PresetCategory,
    pub codec: Codec,
    pub resolution: ResolutionTier,
    pub cq: Option<u8>,
    pub nvenc_preset: &'static str,
    pub container: &'static str,
    pub prefer_gpu: bool,
    pub preserve_hdr: bool,
    pub gop_size: Option<u32>,
    pub orientation_hint: &'static str,
}

impl Preset {
    pub fn is_available(&self, caps: &HardwareCapabilities) -> bool {
        let nvenc_ok = self.prefer_gpu
            && self
                .codec
                .nvenc_encoder()
                .map(|enc| caps.has_nvenc() && caps.has_encoder(enc))
                .unwrap_or(false);
        let sw_ok = self
            .codec
            .software_encoder()
            .map(|enc| caps.has_encoder(enc))
            .unwrap_or(false);
        nvenc_ok || sw_ok
    }
}

pub fn all_presets() -> Vec<Preset> {
    vec![
        // Adaptive Master (H & V safe)
        Preset {
            id: "master_1080p_h264",
            name: "Master 1080p — H.264",
            subtitle: "Adaptive H/V · CQ 17 · Spatial AQ · Universal delivery",
            category: PresetCategory::Master,
            codec: Codec::H264,
            resolution: ResolutionTier::P1080,
            cq: Some(17),
            nvenc_preset: "p6",
            container: "mp4",
            prefer_gpu: true,
            preserve_hdr: false,
            gop_size: None,
            orientation_hint: "auto",
        },
        Preset {
            id: "master_4k_hevc",
            name: "Master 4K — HEVC 10-bit",
            subtitle: "Adaptive H/V · CQ 18 · HDR Safe · High efficiency",
            category: PresetCategory::Master,
            codec: Codec::Hevc,
            resolution: ResolutionTier::P2160,
            cq: Some(18),
            nvenc_preset: "p6",
            container: "mp4",
            prefer_gpu: true,
            preserve_hdr: true,
            gop_size: None,
            orientation_hint: "auto",
        },
        Preset {
            id: "master_4k_av1",
            name: "Master 4K — AV1 Next-Gen",
            subtitle: "Adaptive H/V · CQ 22 · HDR Safe · Smallest 4K master",
            category: PresetCategory::Master,
            codec: Codec::Av1,
            resolution: ResolutionTier::P2160,
            cq: Some(22),
            nvenc_preset: "p6",
            container: "mp4",
            prefer_gpu: true,
            preserve_hdr: true,
            gop_size: None,
            orientation_hint: "auto",
        },
        // Vertical / Short-Form (9:16 Reels, Shorts, TikTok)
        Preset {
            id: "vertical_1080p_fast",
            name: "Vertical 1080p — Fast (Reels / Shorts)",
            subtitle: "9:16 Native · H.264 · CQ 20 · Fast upload",
            category: PresetCategory::Vertical,
            codec: Codec::H264,
            resolution: ResolutionTier::P1080,
            cq: Some(20),
            nvenc_preset: "p4",
            container: "mp4",
            prefer_gpu: true,
            preserve_hdr: false,
            gop_size: None,
            orientation_hint: "vertical",
        },
        Preset {
            id: "vertical_1080p_master",
            name: "Vertical 1080p — Master",
            subtitle: "9:16 Native · H.264 · CQ 17 · Spatial AQ",
            category: PresetCategory::Vertical,
            codec: Codec::H264,
            resolution: ResolutionTier::P1080,
            cq: Some(17),
            nvenc_preset: "p6",
            container: "mp4",
            prefer_gpu: true,
            preserve_hdr: false,
            gop_size: None,
            orientation_hint: "vertical",
        },
        Preset {
            id: "vertical_4k_hevc",
            name: "Vertical 4K — HEVC Master",
            subtitle: "9:16 Native · HEVC 10-bit · CQ 18 · HDR Safe",
            category: PresetCategory::Vertical,
            codec: Codec::Hevc,
            resolution: ResolutionTier::P2160,
            cq: Some(18),
            nvenc_preset: "p6",
            container: "mp4",
            prefer_gpu: true,
            preserve_hdr: true,
            gop_size: None,
            orientation_hint: "vertical",
        },
        Preset {
            id: "vertical_4k_av1",
            name: "Vertical 4K — AV1 Next-Gen",
            subtitle: "9:16 Native · AV1 · CQ 22 · HDR Safe",
            category: PresetCategory::Vertical,
            codec: Codec::Av1,
            resolution: ResolutionTier::P2160,
            cq: Some(22),
            nvenc_preset: "p6",
            container: "mp4",
            prefer_gpu: true,
            preserve_hdr: true,
            gop_size: None,
            orientation_hint: "vertical",
        },
        // Horizontal / Long-Form (16:9 YouTube, Client)
        Preset {
            id: "horizontal_1080p_fast",
            name: "Horizontal 1080p — Fast",
            subtitle: "16:9 Native · H.264 · CQ 20 · Fast delivery",
            category: PresetCategory::Horizontal,
            codec: Codec::H264,
            resolution: ResolutionTier::P1080,
            cq: Some(20),
            nvenc_preset: "p4",
            container: "mp4",
            prefer_gpu: true,
            preserve_hdr: false,
            gop_size: None,
            orientation_hint: "horizontal",
        },
        Preset {
            id: "horizontal_1080p_master",
            name: "Horizontal 1080p — Master",
            subtitle: "16:9 Native · H.264 · CQ 17 · Spatial AQ",
            category: PresetCategory::Horizontal,
            codec: Codec::H264,
            resolution: ResolutionTier::P1080,
            cq: Some(17),
            nvenc_preset: "p6",
            container: "mp4",
            prefer_gpu: true,
            preserve_hdr: false,
            gop_size: None,
            orientation_hint: "horizontal",
        },
        Preset {
            id: "horizontal_1440p_youtube",
            name: "Horizontal 1440p — YouTube (HEVC)",
            subtitle: "16:9 Native · HEVC · CQ 18 · HDR Safe",
            category: PresetCategory::Horizontal,
            codec: Codec::Hevc,
            resolution: ResolutionTier::P1440,
            cq: Some(18),
            nvenc_preset: "p6",
            container: "mp4",
            prefer_gpu: true,
            preserve_hdr: true,
            gop_size: None,
            orientation_hint: "horizontal",
        },
        Preset {
            id: "horizontal_4k_youtube",
            name: "Horizontal 4K — YouTube Master",
            subtitle: "16:9 Native · HEVC · CQ 17 · HDR Safe",
            category: PresetCategory::Horizontal,
            codec: Codec::Hevc,
            resolution: ResolutionTier::P2160,
            cq: Some(17),
            nvenc_preset: "p6",
            container: "mp4",
            prefer_gpu: true,
            preserve_hdr: true,
            gop_size: None,
            orientation_hint: "horizontal",
        },
        Preset {
            id: "horizontal_4k_av1",
            name: "Horizontal 4K — AV1 Archive",
            subtitle: "16:9 Native · AV1 · CQ 20 · HDR Safe",
            category: PresetCategory::Horizontal,
            codec: Codec::Av1,
            resolution: ResolutionTier::P2160,
            cq: Some(20),
            nvenc_preset: "p6",
            container: "mp4",
            prefer_gpu: true,
            preserve_hdr: true,
            gop_size: None,
            orientation_hint: "horizontal",
        },
        // Turbo GPU Drafts
        Preset {
            id: "gpu_turbo_1080p",
            name: "Turbo GPU Draft — 1080p",
            subtitle: "NVENC p2 · Fastest review export · H.264",
            category: PresetCategory::Turbo,
            codec: Codec::H264,
            resolution: ResolutionTier::P1080,
            cq: Some(22),
            nvenc_preset: "p2",
            container: "mp4",
            prefer_gpu: true,
            preserve_hdr: false,
            gop_size: None,
            orientation_hint: "auto",
        },
        Preset {
            id: "gpu_turbo_720p",
            name: "Turbo GPU Draft — 720p",
            subtitle: "NVENC p1 · Maximum throughput · H.264",
            category: PresetCategory::Turbo,
            codec: Codec::H264,
            resolution: ResolutionTier::P720,
            cq: Some(23),
            nvenc_preset: "p1",
            container: "mp4",
            prefer_gpu: true,
            preserve_hdr: false,
            gop_size: None,
            orientation_hint: "auto",
        },
        // Editing / Intermediates
        Preset {
            id: "h264_proxy_1080p",
            name: "H.264 Proxy 1080p",
            subtitle: "Smooth timeline scrub · Short GOP 15",
            category: PresetCategory::Editing,
            codec: Codec::H264,
            resolution: ResolutionTier::P1080,
            cq: Some(22),
            nvenc_preset: "p4",
            container: "mp4",
            prefer_gpu: true,
            preserve_hdr: false,
            gop_size: Some(15),
            orientation_hint: "auto",
        },
        Preset {
            id: "prores_proxy",
            name: "ProRes Proxy (MOV)",
            subtitle: "10-bit 4:2:2 intermediate · CPU",
            category: PresetCategory::Editing,
            codec: Codec::ProResProxy,
            resolution: ResolutionTier::P1080,
            cq: None,
            nvenc_preset: "p6",
            container: "mov",
            prefer_gpu: false,
            preserve_hdr: true,
            gop_size: None,
            orientation_hint: "auto",
        },
        Preset {
            id: "prores_lt",
            name: "ProRes LT (MOV)",
            subtitle: "10-bit 4:2:2 source res · CPU",
            category: PresetCategory::Editing,
            codec: Codec::ProResLt,
            resolution: ResolutionTier::Source,
            cq: None,
            nvenc_preset: "p6",
            container: "mov",
            prefer_gpu: false,
            preserve_hdr: true,
            gop_size: None,
            orientation_hint: "auto",
        },
        Preset {
            id: "prores_422",
            name: "ProRes 422 (MOV)",
            subtitle: "10-bit 4:2:2 master · CPU",
            category: PresetCategory::Editing,
            codec: Codec::ProRes422,
            resolution: ResolutionTier::Source,
            cq: None,
            nvenc_preset: "p6",
            container: "mov",
            prefer_gpu: false,
            preserve_hdr: true,
            gop_size: None,
            orientation_hint: "auto",
        },
        Preset {
            id: "dnxhr_sq",
            name: "DNxHR SQ (MOV)",
            subtitle: "Avid / DaVinci intermediate · CPU",
            category: PresetCategory::Editing,
            codec: Codec::DnxHrSq,
            resolution: ResolutionTier::Source,
            cq: None,
            nvenc_preset: "p6",
            container: "mov",
            prefer_gpu: false,
            preserve_hdr: true,
            gop_size: None,
            orientation_hint: "auto",
        },
        Preset {
            id: "dnxhr_hq",
            name: "DNxHR HQ (MOV)",
            subtitle: "High-quality editing master · CPU",
            category: PresetCategory::Editing,
            codec: Codec::DnxHrHq,
            resolution: ResolutionTier::Source,
            cq: None,
            nvenc_preset: "p6",
            container: "mov",
            prefer_gpu: false,
            preserve_hdr: true,
            gop_size: None,
            orientation_hint: "auto",
        },
    ]
}
