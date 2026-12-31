use crate::config::CliConfig;
use bugbrief_core::{
    build_github_issue_api_payload, build_github_issue_url, render_discord_export, render_markdown,
    BugSession,
};
use std::fs;
use std::path::Path;

pub fn export_markdown(session: &BugSession, out_file: Option<&Path>) -> Result<(), String> {
    let md = render_markdown(session);
    if let Some(path) = out_file {
        fs::write(path, &md).map_err(|e| format!("Erro ao gravar {}: {e}", path.display()))?;
        eprintln!("Relatório Markdown salvo em {}", path.display());
    } else {
        print!("{md}");
    }
    Ok(())
}

pub fn export_github(
    session: &BugSession,
    cfg: &CliConfig,
    repo_override: Option<&str>,
    send_via_api: bool,
    out_file: Option<&Path>,
) -> Result<(), String> {
    let repo = repo_override
        .map(str::to_string)
        .or_else(|| cfg.default_repo.clone())
        .ok_or_else(|| {
            "Informe `--repo owner/repo` ou configure `default_repo` com `bugbrief config --repo owner/repo`."
                .to_string()
        })?;

    let gh = build_github_issue_url(session, &repo)?;

    if let Some(path) = out_file {
        fs::write(path, &gh.body)
            .map_err(|e| format!("Erro ao gravar {}: {e}", path.display()))?;
        eprintln!("Corpo da issue salvo em {}", path.display());
    }

    if send_via_api {
        let token = cfg
            .github_token
            .as_deref()
            .filter(|t| !t.trim().is_empty())
            .ok_or_else(|| {
                "Token do GitHub não configurado. Use `bugbrief config --github-token <TOKEN>`."
                    .to_string()
            })?;

        let api_url = format!("https://api.github.com/repos/{}/issues", gh.repo);
        let payload = build_github_issue_api_payload(session, vec!["bug".into()]);
        let response = ureq::post(&api_url)
            .set("Authorization", &format!("Bearer {token}"))
            .set("Accept", "application/vnd.github+json")
            .set("User-Agent", "bugbrief-cli")
            .send_json(&payload)
            .map_err(|e| format!("Falha ao criar issue na API do GitHub: {e}"))?;

        let body: serde_json::Value = response
            .into_json()
            .map_err(|e| format!("Resposta inválida da API do GitHub: {e}"))?;
        let html_url = body["html_url"].as_str().unwrap_or("(sem URL retornada)");
        println!("Issue criada no GitHub: {html_url}");
        return Ok(());
    }

    println!("URL pré-preenchida do GitHub:\n{}\n", gh.issue_url);
    if gh.url_truncated {
        eprintln!(
            "Aviso: o corpo excedeu o limite seguro de URL e foi resumido no link. Use `--out report.md` ou `--send` com token para enviar completo."
        );
    }
    Ok(())
}

pub fn export_discord(
    session: &BugSession,
    cfg: &CliConfig,
    send_webhook: bool,
    out_file: Option<&Path>,
) -> Result<(), String> {
    let discord = render_discord_export(session);

    if let Some(path) = out_file {
        let content_to_write = discord
            .attachment_content
            .as_deref()
            .unwrap_or(&discord.content);
        fs::write(path, content_to_write)
            .map_err(|e| format!("Erro ao gravar {}: {e}", path.display()))?;
        eprintln!("Arquivo .md salvo em {}", path.display());
    }

    if send_webhook {
        let webhook = cfg
            .discord_webhook_url
            .as_deref()
            .filter(|u| !u.trim().is_empty())
            .ok_or_else(|| {
                "Webhook do Discord não configurado. Use `bugbrief config --discord-webhook <URL>`."
                    .to_string()
            })?;

        let valid_discord_host = webhook.starts_with("https://discord.com/api/webhooks/")
            || webhook.starts_with("https://discordapp.com/api/webhooks/")
            || webhook.starts_with("https://canary.discord.com/api/webhooks/")
            || webhook.starts_with("https://ptb.discord.com/api/webhooks/");
        if !valid_discord_host {
            return Err(
                "URL de webhook do Discord inválida. Deve iniciar com `https://discord.com/api/webhooks/`."
                    .to_string(),
            );
        }

        if let (Some(filename), Some(full_md)) = (
            discord.attachment_filename.as_deref(),
            discord.attachment_content.as_deref(),
        ) {
            send_discord_multipart(webhook, &discord.content, filename, full_md.as_bytes())?;
            println!(
                "Relatório enviado para o Discord ({} chars + anexo `{filename}`).",
                discord.char_count
            );
        } else {
            let payload = serde_json::json!({ "content": discord.content });
            ureq::post(webhook)
                .set("User-Agent", "bugbrief-cli")
                .send_json(payload)
                .map_err(|e| format!("Falha ao enviar para webhook do Discord: {e}"))?;
            println!("Relatório enviado para o Discord ({} chars).", discord.char_count);
        }
        return Ok(());
    }

    println!("{}", discord.content);
    if discord.truncated {
        if let (Some(filename), Some(full_md)) = (
            discord.attachment_filename.as_deref(),
            discord.attachment_content.as_deref(),
        ) {
            if out_file.is_none() {
                fs::write(filename, full_md)
                    .map_err(|e| format!("Erro ao gravar anexo {filename}: {e}"))?;
                eprintln!(
                    "\n[Discord] Mensagem truncada para {} caracteres (limite 2000). Relatório completo salvo em `{filename}` para anexar.",
                    discord.char_count
                );
            }
        }
    }
    Ok(())
}

fn send_discord_multipart(
    webhook_url: &str,
    content: &str,
    filename: &str,
    file_bytes: &[u8],
) -> Result<(), String> {
    let boundary = format!("----BugBriefBoundary{}", uuid::Uuid::new_v4().simple());
    let payload_json = serde_json::json!({ "content": content }).to_string();

    let mut body: Vec<u8> = Vec::new();
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        b"Content-Disposition: form-data; name=\"payload_json\"\r\nContent-Type: application/json\r\n\r\n",
    );
    body.extend_from_slice(payload_json.as_bytes());
    body.extend_from_slice(b"\r\n");

    let safe_filename: String = filename
        .chars()
        .filter(|c| !matches!(c, '"' | '\'' | '\r' | '\n' | '\\'))
        .take(120)
        .collect();
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        format!(
            "Content-Disposition: form-data; name=\"files[0]\"; filename=\"{safe_filename}\"\r\nContent-Type: text/markdown; charset=utf-8\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(file_bytes);
    body.extend_from_slice(b"\r\n");

    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());

    ureq::post(webhook_url)
        .set("User-Agent", "bugbrief-cli")
        .set(
            "Content-Type",
            &format!("multipart/form-data; boundary={boundary}"),
        )
        .send_bytes(&body)
        .map_err(|e| format!("Falha ao enviar webhook multipart do Discord: {e}"))?;

    Ok(())
}
