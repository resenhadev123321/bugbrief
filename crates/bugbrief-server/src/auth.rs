use crate::access::{constant_time_eq, Requester};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::Utc;
use hmac::{Hmac, Mac};
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::sync::OnceLock;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

/// Maximum accepted password size in bytes to prevent Argon2 CPU DoS attacks.
pub const MAX_PASSWORD_BYTES: usize = 128;
pub const MIN_PASSWORD_CHARS: usize = 8;
pub const MIN_JWT_SECRET_BYTES: usize = 32;

/// Do not use the former public example as a signing key on upgraded installs.
pub fn valid_session_secret(raw: &str) -> bool {
    let key = raw.trim();
    key.len() >= MIN_JWT_SECRET_BYTES && key != "troque-por-um-segredo-aleatorio-forte"
}

fn default_token_version() -> i32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenClaims {
    pub sub: Uuid,
    pub email: String,
    pub exp: i64,
    #[serde(default = "default_token_version")]
    pub ver: i32,
}

/// Generates a 256-bit cryptographically secure random hex secret (64 hex chars).
/// Used instead of hardcoded default secrets whenever `JWT_SECRET` is not provided.
pub fn generate_csprng_secret() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

pub fn hash_password(password: &str) -> Result<String, String> {
    if password.len() > MAX_PASSWORD_BYTES {
        return Err(format!(
            "Senha excede o tamanho máximo permitido ({MAX_PASSWORD_BYTES} bytes)."
        ));
    }
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| format!("Falha ao gerar hash de senha: {e}"))
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    if password.len() > MAX_PASSWORD_BYTES {
        return false;
    }
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

/// Performs a dummy Argon2 verification when an email is not found during login,
/// mitigating account-enumeration timing side-channels.
pub fn verify_dummy_password(password: &str) {
    static DUMMY_HASH: OnceLock<String> = OnceLock::new();
    let dummy = DUMMY_HASH.get_or_init(|| {
        hash_password("bugbrief-dummy-timing-equalizer-password").expect("valid dummy hash")
    });
    let clamped = if password.len() > MAX_PASSWORD_BYTES {
        "oversized-invalid-password"
    } else {
        password
    };
    let _ = verify_password(clamped, dummy);
}

pub fn sign_token(secret: &str, user_id: Uuid, email: &str, ttl_seconds: i64) -> Result<String, String> {
    sign_token_with_version(secret, user_id, email, 1, ttl_seconds)
}

pub fn sign_token_with_version(
    secret: &str,
    user_id: Uuid,
    email: &str,
    token_version: i32,
    ttl_seconds: i64,
) -> Result<String, String> {
    let claims = TokenClaims {
        sub: user_id,
        email: email.to_lowercase(),
        exp: Utc::now().timestamp() + ttl_seconds,
        ver: token_version,
    };
    let payload_json = serde_json::to_vec(&claims).map_err(|e| e.to_string())?;
    let payload_b64 = URL_SAFE_NO_PAD.encode(payload_json);

    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).map_err(|e| format!("HMAC error: {e}"))?;
    mac.update(payload_b64.as_bytes());
    let sig = hex::encode(mac.finalize().into_bytes());

    Ok(format!("{payload_b64}.{sig}"))
}

pub fn verify_token(secret: &str, token: &str) -> Option<Requester> {
    if token.len() > 2048 {
        return None;
    }
    let (payload_b64, sig_hex) = token.split_once('.')?;
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).ok()?;
    mac.update(payload_b64.as_bytes());
    let expected_sig = hex::encode(mac.finalize().into_bytes());

    if !constant_time_eq(sig_hex.as_bytes(), expected_sig.as_bytes()) {
        return None;
    }

    let payload_bytes = URL_SAFE_NO_PAD.decode(payload_b64).ok()?;
    let claims: TokenClaims = serde_json::from_slice(&payload_bytes).ok()?;
    if Utc::now().timestamp() > claims.exp {
        return None;
    }

    Some(Requester {
        user_id: claims.sub,
        email: claims.email,
        token_version: claims.ver,
    })
}

pub fn extract_bearer_requester(
    secret: &str,
    auth_header: Option<&str>,
) -> Option<Requester> {
    let header = auth_header?;
    let token = header.strip_prefix("Bearer ").or_else(|| header.strip_prefix("bearer "))?;
    verify_token(secret, token.trim())
}

pub fn generate_share_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_verifies_password_and_signs_tokens() {
        let hash = hash_password("MinhaSenhaSegura123!").unwrap();
        assert!(verify_password("MinhaSenhaSegura123!", &hash));
        assert!(!verify_password("errada", &hash));

        let uid = Uuid::new_v4();
        let secret = generate_csprng_secret();
        assert_eq!(secret.len(), 64);

        let token = sign_token(&secret, uid, "Dev@Exemplo.com", 3600).unwrap();
        let req = verify_token(&secret, &token).expect("valid token");
        assert_eq!(req.user_id, uid);
        assert_eq!(req.email, "dev@exemplo.com");

        // Wrong secret fails
        assert!(verify_token("wrong-secret", &token).is_none());
        // Expired token fails
        let expired = sign_token(&secret, uid, "dev@exemplo.com", -10).unwrap();
        assert!(verify_token(&secret, &expired).is_none());
    }

    #[test]
    fn rejects_oversized_passwords_to_prevent_argon2_dos() {
        let huge = "A".repeat(MAX_PASSWORD_BYTES + 1);
        verify_dummy_password(&format!("{}é", "a".repeat(MAX_PASSWORD_BYTES-1)));
        assert!(hash_password(&huge).is_err());
        let valid_hash = hash_password("SenhaValida123!").unwrap();
        assert!(!verify_password(&huge, &valid_hash));
    }
}
