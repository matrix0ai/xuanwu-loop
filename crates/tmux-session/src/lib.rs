//! RFC 0015: tmux owns each agent CLI session on a private socket.

use std::io::Write;
use std::process::{Command, Stdio};


pub const SOCKET: &str = "xuanwu";
pub const INSTALL_HINT: &str = "tmux is not installed. Install it (macOS: brew install tmux).";

/// One session per repo and CLI, shared by its tasks.
pub fn session_name(cwd: &str, cli: &str) -> String {
    let cli: String = cli
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(cli)
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    format!("xuanwu-{:016x}-{cli}", repo_id::path_hash(&repo_id::canonical(cwd)))
}

pub fn find_in_path(program: &str) -> bool {
    if program.contains('/') {
        return std::path::Path::new(program).is_file();
    }
    std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).any(|dir| dir.join(program).is_file()))
        .unwrap_or(false)
}

/// Arguments of the attach client: create the session if needed, then attach.
pub fn attach_args(session: &str, cwd: &str, program: &str) -> Vec<String> {
    let mut args: Vec<&str> = vec![
        // -u: UTF-8 even when the app was started without a locale.
        "-u", "-L", SOCKET, "new-session", "-A", "-s", session, "-c", cwd, program, ";",
        "set-option", "status", "off", ";",
        "set-option", "window-size", "latest", ";",
        // Wheel scrolls back, as in a regular terminal.
        "set-option", "mouse", "on",
    ];
    if cfg!(target_os = "macos") {
        // Drag-select goes to the system clipboard.
        args.extend([";", "set-option", "-s", "copy-command", "pbcopy"]);
    }
    args.iter().map(|s| s.to_string()).collect()
}

fn run(socket: &str, args: &[&str], stdin: Option<&str>) -> Result<String, String> {
    let mut child = Command::new("tmux")
        .arg("-L")
        .arg(socket)
        .args(args)
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{INSTALL_HINT} ({e})"))?;
    if let (Some(text), Some(mut pipe)) = (stdin, child.stdin.take()) {
        pipe.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "tmux {}: {}",
            args.first().unwrap_or(&""),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// `=name:` matches the session name exactly.
fn target(session: &str) -> String {
    format!("={session}:")
}

/// History plus visible screen, wrapped lines joined.
pub fn capture(socket: &str, session: &str) -> Result<String, String> {
    run(socket, &["capture-pane", "-p", "-J", "-S", "-3000", "-t", &target(session)], None)
}

/// Bracketed paste, so newlines inside `text` do not submit early.
pub fn paste(socket: &str, session: &str, text: &str) -> Result<(), String> {
    run(socket, &["load-buffer", "-b", "xuanwu", "-"], Some(text))?;
    run(socket, &["paste-buffer", "-p", "-d", "-b", "xuanwu", "-t", &target(session)], None)
        .map(drop)
}

/// Short text typed as key presses, so menus see it as input, not as a paste.
pub fn type_text(socket: &str, session: &str, text: &str) -> Result<(), String> {
    run(socket, &["send-keys", "-t", &target(session), "-l", "--", text], None).map(drop)
}

/// Named keys such as `Enter`, `Up`, `Space`, `Escape`, `Tab`.
pub fn send_keys(socket: &str, session: &str, keys: &[&str]) -> Result<(), String> {
    let target = target(session);
    let mut args = vec!["send-keys", "-t", target.as_str()];
    args.extend_from_slice(keys);
    run(socket, &args, None).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn session_name_is_per_repo_and_cli() {
        assert_ne!(session_name("/repo/a", "claude"), session_name("/repo/b", "claude"));
        assert_ne!(session_name("/repo/a", "claude"), session_name("/repo/a", "codex"));
        assert!(session_name("/repo/a", "/usr/bin/claude").ends_with("-claude"));
    }

    #[test]
    fn paste_keys_and_capture_against_a_real_server() {
        if !find_in_path("tmux") {
            eprintln!("skipped: tmux not installed");
            return;
        }
        let socket = format!("xuanwu-test-{}", std::process::id());
        run(&socket, &["new-session", "-d", "-s", "t", "-x", "80", "-y", "24", "cat"], None).unwrap();
        paste(&socket, "t", "hello from xuanwu").unwrap();
        send_keys(&socket, "t", &["Enter"]).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        let seen = capture(&socket, "t");
        let _ = run(&socket, &["kill-server"], None);
        assert_eq!(seen.unwrap().matches("hello from xuanwu").count(), 2);
    }
}
