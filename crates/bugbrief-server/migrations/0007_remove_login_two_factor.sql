-- Retire login MFA, preserving one-time email ownership verification for new accounts.
-- Historical migrations are kept unchanged for SQLx checksum compatibility.
DELETE FROM auth_challenges WHERE purpose = 'login' OR method = 'totp';
DELETE FROM email_otp_codes WHERE purpose = 'login';
UPDATE users SET token_version = token_version + 1 WHERE totp_enabled;
UPDATE users SET twofa_failures = 0, twofa_locked_until = NULL WHERE email_verified_at IS NOT NULL;
ALTER TABLE users DROP COLUMN totp_secret, DROP COLUMN totp_enabled,
    DROP COLUMN totp_last_step, DROP COLUMN totp_pending_until;
ALTER TABLE auth_challenges ADD CONSTRAINT auth_challenges_registration_only CHECK (purpose = 'register' AND method = 'email');
ALTER TABLE email_otp_codes ADD CONSTRAINT email_otp_registration_only CHECK (purpose = 'register');
