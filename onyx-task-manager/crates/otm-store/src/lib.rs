//! ONYX Task Manager — local SQLite storage (TM-12, TM-14, TM-19).
//!
//! Everything lives in one local database file: settings, profiles, rules,
//! the problem log, the action log, app history and problem-window
//! summaries. Nothing is sent anywhere; the diagnostic report is produced
//! as a JSON string for preview before the user chooses to export it.
//!
//! `Store` wraps the connection in a `Mutex`, so it is `Send + Sync` and
//! can be shared between the UI thread and the monitoring thread.

use std::fmt;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use otm_core::rules::{builtin_profiles, AppliedChange, PriorityClass, Profile, ProfileKind, Rule};
use otm_core::{ProblemEvent, Severity};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

/// Errors returned by every fallible `Store` operation.
#[derive(Debug)]
pub enum StoreError {
    /// Underlying SQLite failure.
    Sqlite(rusqlite::Error),
    /// Filesystem failure while preparing the database path.
    Io(std::io::Error),
    /// JSON encoding failure (diagnostic report).
    Json(serde_json::Error),
    /// Caller supplied a value the store refuses to persist.
    InvalidInput(String),
    /// A row already in the database does not parse back into core types.
    InvalidData(String),
    /// The requested row does not exist.
    NotFound(String),
    /// The internal connection lock was poisoned by a panicking thread.
    LockPoisoned,
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Sqlite(e) => write!(f, "sqlite error: {e}"),
            StoreError::Io(e) => write!(f, "io error: {e}"),
            StoreError::Json(e) => write!(f, "json error: {e}"),
            StoreError::InvalidInput(m) => write!(f, "invalid input: {m}"),
            StoreError::InvalidData(m) => write!(f, "invalid stored data: {m}"),
            StoreError::NotFound(m) => write!(f, "not found: {m}"),
            StoreError::LockPoisoned => write!(f, "store lock poisoned"),
        }
    }
}

impl std::error::Error for StoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            StoreError::Sqlite(e) => Some(e),
            StoreError::Io(e) => Some(e),
            StoreError::Json(e) => Some(e),
            _ => None,
        }
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(e: rusqlite::Error) -> Self {
        StoreError::Sqlite(e)
    }
}

impl From<std::io::Error> for StoreError {
    fn from(e: std::io::Error) -> Self {
        StoreError::Io(e)
    }
}

impl From<serde_json::Error> for StoreError {
    fn from(e: serde_json::Error) -> Self {
        StoreError::Json(e)
    }
}

/// One accumulated app-history row (TM-14). Counters only grow from the
/// moment history recording was enabled; they are never back-filled.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppHistoryEntry {
    pub exe_name: String,
    pub first_seen_unix: i64,
    pub last_seen_unix: i64,
    pub total_cpu_time_secs: u64,
    pub total_network_bytes: u64,
    pub launches: u64,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS profiles (
    id          INTEGER PRIMARY KEY,
    name        TEXT NOT NULL,
    kind        TEXT NOT NULL,
    trigger_exe TEXT,
    active      INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS rules (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    exe_name           TEXT NOT NULL,
    enabled            INTEGER NOT NULL DEFAULT 1,
    priority           TEXT,
    affinity_mask      INTEGER,
    cpu_rate_percent   INTEGER,
    memory_limit_bytes INTEGER,
    profile_id         INTEGER REFERENCES profiles(id) ON DELETE SET NULL
);
CREATE TABLE IF NOT EXISTS events (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    at_unix_ms   INTEGER NOT NULL,
    kind         TEXT NOT NULL,
    severity     TEXT NOT NULL,
    component    TEXT NOT NULL,
    related_pid  INTEGER,
    related_name TEXT,
    summary      TEXT NOT NULL,
    evidence_json TEXT NOT NULL,
    source       TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_events_at ON events(at_unix_ms DESC, id DESC);
CREATE TABLE IF NOT EXISTS action_log (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    at_unix_ms  INTEGER NOT NULL,
    pid         INTEGER NOT NULL,
    exe_name    TEXT NOT NULL,
    field       TEXT NOT NULL,
    before_value TEXT NOT NULL,
    after_value  TEXT NOT NULL,
    requested   TEXT NOT NULL,
    applied     TEXT NOT NULL,
    reason      TEXT NOT NULL,
    result      TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_action_log_at ON action_log(at_unix_ms DESC, id DESC);
CREATE TABLE IF NOT EXISTS app_history (
    exe_name            TEXT PRIMARY KEY,
    first_seen_unix     INTEGER NOT NULL,
    last_seen_unix      INTEGER NOT NULL,
    total_cpu_time_secs INTEGER NOT NULL DEFAULT 0,
    total_network_bytes INTEGER NOT NULL DEFAULT 0,
    launches            INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS samples_summary (
    event_id    INTEGER PRIMARY KEY REFERENCES events(id) ON DELETE CASCADE,
    window_json TEXT NOT NULL
);
";

/// The local store. Open once, share behind an `Arc`.
pub struct Store {
    conn: Mutex<Connection>,
}

impl Store {
    /// Open (creating if needed) the database at `path`, create the schema,
    /// and seed the four built-in profiles if the profiles table is empty.
    /// Parent directories are created when missing.
    pub fn open(path: &Path) -> Result<Store, StoreError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(path)?;
        Self::init(conn, true)
    }

    /// In-memory store with the same schema and seeding. Used by tests and
    /// by any mode that must not touch disk.
    pub fn open_in_memory() -> Result<Store, StoreError> {
        let conn = Connection::open_in_memory()?;
        Self::init(conn, false)
    }

    fn init(mut conn: Connection, on_disk: bool) -> Result<Store, StoreError> {
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        if on_disk {
            // WAL keeps UI reads from blocking the monitoring writer.
            conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;")?;
        }
        conn.execute_batch(SCHEMA)?;
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM profiles", [], |r| r.get(0))?;
        if count == 0 {
            let tx = conn.transaction()?;
            for p in builtin_profiles() {
                tx.execute(
                    "INSERT INTO profiles (id, name, kind, trigger_exe, active)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        p.id,
                        p.name,
                        p.kind.as_str(),
                        p.trigger_exe,
                        p.active as i64
                    ],
                )?;
            }
            tx.commit()?;
        }
        Ok(Store {
            conn: Mutex::new(conn),
        })
    }

    fn lock(&self) -> Result<MutexGuard<'_, Connection>, StoreError> {
        self.conn.lock().map_err(|_| StoreError::LockPoisoned)
    }

    // ---- settings -------------------------------------------------------

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, StoreError> {
        let conn = self.lock()?;
        let value = conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        Ok(value)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), StoreError> {
        if key.trim().is_empty() {
            return Err(StoreError::InvalidInput("setting key is empty".into()));
        }
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    // ---- profiles -------------------------------------------------------

    pub fn list_profiles(&self) -> Result<Vec<Profile>, StoreError> {
        let conn = self.lock()?;
        let mut stmt =
            conn.prepare("SELECT id, name, kind, trigger_exe, active FROM profiles ORDER BY id")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, name, kind, trigger_exe, active) = row?;
            out.push(Profile {
                id,
                name,
                kind: parse_profile_kind(&kind)?,
                trigger_exe,
                active: active != 0,
            });
        }
        Ok(out)
    }

    /// Insert or update a profile. `id == 0` inserts with a fresh id
    /// (read it back via `list_profiles`). If the profile is marked active,
    /// every other profile is deactivated in the same transaction, so the
    /// one-active invariant always holds.
    pub fn upsert_profile(&self, profile: &Profile) -> Result<(), StoreError> {
        if profile.name.trim().is_empty() {
            return Err(StoreError::InvalidInput("profile name is empty".into()));
        }
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        if profile.active {
            tx.execute("UPDATE profiles SET active = 0", [])?;
        }
        if profile.id == 0 {
            tx.execute(
                "INSERT INTO profiles (name, kind, trigger_exe, active) VALUES (?1, ?2, ?3, ?4)",
                params![
                    profile.name,
                    profile.kind.as_str(),
                    profile.trigger_exe,
                    profile.active as i64
                ],
            )?;
        } else {
            tx.execute(
                "INSERT INTO profiles (id, name, kind, trigger_exe, active)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET
                     name = excluded.name,
                     kind = excluded.kind,
                     trigger_exe = excluded.trigger_exe,
                     active = excluded.active",
                params![
                    profile.id,
                    profile.name,
                    profile.kind.as_str(),
                    profile.trigger_exe,
                    profile.active as i64
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Make `id` the single active profile.
    pub fn set_active_profile(&self, id: i64) -> Result<(), StoreError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let exists: i64 = tx.query_row(
            "SELECT COUNT(*) FROM profiles WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )?;
        if exists == 0 {
            return Err(StoreError::NotFound(format!("profile {id}")));
        }
        tx.execute("UPDATE profiles SET active = 0", [])?;
        tx.execute("UPDATE profiles SET active = 1 WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(())
    }

    // ---- rules ----------------------------------------------------------

    pub fn list_rules(&self) -> Result<Vec<Rule>, StoreError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, exe_name, enabled, priority, affinity_mask,
                    cpu_rate_percent, memory_limit_bytes, profile_id
             FROM rules ORDER BY id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<i64>>(4)?,
                r.get::<_, Option<i64>>(5)?,
                r.get::<_, Option<i64>>(6)?,
                r.get::<_, Option<i64>>(7)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, exe_name, enabled, priority, affinity, cpu_rate, mem, profile_id) = row?;
            let priority = match priority {
                Some(s) => Some(PriorityClass::from_str(&s).ok_or_else(|| {
                    StoreError::InvalidData(format!("unknown priority class {s:?}"))
                })?),
                None => None,
            };
            out.push(Rule {
                id,
                exe_name,
                enabled: enabled != 0,
                priority,
                affinity_mask: affinity.map(|v| v as u64),
                cpu_rate_percent: cpu_rate.map(|v| v as u32),
                memory_limit_bytes: mem.map(|v| v as u64),
                profile_id,
            });
        }
        Ok(out)
    }

    /// Insert or update a rule, returning its id. `id == 0` inserts a new
    /// rule; a non-zero id updates that row (inserting it if absent).
    /// The rule is validated first and `exe_name` stored lowercase.
    pub fn upsert_rule(&self, rule: &Rule) -> Result<i64, StoreError> {
        rule.validate().map_err(StoreError::InvalidInput)?;
        let exe_name = rule.exe_name.trim().to_ascii_lowercase();
        let affinity = rule.affinity_mask.map(to_i64).transpose()?;
        let memory = rule.memory_limit_bytes.map(to_i64).transpose()?;
        let conn = self.lock()?;
        if rule.id == 0 {
            conn.execute(
                "INSERT INTO rules (exe_name, enabled, priority, affinity_mask,
                                    cpu_rate_percent, memory_limit_bytes, profile_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    exe_name,
                    rule.enabled as i64,
                    rule.priority.map(|p| p.as_str()),
                    affinity,
                    rule.cpu_rate_percent.map(|v| v as i64),
                    memory,
                    rule.profile_id,
                ],
            )?;
            Ok(conn.last_insert_rowid())
        } else {
            conn.execute(
                "INSERT INTO rules (id, exe_name, enabled, priority, affinity_mask,
                                    cpu_rate_percent, memory_limit_bytes, profile_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET
                     exe_name = excluded.exe_name,
                     enabled = excluded.enabled,
                     priority = excluded.priority,
                     affinity_mask = excluded.affinity_mask,
                     cpu_rate_percent = excluded.cpu_rate_percent,
                     memory_limit_bytes = excluded.memory_limit_bytes,
                     profile_id = excluded.profile_id",
                params![
                    rule.id,
                    exe_name,
                    rule.enabled as i64,
                    rule.priority.map(|p| p.as_str()),
                    affinity,
                    rule.cpu_rate_percent.map(|v| v as i64),
                    memory,
                    rule.profile_id,
                ],
            )?;
            Ok(rule.id)
        }
    }

    pub fn delete_rule(&self, id: i64) -> Result<(), StoreError> {
        let conn = self.lock()?;
        let changed = conn.execute("DELETE FROM rules WHERE id = ?1", params![id])?;
        if changed == 0 {
            return Err(StoreError::NotFound(format!("rule {id}")));
        }
        Ok(())
    }

    pub fn set_rule_enabled(&self, id: i64, enabled: bool) -> Result<(), StoreError> {
        let conn = self.lock()?;
        let changed = conn.execute(
            "UPDATE rules SET enabled = ?2 WHERE id = ?1",
            params![id, enabled as i64],
        )?;
        if changed == 0 {
            return Err(StoreError::NotFound(format!("rule {id}")));
        }
        Ok(())
    }

    // ---- problem events -------------------------------------------------

    /// Insert a problem event, returning its new id (`event.id` is ignored).
    pub fn insert_event(&self, event: &ProblemEvent) -> Result<i64, StoreError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO events (at_unix_ms, kind, severity, component, related_pid,
                                 related_name, summary, evidence_json, source)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                event.at_unix_ms,
                event.kind,
                event.severity.as_str(),
                event.component,
                event.related_pid.map(|v| v as i64),
                event.related_name,
                event.summary,
                event.evidence_json,
                event.source,
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    /// Newest events first, at most `limit` of them.
    pub fn list_events(&self, limit: usize) -> Result<Vec<ProblemEvent>, StoreError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, at_unix_ms, kind, severity, component, related_pid,
                    related_name, summary, evidence_json, source
             FROM events ORDER BY at_unix_ms DESC, id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<i64>>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, String>(9)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (
                id,
                at_unix_ms,
                kind,
                severity,
                component,
                related_pid,
                related_name,
                summary,
                evidence_json,
                source,
            ) = row?;
            out.push(ProblemEvent {
                id,
                at_unix_ms,
                kind,
                severity: parse_severity(&severity)?,
                component,
                related_pid: related_pid.map(|v| v as u32),
                related_name,
                summary,
                evidence_json,
                source,
            });
        }
        Ok(out)
    }

    /// Delete events strictly older than `unix_ms` (their window summaries
    /// cascade away with them).
    pub fn delete_events_before(&self, unix_ms: i64) -> Result<(), StoreError> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM events WHERE at_unix_ms < ?1", params![unix_ms])?;
        Ok(())
    }

    /// Retention (TM-12/TM-19): drop events older than `max_age_days`, then
    /// keep only the newest `max_events`. `max_events == 0` clears the log.
    pub fn enforce_retention(
        &self,
        max_events: usize,
        max_age_days: u32,
    ) -> Result<(), StoreError> {
        let cutoff_ms = now_unix_ms().saturating_sub(max_age_days as i64 * 86_400_000);
        let conn = self.lock()?;
        conn.execute(
            "DELETE FROM events WHERE at_unix_ms < ?1",
            params![cutoff_ms],
        )?;
        conn.execute(
            "DELETE FROM events WHERE id NOT IN
                 (SELECT id FROM events ORDER BY at_unix_ms DESC, id DESC LIMIT ?1)",
            params![max_events as i64],
        )?;
        Ok(())
    }

    /// Delete the problem log, the action log and app history.
    /// Settings, profiles and rules are configuration, not history, and stay.
    pub fn clear_history(&self) -> Result<(), StoreError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM samples_summary", [])?;
        tx.execute("DELETE FROM events", [])?;
        tx.execute("DELETE FROM action_log", [])?;
        tx.execute("DELETE FROM app_history", [])?;
        tx.commit()?;
        Ok(())
    }

    // ---- problem-window summaries ---------------------------------------

    /// Store (or replace) the evidence-window summary for an event: the
    /// ring-buffer window around it, serialized by the caller (TM-12).
    pub fn insert_sample_summary(
        &self,
        event_id: i64,
        window_json: &str,
    ) -> Result<(), StoreError> {
        let conn = self.lock()?;
        // Checked under the same lock, so the insert below cannot orphan.
        let exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM events WHERE id = ?1",
            params![event_id],
            |r| r.get(0),
        )?;
        if exists == 0 {
            return Err(StoreError::NotFound(format!("event {event_id}")));
        }
        conn.execute(
            "INSERT INTO samples_summary (event_id, window_json) VALUES (?1, ?2)
             ON CONFLICT(event_id) DO UPDATE SET window_json = excluded.window_json",
            params![event_id, window_json],
        )?;
        Ok(())
    }

    pub fn get_sample_summary(&self, event_id: i64) -> Result<Option<String>, StoreError> {
        let conn = self.lock()?;
        let value = conn
            .query_row(
                "SELECT window_json FROM samples_summary WHERE event_id = ?1",
                params![event_id],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        Ok(value)
    }

    // ---- action log -----------------------------------------------------

    pub fn log_action(&self, change: &AppliedChange) -> Result<(), StoreError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO action_log (at_unix_ms, pid, exe_name, field, before_value,
                                     after_value, requested, applied, reason, result)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                change.at_unix_ms,
                change.pid as i64,
                change.exe_name,
                change.field,
                change.before,
                change.after,
                change.requested,
                change.applied,
                change.reason,
                change.result,
            ],
        )?;
        Ok(())
    }

    /// Newest applied changes first, at most `limit` of them.
    pub fn list_actions(&self, limit: usize) -> Result<Vec<AppliedChange>, StoreError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT at_unix_ms, pid, exe_name, field, before_value, after_value,
                    requested, applied, reason, result
             FROM action_log ORDER BY at_unix_ms DESC, id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |r| {
            Ok(AppliedChange {
                at_unix_ms: r.get(0)?,
                pid: r.get::<_, i64>(1)? as u32,
                exe_name: r.get(2)?,
                field: r.get(3)?,
                before: r.get(4)?,
                after: r.get(5)?,
                requested: r.get(6)?,
                applied: r.get(7)?,
                reason: r.get(8)?,
                result: r.get(9)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    // ---- app history ----------------------------------------------------

    /// Accumulate usage for one executable (TM-14). Deltas are added to the
    /// running totals; the first record creates the row with
    /// `first_seen_unix = last_seen_unix = now_unix` and `launches = 1`.
    /// Names are stored lowercase so casing never splits a row.
    pub fn record_app_usage(
        &self,
        exe_name: &str,
        cpu_time_secs_delta: u64,
        network_bytes_delta: u64,
        now_unix: i64,
    ) -> Result<(), StoreError> {
        let exe_name = exe_name.trim().to_ascii_lowercase();
        if exe_name.is_empty() {
            return Err(StoreError::InvalidInput("exe_name is empty".into()));
        }
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO app_history (exe_name, first_seen_unix, last_seen_unix,
                                      total_cpu_time_secs, total_network_bytes, launches)
             VALUES (?1, ?2, ?2, ?3, ?4, 1)
             ON CONFLICT(exe_name) DO UPDATE SET
                 last_seen_unix = MAX(last_seen_unix, excluded.last_seen_unix),
                 total_cpu_time_secs = total_cpu_time_secs + excluded.total_cpu_time_secs,
                 total_network_bytes = total_network_bytes + excluded.total_network_bytes",
            params![
                exe_name,
                now_unix,
                to_i64(cpu_time_secs_delta)?,
                to_i64(network_bytes_delta)?,
            ],
        )?;
        Ok(())
    }

    /// All app-history rows, heaviest CPU consumers first.
    pub fn list_app_history(&self) -> Result<Vec<AppHistoryEntry>, StoreError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT exe_name, first_seen_unix, last_seen_unix,
                    total_cpu_time_secs, total_network_bytes, launches
             FROM app_history ORDER BY total_cpu_time_secs DESC, exe_name ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(AppHistoryEntry {
                exe_name: r.get(0)?,
                first_seen_unix: r.get(1)?,
                last_seen_unix: r.get(2)?,
                total_cpu_time_secs: r.get::<_, i64>(3)?.max(0) as u64,
                total_network_bytes: r.get::<_, i64>(4)?.max(0) as u64,
                launches: r.get::<_, i64>(5)?.max(0) as u64,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    // ---- report & size --------------------------------------------------

    /// Diagnostic report as pretty JSON, for preview before export (TM-19).
    /// Includes non-sensitive settings, profiles, rules, the newest 100
    /// events and actions, and app history. Settings whose key looks like a
    /// credential are always omitted. Unless `include_command_lines` is set,
    /// any `command_line`-style field inside event evidence is stripped.
    /// On internal failure the returned JSON carries an `error` field
    /// instead of partial data dressed up as a report.
    pub fn export_report_json(&self, include_command_lines: bool) -> String {
        match self.build_report(include_command_lines) {
            Ok(value) => serde_json::to_string_pretty(&value)
                .unwrap_or_else(|e| format!("{{\"error\": \"report encoding failed: {e}\"}}")),
            Err(e) => format!("{{\"error\": \"report failed: {e}\"}}"),
        }
    }

    fn build_report(&self, include_command_lines: bool) -> Result<serde_json::Value, StoreError> {
        let settings = {
            let conn = self.lock()?;
            let mut stmt = conn.prepare("SELECT key, value FROM settings ORDER BY key")?;
            let rows =
                stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
            let mut map = serde_json::Map::new();
            for row in rows {
                let (key, value) = row?;
                if !is_sensitive_setting_key(&key) {
                    map.insert(key, serde_json::Value::String(value));
                }
            }
            serde_json::Value::Object(map)
        };

        let events: Vec<serde_json::Value> = self
            .list_events(100)?
            .into_iter()
            .map(|mut e| {
                e.evidence_json = sanitize_evidence(&e.evidence_json, include_command_lines);
                serde_json::to_value(&e).unwrap_or(serde_json::Value::Null)
            })
            .collect();

        let profiles = self.list_profiles()?;
        let rules = self.list_rules()?;
        let actions = self.list_actions(100)?;
        let app_history = self.list_app_history()?;
        Ok(serde_json::json!({
            "report": "onyx-task-manager-diagnostic",
            "generated_at_unix_ms": now_unix_ms(),
            "include_command_lines": include_command_lines,
            "db_size_bytes": self.db_size_bytes(),
            "settings": settings,
            "profiles": profiles,
            "rules": rules,
            "recent_events": events,
            "recent_actions": actions,
            "app_history": app_history,
        }))
    }

    /// Current database size in bytes (page count × page size; for an
    /// in-memory store this is the in-memory footprint). 0 if unreadable.
    pub fn db_size_bytes(&self) -> u64 {
        let Ok(conn) = self.lock() else {
            return 0;
        };
        let page_count: i64 = conn
            .query_row("PRAGMA page_count", [], |r| r.get(0))
            .unwrap_or(0);
        let page_size: i64 = conn
            .query_row("PRAGMA page_size", [], |r| r.get(0))
            .unwrap_or(0);
        (page_count.max(0) as u64).saturating_mul(page_size.max(0) as u64)
    }
}

fn to_i64(v: u64) -> Result<i64, StoreError> {
    i64::try_from(v).map_err(|_| StoreError::InvalidInput(format!("value {v} exceeds i64")))
}

fn now_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn parse_profile_kind(s: &str) -> Result<ProfileKind, StoreError> {
    match s {
        "balanced" => Ok(ProfileKind::Balanced),
        "gaming" => Ok(ProfileKind::Gaming),
        "quiet" => Ok(ProfileKind::Quiet),
        "custom" => Ok(ProfileKind::Custom),
        other => Err(StoreError::InvalidData(format!(
            "unknown profile kind {other:?}"
        ))),
    }
}

fn parse_severity(s: &str) -> Result<Severity, StoreError> {
    match s {
        "info" => Ok(Severity::Info),
        "warning" => Ok(Severity::Warning),
        "critical" => Ok(Severity::Critical),
        other => Err(StoreError::InvalidData(format!(
            "unknown severity {other:?}"
        ))),
    }
}

/// Settings keys that must never leave the machine in a report.
fn is_sensitive_setting_key(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    [
        "password",
        "passwd",
        "token",
        "secret",
        "credential",
        "api_key",
        "apikey",
        "auth",
    ]
    .iter()
    .any(|needle| k.contains(needle))
}

/// Return evidence JSON with command-line fields removed unless the user
/// explicitly opted in. Unparseable evidence is withheld rather than
/// passed through unchecked when command lines are excluded.
fn sanitize_evidence(evidence_json: &str, include_command_lines: bool) -> String {
    if include_command_lines {
        return evidence_json.to_string();
    }
    match serde_json::from_str::<serde_json::Value>(evidence_json) {
        Ok(mut value) => {
            strip_command_lines(&mut value);
            value.to_string()
        }
        Err(_) => "{\"redacted\": \"unparseable evidence withheld\"}".to_string(),
    }
}

fn strip_command_lines(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            map.retain(|k, _| {
                let k = k.to_ascii_lowercase();
                k != "command_line" && k != "commandline" && k != "cmdline" && k != "command"
            });
            for v in map.values_mut() {
                strip_command_lines(v);
            }
        }
        serde_json::Value::Array(items) => {
            for v in items {
                strip_command_lines(v);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        Store::open_in_memory().expect("in-memory store")
    }

    fn sample_rule() -> Rule {
        Rule {
            id: 0,
            exe_name: "Game.EXE".into(),
            enabled: true,
            priority: Some(PriorityClass::High),
            affinity_mask: Some(0b1010),
            cpu_rate_percent: Some(50),
            memory_limit_bytes: Some(512 * 1024 * 1024),
            profile_id: Some(2),
        }
    }

    fn sample_event(at_unix_ms: i64, summary: &str) -> ProblemEvent {
        ProblemEvent {
            id: 0,
            at_unix_ms,
            kind: "cpu_sustained".into(),
            severity: Severity::Warning,
            component: "cpu".into(),
            related_pid: Some(4242),
            related_name: Some("game.exe".into()),
            summary: summary.into(),
            evidence_json: "{\"cpu_percent\": 97.5}".into(),
            source: "test".into(),
        }
    }

    #[test]
    fn open_in_memory_seeds_four_profiles_one_active() {
        let s = store();
        let profiles = s.list_profiles().unwrap();
        assert_eq!(profiles.len(), 4);
        let active: Vec<_> = profiles.iter().filter(|p| p.active).collect();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].kind, ProfileKind::Balanced);
        assert!(s.db_size_bytes() > 0);
    }

    #[test]
    fn set_active_profile_keeps_exactly_one_active() {
        let s = store();
        s.set_active_profile(2).unwrap();
        let profiles = s.list_profiles().unwrap();
        let active: Vec<_> = profiles.iter().filter(|p| p.active).collect();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].id, 2);
        assert!(matches!(
            s.set_active_profile(999),
            Err(StoreError::NotFound(_))
        ));
        // Failed switch leaves the previous active profile untouched.
        let profiles = s.list_profiles().unwrap();
        assert_eq!(profiles.iter().filter(|p| p.active).count(), 1);
        assert!(profiles.iter().find(|p| p.id == 2).unwrap().active);
    }

    #[test]
    fn upsert_profile_inserts_and_updates() {
        let s = store();
        s.upsert_profile(&Profile {
            id: 0,
            name: "Streaming".into(),
            kind: ProfileKind::Custom,
            trigger_exe: Some("obs64.exe".into()),
            active: true,
        })
        .unwrap();
        let profiles = s.list_profiles().unwrap();
        assert_eq!(profiles.len(), 5);
        let streaming = profiles.iter().find(|p| p.name == "Streaming").unwrap();
        assert!(streaming.active);
        assert_eq!(profiles.iter().filter(|p| p.active).count(), 1);

        let mut renamed = streaming.clone();
        renamed.name = "Streaming v2".into();
        renamed.active = false;
        s.upsert_profile(&renamed).unwrap();
        let profiles = s.list_profiles().unwrap();
        assert_eq!(profiles.len(), 5);
        assert!(profiles.iter().any(|p| p.name == "Streaming v2"));
    }

    #[test]
    fn settings_roundtrip_and_overwrite() {
        let s = store();
        assert_eq!(s.get_setting("theme").unwrap(), None);
        s.set_setting("theme", "dark").unwrap();
        assert_eq!(s.get_setting("theme").unwrap().as_deref(), Some("dark"));
        s.set_setting("theme", "light").unwrap();
        assert_eq!(s.get_setting("theme").unwrap().as_deref(), Some("light"));
        assert!(s.set_setting("  ", "x").is_err());
    }

    #[test]
    fn rule_crud_and_enable_disable() {
        let s = store();
        let id = s.upsert_rule(&sample_rule()).unwrap();
        assert!(id > 0);

        let rules = s.list_rules().unwrap();
        assert_eq!(rules.len(), 1);
        let r = &rules[0];
        assert_eq!(r.id, id);
        assert_eq!(r.exe_name, "game.exe"); // stored lowercase
        assert!(r.enabled);
        assert_eq!(r.priority, Some(PriorityClass::High));
        assert_eq!(r.affinity_mask, Some(0b1010));
        assert_eq!(r.cpu_rate_percent, Some(50));
        assert_eq!(r.memory_limit_bytes, Some(512 * 1024 * 1024));
        assert_eq!(r.profile_id, Some(2));

        // Update in place keeps the same id and row count.
        let mut updated = r.clone();
        updated.cpu_rate_percent = Some(25);
        updated.priority = None;
        assert_eq!(s.upsert_rule(&updated).unwrap(), id);
        let rules = s.list_rules().unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].cpu_rate_percent, Some(25));
        assert_eq!(rules[0].priority, None);

        s.set_rule_enabled(id, false).unwrap();
        assert!(!s.list_rules().unwrap()[0].enabled);
        s.set_rule_enabled(id, true).unwrap();
        assert!(s.list_rules().unwrap()[0].enabled);
        assert!(matches!(
            s.set_rule_enabled(999, true),
            Err(StoreError::NotFound(_))
        ));

        s.delete_rule(id).unwrap();
        assert!(s.list_rules().unwrap().is_empty());
        assert!(matches!(s.delete_rule(id), Err(StoreError::NotFound(_))));
    }

    #[test]
    fn invalid_rule_is_rejected() {
        let s = store();
        let mut r = sample_rule();
        r.cpu_rate_percent = Some(0);
        assert!(matches!(
            s.upsert_rule(&r),
            Err(StoreError::InvalidInput(_))
        ));
        assert!(s.list_rules().unwrap().is_empty());
    }

    #[test]
    fn event_insert_and_list_newest_first() {
        let s = store();
        let now = now_unix_ms();
        let a = s.insert_event(&sample_event(now - 2_000, "older")).unwrap();
        let b = s.insert_event(&sample_event(now - 1_000, "newer")).unwrap();
        assert!(b > a);

        let events = s.list_events(10).unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].id, b);
        assert_eq!(events[0].summary, "newer");
        assert_eq!(events[0].severity, Severity::Warning);
        assert_eq!(events[0].related_pid, Some(4242));
        assert_eq!(s.list_events(1).unwrap().len(), 1);
        assert!(s.list_events(0).unwrap().is_empty());
    }

    #[test]
    fn retention_by_age_and_by_count() {
        let s = store();
        let now = now_unix_ms();
        let day = 86_400_000_i64;
        s.insert_event(&sample_event(now - 40 * day, "ancient"))
            .unwrap();
        s.insert_event(&sample_event(now - 10 * day, "old"))
            .unwrap();
        for i in 0..5 {
            s.insert_event(&sample_event(now - i * 1_000, "recent"))
                .unwrap();
        }
        // Age limit alone: 30 days removes only the 40-day-old event.
        s.enforce_retention(100, 30).unwrap();
        let events = s.list_events(100).unwrap();
        assert_eq!(events.len(), 6);
        assert!(events.iter().all(|e| e.summary != "ancient"));

        // Count limit keeps the newest 3.
        s.enforce_retention(3, 365).unwrap();
        let events = s.list_events(100).unwrap();
        assert_eq!(events.len(), 3);
        assert!(events.iter().all(|e| e.summary == "recent"));

        s.delete_events_before(now + 1).unwrap();
        assert!(s.list_events(100).unwrap().is_empty());
    }

    #[test]
    fn sample_summary_roundtrip_and_cascade() {
        let s = store();
        let id = s
            .insert_event(&sample_event(now_unix_ms(), "spike"))
            .unwrap();
        assert_eq!(s.get_sample_summary(id).unwrap(), None);
        s.insert_sample_summary(id, "{\"window_secs\": 420}")
            .unwrap();
        assert_eq!(
            s.get_sample_summary(id).unwrap().as_deref(),
            Some("{\"window_secs\": 420}")
        );
        // Replace, not duplicate.
        s.insert_sample_summary(id, "{\"window_secs\": 60}")
            .unwrap();
        assert_eq!(
            s.get_sample_summary(id).unwrap().as_deref(),
            Some("{\"window_secs\": 60}")
        );
        // Unknown event is an honest NotFound, not a silent orphan row.
        assert!(matches!(
            s.insert_sample_summary(999_999, "{}"),
            Err(StoreError::NotFound(_))
        ));
        // Deleting the event cascades to its summary.
        s.delete_events_before(now_unix_ms() + 1).unwrap();
        assert_eq!(s.get_sample_summary(id).unwrap(), None);
    }

    #[test]
    fn action_log_roundtrip() {
        let s = store();
        let change = AppliedChange {
            at_unix_ms: now_unix_ms(),
            pid: 4242,
            exe_name: "game.exe".into(),
            field: "priority".into(),
            before: "normal".into(),
            after: "high".into(),
            requested: "high".into(),
            applied: "high".into(),
            reason: "rule 1".into(),
            result: "ok".into(),
        };
        s.log_action(&change).unwrap();
        let actions = s.list_actions(10).unwrap();
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].pid, 4242);
        assert_eq!(actions[0].before, "normal");
        assert_eq!(actions[0].after, "high");
        assert_eq!(actions[0].result, "ok");
    }

    #[test]
    fn app_history_accumulates() {
        let s = store();
        s.record_app_usage("Game.EXE", 120, 1_000_000, 1_700_000_000)
            .unwrap();
        s.record_app_usage("game.exe", 30, 500_000, 1_700_003_600)
            .unwrap();
        s.record_app_usage("browser.exe", 600, 9_000_000, 1_700_003_600)
            .unwrap();

        let history = s.list_app_history().unwrap();
        assert_eq!(history.len(), 2);
        // Heaviest CPU first.
        assert_eq!(history[0].exe_name, "browser.exe");
        let game = &history[1];
        assert_eq!(game.exe_name, "game.exe");
        assert_eq!(game.total_cpu_time_secs, 150);
        assert_eq!(game.total_network_bytes, 1_500_000);
        assert_eq!(game.first_seen_unix, 1_700_000_000);
        assert_eq!(game.last_seen_unix, 1_700_003_600);
        assert_eq!(game.launches, 1);
        assert!(s.record_app_usage("  ", 1, 1, 0).is_err());
    }

    #[test]
    fn clear_history_keeps_configuration() {
        let s = store();
        s.set_setting("theme", "dark").unwrap();
        let rule_id = s.upsert_rule(&sample_rule()).unwrap();
        let event_id = s
            .insert_event(&sample_event(now_unix_ms(), "spike"))
            .unwrap();
        s.insert_sample_summary(event_id, "{}").unwrap();
        s.log_action(&AppliedChange {
            at_unix_ms: now_unix_ms(),
            pid: 1,
            exe_name: "game.exe".into(),
            field: "priority".into(),
            before: "normal".into(),
            after: "high".into(),
            requested: "high".into(),
            applied: "high".into(),
            reason: "test".into(),
            result: "ok".into(),
        })
        .unwrap();
        s.record_app_usage("game.exe", 10, 10, 1_700_000_000)
            .unwrap();

        s.clear_history().unwrap();

        assert!(s.list_events(10).unwrap().is_empty());
        assert!(s.list_actions(10).unwrap().is_empty());
        assert!(s.list_app_history().unwrap().is_empty());
        assert_eq!(s.get_sample_summary(event_id).unwrap(), None);
        // Configuration survives.
        assert_eq!(s.get_setting("theme").unwrap().as_deref(), Some("dark"));
        assert_eq!(s.list_profiles().unwrap().len(), 4);
        assert_eq!(s.list_rules().unwrap()[0].id, rule_id);
    }

    #[test]
    fn export_report_redacts_secrets_and_command_lines() {
        let s = store();
        s.set_setting("theme", "dark").unwrap();
        s.set_setting("api_token", "should-not-appear").unwrap();
        let mut e = sample_event(now_unix_ms(), "spike");
        e.evidence_json =
            "{\"cpu_percent\": 99.0, \"command_line\": \"game.exe --secret-flag\"}".into();
        s.insert_event(&e).unwrap();

        let redacted = s.export_report_json(false);
        assert!(redacted.contains("\"theme\""));
        assert!(!redacted.contains("should-not-appear"));
        assert!(!redacted.contains("api_token"));
        assert!(!redacted.contains("--secret-flag"));
        assert!(redacted.contains("cpu_percent"));
        // It is valid JSON with the expected sections.
        let parsed: serde_json::Value = serde_json::from_str(&redacted).unwrap();
        assert_eq!(parsed["profiles"].as_array().unwrap().len(), 4);
        assert_eq!(parsed["recent_events"].as_array().unwrap().len(), 1);

        let full = s.export_report_json(true);
        assert!(full.contains("--secret-flag"));
        // Settings secrets stay out even when command lines are included.
        assert!(!full.contains("should-not-appear"));
    }

    #[test]
    fn file_store_persists_and_does_not_reseed() {
        let dir = std::env::temp_dir().join(format!(
            "otm-store-test-{}-{}",
            std::process::id(),
            now_unix_ms()
        ));
        let path = dir.join("nested").join("otm.db");
        {
            let s = Store::open(&path).unwrap();
            s.set_setting("theme", "dark").unwrap();
            s.set_active_profile(3).unwrap();
            s.insert_event(&sample_event(now_unix_ms(), "persisted"))
                .unwrap();
            assert!(s.db_size_bytes() > 0);
        }
        {
            let s = Store::open(&path).unwrap();
            assert_eq!(s.get_setting("theme").unwrap().as_deref(), Some("dark"));
            let profiles = s.list_profiles().unwrap();
            assert_eq!(profiles.len(), 4); // seeded once, not duplicated
            assert!(profiles.iter().find(|p| p.id == 3).unwrap().active);
            assert_eq!(s.list_events(10).unwrap()[0].summary, "persisted");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
