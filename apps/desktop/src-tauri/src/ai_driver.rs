//! 本地 LLM 决策：oMLX（OpenAI 兼容服务，如 `mlx_lm.server`）与 Ollama。
//!
//! 优先级：进程环境变量 > `~/.xuanwu/settings.toml`（`global_settings`：`omlx_*` / `ollama_*`）> 内置默认。
//!
//! **Prompt 契约：** 各次 `complete_*` 调用应对应具名模式（如 `P-CONFIRM`）——见仓库 **`docs/rfc/0010-ai-driver-prompt-patterns.md`**；禁止在同一次调用内混用多种模式的 JSON schema。

use serde::{Deserialize, Serialize};
use std::env;
use std::time::Duration;

use crate::global_settings;

// —— 环境变量名（与文档和 .env 约定一致，避免魔法字符串散落） ————————————————
pub const ENV_OLLAMA_BASE: &str = "XUANWU_OLLAMA_URL";
pub const ENV_OLLAMA_MODEL: &str = "XUANWU_OLLAMA_MODEL";
pub const ENV_OLLAMA_API_KEY: &str = "XUANWU_OLLAMA_API_KEY";
pub const ENV_OMLX_BASE: &str = "XUANWU_OMLX_URL";
pub const ENV_OMLX_MODEL: &str = "XUANWU_OMLX_MODEL";
/// OpenAI 兼容服务鉴权：若设置则随请求附带 `Authorization: Bearer <key>`。
pub const ENV_OMLX_API_KEY: &str = "XUANWU_OMLX_API_KEY";
pub const ENV_AUTO_APPROVE_CONF: &str = "XUANWU_AI_DRIVER_AUTO_APPROVE_MIN_CONFIDENCE";

/// 默认 Ollama HTTP 根路径。
pub const DEFAULT_OLLAMA_BASE: &str = "http://127.0.0.1:11434";
/// 默认 oMLX / OpenAI 兼容根路径（本机常见自定义端口见环境变量覆盖）。
pub const DEFAULT_OMLX_BASE: &str = "http://127.0.0.1:8989";
/// 当未配置模型且无法列举时的兜底名（用户需自行安装对应模型）。
pub const FALLBACK_OLLAMA_MODEL: &str = "llama3.2";
pub const FALLBACK_OMLX_MODEL: &str = "default";

const PROVIDER_OMLX: &str = "omlx";
const PROVIDER_OLLAMA: &str = "ollama";

// —— 对外 API 负载 ——————————————————————————————————————————————————

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmHealthEntry {
    pub provider: String,
    pub reachable: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalDecisionOutcome {
      pub thought: String,
      pub action: String,
      pub backend: Option<String>,
      pub auto_replied: bool,
      pub approve: Option<bool>,
      pub confidence: Option<f32>,
}

#[derive(Debug, Deserialize)]
struct OllamaTagsResponse {
    models: Option<Vec<OllamaModelTag>>,
}

#[derive(Debug, Deserialize)]
struct OllamaModelTag {
    name: String,
}

/// oMLX / OpenAI 兼容 refine 温度（RFC 0010：低温度）。
const REFINE_TEMP_OMLX: f32 = 0.15;
/// Ollama refine 温度。
const REFINE_TEMP_OLLAMA: f32 = 0.2;
/// `P-MONITOR`：仅状态估计，略低于 refine 亦可（RFC 0010：低温度）。
const MONITOR_TEMP_OMLX: f32 = 0.12;
const MONITOR_TEMP_OLLAMA: f32 = 0.15;

/// `P-MONITOR` JSON **schema_version** 当前唯一合法值（RFC 0010）。
pub const MONITOR_SCHEMA_VERSION_V1: u32 = 1;

#[derive(Debug, Serialize)]
struct OllamaOptions {
    temperature: f32,
}

#[derive(Debug, Serialize)]
struct OllamaChatRequest<'a> {
    model: &'a str,
    messages: Vec<OllamaChatMessage<'a>>,
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    options: Option<OllamaOptions>,
}

#[derive(Debug, Serialize)]
struct OllamaChatMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Debug, Deserialize)]
struct OllamaChatResponse {
    message: OllamaChatMsgBody,
}

#[derive(Debug, Deserialize)]
struct OllamaChatMsgBody {
    content: String,
}

#[derive(Debug, Deserialize)]
struct OpenAiModelsResponse {
    data: Option<Vec<OpenAiModelId>>,
}

#[derive(Debug, Deserialize)]
struct OpenAiModelId {
    id: String,
}

#[derive(Debug, Serialize)]
struct OpenAiChatRequest<'a> {
    model: &'a str,
    messages: Vec<OpenAiChatMessage<'a>>,
    temperature: f32,
}

#[derive(Debug, Serialize)]
struct OpenAiChatMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Debug, Deserialize)]
struct OpenAiChatResponse {
    choices: Option<Vec<OpenAiChoice>>,
}

#[derive(Debug, Deserialize)]
struct OpenAiChoice {
    message: Option<OpenAiChoiceMsg>,
}

#[derive(Debug, Deserialize)]
struct OpenAiChoiceMsg {
    content: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DriverDecisionJson {
    pub approve: bool,
    pub confidence: f32,
    pub reason: String,
}

/// `P-REFINE` 模型输出（RFC 0009 / 0010）。
#[derive(Debug, Deserialize)]
pub struct RefineJson {
    pub lines: Vec<String>,
    pub rationale: String,
}

/// `P-MONITOR` v1 模型输出（RFC 0010）。
#[derive(Debug, Deserialize)]
pub struct MonitorJson {
    pub schema_version: u32,
    pub phase: String,
    pub hint: String,
    pub confidence: f32,
}

/// 空闲/周期观测 LLM 调用的可记录结果（不向 PTY 写入）。
#[derive(Debug, Clone)]
pub struct MonitorOutcome {
    pub thought: String,
    pub action: String,
    pub backend: Option<String>,
    /// 解析成功时为 `idle` / `blocked` / `streaming` / `unknown`。
    pub phase: Option<String>,
}

/// 成功精炼后的可注入行与元数据。
#[derive(Debug, Clone)]
pub struct TaskRefineOutcome {
    pub lines: Vec<String>,
    pub rationale: String,
    pub backend: String,
}

fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(45))
        .connect_timeout(Duration::from_secs(5))
        .build()
        .map_err(|e| e.to_string())
}

fn trim_base(url: &str) -> String {
    url.trim_end_matches('/').to_string()
}

fn ollama_base() -> String {
    if let Ok(v) = env::var(ENV_OLLAMA_BASE) {
        let t = v.trim();
        if !t.is_empty() {
            return trim_base(&v);
        }
    }
    let disk = global_settings::read_disk();
    if let Some(ref u) = disk.ollama_url {
        let t = u.trim();
        if !t.is_empty() {
            return trim_base(u);
        }
    }
    trim_base(DEFAULT_OLLAMA_BASE)
}

fn ollama_api_key() -> Option<String> {
    if let Ok(v) = env::var(ENV_OLLAMA_API_KEY) {
        let t = v.trim().to_string();
        if !t.is_empty() {
            return Some(t);
        }
    }
    global_settings::read_disk().ollama_api_key.and_then(|s| {
        let t = s.trim().to_string();
        if t.is_empty() {
            None
        } else {
            Some(t)
        }
    })
}

fn ollama_apply_auth(req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    if let Some(key) = ollama_api_key() {
        req.header("Authorization", format!("Bearer {key}"))
    } else {
        req
    }
}

fn omlx_base() -> String {
    if let Ok(v) = env::var(ENV_OMLX_BASE) {
        let t = v.trim();
        if !t.is_empty() {
            return trim_base(&v);
        }
    }
    if let Some(u) = global_settings::read_disk().omlx_url {
        let t = u.trim();
        if !t.is_empty() {
            return trim_base(&u);
        }
    }
    trim_base(DEFAULT_OMLX_BASE)
}

/// 非空则用于 oMLX（OpenAI 兼容）请求的 Bearer 令牌。
fn omlx_api_key() -> Option<String> {
    if let Ok(v) = env::var(ENV_OMLX_API_KEY) {
        let t = v.trim().to_string();
        if !t.is_empty() {
            return Some(t);
        }
    }
    global_settings::read_disk().omlx_api_key.and_then(|s| {
        let t = s.trim().to_string();
        if t.is_empty() {
            None
        } else {
            Some(t)
        }
    })
}

fn omlx_apply_auth(req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    if let Some(key) = omlx_api_key() {
        req.header("Authorization", format!("Bearer {key}"))
    } else {
        req
    }
}

fn auto_approve_confidence_threshold() -> f32 {
    env::var(ENV_AUTO_APPROVE_CONF)
        .ok()
        .and_then(|s| s.parse().ok())
        .filter(|v: &f32| *v >= 0.0 && *v <= 1.0)
        .unwrap_or(0.9)
}

/// 与工作区 `effective_llm_provider` 对齐的后端尝试顺序。
pub fn provider_attempt_sequence(effective_llm_provider: &str) -> Vec<&'static str> {
    match effective_llm_provider.trim().to_lowercase().as_str() {
        "ollama" => vec![PROVIDER_OLLAMA, PROVIDER_OMLX],
        "omlx" => vec![PROVIDER_OMLX, PROVIDER_OLLAMA],
        _ => vec![PROVIDER_OMLX, PROVIDER_OLLAMA],
    }
}

async fn ollama_resolve_model(client: &reqwest::Client, base: &str) -> Result<String, String> {
    if let Ok(m) = env::var(ENV_OLLAMA_MODEL) {
        let t = m.trim();
        if !t.is_empty() {
            return Ok(t.to_string());
        }
    }
    let disk = global_settings::read_disk();
    if let Some(ref m) = disk.ollama_model {
        let t = m.trim();
        if !t.is_empty() {
            return Ok(t.to_string());
        }
    }
    let url = format!("{base}/api/tags");
    let res = ollama_apply_auth(client.get(&url))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("Ollama /api/tags HTTP {}", res.status()));
    }
    let body: OllamaTagsResponse = res.json().await.map_err(|e| e.to_string())?;
    let name = body
        .models
        .as_ref()
        .and_then(|m| m.first())
        .map(|x| x.name.clone())
        .unwrap_or_else(|| FALLBACK_OLLAMA_MODEL.to_string());
    Ok(name)
}

async fn omlx_resolve_model(client: &reqwest::Client, base: &str) -> Result<String, String> {
    if let Ok(m) = env::var(ENV_OMLX_MODEL) {
        let t = m.trim();
        if !t.is_empty() {
            return Ok(t.to_string());
        }
    }
    let disk = global_settings::read_disk();
    if let Some(ref m) = disk.omlx_model {
        let t = m.trim();
        if !t.is_empty() {
            return Ok(t.to_string());
        }
    }
    let url = format!("{base}/v1/models");
    let res = omlx_apply_auth(client.get(&url))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Ok(FALLBACK_OMLX_MODEL.to_string());
    }
    let body: OpenAiModelsResponse = res.json().await.map_err(|e| e.to_string())?;
    Ok(body
        .data
        .as_ref()
        .and_then(|d| d.first())
        .map(|x| x.id.clone())
        .unwrap_or_else(|| FALLBACK_OMLX_MODEL.to_string()))
}

async fn ollama_chat(client: &reqwest::Client, base: &str, user_prompt: &str) -> Result<String, String> {
    ollama_chat_with_options(client, base, user_prompt, None).await
}

async fn ollama_chat_with_options(
    client: &reqwest::Client,
    base: &str,
    user_prompt: &str,
    options: Option<OllamaOptions>,
) -> Result<String, String> {
    let model = ollama_resolve_model(client, base).await?;
    let url = format!("{base}/api/chat");
    let req_body = OllamaChatRequest {
        model: &model,
        messages: vec![OllamaChatMessage {
            role: "user",
            content: user_prompt,
        }],
        stream: false,
        options,
    };
    let res = ollama_apply_auth(client.post(&url).json(&req_body))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = res.status();
    if !status.is_success() {
        let t = res.text().await.unwrap_or_default();
        return Err(format!("Ollama /api/chat {status}: {t}"));
    }
    let body: OllamaChatResponse = res.json().await.map_err(|e| e.to_string())?;
    Ok(body.message.content)
}

async fn omlx_chat(client: &reqwest::Client, base: &str, user_prompt: &str) -> Result<String, String> {
    omlx_chat_with_temperature(client, base, user_prompt, 0.1).await
}

async fn omlx_chat_with_temperature(
    client: &reqwest::Client,
    base: &str,
    user_prompt: &str,
    temperature: f32,
) -> Result<String, String> {
    let model = omlx_resolve_model(client, base).await?;
    let url = format!("{base}/v1/chat/completions");
    let req_body = OpenAiChatRequest {
        model: &model,
        messages: vec![OpenAiChatMessage {
            role: "user",
            content: user_prompt,
        }],
        temperature,
    };
    let res = omlx_apply_auth(client.post(&url).json(&req_body))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = res.status();
    if !status.is_success() {
        let t = res.text().await.unwrap_or_default();
        return Err(format!("oMLX /v1/chat/completions {status}: {t}"));
    }
    let body: OpenAiChatResponse = res.json().await.map_err(|e| e.to_string())?;
    body
        .choices
        .as_ref()
        .and_then(|c| c.first())
        .and_then(|ch| ch.message.as_ref())
        .and_then(|m| m.content.clone())
        .ok_or_else(|| "oMLX 响应缺少 choices[0].message.content".to_string())
}

fn build_decision_prompt(terminal_tail: &str, matched_line: &str) -> String {
    format!(
        r#"You supervise an interactive terminal session. A confirmation-style prompt may be shown.
Reply with ONLY one JSON object and no markdown fences. Keys: "approve" (boolean), "confidence" (number 0-1), "reason" (short string, English or Chinese ok).
Set approve=true only for clearly low-risk confirmations (e.g. proceed with obvious read-only steps). For destructive commands be conservative.
Matched line fragment:
{matched_line}
Recent terminal context (may be truncated):
{terminal_tail}"#
    )
}

/// 从模型原始输出中解析 JSON 决策（允许前后有杂讯或 ``` 代码块）。
pub fn parse_decision_json(raw: &str) -> Result<DriverDecisionJson, String> {
    let t = raw.trim();
    let json_slice = extract_json_object(t).ok_or_else(|| "无法在模型输出中定位 JSON 对象".to_string())?;
    serde_json::from_str::<DriverDecisionJson>(json_slice)
        .map_err(|e| format!("解析决策 JSON 失败: {e}"))
}

fn extract_json_object(s: &str) -> Option<&str> {
    if let Some(stripped) = strip_markdown_fence(s) {
        return extract_brace_object(stripped);
    }
    extract_brace_object(s)
}

fn strip_markdown_fence(s: &str) -> Option<&str> {
    let t = s.trim();
    if !t.starts_with("```") {
        return None;
    }
    let mut rest = t[3..].trim_start();
    rest = rest.strip_prefix("json").unwrap_or(rest).trim_start();
    let end = rest.rfind("```")?;
    Some(rest[..end].trim())
}

fn extract_brace_object(s: &str) -> Option<&str> {
    let start = s.find('{')?;
    let mut depth = 0i32;
    for (i, c) in s[start..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    let end = start + i + c.len_utf8();
                    return Some(&s[start..end]);
                }
            }
            _ => {}
        }
    }
    None
}

/// 依次调用配置顺序中的后端，直至成功返回模型文本。
pub async fn complete_with_fallback(
    provider_order: &[&str],
    user_prompt: &str,
) -> Result<(String, String), String> {
    let client = http_client()?;
    let mut last_err = String::new();
    for p in provider_order {
        let r = match *p {
            PROVIDER_OLLAMA => {
                let base = ollama_base();
                ollama_chat(&client, &base, user_prompt).await
            }
            PROVIDER_OMLX => {
                let base = omlx_base();
                omlx_chat(&client, &base, user_prompt).await
            }
            _ => Err(format!("未知 LLM 后端: {p}")),
        };
        match r {
            Ok(text) => return Ok((p.to_string(), text)),
            Err(e) => last_err = e,
        }
    }
    Err(format!(
        "所有本地 LLM 后端均失败；最后错误: {last_err}"
    ))
}

/// `P-REFINE`：按 RFC 0006 顺序尝试后端，低温度（RFC 0010）。
pub async fn complete_refine_with_fallback(
    provider_order: &[&str],
    user_prompt: &str,
) -> Result<(String, String), String> {
    let client = http_client()?;
    let mut last_err = String::new();
    for p in provider_order {
        let r = match *p {
            PROVIDER_OLLAMA => {
                let base = ollama_base();
                ollama_chat_with_options(
                    &client,
                    &base,
                    user_prompt,
                    Some(OllamaOptions {
                        temperature: REFINE_TEMP_OLLAMA,
                    }),
                )
                .await
            }
            PROVIDER_OMLX => {
                let base = omlx_base();
                omlx_chat_with_temperature(
                    &client,
                    &base,
                    user_prompt,
                    REFINE_TEMP_OMLX,
                )
                .await
            }
            _ => Err(format!("未知 LLM 后端: {p}")),
        };
        match r {
            Ok(text) => return Ok((p.to_string(), text)),
            Err(e) => last_err = e,
        }
    }
    Err(format!(
        "所有本地 LLM 后端均失败；最后错误: {last_err}"
    ))
}

/// `P-MONITOR`：按 RFC 0006 顺序尝试后端，低温度（RFC 0010）。
pub async fn complete_monitor_with_fallback(
    provider_order: &[&str],
    user_prompt: &str,
) -> Result<(String, String), String> {
    let client = http_client()?;
    let mut last_err = String::new();
    for p in provider_order {
        let r = match *p {
            PROVIDER_OLLAMA => {
                let base = ollama_base();
                ollama_chat_with_options(
                    &client,
                    &base,
                    user_prompt,
                    Some(OllamaOptions {
                        temperature: MONITOR_TEMP_OLLAMA,
                    }),
                )
                .await
            }
            PROVIDER_OMLX => {
                let base = omlx_base();
                omlx_chat_with_temperature(
                    &client,
                    &base,
                    user_prompt,
                    MONITOR_TEMP_OMLX,
                )
                .await
            }
            _ => Err(format!("未知 LLM 后端: {p}")),
        };
        match r {
            Ok(text) => return Ok((p.to_string(), text)),
            Err(e) => last_err = e,
        }
    }
    Err(format!(
        "所有本地 LLM 后端均失败；最后错误: {last_err}"
    ))
}

/// `P-REFINE` 用户消息装配（与 `build_decision_prompt` 分离，禁止混用 schema）。
/// `references`：RFC 0011 Phase B，工作区相对 POSIX 路径；空则省略该段。
pub fn build_refine_prompt(
    title: &str,
    notes: &str,
    workspace_path: &str,
    references: &[String],
) -> String {
    let notes_block = if notes.trim().is_empty() {
        String::new()
    } else {
        format!("\nAdditional notes:\n{}\n", notes.trim())
    };
    let refs_block = if references.is_empty() {
        String::new()
    } else {
        let bullets: String = references
            .iter()
            .map(|r| format!("- {}\n", r.trim()))
            .collect();
        format!(
            "\nReferenced files (workspace-relative paths; bias commands and rationale toward these):\n{bullets}"
        )
    };
    format!(
        r#"You translate a high-level task into concrete terminal input lines for a developer workspace.
Reply with ONLY one JSON object (no markdown fences). Keys: "lines" (array of strings; each non-empty string is one logical line to send to the terminal), "rationale" (short string).
Prefer safe, read-only commands when the task is ambiguous; destructive steps only if the task clearly requires them.
Workspace path (context only): {workspace_path}
Task title: {title}{notes_block}{refs_block}"#
    )
}

/// 解析 `P-REFINE` JSON（允许与 `parse_decision_json` 相同的前后杂讯）。
pub fn parse_refine_json(raw: &str) -> Result<RefineJson, String> {
    let t = raw.trim();
    let json_slice = extract_json_object(t).ok_or_else(|| "无法在模型输出中定位 JSON 对象".to_string())?;
    serde_json::from_str::<RefineJson>(json_slice).map_err(|e| format!("解析 refine JSON 失败: {e}"))
}

/// `P-MONITOR` 用户消息装配（与 `P-CONFIRM` / `P-REFINE` 分离）。
pub fn build_monitor_prompt(terminal_tail: &str, log_digest: Option<&str>) -> String {
    let log_block = match log_digest {
        Some(d) if !d.trim().is_empty() => format!(
            r#"Recent AI Driver log lines for this terminal session (oldest first; truncated):
{d}

"#
        ),
        _ => String::new(),
    };
    format!(
        r#"You estimate the high-level state of an interactive coding terminal (CLI / TUI) from text only.
Reply with ONLY one JSON object (no markdown fences). Keys:
- "schema_version": number, must be {v}
- "phase": one of "idle", "blocked", "streaming", "unknown"
- "hint": short string (English or Chinese) describing what the UI might be doing or asking
- "confidence": number from 0 to 1
Do not suggest shell commands or keystrokes; observation only.
{log_block}Recent terminal output (may be truncated):
{terminal_tail}"#,
        v = MONITOR_SCHEMA_VERSION_V1,
    )
}

fn normalize_monitor_phase(raw: &str) -> String {
    raw.trim().to_lowercase()
}

fn validate_monitor_json(j: &MonitorJson) -> Result<(), String> {
    if j.schema_version != MONITOR_SCHEMA_VERSION_V1 {
        return Err(format!(
            "schema_version 应为 {}，实际 {}",
            MONITOR_SCHEMA_VERSION_V1, j.schema_version
        ));
    }
    let p = normalize_monitor_phase(&j.phase);
    if !matches!(p.as_str(), "idle" | "blocked" | "streaming" | "unknown") {
        return Err(format!("非法 phase: {}", j.phase));
    }
    if !(0.0..=1.0).contains(&j.confidence) {
        return Err(format!("confidence 须在 0–1 内，实际 {}", j.confidence));
    }
    Ok(())
}

/// 解析 `P-MONITOR` JSON（允许与 `parse_decision_json` 相同的前后杂讯）。
pub fn parse_monitor_json(raw: &str) -> Result<MonitorJson, String> {
    let t = raw.trim();
    let json_slice = extract_json_object(t).ok_or_else(|| "无法在模型输出中定位 JSON 对象".to_string())?;
    let j: MonitorJson =
        serde_json::from_str(json_slice).map_err(|e| format!("解析 monitor JSON 失败: {e}"))?;
    validate_monitor_json(&j)?;
    Ok(j)
}

/// 队列任务精炼：成功则返回可注入行；失败返回错误字符串（含 LLM 不可用或解析失败）。
pub async fn run_task_refine(
    effective_llm_provider: &str,
    title: &str,
    notes: &str,
    workspace_path: &str,
    references: &[String],
) -> Result<TaskRefineOutcome, String> {
    let order = provider_attempt_sequence(effective_llm_provider);
    let order_refs: Vec<&str> = order.iter().copied().collect();
    let prompt = build_refine_prompt(title, notes, workspace_path, references);
    match complete_refine_with_fallback(&order_refs, &prompt).await {
        Ok((backend, raw)) => match parse_refine_json(&raw) {
            Ok(j) => {
                let lines: Vec<String> = j
                    .lines
                    .into_iter()
                    .filter(|s| !s.trim().is_empty())
                    .collect();
                if lines.is_empty() {
                    return Err(format!(
                        "refine 返回的 lines 全为空；原始: {}",
                        preview(&raw, 200)
                    ));
                }
                Ok(TaskRefineOutcome {
                    lines,
                    rationale: j.rationale,
                    backend,
                })
            }
            Err(e) => Err(e),
        },
        Err(e) => Err(e),
    }
}

/// `P-MONITOR`：仅状态估计，不向 PTY 注入（RFC 0010）。
pub async fn run_monitor_check(
    effective_llm_provider: &str,
    terminal_tail: &str,
    log_digest: Option<String>,
) -> MonitorOutcome {
    let order = provider_attempt_sequence(effective_llm_provider);
    let order_refs: Vec<&str> = order.iter().copied().collect();
    let prompt = build_monitor_prompt(terminal_tail, log_digest.as_deref());

    match complete_monitor_with_fallback(&order_refs, &prompt).await {
        Ok((backend, raw)) => match parse_monitor_json(&raw) {
            Ok(j) => {
                let phase_norm = normalize_monitor_phase(&j.phase);
                MonitorOutcome {
                    thought: format!(
                        "phase={} | conf={:.2} | {}",
                        phase_norm, j.confidence, j.hint
                    ),
                    action: "P_MONITOR_OK".to_string(),
                    backend: Some(backend),
                    phase: Some(phase_norm),
                }
            }
            Err(e) => MonitorOutcome {
                thought: format!("模型已响应但解析失败: {e}；原始片段: {}", preview(&raw, 280)),
                action: "P_MONITOR_PARSE_ERROR".to_string(),
                backend: None,
                phase: None,
            },
        },
        Err(e) => MonitorOutcome {
            thought: e.clone(),
            action: "LLM_UNAVAILABLE".to_string(),
            backend: None,
            phase: None,
        },
    }
}

/// 针对终端确认提示的端到端决策（解析 JSON + 是否自动 y）。
pub async fn run_terminal_decision(
    effective_llm_provider: &str,
    terminal_tail: &str,
    matched_line: &str,
) -> TerminalDecisionOutcome {
    let order = provider_attempt_sequence(effective_llm_provider);
    let order_refs: Vec<&str> = order.iter().copied().collect();
    let prompt = build_decision_prompt(terminal_tail, matched_line);
    let threshold = auto_approve_confidence_threshold();

    match complete_with_fallback(&order_refs, &prompt).await {
        Ok((backend, raw)) => match parse_decision_json(&raw) {
            Ok(decision) => {
                let auto = decision.approve && decision.confidence >= threshold;
                TerminalDecisionOutcome {
                    thought: format!(
                        "{} (confidence {:.2})",
                        decision.reason, decision.confidence
                    ),
                    action: if auto {
                        format!(
                            "AUTO_APPROVE: 将发送 y（后端 {backend}，阈值 {threshold:.2}）"
                        )
                    } else {
                        format!(
                            "SUGGEST_MANUAL: 未达自动批准阈值（后端 {}）",
                            backend
                        )
                    },
                    backend: Some(backend),
                    auto_replied: auto,
                    approve: Some(decision.approve),
                    confidence: Some(decision.confidence),
                }
            }
            Err(e) => TerminalDecisionOutcome {
                thought: format!("模型已响应但解析失败: {e}；原始片段: {}", preview(&raw, 280)),
                action: "DECISION_PARSE_ERROR".to_string(),
                backend: None,
                auto_replied: false,
                approve: None,
                confidence: None,
            },
        },
        Err(e) => TerminalDecisionOutcome {
            thought: e.clone(),
            action: "LLM_UNAVAILABLE".to_string(),
            backend: None,
            auto_replied: false,
            approve: None,
            confidence: None,
        },
    }
}

fn preview(s: &str, max: usize) -> String {
    let t = s.trim();
    if t.len() <= max {
        t.to_string()
    } else {
        format!("{}…", &t[..max])
    }
}

/// 启动时或设置页：探测已配置的两类后端连通性（与当前工作区 provider 顺序无关，便于展示）。
pub async fn probe_all_llm_backends() -> Vec<LlmHealthEntry> {
    let client = match http_client() {
        Ok(c) => c,
        Err(e) => {
            return vec![
                LlmHealthEntry {
                    provider: PROVIDER_OMLX.to_string(),
                    reachable: false,
                    detail: e.clone(),
                },
                LlmHealthEntry {
                    provider: PROVIDER_OLLAMA.to_string(),
                    reachable: false,
                    detail: e,
                },
            ];
        }
    };
    let mut out = Vec::new();
    let omlx = omlx_base();
    let ollama = ollama_base();
    let omlx_probe = omlx_apply_auth(client.get(format!("{omlx}/v1/models")))
        .send()
        .await;
    let (omlx_ok, omlx_detail) = match omlx_probe {
        Ok(r) => {
            let code = r.status();
            if code.is_success() {
                (true, format!("GET {omlx}/v1/models HTTP {code}"))
            } else {
                let err_body = r.text().await.unwrap_or_default();
                let snip = preview(&err_body, 120);
                let hint = if omlx_api_key().is_none() {
                    "；若服务要求鉴权请设置 XUANWU_OMLX_API_KEY"
                } else {
                    ""
                };
                (
                    false,
                    format!("GET {omlx}/v1/models HTTP {code}{hint} — {snip}"),
                )
            }
        }
        Err(e) => (
            false,
            format!("请求 oMLX {omlx} 失败: {e}（检查地址、服务是否启动、防火墙）"),
        ),
    };
    out.push(LlmHealthEntry {
        provider: PROVIDER_OMLX.to_string(),
        reachable: omlx_ok,
        detail: omlx_detail,
    });
    let ollama_probe = ollama_apply_auth(client.get(format!("{ollama}/api/tags")))
        .send()
        .await;
    let (ollama_ok, ollama_detail) = match ollama_probe {
        Ok(r) => {
            let code = r.status();
            if code.is_success() {
                (true, format!("GET {ollama}/api/tags HTTP {code}"))
            } else {
                let err_body = r.text().await.unwrap_or_default();
                let snip = preview(&err_body, 120);
                let hint = if ollama_api_key().is_none() {
                    "；若经网关访问请设置 XUANWU_OLLAMA_API_KEY 或全局 ollama_api_key"
                } else {
                    ""
                };
                (
                    false,
                    format!("GET {ollama}/api/tags HTTP {code}{hint} — {snip}"),
                )
            }
        }
        Err(e) => (
            false,
            format!("请求 Ollama {ollama} 失败: {e}（请确认 ollama serve 或远程地址）"),
        ),
    };
    out.push(LlmHealthEntry {
        provider: PROVIDER_OLLAMA.to_string(),
        reachable: ollama_ok,
        detail: ollama_detail,
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_json() {
        let j = parse_decision_json(r#"{"approve":true,"confidence":0.95,"reason":"safe read"}"#).unwrap();
        assert!(j.approve);
        assert!((j.confidence - 0.95).abs() < 0.001);
    }

    #[test]
    fn parses_fenced_json() {
        let raw = "```json\n{\"approve\":false,\"confidence\":0.2,\"reason\":\"risky\"}\n```";
        let j = parse_decision_json(raw).unwrap();
        assert!(!j.approve);
    }

    #[test]
    fn parses_with_prefix_text() {
        let raw = "Sure, here you go: {\"approve\":true,\"confidence\":0.91,\"reason\":\"ok\"} thanks";
        let j = parse_decision_json(raw).unwrap();
        assert!(j.approve);
    }

    #[test]
    fn parses_refine_json_plain() {
        let raw = r#"{"lines":["git status","ls"],"rationale":"probe"}"#;
        let j = parse_refine_json(raw).unwrap();
        assert_eq!(j.lines.len(), 2);
        assert!(j.rationale.contains("probe"));
    }

    #[test]
    fn parses_refine_fenced() {
        let raw = "```json\n{\"lines\":[\"echo hi\"],\"rationale\":\"test\"}\n```";
        let j = parse_refine_json(raw).unwrap();
        assert_eq!(j.lines, vec!["echo hi"]);
    }

    #[test]
    fn parses_monitor_plain() {
        let raw = r#"{"schema_version":1,"phase":"idle","hint":"prompt","confidence":0.7}"#;
        let j = parse_monitor_json(raw).unwrap();
        assert_eq!(j.schema_version, 1);
        assert_eq!(j.phase, "idle");
        assert!((j.confidence - 0.7).abs() < 0.001);
    }

    #[test]
    fn parses_monitor_fenced() {
        let raw =
            "```json\n{\"schema_version\":1,\"phase\":\"BLOCKED\",\"hint\":\"confirm\",\"confidence\":0.5}\n```";
        let j = parse_monitor_json(raw).unwrap();
        assert_eq!(j.phase, "BLOCKED");
    }

    #[test]
    fn monitor_rejects_bad_schema_version() {
        let raw = r#"{"schema_version":2,"phase":"idle","hint":"x","confidence":0.5}"#;
        assert!(parse_monitor_json(raw).is_err());
    }

    #[test]
    fn monitor_rejects_bad_phase() {
        let raw = r#"{"schema_version":1,"phase":"running","hint":"x","confidence":0.5}"#;
        assert!(parse_monitor_json(raw).is_err());
    }

    #[test]
    fn build_monitor_prompt_includes_log_digest_when_present() {
        let p = build_monitor_prompt("TERM_TAIL", Some("L1\nL2"));
        assert!(p.contains("Recent AI Driver log lines"));
        assert!(p.contains("L1"));
        assert!(p.contains("TERM_TAIL"));
    }

    #[test]
    fn build_monitor_prompt_skips_whitespace_only_digest() {
        let p = build_monitor_prompt("TERM_TAIL", Some("  \n\t"));
        assert!(!p.contains("Recent AI Driver log lines"));
    }

    #[test]
    fn build_refine_prompt_omits_refs_when_empty() {
        let p = build_refine_prompt("t", "n", "/w", &[]);
        assert!(!p.contains("Referenced files"));
        assert!(p.contains("Task title: t"));
    }

    #[test]
    fn build_refine_prompt_includes_references() {
        let refs = vec!["apps/desktop/src/App.tsx".to_string(), "docs/rfc/0009.md".to_string()];
        let p = build_refine_prompt("fix ui", "notes", "/proj", &refs);
        assert!(p.contains("Referenced files"));
        assert!(p.contains("apps/desktop/src/App.tsx"));
        assert!(p.contains("docs/rfc/0009.md"));
    }
}
