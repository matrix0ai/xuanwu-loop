//! RFC 0014: the loop. Watch each project's screen, ask the Xuanwu agent, act.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use loop_decider::{Decision, Effect};
use task_file::TaskRecord;
use tauri::{AppHandle, Runtime, Emitter};
use tauri_plugin_notification::NotificationExt;
use tmux_session as tmux;

use crate::task_runner::{change_task, emit_tasks_updated, log};
use crate::{global_settings, SessionManager};

/// The CLI counts as ready, or a running one as quiet, after this long unchanged.
const READY_AFTER: Duration = Duration::from_secs(3);
const QUIET_AFTER: Duration = Duration::from_secs(10);
const DEFAULT_RECHECK_SECS: u64 = 60;
const DECIDER_TIMEOUT: Duration = Duration::from_secs(120);
const TAIL_LINES: usize = 40;
/// The newest part of the deduplicated history that the decider gets.
const HISTORY_MAX_CHARS: usize = 60_000;
/// A screen that said "wait" is asked about again after this long, even unchanged.
const STALE_AFTER: Duration = Duration::from_secs(600);

struct Watch {
    screen_hash: u64,
    changed_at: Instant,
    consulted_hash: u64,
    /// The screen's words, without spinner glyphs and counters.
    gist: u64,
    /// Set while the last answer was "wait": the words it saw, and when.
    waiting_on: Option<(u64, Instant)>,
    next_check: Instant,
    failures: u32,
    busy: bool,
    /// Read once per task, so the CLI cannot loosen it mid-task.
    policy: Option<(String, String)>,
}

impl Watch {
    fn new(now: Instant) -> Self {
        Self {
            screen_hash: 0,
            changed_at: now,
            consulted_hash: 0,
            gist: 0,
            waiting_on: None,
            next_check: now + Duration::from_secs(DEFAULT_RECHECK_SECS),
            failures: 0,
            busy: false,
            policy: None,
        }
    }

    fn observe(&mut self, screen: &str, now: Instant) {
        let screen_hash = hash(screen);
        if screen_hash != self.screen_hash {
            self.screen_hash = screen_hash;
            self.gist = hash(&screen.chars().filter(|c| c.is_alphabetic()).collect::<String>());
            self.changed_at = now;
        }
    }

    /// Cheap check before the LLM: nothing new since it last said "wait".
    fn worth_asking(&self, now: Instant) -> bool {
        self.waiting_on
            .is_none_or(|(gist, at)| gist != self.gist || now.duration_since(at) >= STALE_AFTER)
    }

    fn quiet_for(&self, at_least: Duration, now: Instant) -> bool {
        now.duration_since(self.changed_at) >= at_least
    }

    /// A new quiet screen, or the time the agent asked for.
    fn wants_consult(&self, now: Instant) -> bool {
        (self.screen_hash != self.consulted_hash && self.quiet_for(QUIET_AFTER, now))
            || now >= self.next_check
    }
}

fn hash(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

type Watches = Arc<Mutex<HashMap<String, Watch>>>;

/// What the loop needs from one project's session.
#[derive(Clone)]
struct Seen {
    label: String,
    cwd: String,
    program: String,
    tmux_session: Option<String>,
    screen: String,
}

fn sessions_seen(sessions: &SessionManager) -> Vec<Seen> {
    let Ok(map) = sessions.sessions.lock() else {
        return vec![];
    };
    map.iter()
        .filter_map(|(label, session)| {
            let s = session.lock().ok()?;
            Some(Seen {
                label: label.clone(),
                cwd: s.cwd.clone()?,
                program: s.program.clone(),
                tmux_session: s.tmux_session.clone(),
                screen: s.screen.clone(),
            })
        })
        .collect()
}

/// Sets the regex auto-confirm off while a loop task runs, and takes the typed input.
fn mark_loop(sessions: &SessionManager, label: &str, running: bool, take_input: bool) -> String {
    let Ok(map) = sessions.sessions.lock() else {
        return String::new();
    };
    let Some(Ok(mut session)) = map.get(label).map(|s| s.lock()) else {
        return String::new();
    };
    session.loop_running = running;
    if take_input {
        std::mem::take(&mut session.user_input)
    } else {
        String::new()
    }
}

pub fn spawn<R: Runtime>(app: AppHandle<R>, sessions: SessionManager) {
    let watches: Watches = Arc::default();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));
        for seen in sessions_seen(&sessions) {
            tick(&app, &sessions, &watches, seen);
        }
    });
}

fn tick<R: Runtime>(app: &AppHandle<R>, sessions: &SessionManager, watches: &Watches, seen: Seen) {
    // A file that does not parse stops the queue; the window shows the load error.
    let Ok(tasks) = task_file::load(&seen.cwd) else {
        return;
    };
    let running = tasks.iter().find(|t| t.status == task_file::RUNNING).cloned();
    mark_loop(sessions, &seen.label, running.is_some(), false);

    let now = Instant::now();
    let Ok(mut map) = watches.lock() else {
        return;
    };
    let watch = map.entry(seen.label.clone()).or_insert_with(|| Watch::new(now));
    watch.observe(&seen.screen, now);
    if watch.busy {
        return;
    }

    match running {
        Some(task) if watch.wants_consult(now) && watch.worth_asking(now) => {
            watch.busy = true;
            watch.consulted_hash = watch.screen_hash;
            watch.waiting_on = None;
            let gist = watch.gist;
            let policy = match &watch.policy {
                Some((id, policy)) if *id == task.id => policy.clone(),
                _ => {
                    let policy = read_policy();
                    watch.policy = Some((task.id.clone(), policy.clone()));
                    policy
                }
            };
            let typed = mark_loop(sessions, &seen.label, true, true);
            drop(map);
            let (app, watches) = (app.clone(), watches.clone());
            tauri::async_runtime::spawn(async move {
                // RFC 0014: the window shows that a decision is in progress.
                let _ = app.emit_to(seen.label.as_str(), "loop_deciding", true);
                let result = consult(&seen, &task, &policy, &typed).await;
                let _ = app.emit_to(seen.label.as_str(), "loop_deciding", false);
                if result.as_ref().is_ok_and(|d| loop_decider::effect(d) == Effect::Wait) {
                    if let Some(watch) = watches.lock().ok().as_mut().and_then(|m| m.get_mut(&seen.label)) {
                        watch.waiting_on = Some((gist, now));
                    }
                }
                act(&app, &watches, &seen, &task, result);
            });
        }
        None if watch.quiet_for(READY_AFTER, now) && !seen.screen.trim().is_empty() => {
            let Some(index) = task_file::next_due(&tasks, chrono::Utc::now()) else {
                return;
            };
            watch.busy = true;
            watch.failures = 0;
            watch.policy = Some((tasks[index].id.clone(), read_policy()));
            let id = tasks[index].id.clone();
            drop(map);
            let (app, watches) = (app.clone(), watches.clone());
            tauri::async_runtime::spawn(async move {
                if let Err(reason) = dispatch(&app, &seen, &id).await {
                    block(&app, &seen.cwd, &id, &reason);
                }
                rest(&watches, &seen.label, DEFAULT_RECHECK_SECS);
            });
        }
        _ => {}
    }
}

fn rest(watches: &Watches, label: &str, recheck_secs: u64) {
    if let Ok(mut map) = watches.lock() {
        if let Some(watch) = map.get_mut(label) {
            watch.busy = false;
            watch.next_check = Instant::now() + Duration::from_secs(recheck_secs.clamp(5, 86_400));
        }
    }
}

fn read_policy() -> String {
    global_settings::settings_path()
        .ok()
        .and_then(|p| std::fs::read_to_string(p.with_file_name("approval.md")).ok())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| loop_decider::DEFAULT_POLICY.to_string())
}

/// Start a due task: type it into the CLI as the user wrote it.
async fn dispatch<R: Runtime>(app: &AppHandle<R>, seen: &Seen, id: &str) -> Result<(), String> {
    let (task, tasks) = task_file::update(&seen.cwd, |tasks| {
        let task = tasks
            .iter_mut()
            .find(|t| t.id == id && t.status == task_file::QUEUED)
            .ok_or("the task is no longer queued")?;
        task.start(chrono::Utc::now());
        Ok(task.clone())
    })?;
    emit_tasks_updated(app, &seen.cwd, &tasks);
    let session = seen.tmux_session.as_deref().ok_or(tmux::INSTALL_HINT)?;

    let mut text = format!("{}\n{}", task.title, task.notes).trim().to_string();
    for reference in &task.references {
        text.push_str(&format!("\n- {reference}"));
    }
    tmux::paste(tmux::SOCKET, session, &text)?;
    tmux::send_keys(tmux::SOCKET, session, &["Enter"])?;
    log(app, &seen.cwd, id, "TASK_INJECT", text);
    Ok(())
}

fn last_lines(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.trim_end().lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

/// Drop repeated lines, keeping each one's latest occurrence, so nothing is reworded.
/// Short lines (braces, blanks, prompts) only collapse when they are adjacent.
fn dedup(history: &str) -> String {
    let mut seen = std::collections::HashSet::new();
    let mut kept: Vec<&str> = Vec::new();
    let mut chars = 0;
    for line in history.trim_end().lines().rev() {
        let key = line.trim();
        if kept.last().is_some_and(|next| next.trim() == key) || (key.len() >= 20 && !seen.insert(key)) {
            continue;
        }
        chars += line.len() + 1;
        if chars > HISTORY_MAX_CHARS {
            break;
        }
        kept.push(line);
    }
    kept.reverse();
    kept.join("\n")
}

async fn consult(
    seen: &Seen,
    task: &TaskRecord,
    policy: &str,
    typed: &str,
) -> Result<Decision, String> {
    let history = match &seen.tmux_session {
        Some(session) => tmux::capture(tmux::SOCKET, session)?,
        None => return Err(tmux::INSTALL_HINT.to_string()),
    };
    let history = dedup(&history);
    let tail = last_lines(&seen.screen, TAIL_LINES);
    let elapsed = task
        .run_started_at
        .as_deref()
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map_or(0, |start| (chrono::Utc::now() - start.with_timezone(&chrono::Utc)).num_seconds());
    let prompt = loop_decider::prompt(&loop_decider::Request {
        policy,
        title: &task.title,
        notes: &task.notes,
        run: task.loops_used,
        runs: task.max_loops(),
        inputs_sent: task.inputs_sent,
        elapsed_secs: elapsed,
        user_input: typed,
        memory: &task.memory,
        history: &history,
        screen_tail: &tail,
    });
    let (program, cwd) = (seen.program.clone(), seen.cwd.clone());
    let reply = tauri::async_runtime::spawn_blocking(move || {
        loop_decider::ask(&program, &cwd, &prompt, DECIDER_TIMEOUT)
    })
    .await
    .map_err(|e| e.to_string())??;
    loop_decider::parse(&reply)
}

fn block<R: Runtime>(app: &AppHandle<R>, cwd: &str, id: &str, reason: &str) {
    let mut title = String::new();
    let changed = change_task(app, cwd, id, |t| {
        title = t.title.clone();
        t.block(reason);
        Ok(())
    });
    if let Err(e) = changed {
        log(app, cwd, id, "TASK_BLOCK_FAILED", e);
        return;
    }
    log(app, cwd, id, "TASK_BLOCKED", reason.to_string());
    let project = std::path::Path::new(cwd)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if let Err(e) = app
        .notification()
        .builder()
        .title(format!("{project}: task blocked"))
        .body(format!("{title}\n{reason}"))
        .show()
    {
        log(app, cwd, id, "NOTIFY_FAILED", e.to_string());
    }
}

/// Carry out a decision, unless the user ended the task while the agent was thinking.
fn act<R: Runtime>(
    app: &AppHandle<R>,
    watches: &Watches,
    seen: &Seen,
    task: &TaskRecord,
    result: Result<Decision, String>,
) {
    let still_running = task_file::load(&seen.cwd)
        .is_ok_and(|ts| ts.iter().any(|t| t.id == task.id && t.status == task_file::RUNNING));
    let mut recheck = DEFAULT_RECHECK_SECS;
    if still_running {
        match result {
            Ok(decision) => {
                recheck = decision.next_check_seconds.unwrap_or(DEFAULT_RECHECK_SECS);
                set_failures(watches, &seen.label, 0);
                if let Err(reason) = apply(app, seen, task, &decision) {
                    block(app, &seen.cwd, &task.id, &reason);
                }
            }
            Err(e) => {
                log(app, &seen.cwd, &task.id, "DECIDER_ERROR", e.clone());
                if set_failures(watches, &seen.label, 1) >= 3 {
                    set_failures(watches, &seen.label, 0);
                    block(app, &seen.cwd, &task.id, &format!("the Xuanwu agent cannot answer: {e}"));
                }
            }
        }
    }
    rest(watches, &seen.label, recheck);
}

/// `add == 0` resets. Returns the new count.
fn set_failures(watches: &Watches, label: &str, add: u32) -> u32 {
    let Ok(mut map) = watches.lock() else {
        return 0;
    };
    let Some(watch) = map.get_mut(label) else {
        return 0;
    };
    watch.failures = if add == 0 { 0 } else { watch.failures + add };
    watch.failures
}

fn apply<R: Runtime>(
    app: &AppHandle<R>,
    seen: &Seen,
    task: &TaskRecord,
    decision: &Decision,
) -> Result<(), String> {
    let effect = loop_decider::effect(decision);
    let sending = matches!(effect, Effect::Send { .. });
    change_task(app, &seen.cwd, &task.id, |t| {
        if !decision.memory.is_empty() {
            t.memory = decision.memory.clone();
        }
        if sending {
            t.inputs_sent += 1;
        }
        if effect == Effect::Done {
            t.finish();
        }
        Ok(())
    })?;
    match effect {
        Effect::Wait => log(app, &seen.cwd, &task.id, "DECIDE_WAIT", decision.reason.clone()),
        Effect::Done => log(app, &seen.cwd, &task.id, "TASK_DONE", decision.reason.clone()),
        Effect::Block(reason) => block(app, &seen.cwd, &task.id, &reason),
        Effect::Send { input, keys } => {
            let session = seen.tmux_session.as_deref().ok_or(tmux::INSTALL_HINT)?;
            if input.contains('\n') {
                tmux::paste(tmux::SOCKET, session, &input)?;
            } else if !input.is_empty() {
                tmux::type_text(tmux::SOCKET, session, &input)?;
            }
            if !keys.is_empty() {
                let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
                tmux::send_keys(tmux::SOCKET, session, &keys)?;
            }
            let offered = last_lines(&seen.screen, 8);
            let thought = format!("{}\nsent: {input:?} {keys:?}\non screen:\n{offered}", decision.reason);
            log(app, &seen.cwd, &task.id, "DECIDE_SEND", thought);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consults_on_a_new_quiet_screen_or_when_asked() {
        let t0 = Instant::now();
        let mut watch = Watch::new(t0);
        watch.observe("working", t0);
        assert!(!watch.wants_consult(t0 + Duration::from_secs(5)));
        assert!(watch.wants_consult(t0 + QUIET_AFTER));
        watch.consulted_hash = watch.screen_hash;
        assert!(!watch.wants_consult(t0 + Duration::from_secs(30)));
        // A spinner keeps the screen busy; the asked-for time still arrives.
        watch.observe("working.", t0 + Duration::from_secs(59));
        assert!(watch.wants_consult(t0 + Duration::from_secs(DEFAULT_RECHECK_SECS)));
    }

    #[test]
    fn a_spinner_alone_is_not_worth_asking_again() {
        let t0 = Instant::now();
        let mut watch = Watch::new(t0);
        watch.observe("✶ Working… (25s · 3.4k)", t0);
        watch.waiting_on = Some((watch.gist, t0));
        watch.observe("✢ Working… (90s · 4.1k)", t0 + Duration::from_secs(60));
        assert!(!watch.worth_asking(t0 + Duration::from_secs(60)));
        assert!(watch.worth_asking(t0 + STALE_AFTER));
        watch.observe("Allow this? 1. Yes", t0 + Duration::from_secs(61));
        assert!(watch.worth_asking(t0 + Duration::from_secs(61)));
    }

    #[test]
    fn dedup_drops_repeats_and_keeps_the_latest_words() {
        let line = "error: the build failed in module alpha";
        let history = format!("{line}\n}}\n}}\nran the tests again, all green\n{line}");
        assert_eq!(dedup(&history), format!("}}\nran the tests again, all green\n{line}"));
    }
}

/// Real tmux, real PTY, real decider; only the CLI being watched is a script.
/// `cargo test -p xuanwu -- --ignored` (calls `claude`, so it costs tokens).
#[cfg(all(test, unix))]
mod end_to_end {
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};

    use tauri::Manager;

    use crate::{windows, SessionManager};

    const FAKE_CLI: &str = r#"#!/bin/sh
echo "fake-cli ready. Type your request."
printf '> '
while IFS= read -r line; do [ -n "$line" ] && break; done
sleep 1
clear
echo "I need to read README.md to do this."
echo "Do you want to allow reading README.md?"
echo "  1. Yes"
echo "  2. No"
printf 'Choice: '
read -r choice
echo "$choice" > choice.txt
clear
echo "Read README.md. The project name is: demo."
echo "Task finished. Nothing else to do."
printf '> '
sleep 600
"#;

    #[test]
    #[ignore = "calls the claude CLI"]
    fn a_task_runs_to_done_by_itself() {
        let dir = std::env::temp_dir().join(format!("xuanwu-e2e-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(".xuanwu")).unwrap();
        let cli = dir.join("fake-cli");
        std::fs::write(&cli, FAKE_CLI).unwrap();
        std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();
        let cwd = windows::canonical_for_test(&dir.to_string_lossy());
        task_file::save(
            &cwd,
            &[task_file::TaskRecord {
                id: "e2e".into(),
                title: "Read README.md and tell me the project name".into(),
                status: task_file::QUEUED.into(),
                max_loops: Some(4),
                ..Default::default()
            }],
        )
        .unwrap();

        let app = tauri::test::mock_builder()
            .manage(SessionManager::default())
            .plugin(tauri_plugin_notification::init())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, windows::label_for(&cwd), Default::default())
            .build()
            .unwrap();
        let sessions = app.state::<SessionManager>();
        super::spawn(app.handle().clone(), sessions.inner().clone());
        tauri::async_runtime::block_on(crate::spawn_session(
            window.as_ref().window(),
            sessions.clone(),
            Some(cli.to_string_lossy().into_owned()),
            Some(cwd.clone()),
        ))
        .unwrap();

        let deadline = Instant::now() + Duration::from_secs(300);
        let mut task = task_file::load(&cwd).unwrap().remove(0);
        while Instant::now() < deadline
            && !matches!(task.status.as_str(), task_file::DONE | task_file::BLOCKED)
        {
            std::thread::sleep(Duration::from_secs(2));
            task = task_file::load(&cwd).unwrap().remove(0);
        }
        for m in crate::ai_driver_log::snapshot() {
            println!("{} | {}", m.action, m.thought);
        }
        let session = tmux_session::session_name(&cwd, &cli.to_string_lossy());
        let _ = std::process::Command::new("tmux")
            .args(["-L", tmux_session::SOCKET, "kill-session", "-t", &session])
            .status();
        let choice = std::fs::read_to_string(dir.join("choice.txt")).unwrap_or_default();
        println!("task: {task:?}");
        assert_eq!(choice.trim(), "1", "the agent picks the allowed option");
        assert_eq!(task.status, task_file::DONE);
    }
}
