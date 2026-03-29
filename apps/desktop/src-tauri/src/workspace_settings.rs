//! Per-workspace `.xuanwu/settings.toml` I/O (preferred terminal CLI & LLM provider).
//!
//! 优先级：`settings.toml` 为默认基数；若进程环境变量 [`PREFERRED_CLI_ENV_KEY`] 非空且合法，则覆盖生效值（用于 CI/DEV 快速切换）。

use serde::{Deserialize, Serialize};
use std::path::Path;

/// File name inside `.xuanwu/`.
pub const SETTINGS_FILENAME: &str = "settings.toml";

/// 覆盖 `preferred_cli` 的环境变量名（高于 `settings.toml`）。
pub const PREFERRED_CLI_ENV_KEY: &str = "XUANWU_PREFERRED_CLI";
pub const LLM_PROVIDER_ENV_KEY: &str = "XUANWU_LLM_PROVIDER";

const HEADER: &str = r#"# xuanwu workspace settings
# preferred_cli: auto | cursor | claude | codex | shell
# llm_provider: auto | omlx | ollama
# Runtime override (optional): export XUANWU_PREFERRED_CLI=claude
# 全局 LLM（oMLX / Ollama 的 URL、模型、API Key）写入 ~/.xuanwu/settings.toml（应用内「设置」）。
# Local LLM 环境变量覆盖（可选，优先于全局文件，见 ai_driver.rs）：
#   export XUANWU_OMLX_URL=...
#   export XUANWU_OMLX_API_KEY=...
#   export XUANWU_OMLX_MODEL=...
#   export XUANWU_OLLAMA_URL=http://127.0.0.1:11434
#   export XUANWU_OLLAMA_API_KEY=...
#   export XUANWU_OLLAMA_MODEL=...
# Auto-approve threshold: export XUANWU_AI_DRIVER_AUTO_APPROVE_MIN_CONFIDENCE=0.9
#
"#;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSettingsDto {
    pub preferred_cli: String,
    pub llm_provider: String,
    pub settings_exists: bool,
}

/// `get_workspace_settings` 返回：文件中的值 + PTY 实际使用的值（含 ENV 覆盖）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSettingsSnapshot {
    /// `.xuanwu/settings.toml` 持久化项（不含 ENV）。
    pub preferred_cli: String,
    pub llm_provider: String,
    pub settings_exists: bool,
    /// 终端 spawn 实际采用的模式（ENV 优先于文件）。
    pub effective_preferred_cli: String,
    pub effective_llm_provider: String,
    /// 当前是否由 `XUANWU_PREFERRED_CLI` 或 `XUANWU_LLM_PROVIDER` 生效。
    pub cli_env_override_active: bool,
    pub llm_env_override_active: bool,
}

#[derive(Serialize, Deserialize)]
struct SettingsToml {
    preferred_cli: String,
    llm_provider: Option<String>,
}

pub fn default_settings() -> WorkspaceSettingsDto {
    WorkspaceSettingsDto {
        preferred_cli: "auto".to_string(),
        llm_provider: "auto".to_string(),
        settings_exists: false,
    }
}

/// Validates and lowercases `preferred_cli` for storage.
pub fn normalize_preferred_cli(input: &str) -> Result<String, String> {
    let s = input.trim().to_lowercase();
    match s.as_str() {
        "auto" | "cursor" | "claude" | "codex" | "shell" => Ok(s),
        _ => Err(format!(
            "无效 preferred_cli: {input}（允许: auto, cursor, claude, codex, shell）"
        )),
    }
}

pub fn normalize_llm_provider(input: &str) -> Result<String, String> {
    let s = input.trim().to_lowercase();
    match s.as_str() {
        "auto" | "omlx" | "ollama" => Ok(s),
        _ => Err(format!(
            "无效 llm_provider: {input}（允许: auto, omlx, ollama）"
        )),
    }
}

pub fn read_settings(cwd: &str) -> Result<WorkspaceSettingsDto, String> {
    let path = Path::new(cwd).join(".xuanwu").join(SETTINGS_FILENAME);
    if !path.exists() {
        return Ok(default_settings());
    }
    let raw = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let parsed: SettingsToml = toml::from_str(&raw).map_err(|e| e.to_string())?;
    let preferred_cli = normalize_preferred_cli(&parsed.preferred_cli)?;
    let llm_provider = normalize_llm_provider(parsed.llm_provider.as_deref().unwrap_or("auto"))?;
    Ok(WorkspaceSettingsDto {
        preferred_cli,
        llm_provider,
        settings_exists: true,
    })
}

pub fn write_settings(cwd: &str, preferred_cli: &str, llm_provider: &str) -> Result<(), String> {
    let preferred_cli = normalize_preferred_cli(preferred_cli)?;
    let llm_provider = normalize_llm_provider(llm_provider)?;
    let x_dir = Path::new(cwd).join(".xuanwu");
    std::fs::create_dir_all(&x_dir).map_err(|e| e.to_string())?;
    let path = x_dir.join(SETTINGS_FILENAME);
    let body = SettingsToml {
        preferred_cli,
        llm_provider: Some(llm_provider),
    };
    let toml_body = toml::to_string_pretty(&body).map_err(|e| e.to_string())?;
    std::fs::write(&path, format!("{HEADER}{toml_body}"))
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// 读取文件并合并环境变量覆盖，供前端展示与 PTY 决策。
pub fn read_settings_snapshot(cwd: &str) -> Result<WorkspaceSettingsSnapshot, String> {
    let file = read_settings(cwd)?;
    let mut snap = WorkspaceSettingsSnapshot {
        preferred_cli: file.preferred_cli.clone(),
        llm_provider: file.llm_provider.clone(),
        settings_exists: file.settings_exists,
        effective_preferred_cli: file.preferred_cli.clone(),
        effective_llm_provider: file.llm_provider.clone(),
        cli_env_override_active: false,
        llm_env_override_active: false,
    };

    // CLI Env Override
    if let Ok(raw) = std::env::var(PREFERRED_CLI_ENV_KEY) {
        let t = raw.trim();
        if !t.is_empty() {
            match normalize_preferred_cli(t) {
                Ok(effective) => {
                    snap.effective_preferred_cli = effective;
                    snap.cli_env_override_active = true;
                }
                Err(e) => {
                    eprintln!(
                        "xuanwu: 忽略环境变量 {}={:?}: {}",
                        PREFERRED_CLI_ENV_KEY,
                        raw,
                        e
                    );
                }
            }
        }
    }

    // LLM Env Override
    if let Ok(raw) = std::env::var(LLM_PROVIDER_ENV_KEY) {
        let t = raw.trim();
        if !t.is_empty() {
            match normalize_llm_provider(t) {
                Ok(effective) => {
                    snap.effective_llm_provider = effective;
                    snap.llm_env_override_active = true;
                }
                Err(e) => {
                    eprintln!(
                        "xuanwu: 忽略环境变量 {}={:?}: {}",
                        LLM_PROVIDER_ENV_KEY,
                        raw,
                        e
                    );
                }
            }
        }
    }

    Ok(snap)
}
