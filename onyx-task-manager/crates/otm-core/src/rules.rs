//! Rules & profiles model. A rule says what was *requested*; the platform
//! layer reports what was *applied*. The two are never conflated.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PriorityClass {
    Idle,
    BelowNormal,
    Normal,
    AboveNormal,
    High,
    Realtime,
}
impl PriorityClass {
    pub fn as_str(&self) -> &'static str {
        match self {
            PriorityClass::Idle => "idle",
            PriorityClass::BelowNormal => "below_normal",
            PriorityClass::Normal => "normal",
            PriorityClass::AboveNormal => "above_normal",
            PriorityClass::High => "high",
            PriorityClass::Realtime => "realtime",
        }
    }
    /// Parse the `as_str` spelling back; `None` for anything unknown.
    /// Kept as the inherent API existing callers use (otm-store),
    /// delegating to the standard `FromStr` impl below so both
    /// spellings agree; removing it would break that caller for no
    /// behaviour gain, hence the targeted allow.
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Option<Self> {
        <Self as std::str::FromStr>::from_str(s).ok()
    }
}

impl std::str::FromStr for PriorityClass {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "idle" => Ok(Self::Idle),
            "below_normal" => Ok(Self::BelowNormal),
            "normal" => Ok(Self::Normal),
            "above_normal" => Ok(Self::AboveNormal),
            "high" => Ok(Self::High),
            "realtime" => Ok(Self::Realtime),
            other => Err(format!("unknown priority class: {other}")),
        }
    }
}

/// How a limit is enforced — shown to the user verbatim in meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LimitKind {
    /// Job Object hard cap (CPU rate / memory) where Windows allows it.
    Hard,
    /// Requested but only partially enforceable on this target.
    Soft,
    Priority,
    Affinity,
}
impl LimitKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            LimitKind::Hard => "hard",
            LimitKind::Soft => "soft",
            LimitKind::Priority => "priority",
            LimitKind::Affinity => "affinity",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rule {
    pub id: i64,
    /// Executable file name the rule matches, e.g. "game.exe" (lowercase).
    pub exe_name: String,
    pub enabled: bool,
    pub priority: Option<PriorityClass>,
    /// CPU affinity mask; None = all cores.
    pub affinity_mask: Option<u64>,
    /// Job Object CPU rate cap, percent of total CPU (1..=100).
    pub cpu_rate_percent: Option<u32>,
    /// Job Object memory cap in bytes.
    pub memory_limit_bytes: Option<u64>,
    pub profile_id: Option<i64>,
}

impl Rule {
    pub fn validate(&self) -> Result<(), String> {
        if self.exe_name.trim().is_empty() {
            return Err("exe_name is empty".into());
        }
        if let Some(p) = self.cpu_rate_percent {
            if !(1..=100).contains(&p) {
                return Err("cpu_rate_percent must be 1..=100".into());
            }
        }
        if let Some(m) = self.affinity_mask {
            if m == 0 {
                return Err("affinity_mask must select at least one core".into());
            }
        }
        if let Some(mem) = self.memory_limit_bytes {
            if mem < 16 * 1024 * 1024 {
                return Err("memory_limit_bytes below 16 MiB would kill most apps".into());
            }
        }
        Ok(())
    }
    pub fn matches(&self, process_name: &str) -> bool {
        self.enabled && process_name.eq_ignore_ascii_case(&self.exe_name)
    }
    pub fn limit_kinds(&self) -> Vec<LimitKind> {
        let mut v = Vec::new();
        if self.cpu_rate_percent.is_some() || self.memory_limit_bytes.is_some() {
            v.push(LimitKind::Hard);
        }
        if self.priority.is_some() {
            v.push(LimitKind::Priority);
        }
        if self.affinity_mask.is_some() {
            v.push(LimitKind::Affinity);
        }
        v
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProfileKind {
    Balanced,
    Gaming,
    Quiet,
    Custom,
}
impl ProfileKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            ProfileKind::Balanced => "balanced",
            ProfileKind::Gaming => "gaming",
            ProfileKind::Quiet => "quiet",
            ProfileKind::Custom => "custom",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub id: i64,
    pub name: String,
    pub kind: ProfileKind,
    /// Executable that triggers auto-activation when it starts.
    pub trigger_exe: Option<String>,
    pub active: bool,
}

/// The four built-in profiles. Balanced changes nothing by itself; Gaming /
/// Quiet only act through rules the user attached to them — this app never
/// kills processes or touches services/Defender/updates for "gaming".
pub fn builtin_profiles() -> Vec<Profile> {
    vec![
        Profile {
            id: 1,
            name: "Balanced".into(),
            kind: ProfileKind::Balanced,
            trigger_exe: None,
            active: true,
        },
        Profile {
            id: 2,
            name: "Gaming".into(),
            kind: ProfileKind::Gaming,
            trigger_exe: None,
            active: false,
        },
        Profile {
            id: 3,
            name: "Quiet".into(),
            kind: ProfileKind::Quiet,
            trigger_exe: None,
            active: false,
        },
        Profile {
            id: 4,
            name: "Custom".into(),
            kind: ProfileKind::Custom,
            trigger_exe: None,
            active: false,
        },
    ]
}

/// One applied change, before/after, for the action log and for restore.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppliedChange {
    pub at_unix_ms: i64,
    pub pid: u32,
    pub exe_name: String,
    pub field: String,
    pub before: String,
    pub after: String,
    pub requested: String,
    pub applied: String,
    pub reason: String,
    pub result: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rule() -> Rule {
        Rule {
            id: 1,
            exe_name: "game.exe".into(),
            enabled: true,
            priority: Some(PriorityClass::High),
            affinity_mask: None,
            cpu_rate_percent: Some(50),
            memory_limit_bytes: None,
            profile_id: Some(2),
        }
    }
    #[test]
    fn validate_rejects_bad_limits() {
        let mut r = rule();
        r.cpu_rate_percent = Some(0);
        assert!(r.validate().is_err());
        let mut r = rule();
        r.affinity_mask = Some(0);
        assert!(r.validate().is_err());
        assert!(rule().validate().is_ok());
    }
    #[test]
    fn matching_is_case_insensitive_and_respects_enabled() {
        assert!(rule().matches("GAME.EXE"));
        let mut r = rule();
        r.enabled = false;
        assert!(!r.matches("game.exe"));
    }
    #[test]
    fn limit_kinds_labelled() {
        assert_eq!(
            rule().limit_kinds(),
            vec![LimitKind::Hard, LimitKind::Priority]
        );
    }
}
