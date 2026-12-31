use crate::access::{constant_time_eq, Requester};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::Utc;
use hmac::{Hmac, Mac};
use rand_core::OsRng;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenClaims {
    pub sub: Uuid,
    pub email: String,
    pub exp: i64,
}

pub fn hash_password(password: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| format!("Falha ao gerar hash de senha: {e}"))
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub fn sign_token(secret: &str, user_id: Uuid, email: &str, ttl_seconds: i64) -> Result<String, String> {
    let claims = TokenClaims {
        sub: user_id,
        email: email.to_lowercase(),
        exp: Utc::now().timestamp() + ttl_seconds,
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
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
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
        let token = sign_token("test-secret", uid, "Dev@Exemplo.com", 3600).unwrap();
        let req = verify_token("test-secret", &token).expect("valid token");
        assert_eq!(req.user_id, uid);
        assert_eq!(req.email, "dev@exemplo.com");

        // Wrong secret fails
        assert!(verify_token("wrong-secret", &token).is_none());
        // Expired token fails
        let expired = sign_token("test-secret", uid, "dev@exemplo.com", -10).unwrap();
        assert!(verify_token("test-secret", &expired).is_none());
    }
}
