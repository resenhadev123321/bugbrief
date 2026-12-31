use crate::config::{ensure_dirs, set_secure_dir_permissions, set_secure_file_permissions};
use bugbrief_core::{redact_session, BugSession};
use rusqlite::{params, Connection, OptionalExtension};
use std::fs;
use std::path::{Path, PathBuf};

pub fn validate_session_id(session_id: &str) -> Result<&str, String> {
    let trimmed = session_id.trim();
    if trimmed.is_empty()
        || trimmed.len() > 128
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("ID de sessão inválido.".to_string());
    }
    Ok(trimmed)
}

pub struct LocalStore {
    base_dir: PathBuf,
    conn: Connection,
}

#[derive(Debug, Clone)]
pub struct SessionSummary {
    pub id: String,
    pub updated_at: String,
    pub visibility: String,
    pub title: String,
    pub remote_url: Option<String>,
}

impl LocalStore {
    pub fn open(base_dir: &Path) -> Result<Self, String> {
        ensure_dirs(base_dir)?;
        let db_path = base_dir.join("bugbrief.db");
        let conn = Connection::open(&db_path)
            .map_err(|e| format!("Erro ao abrir banco SQLite local ({}): {e}", db_path.display()))?;
        set_secure_file_permissions(&db_path);

        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS sessions (
                id TEXT PRIMARY KEY,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                status TEXT NOT NULL,
                visibility TEXT NOT NULL,
                title TEXT NOT NULL,
                remote_url TEXT,
                payload_json TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            ",
        )
        .map_err(|e| format!("Erro ao inicializar schema SQLite: {e}"))?;

        Ok(Self {
            base_dir: base_dir.to_path_buf(),
            conn,
        })
    }

    pub fn session_json_path(&self, session_id: &str) -> Result<PathBuf, String> {
        let safe_id = validate_session_id(session_id)?;
        Ok(self
            .base_dir
            .join("sessions")
            .join(format!("{safe_id}.json")))
    }

    pub fn session_media_dir(&self, session_id: &str) -> Result<PathBuf, String> {
        let safe_id = validate_session_id(session_id)?;
        let dir = self.base_dir.join("media").join(safe_id);
        set_secure_dir_permissions(&dir);
        Ok(dir)
    }

    /// Saves the redacted session to both SQLite (`bugbrief.db`) and `~/.bugbrief/sessions/<id>.json`.
    pub fn save_session(&self, session: &BugSession) -> Result<PathBuf, String> {
        validate_session_id(&session.id)?;
        let clean = redact_session(session);
        let payload_json = serde_json::to_string_pretty(&clean)
            .map_err(|e| format!("Erro ao serializar sessão: {e}"))?;
        let status_str = serde_json::to_string(&clean.status)
            .unwrap_or_else(|_| "\"recording\"".into())
            .trim_matches('"')
            .to_string();

        self.conn
            .execute(
                "
                INSERT INTO sessions (id, created_at, updated_at, status, visibility, title, remote_url, payload_json)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                ON CONFLICT(id) DO UPDATE SET
                    updated_at = excluded.updated_at,
                    status = excluded.status,
                    visibility = excluded.visibility,
                    title = excluded.title,
                    remote_url = excluded.remote_url,
                    payload_json = excluded.payload_json
                ",
                params![
                    clean.id,
                    clean.created_at,
                    clean.updated_at,
                    status_str,
                    clean.visibility.as_str(),
                    clean.effective_title(),
                    clean.remote_report_url,
                    payload_json,
                ],
            )
            .map_err(|e| format!("Erro ao salvar sessão no SQLite: {e}"))?;

        let json_path = self.session_json_path(&clean.id)?;
        fs::write(&json_path, &payload_json)
            .map_err(|e| format!("Erro ao gravar JSON em {}: {e}", json_path.display()))?;
        set_secure_file_permissions(&json_path);

        Ok(json_path)
    }

    pub fn set_active_session(&self, session_id: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO meta (key, value) VALUES ('active_session_id', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![session_id],
            )
            .map_err(|e| format!("Erro ao definir sessão ativa: {e}"))?;
        Ok(())
    }

    pub fn active_session_id(&self) -> Result<Option<String>, String> {
        self.conn
            .query_row(
                "SELECT value FROM meta WHERE key = 'active_session_id'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("Erro ao consultar sessão ativa: {e}"))
    }

    pub fn load_session(&self, session_id: &str) -> Result<BugSession, String> {
        let safe_id = validate_session_id(session_id)?;
        let json: Option<String> = self
            .conn
            .query_row(
                "SELECT payload_json FROM sessions WHERE id = ?1",
                params![safe_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("Erro ao carregar sessão do SQLite: {e}"))?;

        if let Some(payload) = json {
            return serde_json::from_str(&payload)
                .map_err(|e| format!("Sessão corrompida no SQLite: {e}"));
        }

        // Fallback to JSON file in sessions/ directory
        let path = self.session_json_path(safe_id)?;
        if path.exists() {
            let raw = fs::read_to_string(&path)
                .map_err(|e| format!("Erro ao ler {}: {e}", path.display()))?;
            return serde_json::from_str(&raw)
                .map_err(|e| format!("JSON inválido em {}: {e}", path.display()));
        }

        Err(format!("Sessão '{safe_id}' não encontrada."))
    }

    pub fn load_active_or(&self, explicit_id: Option<&str>) -> Result<BugSession, String> {
        let id = match explicit_id {
            Some(id) => id.to_string(),
            None => self.active_session_id()?.ok_or_else(|| {
                "Nenhuma sessão ativa encontrada. Execute `bugbrief start` primeiro.".to_string()
            })?,
        };
        self.load_session(&id)
    }

    pub fn list_sessions(&self, limit: usize) -> Result<Vec<SessionSummary>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, updated_at, visibility, title, remote_url
                 FROM sessions
                 ORDER BY updated_at DESC
                 LIMIT ?1",
            )
            .map_err(|e| format!("Erro ao listar sessões: {e}"))?;

        let rows = stmt
            .query_map(params![limit as i64], |row| {
                Ok(SessionSummary {
                    id: row.get(0)?,
                    updated_at: row.get(1)?,
                    visibility: row.get(2)?,
                    title: row.get(3)?,
                    remote_url: row.get(4)?,
                })
            })
            .map_err(|e| format!("Erro ao ler linhas de sessões: {e}"))?;

        let mut items = Vec::new();
        for item in rows {
            items.push(item.map_err(|e| format!("Erro ao decodificar sessão: {e}"))?);
        }
        Ok(items)
    }
}
