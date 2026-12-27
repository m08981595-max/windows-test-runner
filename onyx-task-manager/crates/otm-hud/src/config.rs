//! HUD overlay configuration. Small by default: FPS, frame time, CPU
//! and RAM only; everything else is opt-in.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HudConfig {
    pub show_fps: bool,
    pub show_frame_time: bool,
    pub show_cpu: bool,
    pub show_ram: bool,
    pub show_gpu: bool,
    pub show_vram: bool,
    pub show_disk: bool,
    pub show_network: bool,
    /// Overlay opacity, 20..=100 (percent). Below 20 the text is
    /// unreadable; the value is validated, never silently clamped.
    pub opacity_percent: u32,
    pub font_size_px: u32,
    /// Clicks pass through the overlay to the game underneath.
    pub click_through: bool,
    /// Hotkey that toggles the overlay, e.g. "Ctrl+Shift+H".
    pub toggle_hotkey: String,
}

impl Default for HudConfig {
    fn default() -> Self {
        HudConfig {
            show_fps: true,
            show_frame_time: true,
            show_cpu: true,
            show_ram: true,
            show_gpu: false,
            show_vram: false,
            show_disk: false,
            show_network: false,
            opacity_percent: 90,
            font_size_px: 14,
            click_through: true,
            toggle_hotkey: "Ctrl+Shift+H".to_string(),
        }
    }
}

impl HudConfig {
    pub fn validate(&self) -> Result<(), String> {
        if !(20..=100).contains(&self.opacity_percent) {
            return Err(format!(
                "opacity_percent must be between 20 and 100, got {}",
                self.opacity_percent
            ));
        }
        if !(8..=48).contains(&self.font_size_px) {
            return Err(format!(
                "font_size_px must be between 8 and 48, got {}",
                self.font_size_px
            ));
        }
        if self.toggle_hotkey.trim().is_empty() {
            return Err("toggle_hotkey must not be empty".to_string());
        }
        if !self.show_fps
            && !self.show_frame_time
            && !self.show_cpu
            && !self.show_ram
            && !self.show_gpu
            && !self.show_vram
            && !self.show_disk
            && !self.show_network
        {
            return Err("at least one HUD metric must be enabled".to_string());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_small_and_valid() {
        let cfg = HudConfig::default();
        assert!(cfg.show_fps && cfg.show_frame_time && cfg.show_cpu && cfg.show_ram);
        assert!(!cfg.show_gpu && !cfg.show_vram && !cfg.show_disk && !cfg.show_network);
        assert!(cfg.click_through);
        assert_eq!(cfg.validate(), Ok(()));
    }

    #[test]
    fn validate_rejects_opacity_out_of_range() {
        for bad in [0, 19, 101, 1000] {
            let cfg = HudConfig {
                opacity_percent: bad,
                ..HudConfig::default()
            };
            assert!(cfg.validate().is_err(), "opacity {bad} must be rejected");
        }
        for ok in [20, 55, 100] {
            let cfg = HudConfig {
                opacity_percent: ok,
                ..HudConfig::default()
            };
            assert_eq!(cfg.validate(), Ok(()), "opacity {ok} must be accepted");
        }
    }

    #[test]
    fn validate_rejects_bad_font_hotkey_and_empty_hud() {
        let cfg = HudConfig {
            font_size_px: 4,
            ..HudConfig::default()
        };
        assert!(cfg.validate().is_err());
        let cfg = HudConfig {
            toggle_hotkey: "  ".into(),
            ..HudConfig::default()
        };
        assert!(cfg.validate().is_err());
        let cfg = HudConfig {
            show_fps: false,
            show_frame_time: false,
            show_cpu: false,
            show_ram: false,
            ..HudConfig::default()
        };
        assert!(cfg.validate().is_err());
    }
}
