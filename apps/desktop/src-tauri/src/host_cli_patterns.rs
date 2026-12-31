//! RFC 0002 / 0005：按宿主 CLI（**实际 spawn 的命令名**或 `effective_preferred_cli`）附加确认类感知片段，与共享基线合并为正则。
//!
//! 仍保持保守策略：宁可少触发，避免误报打 LLM。

use regex::Regex;

/// 所有宿主共享的确认类片段（不含主机专有项）。
const BASE_CONFIRM_ALT: &str = concat!(
    r"(?i)\[y/n\]|(?i)\(y/n\)|",
    r"(?i)proceed\?|(?i)confirm\?|(?i)continue\?|(?i)overwrite\?|(?i)abort\?",
);

/// 按 CLI 标识（命令名或 `preferred_cli`）追加 alternation。
fn host_confirm_extra(cli_tag: &str) -> &'static str {
    let c = cli_tag.trim().to_lowercase();
    if c.contains("claude") {
        return concat!(
            r"|(?i)\[Y/n\]|(?i)dangerously|(?i)allow\s+execution|",
            r"(?i)skip\s+permissions|(?i)run\s+this\s+command",
        );
    }
    // Cursor 对外二进制名为 `agent`（见 `cliCommands.ts`）
    if c.contains("cursor") || c.contains("agent") {
        return r"|(?i)ready\s+to\s+apply|(?i)apply\s+edits|(?i)submit\s+patch";
    }
    if c.contains("codex") {
        return concat!(
            r"|(?i)pip\s+install|(?i)npm\s+install|(?i)approve\s+command|",
            r"(?i)\[a\]\s*accept|(?i)accept\s+once|(?i)\[d\]\s*decline|",
            r"(?i)add\s+to\s+policy|(?i)escape\s+(the\s+)?sandbox|(?i)approval\s+mode",
        );
    }
    ""
}

/// 构建 PTY 读线程使用的单条「确认类」正则（启动时编译一次）。
pub fn confirm_prompt_regex(cli_tag: &str) -> Regex {
    let pattern = format!("{}{}", BASE_CONFIRM_ALT, host_confirm_extra(cli_tag));
    Regex::new(&pattern).expect("host_cli_patterns: combined regex must compile")
}

/// 本地 LLM 批准且达阈值时写入 PTY 的字节（MVP）。Codex CLI 常见为 **`[a]` Accept once**（见 OpenAI Codex approvals 文档）。
pub fn auto_approve_pty_bytes(cli_tag: &str) -> &'static [u8] {
    let c = cli_tag.trim().to_lowercase();
    if c.contains("codex") {
        b"a\n"
    } else {
        b"y\n"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_matches_y_n() {
        let r = confirm_prompt_regex("shell");
        assert!(r.is_match("[y/n]"));
    }

    #[test]
    fn claude_extra_matches_dangerously() {
        let r = confirm_prompt_regex("claude");
        assert!(r.is_match("dangerously allow"));
    }

    #[test]
    fn cursor_agent_shares_ready_to_apply() {
        let r = confirm_prompt_regex("agent");
        assert!(r.is_match("ready to apply"));
    }

    #[test]
    fn codex_extra_matches_accept_once() {
        let r = confirm_prompt_regex("codex");
        assert!(r.is_match("[a] Accept once"));
    }

    #[test]
    fn auto_approve_y_default() {
        assert_eq!(auto_approve_pty_bytes("claude"), b"y\n");
        assert_eq!(auto_approve_pty_bytes("agent"), b"y\n");
    }

    #[test]
    fn auto_approve_a_for_codex() {
        assert_eq!(auto_approve_pty_bytes("codex"), b"a\n");
        assert_eq!(auto_approve_pty_bytes("/opt/homebrew/bin/codex"), b"a\n");
    }
}
