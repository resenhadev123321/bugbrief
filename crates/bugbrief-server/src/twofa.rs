//! Password-proven, single-use authentication challenges and email OTPs.
use hmac::{Hmac, Mac};
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, Row};
use uuid::Uuid;

pub const CODE_TTL_MINUTES: i64 = 10;
pub const MAX_CODE_ATTEMPTS: i32 = 5;
pub const RESEND_COOLDOWN_SECONDS: i64 = 60;

pub fn new_code() -> String {
    // Rejection sampling avoids modulo bias.
    let limit = u32::MAX - u32::MAX % 1_000_000;
    loop {
        let n = OsRng.next_u32();
        if n < limit { return format!("{:06}", n % 1_000_000); }
    }
}
pub fn challenge_hash(token: &str) -> Option<String> {
    if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
    Some(hex::encode(Sha256::digest(token.as_bytes())))
}
fn hash_code(secret: &str, user_id: Uuid, purpose: &str, code: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("valid HMAC key");
    mac.update(format!("email-otp:{user_id}:{purpose}:{code}").as_bytes());
    hex::encode(mac.finalize().into_bytes())
}
/// Caller holds the user row lock. A cooldown preserves the previously sent code.
pub async fn issue_code(conn: &mut PgConnection, secret: &str, user_id: Uuid, purpose: &str) -> Result<Option<String>, sqlx::Error> {
    let recent: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM email_otp_codes WHERE user_id=$1 AND purpose=$2 AND created_at > NOW() - INTERVAL '60 seconds' AND expires_at > NOW())")
        .bind(user_id).bind(purpose).fetch_one(&mut *conn).await?;
    if recent { return Ok(None); }
    let code = new_code();
    sqlx::query("DELETE FROM email_otp_codes WHERE user_id=$1 AND purpose=$2").bind(user_id).bind(purpose).execute(&mut *conn).await?;
    sqlx::query("INSERT INTO email_otp_codes(id,user_id,purpose,code_hash,attempts,expires_at) VALUES ($1,$2,$3,$4,0,NOW()+INTERVAL '10 minutes')")
        .bind(Uuid::new_v4()).bind(user_id).bind(purpose).bind(hash_code(secret,user_id,purpose,&code)).execute(&mut *conn).await?;
    Ok(Some(code))
}
pub async fn check_code(conn: &mut PgConnection, secret: &str, user_id: Uuid, purpose: &str, code: &str) -> Result<bool, sqlx::Error> {
    let row = sqlx::query("SELECT id,code_hash,attempts FROM email_otp_codes WHERE user_id=$1 AND purpose=$2 AND expires_at>NOW() ORDER BY created_at DESC LIMIT 1 FOR UPDATE")
        .bind(user_id).bind(purpose).fetch_optional(&mut *conn).await?;
    let Some(row) = row else { return Ok(false) };
    let id: Uuid = row.get("id");
    let attempts: i32 = row.get("attempts");
    let stored: String = row.get("code_hash");
    if attempts >= MAX_CODE_ATTEMPTS { return Ok(false); }
    let candidate = hash_code(secret,user_id,purpose,code);
    if crate::access::constant_time_eq(candidate.as_bytes(),stored.as_bytes()) {
        return Ok(sqlx::query("DELETE FROM email_otp_codes WHERE id=$1").bind(id).execute(conn).await?.rows_affected() == 1);
    }
    sqlx::query("UPDATE email_otp_codes SET attempts=attempts+1 WHERE id=$1").bind(id).execute(conn).await?;
    Ok(false)
}
pub async fn failure(conn: &mut PgConnection, id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE users SET twofa_locked_until=CASE WHEN twofa_failures+1>=5 THEN NOW()+INTERVAL '15 minutes' ELSE twofa_locked_until END, twofa_failures=CASE WHEN twofa_failures+1>=5 THEN 0 ELSE twofa_failures+1 END WHERE id=$1")
        .bind(id).execute(conn).await?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn validates_challenge_shape_and_domain_separates_hashes() {
        assert!(challenge_hash("123456").is_none());
        let t = crate::auth::generate_csprng_secret();
        assert_ne!(challenge_hash(&t).unwrap(), t);
        let uid=Uuid::new_v4();
        assert_ne!(hash_code("key",uid,"register","123456"),hash_code("key",uid,"login","123456"));
    }
}
