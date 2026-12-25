use egui::IconData;

/// Generates a crisp, pure-geometric "Compression Prism" app icon (no raster AI assets).
/// Two symmetric precision plates pressing around a thin electric-mint core line.
pub fn build_window_icon() -> IconData {
    let size = 64u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];

    for y in 0..size {
        for x in 0..size {
            let nx = (x as f32 + 0.5) / size as f32; // 0..1
            let ny = (y as f32 + 0.5) / size as f32; // 0..1

            // Rounded squircle mask
            let cx = (nx - 0.5).abs() * 2.0;
            let cy = (ny - 0.5).abs() * 2.0;
            let r = 0.28;
            let qx = (cx - (1.0 - r)).max(0.0);
            let qy = (cy - (1.0 - r)).max(0.0);
            let dist = (qx * qx + qy * qy).sqrt() - r;
            if dist > 0.02 {
                continue;
            }
            let mask_alpha = if dist > -0.02 {
                (1.0 - (dist + 0.02) / 0.04).clamp(0.0, 1.0)
            } else {
                1.0
            };

            // Base matte obsidian fill (#14161B)
            let mut cr = 20.0_f32;
            let mut cg = 22.0_f32;
            let mut cb = 27.0_f32;

            // Subtle 1px inner border
            if dist > -0.08 && dist <= 0.0 {
                cr = 48.0;
                cg = 54.0;
                cb = 66.0;
            }

            // Symmetric geometric press plates pressing inward toward y = 0.5
            let in_x = (0.20..=0.80).contains(&nx);
            if in_x {
                // Top plate (wider outer edge, tapering inward like a precision press)
                let taper_top = ((ny - 0.18) / 0.24).clamp(0.0, 1.0);
                let top_half_w = 0.30 - 0.07 * taper_top;
                if (0.19..=0.40).contains(&ny) && (nx - 0.5).abs() <= top_half_w {
                    cr = 238.0;
                    cg = 240.0;
                    cb = 244.0;
                }
                // Bottom plate (mirrored)
                let taper_bot = ((0.82 - ny) / 0.24).clamp(0.0, 1.0);
                let bot_half_w = 0.30 - 0.07 * taper_bot;
                if (0.60..=0.81).contains(&ny) && (nx - 0.5).abs() <= bot_half_w {
                    cr = 196.0;
                    cg = 202.0;
                    cb = 212.0;
                }
            }

            // Thin glowing electric-mint core line (#34D399)
            if (0.465..=0.535).contains(&ny) && (0.17..=0.83).contains(&nx) {
                cr = 52.0;
                cg = 211.0;
                cb = 153.0;
            }

            let idx = ((y * size + x) * 4) as usize;
            rgba[idx] = cr as u8;
            rgba[idx + 1] = cg as u8;
            rgba[idx + 2] = cb as u8;
            rgba[idx + 3] = (mask_alpha * 255.0) as u8;
        }
    }

    IconData {
        rgba,
        width: size,
        height: size,
    }
}
