use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CliConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_repo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discord_webhook_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_token: Option<String>,
    #[serde(default = "default_max_logs")]
    pub max_logs: usize,
}

fn default_max_logs() -> usize {
    50
}

impl Default for CliConfig {
    fn default() -> Self {
        Self {
            default_repo: None,
            discord_webhook_url: None,
            github_token: None,
            server_url: None,
            api_token: None,
            max_logs: default_max_logs(),
        }
    }
}

pub fn bugbrief_home() -> Result<PathBuf, String> {
    if let Ok(custom) = std::env::var("BUGBRIEF_HOME") {
        if !custom.trim().is_empty() {
            return Ok(PathBuf::from(custom));
        }
    }
    let home = dirs::home_dir().ok_or_else(|| "Não foi possível localizar o diretório HOME.".to_string())?;
    Ok(home.join(".bugbrief"))
}

pub fn set_secure_dir_permissions(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

pub fn set_secure_file_permissions(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

pub fn ensure_dirs(base: &Path) -> Result<(), String> {
    fs::create_dir_all(base)
        .map_err(|e| format!("Erro ao criar diretório {}: {e}", base.display()))?;
    let sessions_dir = base.join("sessions");
    let media_dir = base.join("media");
    fs::create_dir_all(&sessions_dir)
        .map_err(|e| format!("Erro ao criar diretório sessions: {e}"))?;
    fs::create_dir_all(&media_dir)
        .map_err(|e| format!("Erro ao criar diretório media: {e}"))?;
    set_secure_dir_permissions(base);
    set_secure_dir_permissions(&sessions_dir);
    set_secure_dir_permissions(&media_dir);
    Ok(())
}

pub fn config_path(base: &Path) -> PathBuf {
    base.join("config.json")
}

pub fn load_config(base: &Path) -> Result<CliConfig, String> {
    ensure_dirs(base)?;
    let path = config_path(base);
    if !path.exists() {
        return Ok(CliConfig::default());
    }
    set_secure_file_permissions(&path);
    let raw = fs::read_to_string(&path).map_err(|e| format!("Erro ao ler {}: {e}", path.display()))?;
    serde_json::from_str(&raw).map_err(|e| format!("Configuração inválida em {}: {e}", path.display()))
}

pub fn save_config(base: &Path, cfg: &CliConfig) -> Result<PathBuf, String> {
    ensure_dirs(base)?;
    let path = config_path(base);
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Erro ao serializar config: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Erro ao gravar {}: {e}", path.display()))?;
    set_secure_file_permissions(&path);
    Ok(path)
}
