use crate::markdown::render_markdown;
use crate::redact::redact_session;
use crate::schema::BugSession;
use serde::{Deserialize, Serialize};

pub const DISCORD_MAX_CHARS: usize = 2000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscordExport {
    /// Ready-to-post Discord markdown content, guaranteed `<= 2000` Unicode chars.
    pub content: String,
    pub char_count: usize,
    pub truncated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachment_filename: Option<String>,
    /// Full Markdown report to attach as `.md` when `truncated == true`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachment_content: Option<String>,
}

/// Renders a Discord-ready Markdown message strictly `<= 2000` characters.
/// When the full report exceeds 2000 chars, performs smart truncation (preserving structure
/// and closing open fenced code blocks) and returns the full report for `.md` attachment.
pub fn render_discord_export(session: &BugSession) -> DiscordExport {
    let clean = redact_session(session);
    let full_markdown = render_markdown(&clean);
    let full_len = full_markdown.chars().count();

    if full_len <= DISCORD_MAX_CHARS {
        return DiscordExport {
            content: full_markdown,
            char_count: full_len,
            truncated: false,
            attachment_filename: None,
            attachment_content: None,
        };
    }

    let filename = format!("bugbrief-{}.md", sanitize_filename(&clean.id));
    let notice = format!(
        "\n\n> 📎 Relatório completo excedeu 2000 caracteres — anexado em `{filename}`."
    );

    let summary = smart_truncate(&full_markdown, &notice, DISCORD_MAX_CHARS);
    let char_count = summary.chars().count();
    debug_assert!(char_count <= DISCORD_MAX_CHARS);

    DiscordExport {
        content: summary,
        char_count,
        truncated: true,
        attachment_filename: Some(filename),
        attachment_content: Some(full_markdown),
    }
}

fn smart_truncate(full_markdown: &str, notice: &str, max_chars: usize) -> String {
    let notice_chars = notice.chars().count();
    let close_fence = "\n```";
    let close_fence_chars = close_fence.chars().count();

    if max_chars <= notice_chars {
        return notice.chars().take(max_chars).collect();
    }

    // Reserve budget for closing an open code fence if truncation lands inside one.
    let budget = max_chars.saturating_sub(notice_chars + close_fence_chars + 4);

    // Prefer cutting cleanly at line boundaries so Markdown headings/tables/code lines stay readable.
    let mut acc = String::new();
    let mut used = 0usize;

    for line in full_markdown.lines() {
        let line_len = line.chars().count();
        let needed = if acc.is_empty() { line_len } else { line_len + 1 };

        if used + needed <= budget {
            if !acc.is_empty() {
                acc.push('\n');
                used += 1;
            }
            acc.push_str(line);
            used += line_len;
        } else {
            // If even the first line (e.g. giant title) exceeds budget, hard-slice it cleanly.
            if acc.is_empty() {
                let take = budget.saturating_sub(3);
                acc = line.chars().take(take).collect();
                acc.push_str("...");
            } else {
                // Drop a dangling heading at the very end so we don't finish on `## Logs` with nothing below.
                while let Some(last_line) = acc.lines().last() {
                    let trimmed = last_line.trim();
                    if trimmed.starts_with("## ") || trimmed == "```text" || trimmed == "```" {
                        if let Some(pos) = acc.rfind('\n') {
                            acc.truncate(pos);
                        } else {
                            break;
                        }
                    } else {
                        break;
                    }
                }
            }
            break;
        }
    }

    let mut result = acc.trim_end().to_string();

    // Ensure fenced code blocks are balanced.
    if result.matches("```").count() % 2 == 1 {
        result.push_str(close_fence);
    }

    result.push_str(notice);

    // Final hard invariant check: never exceed max_chars.
    if result.chars().count() > max_chars {
        let allowed = max_chars.saturating_sub(notice_chars + 3);
        let mut trimmed: String = result.chars().take(allowed).collect();
        trimmed.push_str("...");
        if trimmed.matches("```").count() % 2 == 1 {
            let trimmed_allowed = max_chars.saturating_sub(notice_chars + close_fence_chars + 3);
            trimmed = result.chars().take(trimmed_allowed).collect();
            trimmed.push_str("...");
            trimmed.push_str(close_fence);
        }
        trimmed.push_str(notice);
        result = trimmed;
    }

    result
}

fn sanitize_filename(id: &str) -> String {
    let cleaned: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(36)
        .collect();
    if cleaned.is_empty() {
        "report".to_string()
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{LogEntry, LogKind, LogLevel};

    #[test]
    fn short_report_is_not_truncated() {
        let mut s = BugSession::new("d1", "2026-12-31T12:00:00Z");
        s.title = "Typo no botão".into();
        s.description = "Está escrito 'Salavr' em vez de 'Salvar'.".into();

        let out = render_discord_export(&s);
        assert!(!out.truncated);
        assert!(out.char_count <= DISCORD_MAX_CHARS);
        assert!(out.attachment_filename.is_none());
        assert!(out.attachment_content.is_none());
    }

    #[test]
    fn long_report_truncates_under_2000_chars_closes_fences_and_creates_md_attachment() {
        let mut s = BugSession::new("sess_big_99", "2026-12-31T12:00:00Z");
        s.title = "Crash na sincronização".into();
        s.description = "Após abrir o modal, ocorrem dezenas de erros seguidos.".into();
        for i in 0..60 {
            s.logs.push(LogEntry {
                id: format!("log-{i}"),
                timestamp: "2026-12-31T12:00:00Z".into(),
                kind: LogKind::Exception,
                level: LogLevel::Error,
                message: format!("TypeError: Cannot read properties of undefined (reading 'payload_{i}') Authorization: Bearer secret_{i}"),
                stack: None,
                network: None,
                included: true,
            });
        }

        let out = render_discord_export(&s);
        assert!(out.truncated);
        assert!(
            out.content.chars().count() <= DISCORD_MAX_CHARS,
            "Discord content exceeded 2000 chars: {}",
            out.content.chars().count()
        );
        assert_eq!(out.content.chars().count(), out.char_count);
        assert_eq!(
            out.content.matches("```").count() % 2,
            0,
            "Unclosed code fence in truncated Discord message:\n{}",
            out.content
        );
        assert_eq!(
            out.attachment_filename.as_deref(),
            Some("bugbrief-sess_big_99.md")
        );
        let full = out.attachment_content.as_deref().unwrap();
        assert!(full.contains("payload_59"));
        // Redaction holds in both summary and full attachment
        assert!(!out.content.contains("secret_"));
        assert!(!full.contains("secret_"));
    }

    #[test]
    fn handles_giant_single_line_title_without_exceeding_2000() {
        let mut s = BugSession::new("d3", "2026-12-31T12:00:00Z");
        s.title = "X".repeat(2500);

        let out = render_discord_export(&s);
        assert!(out.truncated);
        assert!(out.content.chars().count() <= DISCORD_MAX_CHARS);
    }
}
