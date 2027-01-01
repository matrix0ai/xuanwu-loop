//! RFC 0017: one project window per repo folder, plus the standalone repo list window.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::global_settings;
use repo_id::{canonical, path_hash};

/// The repo list window.
pub const LIST_LABEL: &str = "main";
const PROJECT_PREFIX: &str = "proj-";

/// Window label of the project rooted at `path`.
pub fn label_for(path: &str) -> String {
    format!("{PROJECT_PREFIX}{:016x}", path_hash(&canonical(path)))
}

#[cfg(test)]
pub fn canonical_for_test(path: &str) -> String {
    canonical(path)
}

fn registry_path() -> Result<PathBuf, String> {
    Ok(global_settings::settings_path()?.with_file_name("repos.json"))
}

fn read_registry(file: &Path) -> Result<Vec<String>, String> {
    match std::fs::read_to_string(file) {
        Ok(raw) => serde_json::from_str(&raw).map_err(|e| format!("{}: {e}", file.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.to_string()),
    }
}

fn register(file: &Path, root: &str) -> Result<(), String> {
    let mut repos = read_registry(file)?;
    if repos.iter().any(|r| r == root) {
        return Ok(());
    }
    repos.push(root.to_string());
    write_registry(file, &repos)
}

fn unregister(file: &Path, root: &str) -> Result<(), String> {
    let mut repos = read_registry(file)?;
    repos.retain(|r| r != root);
    write_registry(file, &repos)
}

fn write_registry(file: &Path, repos: &[String]) -> Result<(), String> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(repos).map_err(|e| e.to_string())?;
    std::fs::write(file, json).map_err(|e| e.to_string())
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum RepoState {
    Running,
    Blocked,
    Idle,
    Closed,
}

fn state_of(open: bool, statuses: &[&str]) -> RepoState {
    if !open {
        RepoState::Closed
    } else if statuses.contains(&"blocked") {
        RepoState::Blocked
    } else if statuses.contains(&"running") {
        RepoState::Running
    } else {
        RepoState::Idle
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoRow {
    path: String,
    name: String,
    state: RepoState,
}

fn folder_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string())
}

#[tauri::command]
pub fn list_repos<R: Runtime>(app: AppHandle<R>) -> Result<Vec<RepoRow>, String> {
    Ok(read_registry(&registry_path()?)?
        .into_iter()
        .map(|path| {
            let open = app.get_webview_window(&label_for(&path)).is_some();
            let tasks = task_file::load(&path).unwrap_or_default();
            let statuses: Vec<&str> = tasks.iter().map(|t| t.status.as_str()).collect();
            RepoRow {
                name: folder_name(&path),
                state: state_of(open, &statuses),
                path,
            }
        })
        .collect())
}

pub fn repos() -> Result<Vec<String>, String> {
    read_registry(&registry_path()?)
}

/// The registered root that `path` names, if the user has opened it before.
pub fn registered(path: &str) -> Option<String> {
    let root = canonical(path);
    repos().ok()?.into_iter().find(|r| *r == root)
}

/// Focus the project's window, or open one. `async` so window creation cannot deadlock on Windows.
#[tauri::command]
pub async fn open_repo<R: Runtime>(app: AppHandle<R>, path: String) -> Result<(), String> {
    let root = canonical(&path);
    if !Path::new(&root).is_dir() {
        return Err(format!("not a folder: {root}"));
    }
    register(&registry_path()?, &root)?;
    let label = label_for(&root);
    if let Some(window) = app.get_webview_window(&label) {
        window.unminimize().map_err(|e| e.to_string())?;
        return window.set_focus().map_err(|e| e.to_string());
    }
    WebviewWindowBuilder::new(&app, label, WebviewUrl::default())
        .title(format!("{} — Xuanwu", folder_name(&root)))
        .inner_size(1600.0, 1000.0)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Take the project off the list and close its window. The folder is not touched.
#[tauri::command]
pub fn remove_repo<R: Runtime>(app: AppHandle<R>, path: String) -> Result<(), String> {
    unregister(&registry_path()?, &path)?;
    match app.get_webview_window(&label_for(&path)) {
        Some(window) => window.close().map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

/// The repo folder the calling project window is scoped to.
#[tauri::command]
pub fn window_repo<R: Runtime>(window: WebviewWindow<R>) -> Result<String, String> {
    read_registry(&registry_path()?)?
        .into_iter()
        .find(|path| label_for(path) == window.label())
        .ok_or_else(|| format!("no repo for window {}", window.label()))
}

pub fn show_repo_list<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(LIST_LABEL) {
        return window.set_focus().map_err(|e| e.to_string());
    }
    WebviewWindowBuilder::new(app, LIST_LABEL, WebviewUrl::default())
        .title("Xuanwu")
        .inner_size(520.0, 640.0)
        .build()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_project_has_its_own_window_label() {
        assert_ne!(label_for("/repo/a"), label_for("/repo/b"));
    }

    #[test]
    fn repo_state_follows_window_and_tasks() {
        assert_eq!(state_of(false, &["running"]), RepoState::Closed);
        assert_eq!(state_of(true, &["running", "blocked"]), RepoState::Blocked);
        assert_eq!(state_of(true, &["done", "running"]), RepoState::Running);
        assert_eq!(state_of(true, &["queued"]), RepoState::Idle);
    }

    #[test]
    fn registry_adds_once_and_removes() {
        let file = std::env::temp_dir().join(format!("xuanwu-repos-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&file);
        register(&file, "/repo/a").unwrap();
        register(&file, "/repo/a").unwrap();
        assert_eq!(read_registry(&file).unwrap(), vec!["/repo/a"]);
        unregister(&file, "/repo/a").unwrap();
        assert!(read_registry(&file).unwrap().is_empty());
        std::fs::remove_file(file).unwrap();
    }
}
