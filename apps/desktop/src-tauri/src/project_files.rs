//! RFC 0016: read-only file and diff contents, inside the window's repo only.

use std::path::{Component, Path, PathBuf};

use serde::Serialize;
use tauri::{Runtime, WebviewWindow};

use crate::windows;

const MAX_BYTES: u64 = 2_000_000;

#[derive(Serialize)]
pub struct Contents {
    current: String,
    head: String,
}

/// `path` joined to `root`, refused if it leaves the root, symlinks included.
fn inside(root: &Path, path: &str) -> Result<PathBuf, String> {
    let outside = || format!("outside the project: {path}");
    if !Path::new(path).components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(outside());
    }
    let joined = root.join(path);
    match joined.canonicalize() {
        Ok(real) if real.starts_with(root.canonicalize().map_err(|e| e.to_string())?) => Ok(real),
        Ok(_) => Err(outside()),
        // A deleted file still has a diff.
        Err(_) => Ok(joined),
    }
}

fn read_text(path: &Path) -> Result<String, String> {
    match std::fs::metadata(path) {
        Ok(meta) if meta.len() > MAX_BYTES => Err("file is too large to show".to_string()),
        Ok(_) => std::fs::read(path)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e.to_string()),
    }
}

/// Empty for a file HEAD does not have.
fn head_text(root: &Path, path: &str) -> Result<String, String> {
    let out = std::process::Command::new("git")
        .args(["show", &format!("HEAD:./{path}")])
        .current_dir(root)
        .output()
        .map_err(|e| e.to_string())?;
    Ok(if out.status.success() {
        String::from_utf8_lossy(&out.stdout).into_owned()
    } else {
        String::new()
    })
}

#[tauri::command]
pub async fn read_project_file<R: Runtime>(
    window: WebviewWindow<R>,
    path: String,
    with_head: bool,
) -> Result<Contents, String> {
    let root = PathBuf::from(windows::window_repo(window)?);
    let current = read_text(&inside(&root, &path)?)?;
    let head = if with_head {
        head_text(&root, &path)?
    } else {
        String::new()
    };
    Ok(Contents { current, head })
}

#[cfg(test)]
mod tests {
    use super::inside;

    #[test]
    fn paths_cannot_leave_the_project() {
        let base = std::env::temp_dir().join(format!("xuanwu-files-{}", std::process::id()));
        let root = base.join("repo");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(base.join("secret"), "s").unwrap();
        std::fs::write(root.join("a.txt"), "a").unwrap();
        assert!(inside(&root, "a.txt").is_ok());
        assert!(inside(&root, "gone.txt").is_ok());
        for bad in ["../secret", "/etc/hosts", "x/../../secret"] {
            assert!(inside(&root, bad).is_err(), "{bad}");
        }
        #[cfg(unix)]
        {
            let _ = std::os::unix::fs::symlink(base.join("secret"), root.join("link"));
            assert!(inside(&root, "link").is_err());
        }
    }
}
