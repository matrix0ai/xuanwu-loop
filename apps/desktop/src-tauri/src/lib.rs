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
    session_id: String,
    data: String,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct AIDriverMsg {
    session_id: String,
    thought: String,
    action: String,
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
    let session_ref = session.clone();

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
                        if let Ok(mut sess) = session_ref.lock() {
                            sess.buffer.extend_from_slice(data_bytes);
                            if sess.buffer.len() > 2048 {
                                let start = sess.buffer.len() - 2048;
                                sess.buffer.drain(0..start);
                            }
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveSettingsArgs {
    cwd: String,
    preferred_cli: String,
    llm_provider: String,
}

#[tauri::command]
async fn save_workspace_settings(
    cwd: String,
    preferredCli: String,
    llmProvider: String,
) -> Result<(), String> {
    workspace_settings::write_settings(&cwd, &preferredCli, &llmProvider)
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
            save_workspace_settings
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
