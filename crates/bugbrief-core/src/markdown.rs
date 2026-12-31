use crate::redact::redact_session;
use crate::schema::{AttachmentKind, BugSession, LogEntry, LogKind, LogLevel};
use crate::steps::format_step_line;

/// Renders a complete, redacted Markdown bug report shared across Extension, CLI, and Server.
pub fn render_markdown(session: &BugSession) -> String {
    let clean = redact_session(session);
    let mut out = String::new();

    out.push_str(&format!("# {}\n", clean.effective_title()));

    // 1. Descrição (+ Esperado vs. Obtido)
    if clean.sections.description || clean.sections.expected_actual {
        let mut desc_parts: Vec<String> = Vec::new();

        if clean.sections.description && !clean.description.trim().is_empty() {
            desc_parts.push(clean.description.trim().to_string());
        }

        if clean.sections.expected_actual {
            let expected = clean.expected_result.trim();
            let actual = clean.actual_result.trim();
            if !expected.is_empty() || !actual.is_empty() {
                let mut ea = String::new();
                if !expected.is_empty() {
                    ea.push_str(&format!("- **Resultado esperado:** {expected}\n"));
                }
                if !actual.is_empty() {
                    ea.push_str(&format!("- **Resultado obtido:** {actual}\n"));
                }
                desc_parts.push(ea.trim_end().to_string());
            }
        }

        if !desc_parts.is_empty() {
            out.push_str("\n## Descrição\n\n");
            out.push_str(&desc_parts.join("\n\n"));
            out.push('\n');
        }
    }

    // 2. Passos para reproduzir
    if clean.sections.steps {
        let included_steps: Vec<_> = clean.steps.iter().filter(|s| s.included).collect();
        if !included_steps.is_empty() {
            out.push_str("\n## Passos para reproduzir\n\n");
            for (idx, step) in included_steps.iter().enumerate() {
                out.push_str(&format_step_line(idx + 1, step));
                out.push('\n');
            }
        }
    }

    // 3. Ambiente (tabela)
    if clean.sections.environment {
        let env = &clean.environment;
        let rows: Vec<(&str, &str)> = [
            ("URL", env.url.as_deref()),
            ("Navegador", env.browser.as_deref()),
            ("Sistema Operacional", env.os.as_deref()),
            ("Viewport", env.viewport.as_deref()),
            ("Idioma", env.language.as_deref()),
            ("Versão do app", env.app_version.as_deref()),
            ("Commit", env.commit_hash.as_deref()),
            ("Runtime", env.runtime.as_deref()),
            ("User-Agent", env.user_agent.as_deref()),
        ]
        .into_iter()
        .filter_map(|(k, v)| v.map(str::trim).filter(|s| !s.is_empty()).map(|s| (k, s)))
        .collect();

        if !rows.is_empty() {
            out.push_str("\n## Ambiente\n\n");
            out.push_str("| Campo | Valor |\n");
            out.push_str("| --- | --- |\n");
            for (k, v) in rows {
                out.push_str(&format!("| {k} | {} |\n", escape_table_cell(v)));
            }
        }
    }

    // 4. Logs (blocos de código)
    if clean.sections.logs {
        let included_logs: Vec<_> = clean.logs.iter().filter(|l| l.included).collect();
        if !included_logs.is_empty() {
            out.push_str("\n## Logs\n\n");
            out.push_str("```text\n");
            for log in included_logs {
                out.push_str(&format_log_entry(log));
                out.push('\n');
            }
            out.push_str("```\n");
        }
    }

    // 5. Evidências (vídeos, screenshots, arquivos anexados, link remoto se houver)
    if clean.sections.evidence {
        let included_attachments: Vec<_> = clean.attachments.iter().filter(|a| a.included).collect();
        let has_remote = clean
            .remote_report_url
            .as_deref()
            .is_some_and(|u| !u.trim().is_empty());

        if !included_attachments.is_empty() || has_remote {
            out.push_str("\n## Evidências\n\n");

            if let Some(remote_url) = clean
                .remote_report_url
                .as_deref()
                .filter(|u| !u.trim().is_empty())
            {
                out.push_str(&format!(
                    "- **Relatório no BugBrief ({}):** {remote_url}\n",
                    clean.visibility.label_pt_br()
                ));
            }

            for att in included_attachments {
                let kind_label = match att.kind {
                    AttachmentKind::Video => "Vídeo",
                    AttachmentKind::Screenshot => "Screenshot",
                    AttachmentKind::LogFile => "Arquivo de log",
                    AttachmentKind::File => "Anexo",
                };
                let size_str = att
                    .size_bytes
                    .map(|b| format!(" ({})", format_bytes(b)))
                    .unwrap_or_default();

                if let Some(url) = att.remote_url.as_deref().filter(|u| !u.trim().is_empty()) {
                    out.push_str(&format!(
                        "- **{kind_label}:** [{}]({url}){size_str}\n",
                        att.name
                    ));
                } else {
                    out.push_str(&format!(
                        "- **{kind_label}:** `{}`{size_str} *(armazenado localmente)*\n",
                        att.name
                    ));
                }

                // Inline text preview for attached log/text files (never binary/data URLs)
                if let Some(preview) = att.content_preview.as_deref() {
                    if !preview.starts_with("data:") && !preview.trim().is_empty() {
                        out.push_str("\n```text\n");
                        out.push_str(preview.trim_end());
                        out.push_str("\n```\n\n");
                    }
                }
            }
        }
    }

    out.push_str("\n---\n_Gerado por BugBrief_\n");
    out
}

pub fn format_log_entry(log: &LogEntry) -> String {
    let level = match log.level {
        LogLevel::Debug => "DEBUG",
        LogLevel::Info => "INFO",
        LogLevel::Warn => "WARN",
        LogLevel::Error => "ERROR",
    };
    let kind = match log.kind {
        LogKind::Console => "console",
        LogKind::Exception => "exception",
        LogKind::UnhandledRejection => "unhandledrejection",
        LogKind::Network => "network",
        LogKind::AttachedLog => "log",
    };

    let mut line = if let Some(net) = &log.network {
        let status = net
            .status
            .map(|s| s.to_string())
            .unwrap_or_else(|| "ERR".to_string());
        let duration = net
            .duration_ms
            .map(|ms| format!(" ({ms}ms)"))
            .unwrap_or_default();
        format!(
            "[{}] [{level}] [{kind}] {} {} -> {status}{duration} {}",
            log.timestamp, net.method, net.url, log.message
        )
        .trim_end()
        .to_string()
    } else {
        format!("[{}] [{level}] [{kind}] {}", log.timestamp, log.message)
    };

    if let Some(stack) = log.stack.as_deref().filter(|s| !s.trim().is_empty()) {
        line.push('\n');
        for sline in stack.lines().take(12) {
            line.push_str("  ");
            line.push_str(sline);
            line.push('\n');
        }
        line = line.trim_end_matches('\n').to_string();
    }

    line
}

fn escape_table_cell(value: &str) -> String {
    value.replace('|', "\\|").replace('\n', " ")
}

fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{Attachment, Environment, NetworkInfo, Step, StepKind};
    use std::collections::BTreeMap;

    fn sample_session() -> BugSession {
        let mut s = BugSession::new("sess-1", "2026-12-31T12:00:00Z");
        s.title = "Erro 500 ao finalizar pedido".into();
        s.description = "Ao clicar em pagar com cartão salvo, a tela trava.".into();
        s.expected_result = "Pedido confirmado e redirecionado para /sucesso.".into();
        s.actual_result = "API retorna 500 e botão fica carregando infinitamente.".into();
        s.environment = Environment {
            browser: Some("Chrome 131".into()),
            os: Some("Linux x86_64".into()),
            viewport: Some("1440x900".into()),
            url: Some("https://loja.exemplo.com/checkout?token=segredo123".into()),
            language: Some("pt-BR".into()),
            commit_hash: Some("a1b2c3d".into()),
            ..Default::default()
        };
        s.steps.push(Step {
            id: "st1".into(),
            timestamp: "2026-12-31T12:00:02Z".into(),
            kind: StepKind::Click,
            summary: "Clicou em \"Finalizar compra\"".into(),
            target: Some("button#checkout".into()),
            url: None,
            included: true,
        });
        s.logs.push(LogEntry {
            id: "l1".into(),
            timestamp: "2026-12-31T12:00:03Z".into(),
            kind: LogKind::Network,
            level: LogLevel::Error,
            message: "Internal Server Error (Authorization: Bearer super_secret_token)".into(),
            stack: None,
            network: Some(NetworkInfo {
                method: "POST".into(),
                url: "https://api.exemplo.com/orders?api_key=9999".into(),
                status: Some(500),
                duration_ms: Some(420),
                headers: BTreeMap::new(),
            }),
            included: true,
        });
        s.logs.push(LogEntry {
            id: "l2".into(),
            timestamp: "2026-12-31T12:00:04Z".into(),
            kind: LogKind::Console,
            level: LogLevel::Warn,
            message: "Este log foi desmarcado pelo usuário".into(),
            stack: None,
            network: None,
            included: false,
        });
        s.attachments.push(Attachment {
            id: "a1".into(),
            name: "reproducao.webm".into(),
            kind: AttachmentKind::Video,
            mime_type: "video/webm".into(),
            size_bytes: Some(2_500_000),
            local_path: Some("/tmp/reproducao.webm".into()),
            remote_url: None,
            content_preview: None,
            captured_at: Some("2026-12-31T12:00:05Z".into()),
            included: true,
        });
        s
    }

    #[test]
    fn renders_all_sections_and_respects_toggles_and_redaction() {
        let mut session = sample_session();
        let md = render_markdown(&session);

        assert!(md.contains("# Erro 500 ao finalizar pedido"));
        assert!(md.contains("## Descrição"));
        assert!(md.contains("**Resultado esperado:**"));
        assert!(md.contains("**Resultado obtido:**"));
        assert!(md.contains("## Passos para reproduzir"));
        assert!(md.contains("1. `[12:00:02]` Clicou em \"Finalizar compra\""));
        assert!(md.contains("## Ambiente"));
        assert!(md.contains("| Commit | a1b2c3d |"));
        assert!(md.contains("## Logs"));
        assert!(md.contains("POST https://api.exemplo.com/orders?api_key=[REDACTED] -> 500 (420ms)"));
        assert!(md.contains("## Evidências"));
        assert!(md.contains("reproducao.webm"));

        // Redaction and per-log toggle checks
        assert!(!md.contains("segredo123"));
        assert!(!md.contains("super_secret_token"));
        assert!(!md.contains("9999"));
        assert!(!md.contains("Este log foi desmarcado"));

        // Section toggle check
        session.sections.logs = false;
        session.sections.environment = false;
        let md_trimmed = render_markdown(&session);
        assert!(!md_trimmed.contains("## Logs"));
        assert!(!md_trimmed.contains("## Ambiente"));
    }
}
