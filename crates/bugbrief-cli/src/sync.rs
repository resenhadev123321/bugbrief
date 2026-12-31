use crate::config::CliConfig;
use crate::db::LocalStore;
use bugbrief_core::{redact_session, BugSession, Visibility};
use std::fs;
use std::path::Path;

pub fn sync_session_to_server(
    store: &LocalStore,
    session: &mut BugSession,
    cfg: &CliConfig,
    server_override: Option<&str>,
    token_override: Option<&str>,
) -> Result<(), String> {
    if session.visibility == Visibility::Local {
        return Err(
            "Sessão marcada como 'local' (somente no dispositivo). Nada foi enviado.\n\
             Para enviar ao servidor com acesso restrito, execute:\n  \
             bugbrief visibility private --allow pessoa@empresa.com\n\
             ou para link público:\n  \
             bugbrief visibility public"
                .to_string(),
        );
    }

    let server_url = server_override
        .map(str::to_string)
        .or_else(|| cfg.server_url.clone())
        .ok_or_else(|| {
            "URL do servidor não configurada. Use `--server https://...` ou `bugbrief config --server-url https://...`."
                .to_string()
        })?
        .trim_end_matches('/')
        .to_string();

    let token = token_override
        .map(str::to_string)
        .or_else(|| cfg.api_token.clone())
        .ok_or_else(|| {
            "Token da API não configurado. Faça login no servidor e salve com `bugbrief config --api-token <TOKEN>`."
                .to_string()
        })?;

    let clean = redact_session(session);
    let create_url = format!("{server_url}/api/reports");

    let payload = serde_json::json!({
        "session": clean,
        "visibility": clean.visibility.as_str(),
        "allowed_emails": clean.access_policy.allowed_emails,
    });

    let resp = ureq::post(&create_url)
        .set("Authorization", &format!("Bearer {token}"))
        .set("User-Agent", "bugbrief-cli")
        .send_json(payload)
        .map_err(|e| format!("Falha ao enviar relatório para {create_url}: {e}"))?;

    let data: serde_json::Value = resp
        .into_json()
        .map_err(|e| format!("Resposta inválida do servidor: {e}"))?;

    let report_id = data["id"]
        .as_str()
        .ok_or_else(|| "Servidor não retornou ID do relatório.".to_string())?;
    let viewer_url = data["viewer_url"]
        .as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("{server_url}/r/{report_id}"));
    let share_token = data["share_token"].as_str().map(|s| s.to_string());

    // Upload local video/screenshot/file attachments to media endpoint
    for att in &mut session.attachments {
        if !att.included {
            continue;
        }
        let Some(local_path_str) = att.local_path.as_deref() else {
            continue;
        };
        let path = Path::new(local_path_str);
        if !path.exists() {
            continue;
        }
        let bytes = fs::read(path)
            .map_err(|e| format!("Erro ao ler anexo local {}: {e}", path.display()))?;
        let media_url = upload_media_file(
            &server_url,
            &token,
            report_id,
            &att.name,
            &att.mime_type,
            &bytes,
        )?;
        att.remote_url = Some(media_url);
    }

    session.remote_report_url = Some(viewer_url.clone());
    session.access_policy.share_token = share_token.clone();
    session.updated_at = chrono::Utc::now().to_rfc3339();
    store.save_session(session)?;

    println!("Relatório sincronizado com sucesso!");
    println!("  Visibilidade: {}", session.visibility.label_pt_br());
    println!("  URL: {viewer_url}");
    if let Some(st) = share_token {
        println!("  Link privado com convite: {viewer_url}?invite={st}");
    }
    Ok(())
}

fn upload_media_file(
    server_url: &str,
    token: &str,
    report_id: &str,
    filename: &str,
    mime_type: &str,
    bytes: &[u8],
) -> Result<String, String> {
    let boundary = format!("----BugBriefMedia{}", uuid::Uuid::new_v4().simple());
    let mut body: Vec<u8> = Vec::new();

    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        format!(
            "Content-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: {mime_type}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(b"\r\n");
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());

    let url = format!("{server_url}/api/reports/{report_id}/media");
    let resp = ureq::post(&url)
        .set("Authorization", &format!("Bearer {token}"))
        .set("User-Agent", "bugbrief-cli")
        .set(
            "Content-Type",
            &format!("multipart/form-data; boundary={boundary}"),
        )
        .send_bytes(&body)
        .map_err(|e| format!("Falha ao enviar mídia '{filename}' para {url}: {e}"))?;

    let json: serde_json::Value = resp
        .into_json()
        .map_err(|e| format!("Resposta inválida ao enviar mídia: {e}"))?;

    json["stream_url"]
        .as_str()
        .map(|s| {
            if s.starts_with("http") {
                s.to_string()
            } else {
                format!("{server_url}{s}")
            }
        })
        .ok_or_else(|| "Servidor não retornou `stream_url` da mídia.".to_string())
}
