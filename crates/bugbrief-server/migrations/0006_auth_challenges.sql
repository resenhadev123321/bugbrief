-- Short-lived, password-proven login challenges. Only a digest is stored.
CREATE TABLE IF NOT EXISTS auth_challenges (
    user_id UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL UNIQUE,
    purpose TEXT NOT NULL CHECK (purpose IN ('register','login')),
    method TEXT NOT NULL CHECK (method IN ('email','totp')),
    token_version INTEGER NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL
);
-- Sessions issued by the previous MFA implementation cannot be proven safe.
UPDATE users SET token_version = token_version + 1;
DELETE FROM email_otp_codes;

ALTER TABLE users ADD COLUMN IF NOT EXISTS totp_pending_until TIMESTAMPTZ;
