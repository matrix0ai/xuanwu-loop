use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use serde::{Deserialize, Serialize};

/// MCP `inspect_pty_buffer` 与 HTTP `/v1/buffer` 共用参数（camelCase）。
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct McpInspectPtyBufferArgs {
    label: String,
    max_bytes: Option<usize>,
}
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Runtime, Window};
use tauri_plugin_opener::OpenerExt;

mod global_settings;
mod ai_driver;
mod workspace_settings;
mod task_runner;
mod watch;
mod ai_driver_log;
mod host_cli_patterns;
mod idle_observe;
mod mcp_http;
mod windows;
mod project_files;
mod agent_api;
use term_screen::Screen;
use tmux_session as tmux;

use workspace_settings::WorkspaceSettingsSnapshot;

/// 同一终端会话内 AI Driver 触发最小间隔，避免重复打 LLM。
const AI_DRIVER_DEBOUNCE: Duration = Duration::from_secs(4);

static AI_DRIVER_LAST_FIRE: LazyLock<Mutex<HashMap<String, Instant>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

#[derive(Default, Clone)]
pub struct SessionManager {
    // Maps window label to its PTY session
    pub sessions: Arc<Mutex<HashMap<String, Arc<Mutex<PtySession>>>>>,
}

pub struct PtySession {
    pub master: Box<dyn portable_pty::MasterPty + Send>,
    pub writer: Box<dyn Write + Send>,
    pub buffer: Vec<u8>, // Last 2048 bytes of output
    killer: Box<dyn portable_pty::ChildKiller + Send + Sync>,
    /// RFC 0015: tmux session behind this PTY; `None` when tmux is missing.
    pub tmux_session: Option<String>,
    /// Rows and columns, applied to the headless screen by the reader thread.
    size: (u16, u16),
    /// Visible screen text from libghostty-vt.
    pub screen: String,
    cwd: Option<String>,
    /// The CLI this session runs; also the decider.
    program: String,
    loop_running: bool,
    /// What the user typed since the agent last looked.
    user_input: String,
}

/// A replaced or closed session must not leave its process running.
impl Drop for PtySession {
    fn drop(&mut self) {
        let _ = self.killer.kill();
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct PtyOutput {
    pub session_id: String,
    pub data: String,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AIDriverMsg {
    pub session_id: String,
    pub thought: String,
    pub action: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backend: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_replied: Option<bool>,
    /// RFC 0009：任务队列阶段遥测。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    /// Unix milliseconds, set when recorded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<i64>,
}

#[tauri::command]
async fn spawn_session<R: Runtime>(
    window: Window<R>,
    state: tauri::State<'_, SessionManager>,
    command: Option<String>,
    cwd: Option<String>,
) -> Result<(), String> {
    let window_label = window.label().to_string();
    let pty_system = native_pty_system();

    let pty_pair = pty_system
        .openpty(PtySize {
            rows: 24,
            cols: 80,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| e.to_string())?;

    let cwd_str = cwd.clone().unwrap_or_else(|| ".".to_string());
    let (effective_cli_for_ai, effective_llm_for_ai) =
        workspace_settings::read_settings_snapshot(&cwd_str)
            .map(|s| (s.effective_preferred_cli, s.effective_llm_provider))
            .unwrap_or_else(|_| ("auto".to_string(), "auto".to_string()));
    let cli_for_patterns = command
        .as_ref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| effective_cli_for_ai.clone());

    let cmd_str = command.unwrap_or_else(|| {
        if cfg!(windows) {
            "powershell.exe".to_string()
        } else {
            "zsh".to_string()
        }
    });

    // With tmux the PTY runs an attach client, so the CLI outlives the app.
    let tmux_session = (cwd.is_some() && tmux::find_in_path("tmux"))
        .then(|| tmux::session_name(&cwd_str, &cmd_str));
    let mut cmd = match &tmux_session {
        Some(session) => {
            if !tmux::find_in_path(&cmd_str) {
                return Err(format!("command not found: {cmd_str}"));
            }
            let mut cmd = CommandBuilder::new("tmux");
            cmd.args(tmux::attach_args(session, &cwd_str, &cmd_str));
            cmd.env_remove("TMUX");
            cmd
        }
        None => CommandBuilder::new(&cmd_str),
    };
    cmd.env("TERM", "xterm-256color");
    
    if let Some(path) = cwd.as_ref() {
        cmd.cwd(path);
    }

    let child = pty_pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;

    let master = pty_pair.master;
    let writer = master.take_writer().map_err(|e| e.to_string())?;
    let mut reader = master.try_clone_reader().map_err(|e| e.to_string())?;

    let session = Arc::new(Mutex::new(PtySession {
        master,
        writer,
        buffer: Vec::new(),
        killer: child.clone_killer(),
        tmux_session,
        size: (24, 80),
        screen: String::new(),
        cwd: cwd.clone(),
        program: cmd_str.clone(),
        loop_running: false,
        user_input: String::new(),
    }));

    {
        let mut sessions = state.sessions.lock().unwrap();
        sessions.insert(window_label.clone(), session.clone());
    }

    let session_id = window_label.clone();

    let app_handle = window.app_handle().clone();
    let sessions_for_ai = state.sessions.clone();

    // Persist session metadata
    if let Some(ref path) = cwd {
        let x_dir = Path::new(path).join(".xuanwu");
        let _ = std::fs::create_dir_all(&x_dir);
        let s_file = x_dir.join("session.json");
        let metadata = serde_json::json!({
            "session_id": session_id,
            "created_at": chrono::Utc::now().to_rfc3339(),
            "cwd": path
        });
        let _ = std::fs::write(s_file, metadata.to_string()).ok();
    }

    // Spawn the reader & AI Observer thread
    let window_clone = window.clone();
    let session_weak = Arc::downgrade(&session);

    std::thread::spawn(move || {
        let mut local_buffer = [0u8; 1024];
        // RFC 0005 / 0002：按**实际 spawn 命令**（`auto` 落到 codex 时含 `codex`）组合确认正则
        let p_question = host_cli_patterns::confirm_prompt_regex(&cli_for_patterns);

        let mut screen = Screen::new(24, 80)
            .map_err(|e| eprintln!("headless screen: {e}"))
            .ok();

        // The start of a character split across two reads.
        let mut pending = Vec::new();

        loop {
            match reader.read(&mut local_buffer) {
                Ok(n) if n > 0 => {
                    let data_bytes = &local_buffer[..n];
                    let data_str = decode_utf8(&mut pending, data_bytes);

                    // 1. Update session buffer for AI context
                    {
                        if let Some(sess_arc) = session_weak.upgrade() {
                            if let Ok(mut sess) = sess_arc.lock() {
                                if let Some(screen) = screen.as_mut() {
                                    let (rows, cols) = sess.size;
                                    if let Err(e) = screen.resize(rows, cols) {
                                        eprintln!("headless screen resize: {e}");
                                    }
                                    screen.write(data_bytes);
                                    match screen.text() {
                                        Ok(text) => sess.screen = text,
                                        Err(e) => eprintln!("headless screen text: {e}"),
                                    }
                                }
                                sess.buffer.extend_from_slice(data_bytes);
                                const SESSION_TAIL_CAP: usize = 8192;
                                if sess.buffer.len() > SESSION_TAIL_CAP {
                                    let start = sess.buffer.len() - SESSION_TAIL_CAP;
                                    sess.buffer.drain(0..start);
                                }
                            }
                        } else {
                            break; // Master was dropped/replaced, kill thread
                        }
                    }

                    // 2. Emit terminal output to frontend
                    let _ = window_clone.emit_to(
                        session_id.as_str(),
                        "pt_output",
                        PtyOutput {
                            session_id: session_id.clone(),
                            data: data_str.clone(),
                        },
                    );

                    // 3. AI Driver：确认类提示 → oMLX（OpenAI 兼容）/ Ollama 推理，可选自动 y
                    let loop_running = session_weak
                        .upgrade()
                        .and_then(|s| s.lock().ok().map(|s| s.loop_running))
                        .unwrap_or(false);
                    if !loop_running && p_question.is_match(&data_str) {
                        {
                            let mut map = AI_DRIVER_LAST_FIRE.lock().unwrap();
                            let now = Instant::now();
                            if let Some(prev) = map.get(&session_id) {
                                if now.duration_since(*prev) < AI_DRIVER_DEBOUNCE {
                                    continue;
                                }
                            }
                            map.insert(session_id.clone(), now);
                        }

                        let terminal_tail =
                            if let Some(sess_arc) = session_weak.upgrade() {
                                if let Ok(sess) = sess_arc.lock() {
                                    let s = String::from_utf8_lossy(&sess.buffer);
                                    s.chars()
                                        .rev()
                                        .take(4000)
                                        .collect::<String>()
                                        .chars()
                                        .rev()
                                        .collect()
                                } else {
                                    String::new()
                                }
                            } else {
                                String::new()
                            };

                        let matched_fragment = data_str // 当前读块中的提示片段
                            .trim()
                            .replace('\n', " ")
                            .chars()
                            .rev()
                            .take(400)
                            .collect::<String>()
                            .chars()
                            .rev()
                            .collect::<String>();

                        let pending = AIDriverMsg {
                            session_id: session_id.clone(),
                            thought: "检测到交互式确认，正在请求本地 LLM（oMLX / Ollama）…".to_string(),
                            action: "LLM_PENDING".to_string(),
                            backend: None,
                            auto_replied: None,
                            task_id: None,
                            phase: None,
                            at: None,
                        };
                        ai_driver_log::record_and_emit(&window_clone.app_handle(), pending);

                        let app = app_handle.clone();
                        let label = session_id.clone();
                        let sessions = sessions_for_ai.clone();
                        let llm_eff = effective_llm_for_ai.clone();
                        let cli_tag = cli_for_patterns.clone();
                        tauri::async_runtime::spawn(async move {
                            let outcome = ai_driver::run_terminal_decision(
                                &llm_eff,
                                &terminal_tail,
                                &matched_fragment,
                            )
                            .await;
                            let auto = outcome.auto_replied;
                            ai_driver_log::record_and_emit(
                                &app,
                                AIDriverMsg {
                                    session_id: label.clone(),
                                    thought: outcome.thought,
                                    action: outcome.action,
                                    backend: outcome.backend,
                                    auto_replied: Some(outcome.auto_replied),
                                    task_id: None,
                                    phase: None,
                                    at: None,
                                },
                            );
                            if auto {
                                if let Ok(map) = sessions.lock() {
                                    if let Some(sess) = map.get(&label) {
                                        if let Ok(mut s) = sess.lock() {
                                            let keys = host_cli_patterns::auto_approve_pty_bytes(&cli_tag);
                                            let _ = s.writer.write_all(keys);
                                            let _ = s.writer.flush();
                                        }
                                    }
                                }
                            }
                        });
                    }
                }
                Ok(_) => break, // EOF
                Err(_) => break,
            }
        }
    });

    Ok(())
}

/// Decode a chunk of terminal output, keeping an incomplete last character for the next one.
fn decode_utf8(pending: &mut Vec<u8>, chunk: &[u8]) -> String {
    pending.extend_from_slice(chunk);
    let mut end = pending.len();
    let mut at = 0;
    while let Err(e) = std::str::from_utf8(&pending[at..]) {
        match e.error_len() {
            Some(bad) => at += e.valid_up_to() + bad,
            None => {
                end = at + e.valid_up_to();
                break;
            }
        }
    }
    let text = String::from_utf8_lossy(&pending[..end]).into_owned();
    pending.drain(..end);
    text
}

#[cfg(test)]
#[test]
fn a_character_split_across_reads_stays_whole() {
    let bytes = "中─a".as_bytes();
    for cut in 0..=bytes.len() {
        let mut pending = Vec::new();
        let text = decode_utf8(&mut pending, &bytes[..cut]) + &decode_utf8(&mut pending, &bytes[cut..]);
        assert_eq!(text, "中─a", "cut at {cut}");
    }
    assert_eq!(decode_utf8(&mut Vec::new(), b"a\xffb"), "a\u{fffd}b");
}

#[tauri::command]
async fn p_input(
    window: Window,
    state: tauri::State<'_, SessionManager>,
    data: String,
) -> Result<(), String> {
    let window_label = window.label();
    let sessions = state.sessions.lock().unwrap();

    if let Some(session) = sessions.get(window_label) {
        let mut session = session.lock().unwrap();
        // Escape sequences are mostly terminal replies, not typing.
        if !data.starts_with('\x1b') && session.user_input.len() < 500 {
            session.user_input.push_str(&data);
        }
        session
            .writer
            .write_all(data.as_bytes())
            .map_err(|e| e.to_string())?;
        session.writer.flush().map_err(|e| e.to_string())?;
    }

    Ok(())
}

#[tauri::command]
async fn pt_resize(
    window: Window,
    state: tauri::State<'_, SessionManager>,
    rows: u16,
    cols: u16,
) -> Result<(), String> {
    let window_label = window.label();
    let sessions = state.sessions.lock().unwrap();

    if let Some(session) = sessions.get(window_label) {
        let mut session = session.lock().unwrap();
        session.size = (rows, cols);
        session
            .master
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| e.to_string())?;
    }

    Ok(())
}

/// Save the UI's task list to `.xuanwu/task.json` (RFC 0013).
#[tauri::command]
async fn save_workspace_data(cwd: String, tasks_json: String) -> Result<(), String> {
    let tasks: Vec<task_file::TaskRecord> =
        serde_json::from_str(&tasks_json).map_err(|e| e.to_string())?;
    task_file::update(&cwd, |disk| {
        *disk = task_file::merge_ui(disk, tasks);
        Ok(())
    })
    .map(drop)
}

#[tauri::command]
async fn get_workspace_data(cwd: String) -> Result<String, String> {
    serde_json::to_string(&task_file::load(&cwd)?).map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_workspace_settings(cwd: String) -> Result<WorkspaceSettingsSnapshot, String> {
    workspace_settings::read_settings_snapshot(&cwd)
}

#[tauri::command]
async fn ai_driver_llm_health() -> Result<Vec<ai_driver::LlmHealthEntry>, String> {
    Ok(ai_driver::probe_all_llm_backends().await)
}

#[tauri::command]
async fn save_workspace_settings(
    cwd: String,
    preferred_cli: String,
    llm_provider: String,
) -> Result<(), String> {
    workspace_settings::write_settings(&cwd, &preferred_cli, &llm_provider)
}

pub use global_settings::GlobalSettings;

/// Which of the variables that override global settings are set.
#[tauri::command]
fn get_env_overrides() -> Vec<String> {
    ["OMLX_URL", "OMLX_API_KEY", "OMLX_MODEL", "OLLAMA_URL", "OLLAMA_API_KEY", "OLLAMA_MODEL"]
        .iter()
        .map(|k| format!("XUANWU_{k}"))
        .filter(|k| std::env::var(k).is_ok_and(|v| !v.trim().is_empty()))
        .collect()
}

#[tauri::command]
async fn get_global_settings() -> Result<GlobalSettings, String> {
    Ok(global_settings::read_disk())
}

#[tauri::command]
async fn save_global_settings(input: global_settings::SaveGlobalSettingsInput) -> Result<(), String> {
    let base = global_settings::read_disk();
    let merged = global_settings::merge_into(base, &input);
    global_settings::write_disk(&merged)
}

/// 读取 `~/.xuanwu/settings.toml` 原始文本（供应用内 Monaco 编辑）。
#[tauri::command]
fn get_global_settings_raw() -> Result<String, String> {
    global_settings::read_raw()
}

/// 将 Monaco 编辑后的完整 TOML 写回磁盘；语法错误时不覆盖。
#[tauri::command]
fn save_global_settings_raw(content: String) -> Result<(), String> {
    global_settings::write_raw_disk(&content)
}

/// 在用户默认编辑器中打开 `~/.xuanwu/settings.toml`；若目录或文件不存在则先创建并写入默认结构。
#[tauri::command]
fn open_global_xuanwu_settings(app: AppHandle) -> Result<(), String> {
    let path = global_settings::settings_path()?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    if !path.exists() {
        global_settings::write_disk(&GlobalSettings::default())?;
    }
    let path_str = path.to_string_lossy().to_string();
    app.opener()
        .open_path(path_str, None::<&str>)
        .map_err(|e| format!("无法打开全局设置文件: {e}"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FileInfo {
    name: String,
    is_dir: bool,
    path: String,
}

/// RFC 0011：`@` 补全用工作区相对路径列表（仅文件；跳过常见大包目录）。
#[tauri::command]
fn list_workspace_paths_for_picker(cwd: String) -> Result<Vec<String>, String> {
    const PICKER_MAX_FILES: usize = 600;
    const PICKER_MAX_DEPTH: usize = 14;
    let root = Path::new(&cwd.trim())
        .canonicalize()
        .map_err(|e| format!("无法解析工作区路径: {e}"))?;
    let mut out = Vec::new();
    collect_picker_paths(&root, &root, 0, PICKER_MAX_DEPTH, PICKER_MAX_FILES, &mut out)?;
    out.sort();
    out.dedup();
    Ok(out)
}

fn skip_heavy_dir(name: &str) -> bool {
    matches!(
        name,
        "node_modules"
            | "target"
            | ".git"
            | "dist"
            | "build"
            | ".next"
            | ".cargo"
            | ".pnpm-store"
    ) || name == ".xuanwu"
}

fn collect_picker_paths(
    dir: &Path,
    root: &Path,
    depth: usize,
    max_depth: usize,
    max_files: usize,
    out: &mut Vec<String>,
) -> Result<(), String> {
    if depth > max_depth || out.len() >= max_files {
        return Ok(());
    }
    let read = std::fs::read_dir(dir).map_err(|e| e.to_string())?;
    let mut entries: Vec<_> = read.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        if out.len() >= max_files {
            break;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let path = entry.path();
        if path.is_dir() {
            if skip_heavy_dir(&name) {
                continue;
            }
            collect_picker_paths(&path, root, depth + 1, max_depth, max_files, out)?;
        } else if let Ok(rel) = path.strip_prefix(root) {
            let s = rel.to_string_lossy().replace('\\', "/");
            if !s.is_empty() {
                out.push(s);
            }
        }
    }
    Ok(())
}

#[tauri::command]
fn list_files(cwd: String) -> Result<Vec<FileInfo>, String> {
    let mut files = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&cwd) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name == ".git" || name == ".DS_Store" {
                continue;
            }
            files.push(FileInfo {
                name,
                is_dir: path.is_dir(),
                path: path.to_string_lossy().to_string(),
            });
        }
    }
    // Sort directories first
    files.sort_by(|a, b| {
        match (b.is_dir, a.is_dir) {
            (true, false) => std::cmp::Ordering::Greater,
            (false, true) => std::cmp::Ordering::Less,
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        }
    });
    Ok(files)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GitStatus {
    branch: String,
    modified: Vec<String>,
}

#[tauri::command]
fn get_git_status(cwd: String) -> Result<GitStatus, String> {
    let branch = std::process::Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .current_dir(&cwd)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|_| "main".to_string());

    let modified = std::process::Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(&cwd)
        .output()
        .map(|o| {
            let out = String::from_utf8_lossy(&o.stdout);
            out.lines().map(|s| s.to_string()).collect()
        })
        .unwrap_or_else(|_| Vec::new());

    // Only take first 15 to avoid massive payloads
    let truncated_modified: Vec<String> = modified.into_iter().take(15).collect();

    Ok(GitStatus { branch, modified: truncated_modified })
}

#[tauri::command]
fn mcp_list_pty_sessions(state: tauri::State<'_, SessionManager>) -> Vec<mcp_http::McpPtySessionRow> {
    mcp_http::list_pty_sessions(&state)
}

#[tauri::command]
fn mcp_inspect_pty_buffer(
    state: tauri::State<'_, SessionManager>,
    args: McpInspectPtyBufferArgs,
) -> Result<String, String> {
    mcp_http::inspect_pty_buffer(&state, &args.label, args.max_bytes)
}

/// RFC 0003：返回内存中最近若干条 AI Driver 日志（与前端事件同源）。
#[tauri::command]
fn get_ai_driver_state(window: Window) -> Vec<AIDriverMsg> {
    ai_driver_log::snapshot()
        .into_iter()
        .filter(|m| m.session_id == window.label())
        .collect()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(SessionManager::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .menu(|app| {
            let menu = tauri::menu::Menu::default(app)?;
            menu.append(&tauri::menu::Submenu::with_items(
                app,
                "Projects",
                true,
                &[&tauri::menu::MenuItem::with_id(
                    app,
                    "show_repos",
                    "Show Projects",
                    true,
                    Some("CmdOrCtrl+Shift+P"),
                )?],
            )?)?;
            Ok(menu)
        })
        .on_menu_event(|app, event| {
            if event.id() == "show_repos" {
                if let Err(e) = windows::show_repo_list(app) {
                    eprintln!("show repo list: {e}");
                }
            }
        })
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                let sessions = window.state::<SessionManager>();
                let removed = sessions
                    .sessions
                    .lock()
                    .ok()
                    .and_then(|mut map| map.remove(window.label()));
                drop(removed);
            }
        })
        .setup(|app| {
            #[cfg(not(mobile))]
            {
                let sm = app.state::<SessionManager>();
                let handle = app.handle().clone();
                mcp_http::spawn(
                    sm.inner().clone(),
                    Arc::new(move |repo, tasks, open| {
                        task_runner::emit_tasks_updated(&handle, repo, tasks);
                        if !open {
                            return;
                        }
                        let (handle, repo) = (handle.clone(), repo.to_string());
                        tauri::async_runtime::spawn(async move {
                            if let Err(e) = windows::open_repo(handle, repo).await {
                                eprintln!("open project for an agent task: {e}");
                            }
                        });
                    }),
                );
                watch::spawn(app.handle().clone(), sm.inner().clone());
                idle_observe::spawn_idle_heartbeat_if_enabled(
                    app.handle().clone(),
                    sm.inner().clone(),
                );
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            spawn_session,
            windows::list_repos,
            windows::open_repo,
            windows::remove_repo,
            windows::window_repo,
            project_files::read_project_file,
            p_input,
            pt_resize,
            save_workspace_data,
            task_runner::task_continue,
            task_runner::task_mark_done,
            task_runner::task_mark_cancelled,
            get_workspace_data,
            get_workspace_settings,
            ai_driver_llm_health,
            save_workspace_settings,
            get_global_settings,
            get_env_overrides,
            save_global_settings,
            get_global_settings_raw,
            save_global_settings_raw,
            open_global_xuanwu_settings,
            list_files,
            list_workspace_paths_for_picker,
            get_git_status,
            mcp_list_pty_sessions,
            mcp_inspect_pty_buffer,
            get_ai_driver_state
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
