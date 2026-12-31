/**
 * First-layer privacy redaction executed directly in the content script BEFORE
 * events are persisted to `chrome.storage.local`.
 * Second-layer full redaction runs in Rust (`bugbrief_wasm.wasm`) prior to rendering/export.
 */

const REDACTED = "[REDACTED]";
const REDACTED_EMAIL = "[REDACTED_EMAIL]";

const SENSITIVE_INPUT_TYPES = new Set(["password", "email", "hidden"]);
const SENSITIVE_FIELD_KEYWORDS = [
  "pass",
  "pwd",
  "senha",
  "secret",
  "token",
  "auth",
  "apikey",
  "api_key",
  "api-key",
  "email",
  "e-mail",
  "mail",
  "cpf",
  "cnpj",
  "ssn",
  "card",
  "cartao",
  "credit",
  "cvv",
  "cvc",
  "cc-",
  "otp",
  "pin",
  "cookie",
  "session",
  "bearer",
  "private",
];

const SENSITIVE_QUERY_KEYS = new Set([
  "token",
  "access_token",
  "refresh_token",
  "id_token",
  "api_key",
  "apikey",
  "key",
  "secret",
  "client_secret",
  "password",
  "passwd",
  "pwd",
  "auth",
  "jwt",
  "session",
  "session_id",
  "sid",
  "sig",
  "signature",
  "code",
  "cookie",
  "email",
  "private_key",
]);

export function isSensitiveField(meta: {
  type?: string;
  name?: string;
  id?: string;
  autocomplete?: string;
  label?: string;
}): boolean {
  if (meta.type && SENSITIVE_INPUT_TYPES.has(meta.type.toLowerCase())) {
    return true;
  }
  const fields = [meta.name, meta.id, meta.autocomplete, meta.label];
  for (const field of fields) {
    if (!field) continue;
    const lower = field.toLowerCase();
    if (SENSITIVE_FIELD_KEYWORDS.some((kw) => lower.includes(kw))) {
      return true;
    }
  }
  return false;
}

export function redactUrlLite(rawUrl: string): string {
  if (!rawUrl) return rawUrl;
  let cleaned = rawUrl.replace(/(https?:\/\/)([^/\s:@]+:[^/\s@]+@)/gi, `$1${REDACTED}@`);
  const hashIdx = cleaned.indexOf("#");
  const beforeHash = hashIdx >= 0 ? cleaned.slice(0, hashIdx) : cleaned;
  const fragment = hashIdx >= 0 ? cleaned.slice(hashIdx + 1) : null;

  const qIdx = beforeHash.indexOf("?");
  let result = beforeHash;
  if (qIdx >= 0) {
    const base = beforeHash.slice(0, qIdx);
    const query = beforeHash.slice(qIdx + 1);
    const pairs = query.split("&").map((pair) => {
      const eq = pair.indexOf("=");
      if (eq < 0) return pair;
      const k = pair.slice(0, eq);
      const v = pair.slice(eq + 1);
      const kl = k.toLowerCase();
      if (
        SENSITIVE_QUERY_KEYS.has(kl) ||
        kl.includes("token") ||
        kl.includes("secret") ||
        kl.includes("password") ||
        kl.includes("cookie")
      ) {
        return `${k}=${REDACTED}`;
      }
      return `${k}=${redactTextLite(v)}`;
    });
    result = `${base}?${pairs.join("&")}`;
  }

  if (fragment !== null) {
    result += `#${redactTextLite(fragment)}`;
  }
  return result;
}

export function redactTextLite(input: string): string {
  if (!input) return input;
  return input
    .replace(/https?:\/\/[^\s"'<>)\]]+/g, (u) => redactUrlLite(u))
    .replace(
      /\b((?:proxy-)?authorization|x-api-key|x-auth-token|x-access-token|(?:set-)?cookie)\s*:\s*[^\r\n]+/gim,
      `$1: ${REDACTED}`
    )
    .replace(/\b(Bearer|Basic|Token)\s+[A-Za-z0-9\-._~+/=]{6,}/gi, `$1 ${REDACTED}`)
    .replace(/\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{4,}\b/g, REDACTED)
    .replace(
      /\b(?:ghp_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|sk-(?:proj-|live-|test-)?[A-Za-z0-9_-]{16,}|xox[baprs]-[A-Za-z0-9-]{10,})\b/g,
      REDACTED
    )
    .replace(
      /(["']?(?:password|passwd|pwd|senha|secret|token|access_token|api_key|apikey|cookie)["']?\s*:\s*["'])([^"']+)(["'])/gi,
      `$1${REDACTED}$3`
    )
    .replace(/\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b/g, REDACTED_EMAIL);
}
