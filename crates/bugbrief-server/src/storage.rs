use std::path::{Path, PathBuf};
use tokio::fs;
use tokio::io::{AsyncReadExt, AsyncSeekExt};

/// Local disk media storage for videos, screenshots, and attachments.
/// Metadata lives in Neon PostgreSQL (`media_assets` table); binary video files stay in
/// object/disk storage so the database stays fast and within Neon storage limits.
#[derive(Debug, Clone)]
pub struct LocalMediaStorage {
    root: PathBuf,
}

impl LocalMediaStorage {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub async fn ensure_ready(&self) -> Result<(), String> {
        fs::create_dir_all(&self.root)
            .await
            .map_err(|e| format!("Falha ao criar STORAGE_DIR {}: {e}", self.root.display()))
    }

    pub async fn save(&self, report_id: &str, asset_id: &str, filename: &str, bytes: &[u8]) -> Result<String, String> {
        let ext = Path::new(filename)
            .extension()
            .and_then(|e| e.to_str())
            .filter(|e| e.len() <= 10 && e.chars().all(|c| c.is_ascii_alphanumeric()))
            .unwrap_or("bin");

        let dir = self.root.join(report_id);
        fs::create_dir_all(&dir)
            .await
            .map_err(|e| format!("Falha ao criar pasta de mídia: {e}"))?;

        let key = format!("{report_id}/{asset_id}.{ext}");
        let full_path = self.root.join(&key);
        fs::write(&full_path, bytes)
            .await
            .map_err(|e| format!("Falha ao gravar arquivo de mídia: {e}"))?;

        Ok(key)
    }

    pub async fn save_avatar(
        &self,
        user_id: &str,
        asset_id: &str,
        ext: &str,
        bytes: &[u8],
    ) -> Result<String, String> {
        let safe_ext = if ext.len() <= 6 && ext.chars().all(|c| c.is_ascii_alphanumeric()) {
            ext
        } else {
            "png"
        };
        let dir = self.root.join("avatars").join(user_id);
        fs::create_dir_all(&dir)
            .await
            .map_err(|e| format!("Falha ao criar pasta de avatar: {e}"))?;

        let key = format!("avatars/{user_id}/{asset_id}.{safe_ext}");
        let full_path = self.safe_path(&key)?;
        fs::write(&full_path, bytes)
            .await
            .map_err(|e| format!("Falha ao gravar foto de perfil: {e}"))?;

        Ok(key)
    }

    pub async fn delete(&self, storage_key: &str) -> Result<(), String> {
        let full_path = self.safe_path(storage_key)?;
        let _ = fs::remove_file(&full_path).await;
        Ok(())
    }

    pub async fn read_all(&self, storage_key: &str) -> Result<Vec<u8>, String> {
        let full_path = self.safe_path(storage_key)?;
        fs::read(&full_path)
            .await
            .map_err(|e| format!("Mídia não encontrada: {e}"))
    }

    /// Reads an inclusive byte range `[start..=end]` for HTML5 `<video>` seeking (HTTP 206).
    pub async fn read_range(&self, storage_key: &str, start: u64, end: u64) -> Result<Vec<u8>, String> {
        let full_path = self.safe_path(storage_key)?;
        let mut file = fs::File::open(&full_path)
            .await
            .map_err(|e| format!("Mídia não encontrada: {e}"))?;

        file.seek(std::io::SeekFrom::Start(start))
            .await
            .map_err(|e| format!("Erro ao posicionar leitura de vídeo: {e}"))?;

        let len = (end - start + 1) as usize;
        let mut buf = vec![0u8; len];
        file.read_exact(&mut buf)
            .await
            .map_err(|e| format!("Erro ao ler trecho do vídeo: {e}"))?;
        Ok(buf)
    }

    fn safe_path(&self, storage_key: &str) -> Result<PathBuf, String> {
        if storage_key.is_empty()
            || storage_key.contains("..")
            || storage_key.starts_with('/')
            || storage_key.contains('\\')
            || storage_key.contains(':')
            || storage_key.contains('\0')
        {
            return Err("Chave de storage inválida.".into());
        }
        Ok(self.root.join(storage_key))
    }
}

/// Parses an HTTP `Range: bytes=start-end` header into inclusive `(start, end)`.
pub fn parse_byte_range(header: &str, total_size: u64) -> Option<(u64, u64)> {
    if total_size == 0 {
        return None;
    }
    let range_spec = header.trim().strip_prefix("bytes=")?;
    let first_range = range_spec.split(',').next()?.trim();
    let (start_str, end_str) = first_range.split_once('-')?;

    if start_str.is_empty() {
        // Suffix range: bytes=-500
        let suffix: u64 = end_str.parse().ok()?;
        let start = total_size.saturating_sub(suffix);
        return Some((start, total_size - 1));
    }

    let start: u64 = start_str.parse().ok()?;
    if start >= total_size {
        return None;
    }
    let end = if end_str.is_empty() {
        // Cap chunk to 4 MiB for responsive video streaming
        (start + 4 * 1024 * 1024 - 1).min(total_size - 1)
    } else {
        end_str.parse::<u64>().ok()?.min(total_size - 1)
    };

    if end < start {
        return None;
    }
    Some((start, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_video_http_byte_ranges() {
        assert_eq!(parse_byte_range("bytes=0-1023", 10_000), Some((0, 1023)));
        assert_eq!(parse_byte_range("bytes=500-", 1_000), Some((500, 999)));
        assert_eq!(parse_byte_range("bytes=-200", 1_000), Some((800, 999)));
        assert_eq!(parse_byte_range("bytes=2000-3000", 1_000), None);
    }
}
