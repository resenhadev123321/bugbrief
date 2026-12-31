use crate::markdown::render_markdown;
use crate::redact::redact_session;
use crate::schema::BugSession;
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use serde::{Deserialize, Serialize};

/// Safe URL ceiling to prevent HTTP 414 URI Too Long on GitHub `issues/new`.
pub const GITHUB_MAX_URL_LEN: usize = 7500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubExport {
    pub repo: String,
    pub title: String,
    pub body: String,
    pub issue_url: String,
    pub url_truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubIssueApiPayload {
    pub title: String,
    pub body: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<String>,
}

/// Builds a GitHub pre-filled `issues/new?title=...&body=...` URL and full Markdown body.
pub fn build_github_issue_url(session: &BugSession, repo: &str) -> Result<GitHubExport, String> {
    let normalized_repo = normalize_repo(repo)?;
    let clean = redact_session(session);
    let title = clean.effective_title();
    let full_body = render_markdown(&clean);

    // Strip the duplicate `# Title\n` heading from the GitHub issue body since GitHub renders title separately.
    let body = strip_leading_title(&full_body, &title);

    let encoded_title = encode_query_component(&title);
    let base = format!("https://github.com/{normalized_repo}/issues/new?title={encoded_title}&body=");

    let encoded_body = encode_query_component(&body);
    let full_url = format!("{base}{encoded_body}");

    if full_url.len() <= GITHUB_MAX_URL_LEN {
        return Ok(GitHubExport {
            repo: normalized_repo,
            title,
            body,
            issue_url: full_url,
            url_truncated: false,
        });
    }

    // Binary-search the largest char prefix of `body` that fits within GITHUB_MAX_URL_LEN with a notice.
    let notice = "\n\n---\n> ⚠️ Corpo truncado para caber na URL do GitHub. Cole o Markdown completo copiado pelo BugBrief.";
    let chars: Vec<char> = body.chars().collect();
    let mut low = 0usize;
    let mut high = chars.len();
    let mut best = String::new();

    while low <= high {
        let mid = (low + high) / 2;
        let mut candidate: String = chars[..mid].iter().collect();
        if candidate.matches("```").count() % 2 == 1 {
            candidate.push_str("\n```");
        }
        candidate.push_str(notice);
        let url_len = base.len() + encode_query_component(&candidate).len();
        if url_len <= GITHUB_MAX_URL_LEN {
            best = candidate;
            low = mid + 1;
        } else if mid == 0 {
            break;
        } else {
            high = mid - 1;
        }
    }

    let issue_url = format!("{base}{}", encode_query_component(&best));
    Ok(GitHubExport {
        repo: normalized_repo,
        title,
        body,
        issue_url,
        url_truncated: true,
    })
}

pub fn build_github_issue_api_payload(
    session: &BugSession,
    labels: Vec<String>,
) -> GitHubIssueApiPayload {
    let clean = redact_session(session);
    let title = clean.effective_title();
    let full_body = render_markdown(&clean);
    let body = strip_leading_title(&full_body, &title);
    GitHubIssueApiPayload {
        title,
        body,
        labels,
    }
}

pub fn normalize_repo(repo: &str) -> Result<String, String> {
    let trimmed = repo
        .trim()
        .trim_start_matches("https://github.com/")
        .trim_start_matches("http://github.com/")
        .trim_end_matches(".git")
        .trim_matches('/');

    let parts: Vec<&str> = trimmed.split('/').collect();
    if parts.len() != 2 || parts[0].is_empty() || parts[1].is_empty() {
        return Err(format!(
            "Repositório inválido '{repo}'. Use o formato 'owner/repo'."
        ));
    }
    Ok(format!("{}/{}", parts[0], parts[1]))
}

fn strip_leading_title(markdown: &str, title: &str) -> String {
    let prefix = format!("# {title}\n");
    markdown
        .strip_prefix(&prefix)
        .unwrap_or(markdown)
        .trim_start_matches('\n')
        .to_string()
}

fn encode_query_component(input: &str) -> String {
    utf8_percent_encode(input, NON_ALPHANUMERIC).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{LogEntry, LogKind, LogLevel};

    #[test]
    fn generates_prefilled_github_issue_url() {
        let mut s = BugSession::new("g1", "2026-12-31T12:00:00Z");
        s.title = "Botão travado".into();
        s.description = "Não responde ao clique.".into();

        let exported = build_github_issue_url(&s, "acme/bugbrief").unwrap();
        assert_eq!(exported.repo, "acme/bugbrief");
        assert!(!exported.url_truncated);
        assert!(exported
            .issue_url
            .starts_with("https://github.com/acme/bugbrief/issues/new?title="));
        assert!(exported.issue_url.contains("&body="));
        assert!(exported.body.contains("## Descrição"));
    }

    #[test]
    fn truncates_overly_long_github_urls_safely() {
        let mut s = BugSession::new("g2", "2026-12-31T12:00:00Z");
        s.title = "Muitos logs".into();
        for i in 0..80 {
            s.logs.push(LogEntry {
                id: format!("l{i}"),
                timestamp: "2026-12-31T12:00:00Z".into(),
                kind: LogKind::Console,
                level: LogLevel::Error,
                message: format!("Erro detalhado número {i} com bastante texto para estourar a URL do navegador"),
                stack: None,
                network: None,
                included: true,
            });
        }

        let exported = build_github_issue_url(&s, "https://github.com/acme/app.git").unwrap();
        assert_eq!(exported.repo, "acme/app");
        assert!(exported.url_truncated);
        assert!(exported.issue_url.len() <= GITHUB_MAX_URL_LEN);
        // Full body stays intact for clipboard / API
        assert!(exported.body.contains("Erro detalhado número 79"));
    }
}
