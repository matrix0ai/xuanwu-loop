//! `~/.xuanwu/settings.toml`：最近工作区、全局 LLM 端点（oMLX / Ollama 等，明文存储，仅本机使用）。

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const GLOBAL_DIR_NAME: &str = ".xuanwu";
pub const GLOBAL_SETTINGS_FILENAME: &str = "settings.toml";

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GlobalSettings {
    pub last_workspace: Option<String>,
    #[serde(default)]
    pub omlx_url: Option<String>,
    #[serde(default)]
    pub omlx_api_key: Option<String>,
    /// 默认 oMLX 模型 id（未设则仍尝试 `/v1/models` 列表）。
    #[serde(default)]
    pub omlx_model: Option<String>,
    #[serde(default)]
    pub ollama_url: Option<String>,
    /// 网关或反向代理若要求 Bearer，可填于此（本地 `ollama serve` 通常留空）。
    #[serde(default)]
    pub ollama_api_key: Option<String>,
    /// 默认 Ollama 模型名；未设则 `/api/tags` 取第一个。
    #[serde(default)]
    pub ollama_model: Option<String>,
    /// RFC 0019: `xuanwu` (default) or `midnight`.
    #[serde(default)]
    pub theme: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SaveGlobalSettingsInput {
    #[serde(default)]
    pub last_workspace: Option<String>,
    #[serde(default)]
    pub omlx_url: Option<String>,
    #[serde(default)]
    pub omlx_api_key: Option<String>,
    #[serde(default)]
    pub omlx_model: Option<String>,
    #[serde(default)]
    pub ollama_url: Option<String>,
    #[serde(default)]
    pub ollama_api_key: Option<String>,
    #[serde(default)]
    pub ollama_model: Option<String>,
    #[serde(default)]
    pub theme: Option<String>,
}

pub fn settings_path() -> Result<PathBuf, String> {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map_err(|e| e.to_string())?;
    Ok(PathBuf::from(home).join(GLOBAL_DIR_NAME).join(GLOBAL_SETTINGS_FILENAME))
}

pub fn read_disk() -> GlobalSettings {
    let Ok(path) = settings_path() else {
        return GlobalSettings::default();
    };
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(parsed) = toml::from_str::<GlobalSettings>(&raw) {
            return parsed;
        }
    }
    GlobalSettings::default()
}

pub fn write_disk(settings: &GlobalSettings) -> Result<(), String> {
    let path = settings_path()?;
    let dir = path
        .parent()
        .ok_or_else(|| "无效的全局设置路径".to_string())?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let content = toml::to_string_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(&path, content).map_err(|e| e.to_string())
}

/// 读取磁盘上的 `settings.toml` 原文；不存在则返回默认结构的 pretty TOML（与结构化写入一致）。
pub fn read_raw() -> Result<String, String> {
    let path = settings_path()?;
    if !path.exists() {
        return toml::to_string_pretty(&GlobalSettings::default()).map_err(|e| e.to_string());
    }
    std::fs::read_to_string(&path).map_err(|e| e.to_string())
}

/// 校验字符串是否为合法 TOML（空串视为可保存，将写入空文件）。
pub fn validate_raw_toml(raw: &str) -> Result<(), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    trimmed
        .parse::<toml::Table>()
        .map(|_| ())
        .map_err(|e| format!("TOML 语法无效: {e}"))
}

/// 将 **完整** 文件内容写回磁盘（覆盖）；写入前做 TOML 语法校验。
pub fn write_raw_disk(content: &str) -> Result<(), String> {
    validate_raw_toml(content)?;
    let path = settings_path()?;
    let dir = path
        .parent()
        .ok_or_else(|| "无效的全局设置路径".to_string())?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(&path, content).map_err(|e| e.to_string())
}

fn trim_base(url: &str) -> String {
    url.trim().trim_end_matches('/').to_string()
}

/// `input` 中为 `Some` 的字段才会写入；空字符串表示清除该字段。
pub fn merge_into(base: GlobalSettings, input: &SaveGlobalSettingsInput) -> GlobalSettings {
    let mut out = base;
    if let Some(ref w) = input.last_workspace {
        out.last_workspace = if w.trim().is_empty() {
            None
        } else {
            Some(w.trim().to_string())
        };
    }
    if let Some(ref u) = input.omlx_url {
        out.omlx_url = if u.trim().is_empty() {
            None
        } else {
            Some(trim_base(u))
        };
    }
    if let Some(ref k) = input.omlx_api_key {
        out.omlx_api_key = if k.trim().is_empty() {
            None
        } else {
            Some(k.trim().to_string())
        };
    }
    if let Some(ref m) = input.omlx_model {
        out.omlx_model = if m.trim().is_empty() {
            None
        } else {
            Some(m.trim().to_string())
        };
    }
    if let Some(ref u) = input.ollama_url {
        out.ollama_url = if u.trim().is_empty() {
            None
        } else {
            Some(trim_base(u))
        };
    }
    if let Some(ref k) = input.ollama_api_key {
        out.ollama_api_key = if k.trim().is_empty() {
            None
        } else {
            Some(k.trim().to_string())
        };
    }
    if let Some(ref m) = input.ollama_model {
        out.ollama_model = if m.trim().is_empty() {
            None
        } else {
            Some(m.trim().to_string())
        };
    }
    if let Some(ref t) = input.theme {
        out.theme = if t.trim().is_empty() {
            None
        } else {
            Some(t.trim().to_string())
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_only_updates_provided_fields() {
        let base = GlobalSettings {
            last_workspace: Some("/a".into()),
            omlx_url: Some("http://old".into()),
            omlx_api_key: None,
            omlx_model: None,
            ollama_url: Some("http://ollama".into()),
            ollama_api_key: None,
            ollama_model: None,
            theme: None,
        };
        let input = SaveGlobalSettingsInput {
            last_workspace: None,
            omlx_url: Some("http://new".into()),
            omlx_api_key: Some("secret".into()),
            omlx_model: None,
            ollama_url: None,
            ollama_api_key: None,
            ollama_model: Some("phi3".into()),
            theme: None,
        };
        let m = merge_into(base, &input);
        assert_eq!(m.last_workspace, Some("/a".into()));
        assert_eq!(m.omlx_url, Some("http://new".into()));
        assert_eq!(m.omlx_api_key, Some("secret".into()));
        assert_eq!(m.ollama_url, Some("http://ollama".into()));
        assert_eq!(m.ollama_model, Some("phi3".into()));
    }

    #[test]
    fn validate_raw_accepts_table() {
        assert!(validate_raw_toml(r#"last_workspace = "/project""#).is_ok());
    }

    #[test]
    fn validate_raw_rejects_invalid() {
        assert!(validate_raw_toml("not toml [[[").is_err());
    }

    #[test]
    fn empty_string_clears_field() {
        let base = GlobalSettings {
            last_workspace: Some("/a".into()),
            omlx_url: Some("http://x".into()),
            omlx_api_key: Some("k".into()),
            omlx_model: Some("m1".into()),
            ollama_url: Some("http://o".into()),
            ollama_api_key: Some("ok".into()),
            ollama_model: Some("m2".into()),
            theme: None,
        };
        let input = SaveGlobalSettingsInput {
            last_workspace: None,
            omlx_url: Some("".into()),
            omlx_api_key: Some("".into()),
            omlx_model: Some("".into()),
            ollama_url: Some("".into()),
            ollama_api_key: Some("".into()),
            ollama_model: Some("".into()),
            theme: None,
        };
        let m = merge_into(base, &input);
        assert_eq!(m.last_workspace, Some("/a".into()));
        assert_eq!(m.omlx_url, None);
        assert_eq!(m.omlx_api_key, None);
        assert_eq!(m.omlx_model, None);
        assert_eq!(m.ollama_url, None);
        assert_eq!(m.ollama_api_key, None);
        assert_eq!(m.ollama_model, None);
    }
}
