mod config;
mod db;
mod env_capture;
mod export;
mod sync;

use bugbrief_core::{
    build_step, redact_text, Attachment, AttachmentKind, BugSession, LogEntry, LogKind, LogLevel,
    RawStepInput, StepKind, Visibility,
};
use chrono::Utc;
use clap::{Parser, Subcommand, ValueEnum};
use config::{bugbrief_home, load_config, save_config};
use db::LocalStore;
use env_capture::capture_local_environment;
use export::{export_discord, export_github, export_markdown};
use std::fs;
use std::path::{Path, PathBuf};
use sync::sync_session_to_server;
use uuid::Uuid;

#[derive(Parser)]
#[command(
    name = "bugbrief",
    version,
    about = "BugBrief CLI — captura local-first, revisão, exportação (GitHub/Discord/MD) e sincronização com vídeo"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Copy, Clone, ValueEnum)]
enum ExportTarget {
    Github,
    Discord,
    Md,
}

#[derive(Copy, Clone, ValueEnum)]
enum CliVisibility {
    Local,
    Private,
    Public,
}

impl From<CliVisibility> for Visibility {
    fn from(v: CliVisibility) -> Self {
        match v {
            CliVisibility::Local => Visibility::Local,
            CliVisibility::Private => Visibility::Private,
            CliVisibility::Public => Visibility::Public,
        }
    }
}

#[derive(Subcommand)]
enum Commands {
    /// Inicia uma nova sessão local em SQLite + ~/.bugbrief/sessions/
    Start {
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        description: Option<String>,
        #[arg(long)]
        expected: Option<String>,
        #[arg(long)]
        actual: Option<String>,
        #[arg(long)]
        url: Option<String>,
        #[arg(long)]
        app_version: Option<String>,
        #[arg(long, value_enum, default_value = "local")]
        visibility: CliVisibility,
        /// E-mails autorizados (separados por vírgula) quando visibility=private
        #[arg(long, value_delimiter = ',')]
        allow: Vec<String>,
    },
    /// Adiciona um passo manual à sessão ativa
    Note {
        text: String,
        #[arg(long)]
        session: Option<String>,
    },
    /// Atualiza título, descrição e esperado vs. obtido na sessão ativa
    Describe {
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        description: Option<String>,
        #[arg(long)]
        expected: Option<String>,
        #[arg(long)]
        actual: Option<String>,
        #[arg(long)]
        session: Option<String>,
    },
    /// Anexa log, vídeo, screenshot ou arquivo à sessão (com redaction automática em textos/logs)
    Attach {
        file: PathBuf,
        #[arg(long)]
        session: Option<String>,
    },
    /// Altera visibilidade (local, private, public) e lista de e-mails autorizados
    Visibility {
        #[arg(value_enum)]
        mode: CliVisibility,
        #[arg(long, value_delimiter = ',')]
        allow: Vec<String>,
        #[arg(long)]
        session: Option<String>,
    },
    /// Exporta a sessão (github, discord, md)
    Export {
        #[arg(long, value_enum)]
        to: ExportTarget,
        #[arg(long)]
        repo: Option<String>,
        /// Envia de fato via API REST (GitHub) ou Webhook (Discord)
        #[arg(long)]
        send: bool,
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long)]
        session: Option<String>,
        /// Renderiza diretamente a partir de um arquivo JSON de sessão
        #[arg(long)]
        from_json: Option<PathBuf>,
    },
    /// Envia relatório (com explicação + vídeos anexados) para o servidor BugBrief (bloqueado para sessões locais)
    Sync {
        #[arg(long)]
        server: Option<String>,
        #[arg(long)]
        token: Option<String>,
        #[arg(long)]
        session: Option<String>,
        /// Permite HTTP sem TLS fora de localhost/LAN (não recomendado)
        #[arg(long)]
        allow_insecure_http: bool,
    },
    /// Mostra resumo da sessão ativa
    Status {
        #[arg(long)]
        session: Option<String>,
    },
    /// Lista sessões salvas no banco SQLite local
    List {
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Lê ou atualiza ~/.bugbrief/config.json
    Config {
        #[arg(long)]
        repo: Option<String>,
        #[arg(long)]
        discord_webhook: Option<String>,
        #[arg(long)]
        github_token: Option<String>,
        #[arg(long)]
        server_url: Option<String>,
        #[arg(long)]
        api_token: Option<String>,
        #[arg(long)]
        max_logs: Option<usize>,
        #[arg(long)]
        show: bool,
    },
}

fn main() {
    if let Err(err) = run() {
        eprintln!("Erro: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let cli = Cli::parse();
    let home = bugbrief_home()?;
    let store = LocalStore::open(&home)?;
    let mut cfg = load_config(&home)?;

    match cli.command {
        Commands::Start {
            title,
            description,
            expected,
            actual,
            url,
            app_version,
            visibility,
            allow,
        } => {
            let now = Utc::now().to_rfc3339();
            let id = format!(
                "sess-{}",
                &Uuid::new_v4().simple().to_string()[..12]
            );
            let mut session = BugSession::new(&id, &now);
            session.title = title.unwrap_or_default();
            session.description = description.unwrap_or_default();
            session.expected_result = expected.unwrap_or_default();
            session.actual_result = actual.unwrap_or_default();
            session.environment = capture_local_environment(url, app_version);
            session.visibility = visibility.into();
            session.access_policy.allowed_emails = allow
                .into_iter()
                .map(|e| e.trim().to_lowercase())
                .filter(|e| !e.is_empty())
                .collect();

            let json_path = store.save_session(&session)?;
            store.set_active_session(&id)?;

            println!("Sessão iniciada: {id}");
            println!("  Visibilidade: {}", session.visibility.label_pt_br());
            println!("  JSON local: {}", json_path.display());
            println!("  Banco SQLite: {}", home.join("bugbrief.db").display());
        }

        Commands::Note { text, session } => {
            let mut sess = store.load_active_or(session.as_deref())?;
            let now = Utc::now().to_rfc3339();
            let step = build_step(&RawStepInput {
                id: format!("step-{}", sess.steps.len() + 1),
                timestamp: now.clone(),
                kind: StepKind::Note,
                label: None,
                selector: None,
                url: None,
                input_type: None,
                input_name: None,
                input_id: None,
                autocomplete: None,
                value: None,
                text: Some(text),
            });
            sess.steps.push(step.clone());
            sess.updated_at = now;
            store.save_session(&sess)?;
            println!("Passo #{} registrado na sessão {}: {}", sess.steps.len(), sess.id, step.summary);
        }

        Commands::Describe {
            title,
            description,
            expected,
            actual,
            session,
        } => {
            let mut sess = store.load_active_or(session.as_deref())?;
            if let Some(t) = title {
                sess.title = t;
            }
            if let Some(d) = description {
                sess.description = d;
            }
            if let Some(e) = expected {
                sess.expected_result = e;
            }
            if let Some(a) = actual {
                sess.actual_result = a;
            }
            sess.updated_at = Utc::now().to_rfc3339();
            store.save_session(&sess)?;
            println!("Sessão {} atualizada.", sess.id);
        }

        Commands::Attach { file, session } => {
            let mut sess = store.load_active_or(session.as_deref())?;
            attach_file(&store, &mut sess, &file, cfg.max_logs)?;
            sess.updated_at = Utc::now().to_rfc3339();
            store.save_session(&sess)?;
            println!(
                "Arquivo `{}` anexado à sessão {} (redaction aplicada em conteúdo textual).",
                file.display(),
                sess.id
            );
        }

        Commands::Visibility {
            mode,
            allow,
            session,
        } => {
            let mut sess = store.load_active_or(session.as_deref())?;
            sess.visibility = mode.into();
            if !allow.is_empty() {
                sess.access_policy.allowed_emails = allow
                    .into_iter()
                    .map(|e| e.trim().to_lowercase())
                    .filter(|e| !e.is_empty())
                    .collect();
            }
            sess.updated_at = Utc::now().to_rfc3339();
            store.save_session(&sess)?;
            println!(
                "Sessão {} agora está como: {}",
                sess.id,
                sess.visibility.label_pt_br()
            );
            if !sess.access_policy.allowed_emails.is_empty() {
                println!(
                    "  Pessoas autorizadas: {}",
                    sess.access_policy.allowed_emails.join(", ")
                );
            }
        }

        Commands::Export {
            to,
            repo,
            send,
            out,
            session,
            from_json,
        } => {
            let sess = if let Some(json_path) = from_json {
                let raw = fs::read_to_string(&json_path)
                    .map_err(|e| format!("Erro ao ler {}: {e}", json_path.display()))?;
                serde_json::from_str::<BugSession>(&raw)
                    .map_err(|e| format!("JSON inválido em {}: {e}", json_path.display()))?
            } else {
                store.load_active_or(session.as_deref())?
            };

            match to {
                ExportTarget::Md => export_markdown(&sess, out.as_deref())?,
                ExportTarget::Github => {
                    export_github(&sess, &cfg, repo.as_deref(), send, out.as_deref())?
                }
                ExportTarget::Discord => export_discord(&sess, &cfg, send, out.as_deref())?,
            }
        }

        Commands::Sync {
            server,
            token,
            session,
            allow_insecure_http,
        } => {
            let mut sess = store.load_active_or(session.as_deref())?;
            sync_session_to_server(
                &store,
                &mut sess,
                &cfg,
                server.as_deref(),
                token.as_deref(),
                allow_insecure_http,
            )?;
        }

        Commands::Status { session } => {
            let sess = store.load_active_or(session.as_deref())?;
            println!("Sessão: {}", sess.id);
            println!("  Título: {}", sess.effective_title());
            println!("  Visibilidade: {}", sess.visibility.label_pt_br());
            println!("  Passos: {}", sess.steps.len());
            println!("  Logs: {}", sess.logs.len());
            println!("  Anexos/Mídia: {}", sess.attachments.len());
            if let Some(url) = &sess.remote_report_url {
                println!("  URL remota: {url}");
            }
        }

        Commands::List { limit } => {
            let active = store.active_session_id()?;
            let items = store.list_sessions(limit)?;
            if items.is_empty() {
                println!("Nenhuma sessão salva ainda. Execute `bugbrief start`.");
            } else {
                for item in items {
                    let marker = if active.as_deref() == Some(item.id.as_str()) {
                        "*"
                    } else {
                        " "
                    };
                    let remote = item
                        .remote_url
                        .as_deref()
                        .map(|u| format!(" -> {u}"))
                        .unwrap_or_default();
                    println!(
                        "{marker} {} [{}] {} ({}){remote}",
                        item.id, item.visibility, item.title, item.updated_at
                    );
                }
            }
        }

        Commands::Config {
            repo,
            discord_webhook,
            github_token,
            server_url,
            api_token,
            max_logs,
            show,
        } => {
            let mut changed = false;
            if let Some(r) = repo {
                cfg.default_repo = Some(r);
                changed = true;
            }
            if let Some(w) = discord_webhook {
                cfg.discord_webhook_url = Some(w);
                changed = true;
            }
            if let Some(t) = github_token {
                cfg.github_token = Some(t);
                changed = true;
            }
            if let Some(s) = server_url {
                cfg.server_url = Some(s);
                changed = true;
            }
            if let Some(t) = api_token {
                cfg.api_token = Some(t);
                changed = true;
            }
            if let Some(n) = max_logs {
                cfg.max_logs = n;
                changed = true;
            }

            if changed {
                let path = save_config(&home, &cfg)?;
                println!("Configuração salva em {}", path.display());
            }

            if show || !changed {
                let masked = serde_json::json!({
                    "default_repo": cfg.default_repo,
                    "discord_webhook_url": cfg.discord_webhook_url.as_ref().map(|_| "[CONFIGURADO]"),
                    "github_token": cfg.github_token.as_ref().map(|_| "[CONFIGURADO]"),
                    "server_url": cfg.server_url,
                    "api_token": cfg.api_token.as_ref().map(|_| "[CONFIGURADO]"),
                    "max_logs": cfg.max_logs,
                });
                println!("{}", serde_json::to_string_pretty(&masked).unwrap());
            }
        }
    }

    Ok(())
}

fn attach_file(
    store: &LocalStore,
    session: &mut BugSession,
    source_path: &Path,
    max_logs: usize,
) -> Result<(), String> {
    if !source_path.exists() {
        return Err(format!("Arquivo não encontrado: {}", source_path.display()));
    }
    let metadata = fs::metadata(source_path)
        .map_err(|e| format!("Erro ao inspecionar {}: {e}", source_path.display()))?;
    let file_name = source_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("anexo")
        .to_string();

    let mime = mime_guess::from_path(source_path)
        .first_or_octet_stream()
        .essence_str()
        .to_string();

    let kind = if mime.starts_with("video/") {
        AttachmentKind::Video
    } else if mime.starts_with("image/") {
        AttachmentKind::Screenshot
    } else if mime.starts_with("text/")
        || file_name.ends_with(".log")
        || file_name.ends_with(".json")
        || file_name.ends_with(".txt")
    {
        AttachmentKind::LogFile
    } else {
        AttachmentKind::File
    };

    let media_dir = store.session_media_dir(&session.id)?;
    fs::create_dir_all(&media_dir)
        .map_err(|e| format!("Erro ao criar pasta de mídia: {e}"))?;
    config::set_secure_dir_permissions(&media_dir);
    let att_id = format!("att-{}", &Uuid::new_v4().simple().to_string()[..8]);
    let dest_path = media_dir.join(format!("{att_id}-{file_name}"));

    let now = Utc::now().to_rfc3339();
    let content_preview = if kind == AttachmentKind::LogFile {
        let raw_bytes = fs::read(source_path)
            .map_err(|e| format!("Erro ao ler arquivo de log: {e}"))?;
        let text = String::from_utf8_lossy(&raw_bytes);
        let redacted = redact_text(&text);

        // Save redacted copy locally
        fs::write(&dest_path, &redacted)
            .map_err(|e| format!("Erro ao salvar cópia local do log: {e}"))?;

        // Also index trailing lines into session logs (respecting circular limit)
        for line in redacted.lines().filter(|l| !l.trim().is_empty()).take(20) {
            session.logs.push(LogEntry {
                id: format!("log-{}", session.logs.len() + 1),
                timestamp: now.clone(),
                kind: LogKind::AttachedLog,
                level: if line.to_ascii_lowercase().contains("err") {
                    LogLevel::Error
                } else if line.to_ascii_lowercase().contains("warn") {
                    LogLevel::Warn
                } else {
                    LogLevel::Info
                },
                message: format!("[{file_name}] {line}"),
                stack: None,
                network: None,
                included: true,
            });
        }
        if session.logs.len() > max_logs {
            let drain_count = session.logs.len() - max_logs;
            session.logs.drain(0..drain_count);
        }

        let preview: String = redacted.chars().take(4000).collect();
        Some(preview)
    } else {
        fs::copy(source_path, &dest_path)
            .map_err(|e| format!("Erro ao copiar anexo para armazenamento local: {e}"))?;
        None
    };

    session.attachments.push(Attachment {
        id: att_id,
        name: file_name,
        kind,
        mime_type: mime,
        size_bytes: Some(metadata.len()),
        local_path: Some(dest_path.to_string_lossy().to_string()),
        remote_url: None,
        content_preview,
        captured_at: Some(now),
        included: true,
    });

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_and_json_session_lifecycle_redacts_attached_logs() {
        let tmp = std::env::temp_dir().join(format!("bugbrief-cli-test-{}", Uuid::new_v4()));
        let store = LocalStore::open(&tmp).unwrap();

        let mut sess = BugSession::new("sess-cli-1", "2026-12-31T12:00:00Z");
        sess.title = "Falha no login".into();
        sess.steps.push(build_step(&RawStepInput {
            id: "s1".into(),
            timestamp: "2026-12-31T12:00:01Z".into(),
            kind: StepKind::Note,
            label: None,
            selector: None,
            url: None,
            input_type: None,
            input_name: None,
            input_id: None,
            autocomplete: None,
            value: None,
            text: Some("Enviou request com Authorization: Bearer secret_abc123".into()),
        }));

        let log_file = tmp.join("app.log");
        fs::write(
            &log_file,
            "ERROR token=ghp_1234567890abcdefghij123456 user=alice@corp.com\nCookie: sid=topsecret\n",
        )
        .unwrap();

        attach_file(&store, &mut sess, &log_file, 50).unwrap();
        let json_path = store.save_session(&sess).unwrap();
        store.set_active_session(&sess.id).unwrap();

        let loaded = store.load_active_or(None).unwrap();
        let saved_json = fs::read_to_string(&json_path).unwrap();
        assert!(!saved_json.contains("secret_abc123"));
        assert!(!saved_json.contains("ghp_1234567890"));
        assert!(!saved_json.contains("alice@corp.com"));
        assert!(!saved_json.contains("topsecret"));
        assert_eq!(loaded.attachments.len(), 1);
        assert_eq!(loaded.attachments[0].kind, AttachmentKind::LogFile);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn enforces_path_traversal_and_https_and_permissions_protections() {
        let tmp = std::env::temp_dir().join(format!("bugbrief-cli-sec-{}", Uuid::new_v4()));
        let store = LocalStore::open(&tmp).unwrap();

        // Path traversal in session_id must be rejected
        assert!(store.load_session("../etc/passwd").is_err());
        assert!(store.load_session("sess/../../secret").is_err());
        assert!(store.session_json_path("..\\windows\\win.ini").is_err());

        // HTTPS enforcement for remote public servers; HTTP allowed only for localhost/LAN
        assert!(sync::validate_server_url("https://bugs.exemplo.com", false).is_ok());
        assert!(sync::validate_server_url("http://localhost:8787", false).is_ok());
        assert!(sync::validate_server_url("http://127.0.0.1:8787", false).is_ok());
        assert!(sync::validate_server_url("http://192.168.1.45:8787", false).is_ok());
        assert!(sync::validate_server_url("http://evil.exemplo.com:8787", false).is_err());
        assert!(sync::validate_server_url("javascript:alert(1)", false).is_err());

        // Local credential and session files must have 0600 permissions on Unix
        let mut cfg = config::CliConfig::default();
        cfg.api_token = Some("secret-token".into());
        let cfg_path = save_config(&tmp, &cfg).unwrap();
        let sess = BugSession::new("sess-sec-1", "2026-12-31T12:00:00Z");
        let sess_path = store.save_session(&sess).unwrap();

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let cfg_mode = fs::metadata(&cfg_path).unwrap().permissions().mode() & 0o777;
            let sess_mode = fs::metadata(&sess_path).unwrap().permissions().mode() & 0o777;
            let db_mode = fs::metadata(tmp.join("bugbrief.db")).unwrap().permissions().mode() & 0o777;
            let dir_mode = fs::metadata(&tmp).unwrap().permissions().mode() & 0o777;
            assert_eq!(cfg_mode, 0o600);
            assert_eq!(sess_mode, 0o600);
            assert_eq!(db_mode, 0o600);
            assert_eq!(dir_mode, 0o700);
        }

        let _ = fs::remove_dir_all(&tmp);
    }
}
