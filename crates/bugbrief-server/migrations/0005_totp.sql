-- Segundo fator opcional por app autenticador (TOTP / Google Authenticator).
-- totp_last_step impede reutilizar o mesmo código dentro da janela de 30 segundos.

ALTER TABLE users ADD COLUMN IF NOT EXISTS totp_secret TEXT;
ALTER TABLE users ADD COLUMN IF NOT EXISTS totp_enabled BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE users ADD COLUMN IF NOT EXISTS totp_last_step BIGINT;

-- Bloqueio por conta: vale para códigos de e-mail e de app. Após 5 erros seguidos, 15 minutos de bloqueio.
ALTER TABLE users ADD COLUMN IF NOT EXISTS twofa_failures INTEGER NOT NULL DEFAULT 0;
ALTER TABLE users ADD COLUMN IF NOT EXISTS twofa_locked_until TIMESTAMPTZ;
