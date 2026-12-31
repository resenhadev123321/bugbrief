use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    #[default]
    Recording,
    Paused,
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    /// Stays strictly on the local device/app. Never uploaded automatically.
    #[default]
    Local,
    /// Uploaded to a BugBrief server, accessible only to owner + authorized users or invite token.
    Private,
    /// Uploaded to a BugBrief server with a public shareable link.
    Public,
}

impl Visibility {
    pub fn as_str(&self) -> &'static str {
        match self {
            Visibility::Local => "local",
            Visibility::Private => "private",
            Visibility::Public => "public",
        }
    }

    pub fn label_pt_br(&self) -> &'static str {
        match self {
            Visibility::Local => "Somente local (no dispositivo)",
            Visibility::Private => "Privado (pessoas específicas)",
            Visibility::Public => "Público (link compartilhável)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct AccessPolicy {
    #[serde(default)]
    pub allowed_emails: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share_token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Environment {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browser: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub os: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewport: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    Click,
    Navigate,
    Input,
    #[default]
    Note,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub id: String,
    pub timestamp: String,
    pub kind: StepKind,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default = "default_true")]
    pub included: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LogKind {
    #[default]
    Console,
    Exception,
    UnhandledRejection,
    Network,
    AttachedLog,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    #[default]
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkInfo {
    pub method: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogEntry {
    pub id: String,
    pub timestamp: String,
    pub kind: LogKind,
    pub level: LogLevel,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<NetworkInfo>,
    #[serde(default = "default_true")]
    pub included: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AttachmentKind {
    Screenshot,
    Video,
    LogFile,
    #[default]
    File,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    pub id: String,
    pub name: String,
    pub kind: AttachmentKind,
    pub mime_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_url: Option<String>,
    /// Optional inline preview (for small text logs or extension screenshot data URL).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_preview: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub captured_at: Option<String>,
    #[serde(default = "default_true")]
    pub included: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectionToggles {
    #[serde(default = "default_true")]
    pub description: bool,
    #[serde(default = "default_true")]
    pub expected_actual: bool,
    #[serde(default = "default_true")]
    pub steps: bool,
    #[serde(default = "default_true")]
    pub environment: bool,
    #[serde(default = "default_true")]
    pub logs: bool,
    #[serde(default = "default_true")]
    pub evidence: bool,
}

impl Default for SectionToggles {
    fn default() -> Self {
        Self {
            description: true,
            expected_actual: true,
            steps: true,
            environment: true,
            logs: true,
            evidence: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BugSession {
    pub id: String,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub status: SessionStatus,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub expected_result: String,
    #[serde(default)]
    pub actual_result: String,
    #[serde(default)]
    pub environment: Environment,
    #[serde(default)]
    pub steps: Vec<Step>,
    #[serde(default)]
    pub logs: Vec<LogEntry>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    #[serde(default)]
    pub sections: SectionToggles,
    #[serde(default)]
    pub visibility: Visibility,
    #[serde(default)]
    pub access_policy: AccessPolicy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_report_url: Option<String>,
}

impl BugSession {
    pub fn new(id: impl Into<String>, now_iso: impl Into<String>) -> Self {
        let now = now_iso.into();
        Self {
            id: id.into(),
            created_at: now.clone(),
            updated_at: now,
            status: SessionStatus::Recording,
            title: String::new(),
            description: String::new(),
            expected_result: String::new(),
            actual_result: String::new(),
            environment: Environment::default(),
            steps: Vec::new(),
            logs: Vec::new(),
            attachments: Vec::new(),
            sections: SectionToggles::default(),
            visibility: Visibility::Local,
            access_policy: AccessPolicy::default(),
            remote_report_url: None,
        }
    }

    pub fn effective_title(&self) -> String {
        let trimmed = self.title.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
        if let Some(err) = self
            .logs
            .iter()
            .find(|l| l.included && l.level == LogLevel::Error)
        {
            let first_line = err.message.lines().next().unwrap_or("").trim();
            if !first_line.is_empty() {
                let short: String = first_line.chars().take(72).collect();
                return format!("Bug: {short}");
            }
        }
        "Relatório de bug".to_string()
    }
}

fn default_true() -> bool {
    true
}
