//! ONYX Task Manager — game HUD frame capture via Intel PresentMon.
//!
//! Design (see `docs/PRESENTMON-EVALUATION-AR.md`):
//! - PresentMon's console application runs as an **optional companion
//!   process** beside this app and writes per-frame CSV to its stdout;
//!   we only read that stdout. Nothing is injected into the game, no
//!   hooks, no DLL in the target process: PresentMon reads Windows ETW
//!   presentation events externally.
//! - If PresentMon is absent, not permitted, or no game is presenting,
//!   the state is explicit ([`FpsState`]) and **no FPS number is shown**.
//!   There are no estimated or fallback frame rates anywhere in here.
//! - Parsing/tracking is cross-platform and unit-tested; only spawning
//!   the companion requires Windows (ETW).

mod config;
mod parser;
mod runner;
mod tracker;

pub use config::HudConfig;
pub use parser::{FrameEvent, PresentMonParser};
pub use runner::{locate_presentmon, PresentMonRunner, PRESENTMON_MISSING_ERROR};
pub use tracker::FpsTracker;

/// Why FPS is (or is not) being shown. Every non-`Active` variant is a
/// reason the UI must display instead of a number.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FpsState {
    /// Frames are arriving from PresentMon for the target process.
    Active,
    /// This platform / graphics path cannot be measured this way.
    Unsupported(String),
    /// ETW trace session was denied: PresentMon needs administrator
    /// privilege or membership in the "Performance Log Users" group.
    PermissionRequired(String),
    /// PresentMon is running (or ready) but the target game has not
    /// presented any frame yet.
    GameNotDetected,
    /// No PresentMon executable was found beside the app or on PATH.
    PresentMonMissing,
}

impl FpsState {
    pub fn as_str(&self) -> &'static str {
        match self {
            FpsState::Active => "active",
            FpsState::Unsupported(_) => "unsupported",
            FpsState::PermissionRequired(_) => "permission_required",
            FpsState::GameNotDetected => "game_not_detected",
            FpsState::PresentMonMissing => "presentmon_missing",
        }
    }

    /// Human-readable detail for variants that carry one.
    pub fn detail(&self) -> Option<&str> {
        match self {
            FpsState::Unsupported(d) | FpsState::PermissionRequired(d) => Some(d.as_str()),
            _ => None,
        }
    }

    pub fn is_active(&self) -> bool {
        matches!(self, FpsState::Active)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_strings_are_stable() {
        assert_eq!(FpsState::Active.as_str(), "active");
        assert_eq!(FpsState::Unsupported("x".into()).as_str(), "unsupported");
        assert_eq!(
            FpsState::PermissionRequired("x".into()).as_str(),
            "permission_required"
        );
        assert_eq!(FpsState::GameNotDetected.as_str(), "game_not_detected");
        assert_eq!(FpsState::PresentMonMissing.as_str(), "presentmon_missing");
        assert!(FpsState::Active.is_active());
        assert!(!FpsState::PresentMonMissing.is_active());
        assert_eq!(
            FpsState::PermissionRequired("denied".into()).detail(),
            Some("denied")
        );
        assert_eq!(FpsState::Active.detail(), None);
    }
}
