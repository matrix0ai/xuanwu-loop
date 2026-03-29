use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Runtime, Window};

mod workspace_settings;

use workspace_settings::WorkspaceSettingsSnapshot;

#[derive(Default)]
pub struct SessionManager {
    // Maps window label to its PTY session
    pub sessions: Arc<Mutex<HashMap<String, Arc<Mutex<PtySession>>>>>,
}

pub struct PtySession {
    pub master: Box<dyn portable_pty::MasterPty + Send>,
    pub writer: Box<dyn Write + Send>,
    pub buffer: Vec<u8>, // Last 2048 bytes of output
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct PtyOutput {
    pub session_id: String,
    pub data: String,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct AIDriverMsg {
    pub session_id: String,
    pub thought: String,
    pub action: String,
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

    let cmd_str = command.unwrap_or_else(|| {
        if cfg!(windows) {
            "powershell.exe".to_string()
        } else {
            "zsh".to_string()
        }
    });

    let mut cmd = CommandBuilder::new(cmd_str);
    cmd.env("TERM", "xterm-256color");
    
    if let Some(path) = cwd.as_ref() {
        cmd.cwd(path);
    }

    let _child = pty_pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;

    let master = pty_pair.master;
    let writer = master.take_writer().map_err(|e| e.to_string())?;
    let mut reader = master.try_clone_reader().map_err(|e| e.to_string())?;

    let session = Arc::new(Mutex::new(PtySession {
        master,
        writer,
        buffer: Vec::new(),
    }));

    {
        let mut sessions = state.sessions.lock().unwrap();
        sessions.insert(window_label.clone(), session.clone());
    }

    let session_id = window_label.clone();
    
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
        let p_question = Regex::new(r"(?i)\[y/n\]|(?i)proceed\?|(?i)confirm\?").unwrap();

        loop {
            match reader.read(&mut local_buffer) {
                Ok(n) if n > 0 => {
                    let data_bytes = &local_buffer[..n];
                    let data_str = String::from_utf8_lossy(data_bytes).to_string();

                    // 1. Update session buffer for AI context
                    {
                        if let Some(sess_arc) = session_weak.upgrade() {
                            if let Ok(mut sess) = sess_arc.lock() {
                                sess.buffer.extend_from_slice(data_bytes);
                                if sess.buffer.len() > 2048 {
                                    let start = sess.buffer.len() - 2048;
                                    sess.buffer.drain(0..start);
                                }
                            }
                        } else {
                            break; // Master was dropped/replaced, kill thread
                        }
                    }

                    // 2. Emit terminal output to frontend
                    let _ = window_clone.emit(
                        "pt_output",
                        PtyOutput {
                            session_id: session_id.clone(),
                            data: data_str.clone(),
                        },
                    );

                    // 3. AI Driver Pattern Matching
                    if p_question.is_match(&data_str) {
                        let msg = AIDriverMsg {
                            session_id: session_id.clone(),
                            thought: format!("Detected terminal prompt in session {}. Analyzing...", session_id),
                            action: "PATTERN_MATCH: QUESTION".to_string(),
                        };
                        let _ = window_clone.emit("ai_driver_msg", msg);
                    }
                }
                Ok(_) => break, // EOF
                Err(_) => break,
            }
        }
    });

    Ok(())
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
        let session = session.lock().unwrap();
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

#[tauri::command]
async fn save_workspace_data(cwd: String, tasksJson: String) -> Result<(), String> {
    let x_dir = Path::new(&cwd).join(".xuanwu");
    let _ = std::fs::create_dir_all(&x_dir).map_err(|e| e.to_string())?;
    let t_file = x_dir.join("task.toml");
    
    let tasks: serde_json::Value = serde_json::from_str(&tasksJson).map_err(|e| e.to_string())?;
    let toml_content = toml::to_string_pretty(&tasks).map_err(|e| e.to_string())?;
    
    std::fs::write(t_file, toml_content).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn get_workspace_data(cwd: String) -> Result<String, String> {
    let t_file = Path::new(&cwd).join(".xuanwu").join("task.toml");
    if !t_file.exists() {
        return Ok("[]".to_string());
    }
    let raw = std::fs::read_to_string(&t_file).map_err(|e| e.to_string())?;
    let parsed: serde_json::Value = toml::from_str(&raw).map_err(|e| e.to_string())?;
    Ok(parsed.to_string())
}

#[tauri::command]
async fn get_workspace_settings(cwd: String) -> Result<WorkspaceSettingsSnapshot, String> {
    workspace_settings::read_settings_snapshot(&cwd)
}

#[tauri::command]
async fn save_workspace_settings(
    cwd: String,
    preferredCli: String,
    llmProvider: String,
) -> Result<(), String> {
    workspace_settings::write_settings(&cwd, &preferredCli, &llmProvider)
}

#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GlobalSettings {
    pub last_workspace: Option<String>,
}

#[tauri::command]
async fn get_global_settings() -> Result<GlobalSettings, String> {
    let home_dir = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_else(|_| ".".into());
    let path = Path::new(&home_dir).join(".xuanwu").join("settings.toml");
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(parsed) = toml::from_str(&raw) {
            return Ok(parsed);
        }
    }
    Ok(GlobalSettings::default())
}

#[tauri::command]
async fn save_global_settings(last_workspace: String) -> Result<(), String> {
    let home_dir = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_else(|_| ".".into());
    let x_dir = Path::new(&home_dir).join(".xuanwu");
    let _ = std::fs::create_dir_all(&x_dir);
    let path = x_dir.join("settings.toml");
    
    let mut settings = get_global_settings().await.unwrap_or_default();
    settings.last_workspace = Some(last_workspace);
    
    if let Ok(toml_content) = toml::to_string_pretty(&settings) {
        let _ = std::fs::write(&path, toml_content);
    }
    Ok(())
}

#[derive(Serialize, Deserialize)]
pub struct FileInfo {
    pub name: String,
    pub is_dir: bool,
    pub path: String,
}

#[tauri::command]
async fn list_files(cwd: String) -> Result<Vec<FileInfo>, String> {
    let path = Path::new(&cwd);
    if !path.exists() { return Err("Path not found".into()); }
    
    let entries = std::fs::read_dir(path).map_err(|e| e.to_string())?;
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let metadata = entry.metadata().map_err(|e| e.to_string())?;
        files.push(FileInfo {
            name: entry.file_name().to_string_lossy().to_string(),
            is_dir: metadata.is_dir(),
            path: entry.path().to_string_lossy().to_string(),
        });
    }
    // Sort directories first
    files.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.name.cmp(&b.name)));
    Ok(files)
}

#[derive(Serialize, Deserialize)]
pub struct GitStatus {
    pub branch: String,
    pub modified: Vec<String>,
}

#[tauri::command]
async fn get_git_status(cwd: String) -> Result<GitStatus, String> {
    use std::process::Command;
    
    // Get Branch
    let branch_out = Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .current_dir(&cwd)
        .output()
        .map_err(|e| e.to_string())?;
    let branch = String::from_utf8_lossy(&branch_out.stdout).trim().to_string();

    // Get modified files
    let status_out = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(&cwd)
        .output()
        .map_err(|e| e.to_string())?;
    let status_str = String::from_utf8_lossy(&status_out.stdout);
    let modified: Vec<String> = status_str
        .lines()
        .map(|l| l.to_string())
        .collect();

    Ok(GitStatus { branch, modified })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FileInfo {
    name: String,
    is_dir: bool,
    path: String,
}

#[tauri::command]
fn list_files(cwd: String) -> Result<Vec<FileInfo>, String> {
    let mut files = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&cwd) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            // Skip hidden files to avoid noise, except maybe .xuanwu, but usually better to list normal files
            if name.starts_with('.') && name != ".xuanwu" {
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(SessionManager::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            spawn_session,
            p_input,
            pt_resize,
            save_workspace_data,
            get_workspace_data,
            get_workspace_settings,
            save_workspace_settings,
            get_global_settings,
            save_global_settings,
            list_files,
            get_git_status
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
