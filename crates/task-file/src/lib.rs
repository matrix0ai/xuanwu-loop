//! RFC 0013: `.xuanwu/task.json`, loops (how many runs), the schedule and task states.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

pub const QUEUED: &str = "queued";
pub const RUNNING: &str = "running";
pub const BLOCKED: &str = "blocked";
pub const DONE: &str = "done";
pub const CANCELLED: &str = "cancelled";
pub const DEFAULT_MAX_LOOPS: u32 = 1;

fn queued() -> String {
    QUEUED.to_string()
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct TaskRecord {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<String>,
    #[serde(default = "queued")]
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enqueued_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_started_at: Option<String>,
    #[serde(default, alias = "maxTurns", skip_serializing_if = "Option::is_none")]
    pub max_loops: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub every: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_run_at: Option<String>,
    #[serde(default, alias = "turnsUsed", skip_serializing_if = "is_zero")]
    pub loops_used: u32,
    /// Inputs sent to the CLI in the current run.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub inputs_sent: u32,
    /// The Xuanwu agent's notes (RFC 0014).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub memory: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub every_pending: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct TaskFile {
    #[serde(default)]
    tasks: Vec<TaskRecord>,
}

impl TaskRecord {
    pub fn max_loops(&self) -> u32 {
        self.max_loops.unwrap_or(DEFAULT_MAX_LOOPS)
    }

    fn is_due(&self, now: DateTime<Utc>) -> bool {
        if self.status != QUEUED {
            return false;
        }
        let (Some(every), Some(last)) = (&self.every, &self.last_run_at) else {
            return true;
        };
        match (parse_every(every), DateTime::parse_from_rfc3339(last)) {
            (Some(period), Ok(last)) => last.with_timezone(&Utc) + period <= now,
            _ => false,
        }
    }

    /// Begin a new run, which is one loop; `memory` is kept.
    pub fn start(&mut self, now: DateTime<Utc>) {
        self.status = RUNNING.to_string();
        self.run_started_at = Some(now.to_rfc3339());
        self.last_run_at = Some(now.to_rfc3339());
        self.loops_used += 1;
        self.inputs_sent = 1;
        self.blocked_reason = None;
    }

    pub fn finish(&mut self) {
        // A schedule without a loop count repeats for ever.
        let repeats = match self.max_loops {
            Some(loops) => self.loops_used < loops,
            None => self.every.as_deref().and_then(parse_every).is_some(),
        };
        self.status = if repeats { QUEUED } else { DONE }.to_string();
    }

    pub fn block(&mut self, reason: impl Into<String>) {
        self.status = BLOCKED.to_string();
        self.blocked_reason = Some(reason.into());
    }

    /// The user's Continue: the same run goes on.
    pub fn resume(&mut self) -> Result<(), String> {
        if self.status != BLOCKED {
            return Err("only a blocked task can continue".to_string());
        }
        self.status = RUNNING.to_string();
        self.blocked_reason = None;
        Ok(())
    }
}

/// `<n>m`, `<n>h` or `<n>d`.
pub fn parse_every(every: &str) -> Option<Duration> {
    let every = every.trim();
    let unit = every.chars().last()?;
    let n: i64 = every.strip_suffix(unit)?.parse().ok().filter(|n| *n > 0)?;
    match unit {
        'm' => Duration::try_minutes(n),
        'h' => Duration::try_hours(n),
        'd' => Duration::try_days(n),
        _ => None,
    }
}

/// First due task in file order. A running or blocked task holds the queue.
pub fn next_due(tasks: &[TaskRecord], now: DateTime<Utc>) -> Option<usize> {
    if tasks.iter().any(|t| t.status == RUNNING || t.status == BLOCKED) {
        return None;
    }
    tasks.iter().position(|t| t.is_due(now))
}

fn json_path(cwd: &str) -> PathBuf {
    Path::new(cwd).join(".xuanwu").join("task.json")
}

fn parse_json(raw: &str) -> Result<Vec<TaskRecord>, String> {
    if raw.trim().is_empty() {
        return Ok(vec![]);
    }
    serde_json::from_str::<TaskFile>(raw)
        .map(|f| f.tasks)
        .map_err(|e| format!("task.json: {e}"))
}

/// Read `task.json`, migrating `task.toml` once. The TOML file is kept.
pub fn load(cwd: &str) -> Result<Vec<TaskRecord>, String> {
    match std::fs::read_to_string(json_path(cwd)) {
        Ok(raw) => return parse_json(&raw),
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
        Err(_) => {}
    }
    let old = Path::new(cwd).join(".xuanwu").join("task.toml");
    let raw = match std::fs::read_to_string(old) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.to_string()),
    };
    let tasks = toml::from_str::<TaskFile>(&raw)
        .map_err(|e| format!("task.toml: {e}"))?
        .tasks;
    save(cwd, &tasks)?;
    Ok(tasks)
}

/// Write atomically. A file that does not parse is never overwritten.
pub fn save(cwd: &str, tasks: &[TaskRecord]) -> Result<(), String> {
    let path = json_path(cwd);
    if let Ok(raw) = std::fs::read_to_string(&path) {
        parse_json(&raw)?;
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(&TaskFile {
        tasks: tasks.to_vec(),
    })
    .map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(tmp, path).map_err(|e| e.to_string())
}

/// Read, change and write under one process-wide lock.
pub fn update<T>(
    cwd: &str,
    change: impl FnOnce(&mut Vec<TaskRecord>) -> Result<T, String>,
) -> Result<(T, Vec<TaskRecord>), String> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().map_err(|e| e.to_string())?;
    let mut tasks = load(cwd)?;
    let value = change(&mut tasks)?;
    save(cwd, &tasks)?;
    Ok((value, tasks))
}

/// Apply the UI's list without letting a stale copy undo the loop's progress.
pub fn merge_ui(disk: &[TaskRecord], mut ui: Vec<TaskRecord>) -> Vec<TaskRecord> {
    for task in &mut ui {
        let Some(old) = disk.iter().find(|d| d.id == task.id) else {
            continue;
        };
        // The UI never sets running or blocked, so those mean its copy is stale.
        if old.status == RUNNING
            || old.status == BLOCKED
            || task.status == RUNNING
            || task.status == BLOCKED
            || old.last_run_at != task.last_run_at
        {
            task.status = old.status.clone();
            task.run_started_at = old.run_started_at.clone();
            task.last_run_at = old.last_run_at.clone();
            task.loops_used = old.loops_used;
            task.inputs_sent = old.inputs_sent;
            task.memory = old.memory.clone();
            task.blocked_reason = old.blocked_reason.clone();
        }
    }
    ui
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: &str) -> TaskRecord {
        TaskRecord {
            id: id.into(),
            title: id.into(),
            status: QUEUED.into(),
            ..Default::default()
        }
    }

    fn workspace(name: &str) -> String {
        let dir = std::env::temp_dir().join(format!("task-file-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".xuanwu")).unwrap();
        dir.to_string_lossy().into_owned()
    }

    #[test]
    fn scheduled_task_waits_a_period_then_is_due_again() {
        let now = Utc::now();
        let mut t = task("a");
        t.every = Some("1h".into());
        let mut tasks = vec![t];
        assert_eq!(next_due(&tasks, now), Some(0));
        tasks[0].start(now);
        tasks[0].finish();
        assert_eq!(tasks[0].status, QUEUED);
        assert_eq!(next_due(&tasks, now + Duration::try_minutes(59).unwrap()), None);
        assert_eq!(next_due(&tasks, now + Duration::try_hours(5).unwrap()), Some(0));
    }

    #[test]
    fn a_blocked_task_holds_the_queue_until_continue() {
        let mut tasks = vec![task("a"), task("b")];
        tasks[0].start(Utc::now());
        tasks[0].block("needs you");
        assert_eq!(next_due(&tasks, Utc::now()), None);
        tasks[0].resume().unwrap();
        assert_eq!((tasks[0].status.as_str(), tasks[0].loops_used), (RUNNING, 1));
    }

    #[test]
    fn a_task_runs_once_per_loop() {
        let mut t = task("a");
        t.max_loops = Some(3);
        let mut tasks = vec![t];
        for _ in 0..3 {
            assert_eq!(next_due(&tasks, Utc::now()), Some(0));
            tasks[0].start(Utc::now());
            tasks[0].finish();
        }
        assert_eq!((tasks[0].status.as_str(), tasks[0].loops_used), (DONE, 3));
    }

    #[test]
    fn toml_is_migrated_once_and_kept() {
        let cwd = workspace("migrate");
        let old = Path::new(&cwd).join(".xuanwu/task.toml");
        std::fs::write(&old, "[[tasks]]\nid = \"a\"\ntitle = \"t\"\nstatus = \"queued\"\n").unwrap();
        assert_eq!(load(&cwd).unwrap()[0].title, "t");
        assert!(json_path(&cwd).exists() && old.exists());
    }

    #[test]
    fn a_broken_file_is_never_overwritten() {
        let cwd = workspace("broken");
        std::fs::write(json_path(&cwd), "{ not json").unwrap();
        assert!(load(&cwd).is_err());
        assert!(save(&cwd, &[]).is_err());
        assert_eq!(std::fs::read_to_string(json_path(&cwd)).unwrap(), "{ not json");
    }

    #[test]
    fn a_stale_ui_save_keeps_loop_progress() {
        let mut disk = vec![task("a")];
        disk[0].start(Utc::now());
        disk[0].memory = "ran tests".into();
        let mut stale = vec![task("a"), task("new")];
        stale[0].title = "renamed".into();
        let merged = merge_ui(&disk, stale);
        assert_eq!((merged[0].status.as_str(), merged[0].title.as_str()), (RUNNING, "renamed"));
        assert_eq!((merged[0].memory.as_str(), merged.len()), ("ran tests", 2));
    }

    #[test]
    fn every_accepts_only_minutes_hours_days() {
        assert!(parse_every("30m").is_some() && parse_every("2h").is_some() && parse_every("1d").is_some());
        for bad in ["", "0m", "-1h", "5s", "m", "1.5h"] {
            assert!(parse_every(bad).is_none(), "{bad}");
        }
    }
}
