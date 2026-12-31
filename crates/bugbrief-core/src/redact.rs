use crate::schema::{Attachment, BugSession, Environment, LogEntry, NetworkInfo, Step};
use regex::{Captures, Regex};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const REDACTED: &str = "[REDACTED]";
pub const REDACTED_EMAIL: &str = "[REDACTED_EMAIL]";

const SENSITIVE_HEADER_KEYS: &[&str] = &[
    "authorization",
    "proxy-authorization",
    "cookie",
    "set-cookie",
    "x-api-key",
    "x-auth-token",
    "x-access-token",
    "x-csrf-token",
    "x-xsrf-token",
    "x-session-token",
    "api-key",
];

const SENSITIVE_QUERY_KEYS: &[&str] = &[
    "token",
    "access_token",
    "refresh_token",
    "id_token",
    "api_key",
    "apikey",
    "key",
    "secret",
    "client_secret",
    "password",
    "passwd",
    "pwd",
    "auth",
    "jwt",
    "session",
    "session_id",
    "sid",
    "sig",
    "signature",
    "code",
    "cookie",
    "email",
    "private_key",
];

const SENSITIVE_INPUT_TYPES: &[&str] = &["password", "email", "hidden"];

const SENSITIVE_FIELD_KEYWORDS: &[&str] = &[
    "pass",
    "pwd",
    "senha",
    "secret",
    "token",
    "auth",
    "apikey",
    "api_key",
    "api-key",
    "email",
    "e-mail",
    "mail",
    "cpf",
    "cnpj",
    "ssn",
    "card",
    "cartao",
    "credit",
    "cvv",
    "cvc",
    "cc-",
    "otp",
    "pin",
    "cookie",
    "session",
    "bearer",
    "private",
];

struct RedactPatterns {
    url_creds: Regex,
    url_in_text: Regex,
    auth_header_line: Regex,
    cookie_header_line: Regex,
    bearer_basic: Regex,
    jwt: Regex,
    provider_tokens: Regex,
    kv_secret_json: Regex,
    kv_secret_plain: Regex,
    email: Regex,
}

fn patterns() -> &'static RedactPatterns {
    static INSTANCE: OnceLock<RedactPatterns> = OnceLock::new();
    INSTANCE.get_or_init(|| RedactPatterns {
        url_creds: Regex::new(r"(?i)(https?://)([^/\s:@]+:[^/\s@]+@)").unwrap(),
        url_in_text: Regex::new(r#"https?://[^\s"'<>)\]]+"#).unwrap(),
        auth_header_line: Regex::new(
            r"(?im)\b((?:proxy-)?authorization|x-api-key|x-auth-token|x-access-token)\s*:\s*[^\r\n]+"
        )
        .unwrap(),
        cookie_header_line: Regex::new(r"(?im)\b((?:set-)?cookie)\s*:\s*[^\r\n]+").unwrap(),
        bearer_basic: Regex::new(r"(?i)\b(Bearer|Basic|Token)\s+[A-Za-z0-9\-._~+/=]{6,}").unwrap(),
        jwt: Regex::new(r"\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{4,}\b").unwrap(),
        provider_tokens: Regex::new(
            r"\b(?:ghp_[A-Za-z0-9]{20,}|gho_[A-Za-z0-9]{20,}|ghu_[A-Za-z0-9]{20,}|ghs_[A-Za-z0-9]{20,}|ghr_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|sk-(?:proj-|live-|test-)?[A-Za-z0-9_-]{16,}|xox[baprs]-[A-Za-z0-9-]{10,}|AIza[0-9A-Za-z_-]{30,}|AKIA[0-9A-Z]{16})\b",
        )
        .unwrap(),
        kv_secret_json: Regex::new(
            r#"(?i)(["']?(?:password|passwd|pwd|senha|secret|client_secret|token|access_token|refresh_token|id_token|api_key|apikey|authorization|cookie|set-cookie|session_id|private_key)["']?\s*:\s*["'])([^"']+)(["'])"#,
        )
        .unwrap(),
        kv_secret_plain: Regex::new(
            r"(?i)\b(password|passwd|pwd|senha|secret|client_secret|token|access_token|refresh_token|id_token|api_key|apikey|session_id|private_key)=(\[REDACTED(?:_EMAIL)?\]|[^\s&;,)\]}]+)",
        )
        .unwrap(),
        email: Regex::new(r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b").unwrap(),
    })
}

pub fn is_sensitive_header(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    SENSITIVE_HEADER_KEYS.contains(&lower.as_str())
        || lower.contains("token")
        || lower.contains("secret")
        || lower.contains("cookie")
        || lower.contains("auth")
}

pub fn is_sensitive_query_key(key: &str) -> bool {
    let lower = key.trim().to_ascii_lowercase();
    SENSITIVE_QUERY_KEYS.contains(&lower.as_str())
        || lower.contains("token")
        || lower.contains("secret")
        || lower.contains("password")
        || lower.contains("passwd")
        || lower.contains("apikey")
        || lower.contains("api_key")
        || lower.contains("cookie")
}

pub fn is_sensitive_input_field(
    input_type: Option<&str>,
    name: Option<&str>,
    id: Option<&str>,
    autocomplete: Option<&str>,
    label: Option<&str>,
) -> bool {
    if let Some(t) = input_type {
        let lower = t.trim().to_ascii_lowercase();
        if SENSITIVE_INPUT_TYPES.contains(&lower.as_str()) {
            return true;
        }
    }

    for candidate in [name, id, autocomplete, label].into_iter().flatten() {
        let lower = candidate.trim().to_ascii_lowercase();
        if SENSITIVE_FIELD_KEYWORDS.iter().any(|kw| lower.contains(kw)) {
            return true;
        }
    }

    false
}

/// Redacts form input values. Sensitive fields always return `[REDACTED]`.
pub fn redact_input_value(
    input_type: Option<&str>,
    name: Option<&str>,
    id: Option<&str>,
    autocomplete: Option<&str>,
    label: Option<&str>,
    value: &str,
) -> String {
    if is_sensitive_input_field(input_type, name, id, autocomplete, label) {
        return REDACTED.to_string();
    }
    let cleaned = redact_text(value);
    if cleaned.chars().count() > 64 {
        let truncated: String = cleaned.chars().take(61).collect();
        format!("{truncated}...")
    } else {
        cleaned
    }
}

pub fn redact_headers(headers: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    headers
        .iter()
        .map(|(k, v)| {
            if is_sensitive_header(k) {
                (k.clone(), REDACTED.to_string())
            } else {
                (k.clone(), redact_text(v))
            }
        })
        .collect()
}

pub fn redact_url(raw_url: &str) -> String {
    let p = patterns();
    let without_creds = p
        .url_creds
        .replace_all(raw_url, format!("$1{REDACTED}@"))
        .into_owned();

    // Split fragment first so query parsing stays clean.
    let (before_hash, fragment) = match without_creds.split_once('#') {
        Some((left, right)) => (left, Some(right)),
        None => (without_creds.as_str(), None),
    };

    let redacted_base_and_query = match before_hash.split_once('?') {
        Some((base, query)) => {
            let redacted_pairs: Vec<String> = query
                .split('&')
                .map(|pair| {
                    if let Some((k, v)) = pair.split_once('=') {
                        if is_sensitive_query_key(k) {
                            format!("{k}={REDACTED}")
                        } else {
                            let clean_v = redact_inline_tokens(v);
                            format!("{k}={clean_v}")
                        }
                    } else if is_sensitive_query_key(pair) {
                        format!("{pair}={REDACTED}")
                    } else {
                        pair.to_string()
                    }
                })
                .collect();
            format!("{base}?{}", redacted_pairs.join("&"))
        }
        None => before_hash.to_string(),
    };

    match fragment {
        Some(frag) => format!("{redacted_base_and_query}#{}", redact_fragment(frag)),
        None => redacted_base_and_query,
    }
}

fn redact_fragment(frag: &str) -> String {
    if frag.contains('=') {
        frag.split('&')
            .map(|pair| {
                if let Some((k, v)) = pair.split_once('=') {
                    if is_sensitive_query_key(k) {
                        format!("{k}={REDACTED}")
                    } else {
                        format!("{k}={}", redact_inline_tokens(v))
                    }
                } else {
                    redact_inline_tokens(pair)
                }
            })
            .collect::<Vec<_>>()
            .join("&")
    } else {
        redact_inline_tokens(frag)
    }
}

fn redact_inline_tokens(input: &str) -> String {
    let p = patterns();
    let s = p.jwt.replace_all(input, REDACTED);
    let s = p.provider_tokens.replace_all(&s, REDACTED);
    let s = p.email.replace_all(&s, REDACTED_EMAIL);
    s.into_owned()
}

pub fn redact_text(input: &str) -> String {
    if input.is_empty() {
        return String::new();
    }
    let p = patterns();

    // First redact any URLs embedded in the text (including query params and credentials).
    let s = p
        .url_in_text
        .replace_all(input, |caps: &Captures| redact_url(&caps[0]))
        .into_owned();

    // Redact HTTP headers in logs.
    let s = p
        .auth_header_line
        .replace_all(&s, format!("$1: {REDACTED}"))
        .into_owned();
    let s = p
        .cookie_header_line
        .replace_all(&s, format!("$1: {REDACTED}"))
        .into_owned();

    // Redact Bearer / Basic / Token credentials.
    let s = p
        .bearer_basic
        .replace_all(&s, format!("$1 {REDACTED}"))
        .into_owned();

    // Redact JWTs and known API token prefixes.
    let s = p.jwt.replace_all(&s, REDACTED).into_owned();
    let s = p.provider_tokens.replace_all(&s, REDACTED).into_owned();

    // Redact JSON-style and key=value secrets.
    let s = p
        .kv_secret_json
        .replace_all(&s, format!("$1{REDACTED}$3"))
        .into_owned();
    let s = p
        .kv_secret_plain
        .replace_all(&s, |caps: &Captures| {
            let key = &caps[1];
            let val = &caps[2];
            if val == REDACTED || val == REDACTED_EMAIL {
                caps[0].to_string()
            } else {
                format!("{key}={REDACTED}")
            }
        })
        .into_owned();

    // Redact emails.
    let s = p.email.replace_all(&s, REDACTED_EMAIL).into_owned();

    s
}

pub fn redact_environment(env: &Environment) -> Environment {
    Environment {
        browser: env.browser.as_ref().map(|v| redact_text(v)),
        os: env.os.as_ref().map(|v| redact_text(v)),
        viewport: env.viewport.as_ref().map(|v| redact_text(v)),
        url: env.url.as_ref().map(|v| redact_url(v)),
        user_agent: env.user_agent.as_ref().map(|v| redact_text(v)),
        language: env.language.as_ref().map(|v| redact_text(v)),
        app_version: env.app_version.as_ref().map(|v| redact_text(v)),
        commit_hash: env.commit_hash.as_ref().map(|v| redact_text(v)),
        runtime: env.runtime.as_ref().map(|v| redact_text(v)),
    }
}

pub fn redact_step(step: &Step) -> Step {
    Step {
        id: step.id.clone(),
        timestamp: step.timestamp.clone(),
        kind: step.kind,
        summary: redact_text(&step.summary),
        target: step.target.as_ref().map(|t| redact_text(t)),
        url: step.url.as_ref().map(|u| redact_url(u)),
        included: step.included,
    }
}

pub fn redact_log_entry(log: &LogEntry) -> LogEntry {
    LogEntry {
        id: log.id.clone(),
        timestamp: log.timestamp.clone(),
        kind: log.kind,
        level: log.level,
        message: redact_text(&log.message),
        stack: log.stack.as_ref().map(|s| redact_text(s)),
        network: log.network.as_ref().map(|n| NetworkInfo {
            method: n.method.clone(),
            url: redact_url(&n.url),
            status: n.status,
            duration_ms: n.duration_ms,
            headers: redact_headers(&n.headers),
        }),
        included: log.included,
    }
}

pub fn redact_attachment(att: &Attachment) -> Attachment {
    let preview = att.content_preview.as_ref().map(|p| {
        if p.starts_with("data:image/") || p.starts_with("data:video/") {
            p.clone()
        } else {
            redact_text(p)
        }
    });
    Attachment {
        id: att.id.clone(),
        name: redact_text(&att.name),
        kind: att.kind,
        mime_type: att.mime_type.clone(),
        size_bytes: att.size_bytes,
        local_path: att.local_path.clone(),
        remote_url: att.remote_url.as_ref().map(|u| redact_url(u)),
        content_preview: preview,
        captured_at: att.captured_at.clone(),
        included: att.included,
    }
}

/// Applies full redaction across an entire `BugSession` prior to rendering or export.
pub fn redact_session(session: &BugSession) -> BugSession {
    BugSession {
        id: session.id.clone(),
        created_at: session.created_at.clone(),
        updated_at: session.updated_at.clone(),
        status: session.status,
        title: redact_text(&session.title),
        description: redact_text(&session.description),
        expected_result: redact_text(&session.expected_result),
        actual_result: redact_text(&session.actual_result),
        environment: redact_environment(&session.environment),
        steps: session.steps.iter().map(redact_step).collect(),
        logs: session.logs.iter().map(redact_log_entry).collect(),
        attachments: session.attachments.iter().map(redact_attachment).collect(),
        sections: session.sections.clone(),
        visibility: session.visibility,
        access_policy: session.access_policy.clone(),
        remote_report_url: session.remote_report_url.as_ref().map(|u| redact_url(u)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_authorization_and_cookies_in_headers_and_text() {
        let mut headers = BTreeMap::new();
        headers.insert(
            "Authorization".into(),
            "Bearer eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NSJ9.abc123signature".into(),
        );
        headers.insert("Cookie".into(), "session_id=supersecret123; theme=dark".into());
        headers.insert("Content-Type".into(), "application/json".into());

        let clean = redact_headers(&headers);
        assert_eq!(clean["Authorization"], REDACTED);
        assert_eq!(clean["Cookie"], REDACTED);
        assert_eq!(clean["Content-Type"], "application/json");

        let raw_log = "Authorization: Bearer my_secret_token_999\nCookie: sid=abc123xyz\nSet-Cookie: auth=secret";
        let clean_log = redact_text(raw_log);
        assert!(!clean_log.contains("my_secret_token_999"));
        assert!(!clean_log.contains("abc123xyz"));
        assert!(!clean_log.contains("auth=secret"));
    }

    #[test]
    fn redacts_sensitive_query_params_and_url_credentials() {
        let url = "https://admin:hunter2@app.example.com/callback?token=abc123&api_key=xyz&page=2&email=dev@example.com#access_token=fragsecret";
        let clean = redact_url(url);
        assert!(!clean.contains("hunter2"));
        assert!(!clean.contains("abc123"));
        assert!(!clean.contains("xyz"));
        assert!(!clean.contains("dev@example.com"));
        assert!(!clean.contains("fragsecret"));
        assert!(clean.contains("page=2"));
        assert!(clean.contains("token=[REDACTED]"));
        assert!(clean.contains("api_key=[REDACTED]"));
        assert!(clean.contains("access_token=[REDACTED]"));
    }

    #[test]
    fn redacts_password_and_email_inputs() {
        assert_eq!(
            redact_input_value(Some("password"), Some("user_pass"), None, None, None, "S3nh@Forte"),
            REDACTED
        );
        assert_eq!(
            redact_input_value(Some("email"), Some("contact"), None, None, None, "alice@corp.io"),
            REDACTED
        );
        assert_eq!(
            redact_input_value(Some("text"), Some("cpf_cliente"), None, None, None, "123.456.789-00"),
            REDACTED
        );
        assert_eq!(
            redact_input_value(Some("text"), Some("search"), None, None, None, "relatório mensal"),
            "relatório mensal"
        );
    }

    #[test]
    fn redacts_jwts_provider_tokens_and_json_secrets() {
        let text = r#"{"password":"mySecretPassword","token":"ghp_1234567890abcdefghij123456","jwt":"eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJ1c2VyIjoiYWRtaW4ifQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c","user":"qa@bugbrief.dev"}"#;
        let clean = redact_text(text);
        assert!(!clean.contains("mySecretPassword"));
        assert!(!clean.contains("ghp_1234567890"));
        assert!(!clean.contains("eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9"));
        assert!(!clean.contains("qa@bugbrief.dev"));
        assert!(clean.contains(REDACTED));
        assert!(clean.contains(REDACTED_EMAIL));
    }

    #[test]
    fn redaction_is_idempotent_across_repeated_passes() {
        let sample = "Clicou em salvar com token=segredo_999 [api_key=abc123] https://u:p@host/p?token=xyz Authorization: Bearer tok_123456789";
        let once = redact_text(sample);
        let twice = redact_text(&once);
        let thrice = redact_text(&twice);
        assert_eq!(once, twice);
        assert_eq!(twice, thrice);
        assert!(once.contains("token=[REDACTED] [api_key=[REDACTED]]"));
        assert!(!once.contains("token=[REDACTED]]"));
    }
}
