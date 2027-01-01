use crate::access::{can_view_report, Requester};
use crate::auth::{
    extract_bearer_requester, generate_share_token, hash_password, sign_token_with_version,
    verify_dummy_password, verify_password, MAX_PASSWORD_BYTES, MIN_PASSWORD_CHARS,
};
use crate::storage::{parse_byte_range, LocalMediaStorage};
use crate::viewer::{
    app_html, explore_html, logo_192_png, logo_512_png, manifest_json, service_worker_js,
    viewer_html,
};
use axum::{
    body::Body,
    extract::{DefaultBodyLimit, Multipart, Path, Query, Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{delete, get, patch, post},
    Json, Router,
};
use bugbrief_core::{redact_session, redact_text, render_markdown, BugSession, Visibility};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tower_http::cors::{AllowOrigin, CorsLayer};
use uuid::Uuid;

const SAFE_INLINE_MEDIA_MIMES: &[&str] = &[
    "video/mp4",
    "video/webm",
    "video/quicktime",
    "video/ogg",
    "image/png",
    "image/jpeg",
    "image/webp",
    "image/gif",
];

const RATE_WINDOW: Duration = Duration::from_secs(60);
const AUTH_MAX_ATTEMPTS_PER_WINDOW: usize = 10;
const REPORTS_PER_WINDOW: usize = 10;
const COMMENTS_PER_WINDOW: usize = 20;
const JSON_BODY_LIMIT_BYTES: usize = 2 * 1024 * 1024; // 2 MiB max for JSON endpoints
const MAX_AVATAR_BYTES: usize = 2 * 1024 * 1024; // 2 MiB max for profile avatar photo
const MAX_BIO_CHARS: usize = 400;
const MAX_WEBSITE_CHARS: usize = 250;

#[derive(Default)]
pub struct AuthRateLimiter {
    buckets: Mutex<HashMap<String, Vec<Instant>>>,
}

impl AuthRateLimiter {
    pub fn check_and_record(&self, key: &str) -> bool {
        self.record(key, AUTH_MAX_ATTEMPTS_PER_WINDOW).is_ok()
    }

    fn record(&self, key: &str, limit: usize) -> Result<(), u64> {
        let mut map = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();

        // Bound the number of distinct rate-limit keys.
        if map.len() >= 4096 && !map.contains_key(key) {
            map.retain(|_, hits| {
                hits.retain(|t| now.duration_since(*t) < RATE_WINDOW);
                !hits.is_empty()
            });
            if map.len() >= 4096 {
                return Err(RATE_WINDOW.as_secs());
            }
        }

        let hits = map.entry(key.to_string()).or_default();
        hits.retain(|t| now.duration_since(*t) < RATE_WINDOW);
        if hits.len() >= limit {
            let wait = RATE_WINDOW.saturating_sub(now.duration_since(hits[0]));
            return Err(wait.as_secs_f64().ceil().max(1.0) as u64);
        }
        hits.push(now);
        Ok(())
    }
}

pub struct AppState {
    pub pool: PgPool,
    pub storage: LocalMediaStorage,
    pub jwt_secret: String,
    pub public_base_url: String,
    pub max_upload_bytes: usize,
    pub auth_limiter: AuthRateLimiter,
    ai_limiter: AuthRateLimiter,
    ai_slots: Arc<tokio::sync::Semaphore>,
}

impl AppState {
    pub fn new(
        pool: PgPool,
        storage: LocalMediaStorage,
        jwt_secret: String,
        public_base_url: String,
        max_upload_bytes: usize,
    ) -> Self {
        Self {
            pool,
            storage,
            jwt_secret,
            public_base_url,
            max_upload_bytes,
            auth_limiter: AuthRateLimiter::default(),
            ai_limiter: AuthRateLimiter::default(),
            ai_slots: Arc::new(tokio::sync::Semaphore::new(3)),
        }
    }
}

#[derive(Deserialize)]
struct RegisterRequest {
    email: String,
    name: String,
    password: String,
}

#[derive(Deserialize)]
struct LoginRequest {
    email: String,
    password: String,
}

#[derive(Serialize)]
struct AuthResponse {
    token: String,
    user_id: Uuid,
    email: String,
    name: String,
    bio: String,
    website: String,
    avatar_url: Option<String>,
}

#[derive(Serialize)]
struct UserProfileResponse {
    user_id: Uuid,
    email: String,
    name: String,
    bio: String,
    website: String,
    avatar_url: Option<String>,
    created_at: String,
}

#[derive(Deserialize)]
struct UpdateProfileRequest {
    name: String,
    #[serde(default)]
    bio: String,
    #[serde(default)]
    website: String,
}

#[derive(Deserialize)]
struct ChangePasswordRequest {
    current_password: String,
    new_password: String,
}

#[derive(Deserialize)]
struct CreateReportRequest {
    session: BugSession,
    visibility: Visibility,
    #[serde(default)]
    allowed_emails: Vec<String>,
}

#[derive(Serialize)]
struct CreateReportResponse {
    id: Uuid,
    visibility: Visibility,
    viewer_url: String,
    share_token: Option<String>,
}

#[derive(Deserialize)]
struct UpdateAccessRequest {
    #[serde(default)]
    visibility: Option<Visibility>,
    #[serde(default)]
    allowed_emails: Vec<String>,
}

#[derive(Deserialize)]
struct InviteQuery {
    invite: Option<String>,
}

#[derive(Deserialize)]
struct ExploreQuery {
    q: Option<String>,
}

#[derive(Deserialize)]
struct CreateCommentRequest {
    body: String,
    #[serde(default)]
    video_timestamp_sec: Option<i32>,
}

#[derive(Serialize)]
struct CommentResponse {
    id: Uuid,
    report_id: Uuid,
    author_id: Uuid,
    author_name: String,
    author_avatar_url: Option<String>,
    author_website: String,
    author_bio: String,
    ai_model: Option<String>,
    ai_question: Option<String>,
    body: String,
    video_timestamp_sec: Option<i32>,
    is_solution: bool,
    can_delete: bool,
    can_mark_solution: bool,
    created_at: String,
}

#[derive(Serialize)]
struct MediaItemResponse {
    id: Uuid,
    filename: String,
    mime_type: String,
    size_bytes: i64,
    stream_url: String,
}

#[derive(Serialize)]
struct ReportResponse {
    id: Uuid,
    title: String,
    visibility: Visibility,
    owner_id: Uuid,
    allowed_emails: Vec<String>,
    session: BugSession,
    markdown: String,
    media: Vec<MediaItemResponse>,
    created_at: String,
}

fn build_cors_layer(public_base_url: &str) -> CorsLayer {
    let mut allowed = vec![public_base_url.trim_end_matches('/').to_string()];
    if let Ok(extra) = std::env::var("CORS_ORIGINS") {
        for item in extra.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            allowed.push(item.trim_end_matches('/').to_string());
        }
    }

    CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(move |origin: &HeaderValue, _| {
            let Ok(orig_str) = origin.to_str() else {
                return false;
            };
            let norm = orig_str;
            (norm.starts_with("https://") || norm.starts_with("http://"))
                && allowed.iter().any(|a| a.eq_ignore_ascii_case(norm))
        }))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .expose_headers([header::RETRY_AFTER])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            header::ACCEPT,
            header::RANGE,
        ])
}

async fn security_headers_middleware(req: Request, next: Next) -> Response {
    let private = req.uri().path().starts_with("/api/")
        || req.uri().path().starts_with("/r/")
        || req.headers().contains_key(header::AUTHORIZATION)
        || req.uri().query().is_some();
    let mut resp = next.run(req).await;
    if private {
        resp.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    }
    let headers = resp.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        axum::http::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("geolocation=(), payment=(), usb=()"),
    );
    if !headers.contains_key(header::CONTENT_SECURITY_POLICY) {
        headers.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("frame-ancestors 'none'; object-src 'none'; base-uri 'self'"),
        );
    }
    resp
}

/// Coerces untrusted upload MIME types to a strict allowlist of video and raster image formats.
/// Prevents Stored XSS via uploaded `text/html`, `image/svg+xml`, or `application/javascript`.
pub fn sanitize_media_mime(raw_mime: &str, filename: &str) -> String {
    let candidate = raw_mime
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();

    if SAFE_INLINE_MEDIA_MIMES.contains(&candidate.as_str()) {
        return candidate;
    }

    let guessed = mime_guess::from_path(filename)
        .first_or_octet_stream()
        .essence_str()
        .to_ascii_lowercase();

    if SAFE_INLINE_MEDIA_MIMES.contains(&guessed.as_str()) {
        guessed
    } else {
        "application/octet-stream".to_string()
    }
}

pub fn sanitize_disposition_filename(filename: &str) -> String {
    let base = filename.rsplit(['/', '\\']).next().unwrap_or(filename);
    let clean: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect::<String>()
        .trim_start_matches('.')
        .chars()
        .take(80)
        .collect();
    if clean.is_empty() {
        "attachment.bin".to_string()
    } else {
        clean
    }
}

/// Verifies actual raster image magic bytes so attackers cannot upload SVG/HTML/JS disguised as `.png`/`.jpg`.
/// Returns `(canonical_mime, safe_ext)` strictly derived from file signature.
pub fn detect_safe_avatar_image(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        return Some(("image/png", "png"));
    }
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Some(("image/jpeg", "jpg"));
    }
    if bytes.len() >= 6 && (&bytes[0..6] == b"GIF87a" || &bytes[0..6] == b"GIF89a") {
        return Some(("image/gif", "gif"));
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(("image/webp", "webp"));
    }
    None
}

/// Validates and normalizes user display name (1..=100 chars, no control characters).
pub fn sanitize_profile_name(raw: &str) -> Result<String, String> {
    let clean: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    let count = clean.chars().count();
    if count == 0 || count > 100 {
        return Err("Informe um nome válido entre 1 e 100 caracteres.".to_string());
    }
    Ok(clean)
}

/// Sanitizes profile bio (max 400 chars, keeps newlines, strips control chars, applies automatic secret redaction).
pub fn sanitize_profile_bio(raw: &str) -> Result<String, String> {
    let clean: String = raw
        .trim()
        .chars()
        .filter(|&c| c == '\n' || !c.is_control())
        .collect();
    if clean.chars().count() > MAX_BIO_CHARS {
        return Err(format!("A bio excede o limite de {MAX_BIO_CHARS} caracteres."));
    }
    Ok(redact_text(&clean))
}

/// Validates a user website URL: allows empty string or strictly `https://` / `http://` with valid host,
/// rejecting `javascript:`, `data:`, `vbscript:`, embedded credentials, whitespace, and control characters.
pub fn sanitize_website_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if trimmed.chars().count() > MAX_WEBSITE_CHARS {
        return Err(format!("O site excede o limite de {MAX_WEBSITE_CHARS} caracteres."));
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("O endereço do site não pode conter espaços ou caracteres inválidos.".to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    let (scheme, rest) = if lower.starts_with("https://") {
        ("https://", &trimmed[8..])
    } else if lower.starts_with("http://") {
        ("http://", &trimmed[7..])
    } else {
        return Err("O site deve começar com https:// ou http://.".to_string());
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err("Endereço de site inválido.".to_string());
    }
    let host = authority.split(':').next().unwrap_or("");
    if host.is_empty()
        || !host.contains('.')
        || host.starts_with('.')
        || host.ends_with('.')
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
    {
        return Err("Informe um domínio válido para o site (ex.: https://seusite.com).".to_string());
    }
    Ok(format!("{scheme}{rest}"))
}

fn avatar_url_for(user_id: Uuid, avatar_storage_key: Option<&str>) -> Option<String> {
    avatar_storage_key
        .filter(|k| !k.trim().is_empty())
        .map(|k| {
            // Include filename hash token as cache-buster without leaking filesystem paths
            let ver = k.rsplit('/').next().unwrap_or("v1").split('.').next().unwrap_or("v1");
            format!("/api/users/{user_id}/avatar?v={ver}")
        })
}

/// Escapes SQL `LIKE` wildcards (`\`, `%`, `_`) so user search terms match literally.
pub fn escape_like_pattern(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars().take(120) {
        if matches!(ch, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

pub fn build_router(state: Arc<AppState>) -> Router {
    let max_media_bytes = state.max_upload_bytes;
    let cors = build_cors_layer(&state.public_base_url);

    let media_upload_router = Router::new()
        .route("/api/reports/:id/media", post(upload_media))
        .layer(DefaultBodyLimit::max(max_media_bytes));

    let avatar_upload_router = Router::new()
        .route("/api/account/avatar", post(upload_avatar))
        .layer(DefaultBodyLimit::max(MAX_AVATAR_BYTES + 64 * 1024));

    let ai_router = Router::new()
        .route("/api/reports/:id/comments/ai", post(ai_chat))
        .layer(DefaultBodyLimit::max(48 * 1024));

    let json_and_web_router = Router::new()
        // Health & installable PWA (PC + Mobile)
        .route("/health", get(health))
        .route("/", get(app_page))
        .route("/app", get(app_page))
        .route("/explorar", get(explore_page))
        .route("/manifest.webmanifest", get(pwa_manifest))
        .route("/sw.js", get(pwa_sw))
        .route("/logo-192.png", get(serve_logo_192))
        .route("/logo-512.png", get(serve_logo_512))
        // Web report viewer with video player + access gate
        .route("/r/:id", get(report_viewer_page))
        // Public search API (never exposes private or local reports)
        .route("/api/public/reports", get(list_public_reports))
        // Public user avatar image endpoint
        .route("/api/users/:id/avatar", get(serve_user_avatar))
        // Auth & Account Profile API
        .route("/api/auth/register", post(register))
        .route("/api/auth/login", post(login))
        .route("/api/auth/password", post(change_password))
        .route("/api/auth/logout-all", post(logout_all))
        .route("/api/auth/verify-email", post(verify_email_code))
        .route("/api/auth/otp/resend", post(resend_code))
        .route("/api/account/me", get(get_my_profile))
        .route("/api/account/profile", patch(update_my_profile).put(update_my_profile))
        .route("/api/account/avatar", delete(delete_avatar))
        // Reports + Access Control + Community Comments API
        .route("/api/reports", post(create_report).get(list_my_reports))
        .route("/api/reports/:id", get(get_report).delete(delete_report))
        .route("/api/reports/:id/access", post(update_report_access))
        .route(
            "/api/reports/:id/comments",
            get(list_comments).post(create_comment),
        )
        .route(
            "/api/reports/:id/comments/:comment_id/solution",
            post(toggle_comment_solution),
        )
        .route(
            "/api/reports/:id/comments/:comment_id",
            delete(delete_comment),
        )
        .route("/api/reports/:id/media/:asset_id", get(stream_media))
        .layer(DefaultBodyLimit::max(JSON_BODY_LIMIT_BYTES));

    json_and_web_router
        .merge(ai_router)
        .merge(avatar_upload_router)
        .merge(media_upload_router)
        .fallback(not_found)
        .layer(cors)
        .layer(middleware::from_fn(security_headers_middleware))
        .with_state(state)
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok",
        "service": "bugbrief-server",
        "database": "neon-postgres"
    }))
}

// Only static, trusted UI templates (plus a parsed UUID) go through this function.
// User-provided report data is loaded separately as JSON.
fn ui_response(template: &str) -> Response {
    let nonce = crate::auth::generate_csprng_secret();
    let html = template.replace("<script>", &format!(r#"<script nonce="{nonce}">"#));
    let policy = format!(
        "default-src 'none'; script-src 'nonce-{nonce}'; style-src 'self' 'unsafe-inline'; \
         img-src 'self' data: blob:; media-src 'self' blob: data:; font-src 'self'; \
         connect-src 'self' https://api.github.com; worker-src 'self'; manifest-src 'self'; \
         frame-ancestors 'none'; base-uri 'none'; form-action 'self'; object-src 'none'"
    );
    ([(header::CONTENT_SECURITY_POLICY, policy)], Html(html)).into_response()
}

async fn app_page() -> Response {
    ui_response(app_html())
}

async fn explore_page() -> Response {
    ui_response(explore_html())
}

async fn pwa_manifest() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "application/manifest+json; charset=utf-8")],
        manifest_json(),
    )
}

async fn pwa_sw() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
        service_worker_js(),
    )
}

async fn serve_logo_192() -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        logo_192_png(),
    )
}

async fn serve_logo_512() -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        logo_512_png(),
    )
}

async fn not_found(uri: axum::http::Uri) -> Response {
    if uri.path().starts_with("/api/") || uri.path() == "/api" {
        return json_error(StatusCode::NOT_FOUND, "Rota não encontrada.");
    }
    (StatusCode::NOT_FOUND, ui_response(&crate::viewer::not_found_html())).into_response()
}

async fn report_viewer_page(Path(id): Path<String>) -> Response {
    match Uuid::parse_str(&id) {
        Ok(id) => ui_response(&viewer_html(&id.to_string())),
        Err(_) => (StatusCode::NOT_FOUND, ui_response(&crate::viewer::not_found_html())).into_response(),
    }
}

fn json_error(status: StatusCode, msg: impl Into<String>) -> Response {
    let message = if status.is_server_error() {
        "Erro interno do servidor.".to_string()
    } else {
        msg.into()
    };
    (status, Json(serde_json::json!({ "error": message }))).into_response()
}

async fn verify_active_requester(state: &AppState, headers: &HeaderMap) -> Option<Requester> {
    let auth_header = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok());
    let req = extract_bearer_requester(&state.jwt_secret, auth_header)?;
    let db_ver: Option<i32> = sqlx::query_scalar("SELECT token_version FROM users WHERE id = $1 AND email_verified_at IS NOT NULL")
        .bind(req.user_id)
        .fetch_optional(&state.pool)
        .await
        .ok()
        .flatten();
    if db_ver == Some(req.token_version) {
        Some(req)
    } else {
        None
    }
}

async fn require_user(state: &AppState, headers: &HeaderMap) -> Result<Requester, Response> {
    verify_active_requester(state, headers)
        .await
        .ok_or_else(|| json_error(StatusCode::UNAUTHORIZED, "Sessão inválida ou expirada. Faça login novamente."))
}

fn ai_error(status: StatusCode, code: &str, message: &str) -> Response {
    (status, Json(serde_json::json!({"code":code,"error":message}))).into_response()
}

async fn ai_chat(
    State(state): State<Arc<AppState>>, headers: HeaderMap,
    Path(report_id): Path<Uuid>, Query(query): Query<InviteQuery>,
    Json(req): Json<crate::ai::ChatRequest>,
) -> Response {
    use crate::ai::AiError;
    let user = match require_user(&state, &headers).await { Ok(user) => user, Err(response) => return response };
    let loaded = match load_and_authorize(&state, report_id, Some(&user), query.invite.as_deref()).await {
        Ok(report) => report, Err(response) => return response,
    };
    // Only the owner may export a private report's summary to an external provider.
    // Other authorized participants may invoke AI with their own explicit question.
    let include_report = loaded.visibility == Visibility::Public || loaded.owner_id == user.user_id;
    let question = match crate::ai::clean_question(&req.question) {
        Ok(question) => question,
        Err(_) => return ai_error(StatusCode::BAD_REQUEST, "invalid_input", "Pergunta muito longa."),
    };
    if !include_report && question.is_empty() {
        return ai_error(StatusCode::BAD_REQUEST, "question_required", "Escreva uma pergunta. Apenas o dono pode enviar o resumo de um relatório privado à IA.");
    }
    let context = include_report.then_some(crate::ai::ReportContext { title: &loaded.title, session: &loaded.session });
    let payload = match crate::ai::prepare(&req, context) {
        Ok(payload) => payload,
        Err(_) => return ai_error(StatusCode::BAD_REQUEST, "invalid_input", "Pergunta inválida."),
    };
    let key = match crate::ai::configured_key() {
        Ok(key) => key,
        Err(_) => return ai_error(StatusCode::SERVICE_UNAVAILABLE, "unconfigured", "A IA não está configurada no servidor."),
    };
    // The global key protects the shared free quota across accounts and the per-user key prevents abuse.
    let permit = match state.ai_slots.clone().try_acquire_owned() {
        Ok(permit) => permit,
        Err(_) => return ai_error(StatusCode::TOO_MANY_REQUESTS, "quota", "Assistente ocupado. Tente novamente em instantes."),
    };
    if let Err(wait) = state.ai_limiter.record(&format!("ai:user:{}", user.user_id), 3)
        .and_then(|_| state.ai_limiter.record("ai:global", 15)) {
        return rate_limited(wait);
    }
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        crate::ai::chat(payload, key)
    }).await;
    match result {
        Ok(Ok(reply)) => {
            // Recheck the session and access after the potentially slow external call.
            let active_user = match require_user(&state, &headers).await {
                Ok(u) if u.user_id == user.user_id => u,
                _ => return json_error(StatusCode::UNAUTHORIZED, "Sessão inválida ou expirada."),
            };
            if let Err(response) = load_and_authorize(&state, report_id, Some(&active_user), query.invite.as_deref()).await {
                return response;
            }
            let comment_id = Uuid::new_v4();
            let saved = sqlx::query(
                "INSERT INTO report_comments (id, report_id, author_id, author_name, body, ai_model, ai_question)
                 VALUES ($1, $2, $3, 'BugBrief IA', $4, $5, $6)"
            ).bind(comment_id).bind(report_id).bind(user.user_id).bind(&reply.answer)
                .bind(&reply.model).bind((!question.is_empty()).then_some(question.as_str()))
                .execute(&state.pool).await;
            match saved {
                Ok(_) => (StatusCode::CREATED, Json(serde_json::json!({"comment_id":comment_id,"model":reply.model}))).into_response(),
                Err(_) => ai_error(StatusCode::INTERNAL_SERVER_ERROR,"save_failed","Não foi possível publicar a resposta da IA."),
            }
        },
        Ok(Err(AiError::Unconfigured)) => ai_error(StatusCode::SERVICE_UNAVAILABLE, "unconfigured", "A IA não está configurada ou a chave foi recusada."),
        Ok(Err(AiError::Quota)) => ai_error(StatusCode::TOO_MANY_REQUESTS, "quota", "Limite dos modelos gratuitos atingido. Tente novamente mais tarde."),
        Ok(Err(AiError::InvalidInput)) => ai_error(StatusCode::BAD_REQUEST, "invalid_input", "Pergunta inválida."),
        _ => ai_error(StatusCode::BAD_GATEWAY, "provider", "Modelos gratuitos indisponíveis no momento. Tente novamente mais tarde."),
    }
}

async fn optional_user(state: &AppState, headers: &HeaderMap) -> Option<Requester> {
    verify_active_requester(state, headers).await
}

fn check_auth_rate_limit(limiter: &AuthRateLimiter, headers: &HeaderMap, scope: &str, account_key: &str) -> Result<(), u64> {
    // Always enforce a per-account bucket so rotating spoofed X-Forwarded-For headers cannot bypass rate limiting.
    let account_key = if account_key.len() > 254 { "invalid" } else { account_key };
    let acct_bucket = format!("{scope}:acct:{account_key}");
    limiter.record(&acct_bucket, AUTH_MAX_ATTEMPTS_PER_WINDOW)?;
    let trust_proxy = std::env::var("TRUST_PROXY")
        .ok()
        .is_some_and(|v| matches!(v.trim(), "1" | "true" | "TRUE"));
    let ip = if trust_proxy {
        headers
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.split(',').next())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("direct")
    } else {
        "direct"
    };
    let ip = ip.parse::<std::net::IpAddr>()
        .map(|addr| addr.to_string())
        .unwrap_or_else(|_| "direct".into());
    let ip_bucket = format!("{scope}:ip:{ip}:{account_key}");
    limiter.record(&ip_bucket, AUTH_MAX_ATTEMPTS_PER_WINDOW)
}

fn rate_limited(wait: u64) -> Response {
    (
        StatusCode::TOO_MANY_REQUESTS,
        [(header::RETRY_AFTER, wait.to_string())],
        Json(serde_json::json!({
            "error": format!("Limite atingido. Tente novamente em {wait} s."),
            "retry_after": wait,
        })),
    ).into_response()
}

fn is_valid_email_shape(email: &str) -> bool {
    if email.len() < 5 || email.len() > 254 {
        return false;
    }
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    !local.is_empty() && !email.bytes().any(|b| b.is_ascii_whitespace() || b.is_ascii_control()) && !domain.contains('@') && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
}

async fn register(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<RegisterRequest>,
) -> Response {
    let email = req.email.trim().to_lowercase();

    if let Err(wait) = check_auth_rate_limit(&state.auth_limiter, &headers, "register", &email) {
        return rate_limited(wait);
    }

    let name = match sanitize_profile_name(&req.name) {
        Ok(n) => n,
        Err(msg) => return json_error(StatusCode::BAD_REQUEST, msg),
    };

    if !is_valid_email_shape(&email)
        || req.password.chars().count() < MIN_PASSWORD_CHARS
        || req.password.len() > MAX_PASSWORD_BYTES
    {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Informe nome (máx. 100), e-mail válido e senha entre 8 e 128 caracteres.",
        );
    }

    let hash = match hash_password(&req.password) {
        Ok(h) => h,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, e),
    };
    let user_id = Uuid::new_v4();

    let res = sqlx::query(
        "INSERT INTO users (id, email, name, password_hash, bio, website, token_version)
         VALUES ($1, $2, $3, $4, '', '', 1)",
    )
    .bind(user_id)
    .bind(&email)
    .bind(&name)
    .bind(&hash)
    .execute(&state.pool)
    .await;

    if let Err(err) = res {
        tracing::warn!("Falha ao registrar usuário: {err}");
        return json_error(
            StatusCode::CONFLICT,
            "Não foi possível criar a conta (verifique se o e-mail já está cadastrado).",
        );
    }

    start_challenge(&state,user_id,1).await.unwrap_or_else(|r|r)
}

async fn login(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> Response {
    let email = req.email.trim().to_lowercase();

    if let Err(wait) = check_auth_rate_limit(&state.auth_limiter, &headers, "login", &email) {
        return rate_limited(wait);
    }

    if req.password.len() > MAX_PASSWORD_BYTES || !is_valid_email_shape(&email) {
        verify_dummy_password(&req.password);
        return json_error(StatusCode::UNAUTHORIZED, "E-mail ou senha inválidos.");
    }

    let row = sqlx::query(
        "SELECT id, password_hash, token_version, email_verified_at, name, bio, website, avatar_storage_key
         FROM users WHERE email = $1",
    )
    .bind(&email)
    .fetch_optional(&state.pool)
    .await;

    let Ok(Some(row)) = row else {
        verify_dummy_password(&req.password);
        return json_error(StatusCode::UNAUTHORIZED, "E-mail ou senha inválidos.");
    };

    let user_id: Uuid = row.get("id");
    let hash: String = row.get("password_hash");
    let version: i32 = row.get("token_version");

    if !verify_password(&req.password, &hash) {
        return json_error(StatusCode::UNAUTHORIZED, "E-mail ou senha inválidos.");
    }

    // Established accounts use password-only login. New accounts still prove email ownership.
    if row.get::<Option<chrono::DateTime<chrono::Utc>>, _>("email_verified_at").is_none() {
        return start_challenge(&state, user_id, version).await.unwrap_or_else(|r| r);
    }
    let token = match sign_token_with_version(&state.jwt_secret, user_id, &email, version, 60 * 60 * 24 * 7) {
        Ok(token) => token,
        Err(_) => return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Falha de sessão."),
    };
    let avatar_key: Option<String> = row.get("avatar_storage_key");
    Json(AuthResponse {
        token, user_id, email,
        name: row.get("name"), bio: row.get("bio"), website: row.get("website"),
        avatar_url: avatar_url_for(user_id, avatar_key.as_deref()),
    }).into_response()
}

fn auth_db_error(e: sqlx::Error) -> Response {
    tracing::warn!("Falha de banco no fluxo de autenticação: {}", e);
    json_error(StatusCode::INTERNAL_SERVER_ERROR, "Erro ao verificar autenticação.")
}
fn invalid_challenge() -> Response {
    json_error(StatusCode::UNAUTHORIZED, "Verificação inválida ou expirada. Entre novamente.")
}
fn account_locked_response() -> Response {
    (StatusCode::TOO_MANY_REQUESTS, [(header::RETRY_AFTER, "900")],
      Json(serde_json::json!({"error":"Muitas tentativas. Aguarde 15 minutos.","retry_after":900}))).into_response()
}
async fn start_challenge(state: &AppState, id: Uuid, expected_version: i32) -> Result<Response, Response> {
    let mut tx = state.pool.begin().await.map_err(auth_db_error)?;
    let row=sqlx::query("SELECT email,email_verified_at,token_version,COALESCE(twofa_locked_until>NOW(),FALSE) AS locked FROM users WHERE id=$1 FOR UPDATE")
        .bind(id).fetch_optional(&mut *tx).await.map_err(auth_db_error)?.ok_or_else(invalid_challenge)?;
    if row.get::<i32,_>("token_version") != expected_version { return Err(invalid_challenge()); }
    if row.get::<bool,_>("locked") { return Err(account_locked_response()); }
    let verified = row.get::<Option<chrono::DateTime<chrono::Utc>>,_>("email_verified_at").is_some();
    if verified { return Err(invalid_challenge()); }
    let purpose = "register";
    let method = "email";
    let email:String=row.get("email");
    let token=crate::auth::generate_csprng_secret();
    let digest=crate::twofa::challenge_hash(&token).expect("generated token");
    let code=crate::twofa::issue_code(&mut tx,&state.jwt_secret,id,purpose).await.map_err(auth_db_error)?;
    sqlx::query("INSERT INTO auth_challenges(user_id,token_hash,purpose,method,token_version,expires_at) VALUES($1,$2,$3,$4,$5,NOW()+INTERVAL '10 minutes') ON CONFLICT(user_id) DO UPDATE SET token_hash=EXCLUDED.token_hash,purpose=EXCLUDED.purpose,method=EXCLUDED.method,token_version=EXCLUDED.token_version,expires_at=EXCLUDED.expires_at")
       .bind(id).bind(digest).bind(purpose).bind(method).bind(expected_version).execute(&mut *tx).await.map_err(auth_db_error)?;
    tx.commit().await.map_err(auth_db_error)?;
    let mut delivery_failed=false;
    if let Some(code)=code {
        if let Err(e)=crate::mail::send_registration_code(&email,&code).await {
            tracing::warn!("Envio OTP falhou: {e}"); delivery_failed=true;
        }
    }
    Ok((StatusCode::ACCEPTED, Json(serde_json::json!({
        "verification_required":true,
        "challenge":token,"method":method,"email":email,"purpose":purpose,"delivery_failed":delivery_failed
    }))).into_response())
}
/// Loads the same challenge only after locking its owner; all mutations follow this order.
async fn lock_challenge(conn: &mut sqlx::PgConnection, token: &str) -> Result<(Uuid,sqlx::postgres::PgRow,sqlx::postgres::PgRow), Response> {
    let hash=crate::twofa::challenge_hash(token).ok_or_else(invalid_challenge)?;
    let id:Uuid=sqlx::query_scalar("SELECT user_id FROM auth_challenges WHERE token_hash=$1 AND expires_at>NOW()")
        .bind(&hash).fetch_optional(&mut *conn).await.map_err(auth_db_error)?.ok_or_else(invalid_challenge)?;
    let user=sqlx::query("SELECT email,name,bio,website,avatar_storage_key,email_verified_at,token_version,COALESCE(twofa_locked_until>NOW(),FALSE) AS locked FROM users WHERE id=$1 FOR UPDATE")
        .bind(id).fetch_optional(&mut *conn).await.map_err(auth_db_error)?.ok_or_else(invalid_challenge)?;
    let challenge=sqlx::query("SELECT purpose,method,token_version FROM auth_challenges WHERE user_id=$1 AND token_hash=$2 AND expires_at>NOW() FOR UPDATE")
        .bind(id).bind(hash).fetch_optional(&mut *conn).await.map_err(auth_db_error)?.ok_or_else(invalid_challenge)?;
    if challenge.get::<i32,_>("token_version")!=user.get::<i32,_>("token_version") {return Err(invalid_challenge());}
    let verified=user.get::<Option<chrono::DateTime<chrono::Utc>>,_>("email_verified_at").is_some();
    let purpose:String=challenge.get("purpose"); let method:String=challenge.get("method");
    if verified || purpose != "register" || method != "email" {return Err(invalid_challenge());}
    if user.get::<bool,_>("locked") {return Err(account_locked_response());}
    Ok((id,user,challenge))
}
#[derive(Deserialize)]
struct VerifyCodeRequest { challenge: String, code: String }
#[derive(Deserialize)]
struct ResendCodeRequest { challenge: String }
async fn verify_email_code(State(state): State<Arc<AppState>>, Json(req): Json<VerifyCodeRequest>) -> Response {
    finish_code(&state,req).await.unwrap_or_else(|r|r)
}
async fn finish_code(state:&AppState, req:VerifyCodeRequest)->Result<Response,Response>{
    if req.code.len()!=6 || !req.code.bytes().all(|b| b.is_ascii_digit()) {return Err(json_error(StatusCode::BAD_REQUEST,"Informe seis dígitos."));}
    if crate::twofa::challenge_hash(&req.challenge).is_none(){return Err(invalid_challenge());}
    let mut tx=state.pool.begin().await.map_err(auth_db_error)?;
    let (id,user,challenge)=lock_challenge(&mut tx,&req.challenge).await?;
    if challenge.get::<String,_>("purpose") != "register" { return Err(invalid_challenge()); }
    let valid=crate::twofa::check_code(&mut tx,&state.jwt_secret,id,"register",&req.code).await.map_err(auth_db_error)?;
    if !valid {
        crate::twofa::failure(&mut tx,id).await.map_err(auth_db_error)?;
        tx.commit().await.map_err(auth_db_error)?;
        return Err(json_error(StatusCode::UNAUTHORIZED,"Código incorreto, expirado ou já utilizado."));
    }
    sqlx::query("DELETE FROM auth_challenges WHERE user_id=$1").bind(id).execute(&mut *tx).await.map_err(auth_db_error)?;
    sqlx::query("UPDATE users SET email_verified_at=COALESCE(email_verified_at,NOW()),twofa_failures=0,twofa_locked_until=NULL WHERE id=$1")
        .bind(id).execute(&mut *tx).await.map_err(auth_db_error)?;
    let email:String=user.get("email");
    let token=sign_token_with_version(&state.jwt_secret,id,&email,user.get("token_version"),60*60*24*7).map_err(|_|json_error(StatusCode::INTERNAL_SERVER_ERROR,"Falha de sessão."))?;
    let avatar_key:Option<String>=user.get("avatar_storage_key");
    let response=AuthResponse{token,user_id:id,email,name:user.get("name"),bio:user.get("bio"),website:user.get("website"),avatar_url:avatar_url_for(id,avatar_key.as_deref())};
    tx.commit().await.map_err(auth_db_error)?;
    Ok(Json(response).into_response())
}
async fn resend_code(State(state):State<Arc<AppState>>,Json(req):Json<ResendCodeRequest>)->Response {
    async {
        if crate::twofa::challenge_hash(&req.challenge).is_none(){return Err(invalid_challenge());}
        let mut tx=state.pool.begin().await.map_err(auth_db_error)?;
        let (id,user,challenge)=lock_challenge(&mut tx,&req.challenge).await?;
        if challenge.get::<String,_>("method")!="email" {return Err(invalid_challenge());}
        let purpose:String=challenge.get("purpose"); let email:String=user.get("email");
        let code=crate::twofa::issue_code(&mut tx,&state.jwt_secret,id,&purpose).await.map_err(auth_db_error)?;
        tx.commit().await.map_err(auth_db_error)?;
        let Some(code)=code else {return Err(rate_limited(crate::twofa::RESEND_COOLDOWN_SECONDS as u64));};
        if let Err(e)=crate::mail::send_registration_code(&email,&code).await {
            tracing::warn!("Envio OTP falhou: {e}");
            return Err((StatusCode::BAD_GATEWAY,Json(serde_json::json!({"error":"Não foi possível enviar o código. Confira a configuração do remetente."}))).into_response());
        }
        Ok(Json(serde_json::json!({"sent":true})).into_response())
    }.await.unwrap_or_else(|r:Response|r)
}

async fn get_my_profile(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let user = match require_user(&state, &headers).await {
        Ok(u) => u,
        Err(resp) => return resp,
    };

    let row = sqlx::query(
        "SELECT id, email, name, bio, website, avatar_storage_key, created_at
         FROM users WHERE id = $1",
    )
    .bind(user.user_id)
    .fetch_optional(&state.pool)
    .await;

    let Ok(Some(row)) = row else {
        return json_error(StatusCode::NOT_FOUND, "Conta não encontrada.");
    };

    let user_id: Uuid = row.get("id");
    let avatar_key: Option<String> = row.get("avatar_storage_key");
    let created_at: chrono::DateTime<chrono::Utc> = row.get("created_at");

    Json(UserProfileResponse {
        user_id,
        email: row.get("email"),
        name: row.get("name"),
        bio: row.get("bio"),
        website: row.get("website"),
        avatar_url: avatar_url_for(user_id, avatar_key.as_deref()),
        created_at: created_at.to_rfc3339(),
    })
    .into_response()
}

async fn update_my_profile(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<UpdateProfileRequest>,
) -> Response {
    let user = match require_user(&state, &headers).await {
        Ok(u) => u,
        Err(resp) => return resp,
    };

    let name = match sanitize_profile_name(&req.name) {
        Ok(n) => n,
        Err(msg) => return json_error(StatusCode::BAD_REQUEST, msg),
    };
    let bio = match sanitize_profile_bio(&req.bio) {
        Ok(b) => b,
        Err(msg) => return json_error(StatusCode::BAD_REQUEST, msg),
    };
    let website = match sanitize_website_url(&req.website) {
        Ok(w) => w,
        Err(msg) => return json_error(StatusCode::BAD_REQUEST, msg),
    };

    let row = sqlx::query(
        "UPDATE users
         SET name = $1, bio = $2, website = $3, updated_at = NOW()
         WHERE id = $4
         RETURNING id, email, name, bio, website, avatar_storage_key, created_at",
    )
    .bind(&name)
    .bind(&bio)
    .bind(&website)
    .bind(user.user_id)
    .fetch_optional(&state.pool)
    .await;

    let Ok(Some(row)) = row else {
        return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Erro ao atualizar perfil.");
    };

    // Keep cached author_name in existing comments in sync with the new display name.
    let _ = sqlx::query("UPDATE report_comments SET author_name = $1 WHERE author_id = $2")
        .bind(&name)
        .bind(user.user_id)
        .execute(&state.pool)
        .await;

    let user_id: Uuid = row.get("id");
    let avatar_key: Option<String> = row.get("avatar_storage_key");
    let created_at: chrono::DateTime<chrono::Utc> = row.get("created_at");

    Json(UserProfileResponse {
        user_id,
        email: row.get("email"),
        name: row.get("name"),
        bio: row.get("bio"),
        website: row.get("website"),
        avatar_url: avatar_url_for(user_id, avatar_key.as_deref()),
        created_at: created_at.to_rfc3339(),
    })
    .into_response()
}

async fn upload_avatar(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Response {
    let user = match require_user(&state, &headers).await {
        Ok(u) => u,
        Err(resp) => return resp,
    };

    while let Ok(Some(field)) = multipart.next_field().await {
        let data = match field.bytes().await {
            Ok(b) => b,
            Err(_) => {
                return json_error(
                    StatusCode::BAD_REQUEST,
                    "Falha ao ler imagem (tamanho máximo permitido: 2 MB).",
                )
            }
        };

        if data.is_empty() || data.len() > MAX_AVATAR_BYTES {
            return json_error(
                StatusCode::BAD_REQUEST,
                "Envie uma imagem válida de até 2 MB (PNG, JPG, WebP ou GIF).",
            );
        }

        // Strict magic-byte verification — blocks SVG/HTML/JS disguised as raster image.
        let Some((safe_mime, safe_ext)) = detect_safe_avatar_image(&data) else {
            return json_error(
                StatusCode::BAD_REQUEST,
                "Formato de imagem não suportado. Envie um arquivo PNG, JPG, WebP ou GIF real.",
            );
        };

        let old_key: Option<String> =
            sqlx::query_scalar("SELECT avatar_storage_key FROM users WHERE id = $1")
                .bind(user.user_id)
                .fetch_optional(&state.pool)
                .await
                .ok()
                .flatten()
                .flatten();

        let asset_id = Uuid::new_v4();
        let new_key = match state
            .storage
            .save_avatar(&user.user_id.to_string(), &asset_id.to_string(), safe_ext, &data)
            .await
        {
            Ok(k) => k,
            Err(e) => {
                tracing::error!("Erro ao gravar avatar: {e}");
                return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Erro ao salvar foto de perfil.");
            }
        };

        let update = sqlx::query(
            "UPDATE users
             SET avatar_storage_key = $1, avatar_mime_type = $2, updated_at = NOW()
             WHERE id = $3",
        )
        .bind(&new_key)
        .bind(safe_mime)
        .bind(user.user_id)
        .execute(&state.pool)
        .await;

        if let Err(err) = update {
            tracing::error!("Erro ao registrar avatar no banco: {err}");
            let _ = state.storage.delete(&new_key).await;
            return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Erro ao salvar foto de perfil.");
        }

        if let Some(prev) = old_key {
            let _ = state.storage.delete(&prev).await;
        }

        return Json(serde_json::json!({
            "ok": true,
            "avatar_url": avatar_url_for(user.user_id, Some(&new_key)),
            "mime_type": safe_mime,
        }))
        .into_response();
    }

    json_error(StatusCode::BAD_REQUEST, "Nenhuma imagem enviada no formulário.")
}

async fn delete_avatar(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let user = match require_user(&state, &headers).await {
        Ok(u) => u,
        Err(resp) => return resp,
    };

    let old_key: Option<String> =
        sqlx::query_scalar("SELECT avatar_storage_key FROM users WHERE id = $1")
            .bind(user.user_id)
            .fetch_optional(&state.pool)
            .await
            .ok()
            .flatten()
            .flatten();

    let _ = sqlx::query(
        "UPDATE users
         SET avatar_storage_key = NULL, avatar_mime_type = NULL, updated_at = NOW()
         WHERE id = $1",
    )
    .bind(user.user_id)
    .execute(&state.pool)
    .await;

    if let Some(prev) = old_key {
        let _ = state.storage.delete(&prev).await;
    }

    Json(serde_json::json!({ "ok": true, "avatar_url": serde_json::Value::Null })).into_response()
}

async fn serve_user_avatar(
    State(state): State<Arc<AppState>>,
    Path(user_id): Path<Uuid>,
) -> Response {
    let row = sqlx::query("SELECT avatar_storage_key, avatar_mime_type FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&state.pool)
        .await;

    let Ok(Some(row)) = row else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let key: Option<String> = row.get("avatar_storage_key");
    let Some(storage_key) = key else {
        return StatusCode::NOT_FOUND.into_response();
    };

    let Ok(bytes) = state.storage.read_all(&storage_key).await else {
        return StatusCode::NOT_FOUND.into_response();
    };

    let Some((safe_mime, safe_ext)) = detect_safe_avatar_image(&bytes) else {
        return StatusCode::NOT_FOUND.into_response();
    };

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, safe_mime)
        .header(
            header::CONTENT_DISPOSITION,
            format!("inline; filename=\"avatar.{safe_ext}\""),
        )
        .header(
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; img-src 'self'; sandbox",
        )
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::CACHE_CONTROL, "public, max-age=300")
        .body(Body::from(bytes))
        .unwrap()
}

async fn change_password(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<ChangePasswordRequest>,
) -> Response {
    let user = match require_user(&state, &headers).await {
        Ok(u) => u,
        Err(resp) => return resp,
    };

    if let Err(wait) = check_auth_rate_limit(&state.auth_limiter, &headers, "password", &user.email) {
        return rate_limited(wait);
    }

    if req.new_password.chars().count() < MIN_PASSWORD_CHARS
        || req.new_password.len() > MAX_PASSWORD_BYTES
    {
        return json_error(
            StatusCode::BAD_REQUEST,
            "A nova senha deve ter entre 8 e 128 caracteres.",
        );
    }

    let row = sqlx::query("SELECT password_hash FROM users WHERE id = $1")
        .bind(user.user_id)
        .fetch_optional(&state.pool)
        .await;

    let Ok(Some(row)) = row else {
        return json_error(StatusCode::NOT_FOUND, "Conta não encontrada.");
    };
    let current_hash: String = row.get("password_hash");
    if !verify_password(&req.current_password, &current_hash) {
        return json_error(StatusCode::UNAUTHORIZED, "Senha atual incorreta.");
    }

    let new_hash = match hash_password(&req.new_password) {
        Ok(h) => h,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, e),
    };

    let updated_ver: Option<i32> = sqlx::query_scalar(
        "UPDATE users
         SET password_hash = $1, token_version = token_version + 1, updated_at = NOW()
         WHERE id = $2 AND token_version = $3
         RETURNING token_version",
    )
    .bind(&new_hash)
    .bind(user.user_id)
    .bind(user.token_version)
    .fetch_optional(&state.pool)
    .await
    .ok()
    .flatten();

    let Some(new_ver) = updated_ver else {
        return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Erro ao atualizar senha.");
    };

    let fresh_token = match sign_token_with_version(
        &state.jwt_secret,
        user.user_id,
        &user.email,
        new_ver,
        60 * 60 * 24 * 7,
    ) {
        Ok(t) => t,
        Err(_) => return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Erro ao renovar sessão."),
    };

    Json(serde_json::json!({
        "ok": true,
        "token": fresh_token,
        "message": "Senha atualizada e sessões anteriores revogadas com sucesso."
    }))
    .into_response()
}

async fn logout_all(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let user = match require_user(&state, &headers).await {
        Ok(u) => u,
        Err(resp) => return resp,
    };

    let result = sqlx::query(
        "UPDATE users SET token_version = token_version + 1, updated_at = NOW() WHERE id = $1",
    )
    .bind(user.user_id)
    .execute(&state.pool)
    .await;

    if let Err(e)=result { return auth_db_error(e); }
    Json(serde_json::json!({ "ok": true })).into_response()
}

async fn create_report(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<CreateReportRequest>,
) -> Response {
    let user = match require_user(&state, &headers).await {
        Ok(u) => u,
        Err(resp) => return resp,
    };
    if let Err(wait) = state.auth_limiter.record(&format!("report:{}", user.user_id), REPORTS_PER_WINDOW) {
        return rate_limited(wait);
    }

    if req.visibility == Visibility::Local {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Relatórios com visibilidade 'local' devem permanecer apenas no dispositivo/app e não são aceitos pelo servidor.",
        );
    }

    if req.allowed_emails.len() > 50
        || req.session.steps.len() > 500
        || req.session.logs.len() > 500
        || req.session.attachments.len() > 25
    {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Relatório excede os limites máximos de itens permitidos.",
        );
    }

    // Always redact on the server as defense-in-depth before storing in Neon.
    let mut clean_session = redact_session(&req.session);
    clean_session.visibility = req.visibility;

    let report_id = Uuid::new_v4();
    let share_token = generate_share_token();
    let title: String = clean_session.effective_title().chars().take(200).collect();
    let session_json = match serde_json::to_value(&clean_session) {
        Ok(v) => v,
        Err(_) => return json_error(StatusCode::BAD_REQUEST, "Formato JSON do relatório inválido."),
    };

    let insert = sqlx::query(
        "INSERT INTO reports (id, owner_id, title, visibility, share_token, session_json)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(report_id)
    .bind(user.user_id)
    .bind(&title)
    .bind(req.visibility.as_str())
    .bind(&share_token)
    .bind(&session_json)
    .execute(&state.pool)
    .await;

    if let Err(err) = insert {
        tracing::error!("Erro ao salvar relatório no banco: {err}");
        return json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Não foi possível salvar o relatório no momento.",
        );
    }

    for email in req
        .allowed_emails
        .iter()
        .map(|e| e.trim().to_lowercase())
        .filter(|e| is_valid_email_shape(e))
    {
        let _ = sqlx::query(
            "INSERT INTO report_access (report_id, email) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(report_id)
        .bind(&email)
        .execute(&state.pool)
        .await;
    }

    let viewer_url = format!(
        "{}/r/{report_id}",
        state.public_base_url.trim_end_matches('/')
    );

    (
        StatusCode::CREATED,
        Json(CreateReportResponse {
            id: report_id,
            visibility: req.visibility,
            viewer_url,
            share_token: if req.visibility == Visibility::Private {
                Some(share_token)
            } else {
                None
            },
        }),
    )
        .into_response()
}

// Match each term against visible report content. Never index the access policy or invite.
macro_rules! search_condition { () => { r#"
    AND NOT EXISTS (
        SELECT 1 FROM unnest($1::text[]) AS terms(term)
        WHERE translate(lower(concat_ws(' ', r.id::text, r.title, r.visibility,
            r.session_json->>'description', r.session_json->>'expected_result',
            r.session_json->>'actual_result', r.session_json->>'steps',
            r.session_json->>'logs', r.session_json->>'environment',
            (SELECT string_agg(m.filename, ' ') FROM media_assets m WHERE m.report_id = r.id),
            (SELECT string_agg(c.author_name || ' ' || c.body, ' ') FROM report_comments c WHERE c.report_id = r.id)
        )), 'áàãâäéèêëíìîïóòõôöúùûüçñ', 'aaaaaeeeeiiiiooooouuuucn')
        NOT LIKE translate(lower(term), 'áàãâäéèêëíìîïóòõôöúùûüçñ', 'aaaaaeeeeiiiiooooouuuucn') ESCAPE '\'
    )
    ORDER BY r.created_at DESC LIMIT 60
"# }; }

fn search_terms(query: ExploreQuery) -> Vec<String> {
    query.q.unwrap_or_default().split_whitespace().take(12)
        .map(|word| format!("%{}%", escape_like_pattern(word))).collect()
}

async fn list_my_reports(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<ExploreQuery>,
) -> Response {
    let user = match require_user(&state, &headers).await {
        Ok(u) => u,
        Err(resp) => return resp,
    };
    let sql = concat!(
        "SELECT r.id, r.title, r.visibility, r.created_at, (r.owner_id = $2) AS is_owner
         FROM reports r
         WHERE (r.owner_id = $2 OR EXISTS (
             SELECT 1 FROM report_access ra WHERE ra.report_id = r.id AND ra.email = $3
         )) ", search_condition!()
    );
    let rows = sqlx::query(sql)
        .bind(search_terms(query))
        .bind(user.user_id)
        .bind(&user.email)
        .fetch_all(&state.pool)
        .await;

    let Ok(rows) = rows else {
        return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Erro ao consultar relatórios.");
    };

    let items: Vec<_> = rows
        .into_iter()
        .map(|r| {
            let id: Uuid = r.get("id");
            let created_at: chrono::DateTime<chrono::Utc> = r.get("created_at");
            serde_json::json!({
                "id": id,
                "title": r.get::<String, _>("title"),
                "visibility": r.get::<String, _>("visibility"),
                "is_owner": r.get::<bool, _>("is_owner"),
                "viewer_url": format!("{}/r/{id}", state.public_base_url.trim_end_matches('/')),
                "created_at": created_at.to_rfc3339(),
            })
        })
        .collect();

    Json(serde_json::json!({ "reports": items })).into_response()
}

async fn list_public_reports(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ExploreQuery>,
) -> Response {
    let sql = concat!(
        "SELECT r.id, r.title, r.created_at,
                COALESCE(r.session_json->>'description', '') AS description,
                EXISTS(SELECT 1 FROM media_assets m WHERE m.report_id = r.id AND m.mime_type LIKE 'video/%') AS has_video,
                (SELECT COUNT(*) FROM media_assets m WHERE m.report_id = r.id) AS media_count,
                (SELECT COUNT(*) FROM report_comments c WHERE c.report_id = r.id) AS comment_count,
                EXISTS(SELECT 1 FROM report_comments c WHERE c.report_id = r.id AND c.is_solution = TRUE) AS has_solution
         FROM reports r WHERE r.visibility = 'public' ", search_condition!()
    );
    let rows = sqlx::query(sql)
        .bind(search_terms(query))
        .fetch_all(&state.pool)
        .await;

    let Ok(rows) = rows else {
        return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Erro ao buscar relatórios públicos.");
    };

    let items: Vec<_> = rows
        .into_iter()
        .map(|r| {
            let id: Uuid = r.get("id");
            let created_at: chrono::DateTime<chrono::Utc> = r.get("created_at");
            serde_json::json!({
                "id": id,
                "title": r.get::<String, _>("title"),
                "description": r.get::<String, _>("description"),
                "has_video": r.get::<bool, _>("has_video"),
                "media_count": r.get::<i64, _>("media_count"),
                "comment_count": r.get::<i64, _>("comment_count"),
                "has_solution": r.get::<bool, _>("has_solution"),
                "viewer_url": format!("/r/{id}"),
                "created_at": created_at.to_rfc3339(),
            })
        })
        .collect();

    Json(serde_json::json!({ "reports": items })).into_response()
}

async fn list_comments(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(report_id): Path<Uuid>,
    Query(query): Query<InviteQuery>,
) -> Response {
    let requester = optional_user(&state, &headers).await;
    let loaded = match load_and_authorize(&state, report_id, requester.as_ref(), query.invite.as_deref()).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };

    let rows = sqlx::query(
        "SELECT c.id, c.report_id, c.author_id,
                COALESCE(u.name, c.author_name) AS author_name,
                COALESCE(u.bio, '') AS author_bio,
                COALESCE(u.website, '') AS author_website,
                u.avatar_storage_key AS author_avatar_key,
                c.body, c.video_timestamp_sec, c.is_solution, c.created_at, c.ai_model, c.ai_question
         FROM report_comments c
         LEFT JOIN users u ON u.id = c.author_id
         WHERE c.report_id = $1
         ORDER BY c.is_solution DESC, c.created_at ASC",
    )
    .bind(report_id)
    .fetch_all(&state.pool)
    .await;

    let Ok(rows) = rows else {
        return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Erro ao carregar comentários.");
    };

    let viewer_id = requester.as_ref().map(|u| u.user_id);
    let is_owner = viewer_id == Some(loaded.owner_id);

    let comments: Vec<CommentResponse> = rows
        .into_iter()
        .map(|row| {
            let author_id: Uuid = row.get("author_id");
            let author_avatar_key: Option<String> = row.get("author_avatar_key");
            let created_at: chrono::DateTime<chrono::Utc> = row.get("created_at");
            let ai_model: Option<String> = row.get("ai_model");
            let is_ai = ai_model.is_some();
            CommentResponse {
                id: row.get("id"),
                report_id: row.get("report_id"),
                author_id,
                author_name: if is_ai { "BugBrief IA".into() } else { row.get("author_name") },
                author_avatar_url: if is_ai { None } else { avatar_url_for(author_id, author_avatar_key.as_deref()) },
                author_website: if is_ai { String::new() } else { row.get("author_website") },
                author_bio: if is_ai { String::new() } else { row.get("author_bio") },
                ai_model,
                ai_question: row.get("ai_question"),
                body: row.get("body"),
                video_timestamp_sec: row.get("video_timestamp_sec"),
                is_solution: row.get("is_solution"),
                can_delete: is_owner || viewer_id == Some(author_id),
                can_mark_solution: is_owner,
                created_at: created_at.to_rfc3339(),
            }
        })
        .collect();

    Json(serde_json::json!({ "comments": comments })).into_response()
}

async fn create_comment(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(report_id): Path<Uuid>,
    Query(query): Query<InviteQuery>,
    Json(req): Json<CreateCommentRequest>,
) -> Response {
    let user = match require_user(&state, &headers).await {
        Ok(u) => u,
        Err(resp) => return resp,
    };
    if let Err(wait) = state.auth_limiter.record(&format!("comment:{}", user.user_id), COMMENTS_PER_WINDOW) {
        return rate_limited(wait);
    }

    let loaded = match load_and_authorize(&state, report_id, Some(&user), query.invite.as_deref()).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };

    let trimmed = req.body.trim();
    if trimmed.is_empty() {
        return json_error(StatusCode::BAD_REQUEST, "Escreva um comentário antes de enviar.");
    }
    if trimmed.chars().count() > 4000 {
        return json_error(StatusCode::BAD_REQUEST, "Comentário excede o limite de 4000 caracteres.");
    }

    // Automatic redaction so community commenters never leak tokens/passwords either.
    let clean_body = redact_text(trimmed);
    let ts_sec = req.video_timestamp_sec.filter(|&s| (0..=86_400).contains(&s));

    let author_row = sqlx::query("SELECT name, bio, website, avatar_storage_key FROM users WHERE id = $1")
        .bind(user.user_id)
        .fetch_optional(&state.pool)
        .await
        .ok()
        .flatten();

    let (author_name, author_bio, author_website, author_avatar_url) = match author_row {
        Some(r) => {
            let key: Option<String> = r.get("avatar_storage_key");
            (
                r.get::<String, _>("name"),
                r.get::<String, _>("bio"),
                r.get::<String, _>("website"),
                avatar_url_for(user.user_id, key.as_deref()),
            )
        }
        None => (user.email.clone(), String::new(), String::new(), None),
    };

    let comment_id = Uuid::new_v4();
    let res = sqlx::query(
        "INSERT INTO report_comments (id, report_id, author_id, author_name, body, video_timestamp_sec)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING created_at",
    )
    .bind(comment_id)
    .bind(report_id)
    .bind(user.user_id)
    .bind(&author_name)
    .bind(&clean_body)
    .bind(ts_sec)
    .fetch_one(&state.pool)
    .await;

    let Ok(row) = res else {
        return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Erro ao salvar comentário.");
    };

    let created_at: chrono::DateTime<chrono::Utc> = row.get("created_at");
    let is_owner = user.user_id == loaded.owner_id;

    (
        StatusCode::CREATED,
        Json(CommentResponse {
            id: comment_id,
            report_id,
            author_id: user.user_id,
            author_name,
            author_avatar_url,
            author_website,
            author_bio,
            ai_model: None,
            ai_question: None,
            body: clean_body,
            video_timestamp_sec: ts_sec,
            is_solution: false,
            can_delete: true,
            can_mark_solution: is_owner,
            created_at: created_at.to_rfc3339(),
        }),
    )
        .into_response()
}

async fn toggle_comment_solution(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((report_id, comment_id)): Path<(Uuid, Uuid)>,
) -> Response {
    let user = match require_user(&state, &headers).await {
        Ok(u) => u,
        Err(resp) => return resp,
    };

    let owner_id: Option<Uuid> = sqlx::query_scalar("SELECT owner_id FROM reports WHERE id = $1")
        .bind(report_id)
        .fetch_optional(&state.pool)
        .await
        .ok()
        .flatten();

    if owner_id != Some(user.user_id) {
        return json_error(
            StatusCode::FORBIDDEN,
            "Apenas o criador do relatório pode marcar um comentário como solução.",
        );
    }

    let updated: Option<bool> = sqlx::query_scalar(
        "UPDATE report_comments SET is_solution = NOT is_solution
         WHERE id = $1 AND report_id = $2
         RETURNING is_solution",
    )
    .bind(comment_id)
    .bind(report_id)
    .fetch_optional(&state.pool)
    .await
    .ok()
    .flatten();

    match updated {
        Some(is_solution) => Json(serde_json::json!({ "ok": true, "is_solution": is_solution })).into_response(),
        None => json_error(StatusCode::NOT_FOUND, "Comentário não encontrado."),
    }
}

/// Exclui um relatório publicado. Somente o criador pode excluir.
/// Comentários, acessos e registros de mídia saem em cascata pelas chaves estrangeiras;
/// os arquivos de mídia são removidos do disco em seguida.
async fn delete_report(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(report_id): Path<Uuid>,
) -> Response {
    let user = match require_user(&state, &headers).await {
        Ok(u) => u,
        Err(resp) => return resp,
    };

    let owner_id: Option<Uuid> =
        sqlx::query_scalar("SELECT owner_id FROM reports WHERE id = $1")
            .bind(report_id)
            .fetch_optional(&state.pool)
            .await
            .ok()
            .flatten();

    let Some(owner_id) = owner_id else {
        return json_error(StatusCode::NOT_FOUND, "Relatório não encontrado.");
    };
    if owner_id != user.user_id {
        return json_error(
            StatusCode::FORBIDDEN,
            "Apenas o criador do relatório pode excluí-lo.",
        );
    }

    let media_keys: Vec<String> =
        sqlx::query_scalar("SELECT storage_key FROM media_assets WHERE report_id = $1")
            .bind(report_id)
            .fetch_all(&state.pool)
            .await
            .unwrap_or_default();

    let deleted = sqlx::query("DELETE FROM reports WHERE id = $1 AND owner_id = $2")
        .bind(report_id)
        .bind(user.user_id)
        .execute(&state.pool)
        .await;
    if deleted.is_err() {
        return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Erro ao excluir relatório.");
    }

    for key in media_keys {
        let _ = state.storage.delete(&key).await;
    }

    Json(serde_json::json!({ "ok": true })).into_response()
}

async fn delete_comment(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((report_id, comment_id)): Path<(Uuid, Uuid)>,
) -> Response {
    let user = match require_user(&state, &headers).await {
        Ok(u) => u,
        Err(resp) => return resp,
    };

    let row = sqlx::query(
        "SELECT c.author_id, r.owner_id
         FROM report_comments c
         JOIN reports r ON r.id = c.report_id
         WHERE c.id = $1 AND c.report_id = $2",
    )
    .bind(comment_id)
    .bind(report_id)
    .fetch_optional(&state.pool)
    .await;

    let Ok(Some(row)) = row else {
        return json_error(StatusCode::NOT_FOUND, "Comentário não encontrado.");
    };

    let author_id: Uuid = row.get("author_id");
    let owner_id: Uuid = row.get("owner_id");
    if user.user_id != author_id && user.user_id != owner_id {
        return json_error(
            StatusCode::FORBIDDEN,
            "Apenas o autor do comentário ou o criador do relatório pode excluí-lo.",
        );
    }

    let _ = sqlx::query("DELETE FROM report_comments WHERE id = $1 AND report_id = $2")
        .bind(comment_id)
        .bind(report_id)
        .execute(&state.pool)
        .await;

    Json(serde_json::json!({ "ok": true })).into_response()
}

async fn get_report(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(report_id): Path<Uuid>,
    Query(query): Query<InviteQuery>,
) -> Response {
    let requester = optional_user(&state, &headers).await;
    let loaded = match load_and_authorize(&state, report_id, requester.as_ref(), query.invite.as_deref()).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };

    let media_rows = sqlx::query(
        "SELECT id, filename, mime_type, size_bytes FROM media_assets WHERE report_id = $1 ORDER BY created_at ASC",
    )
    .bind(report_id)
    .fetch_all(&state.pool)
    .await
    .unwrap_or_default();

    let invite_suffix = query
        .invite
        .as_deref()
        .map(|tok| {
            let encoded: String =
                percent_encoding::utf8_percent_encode(tok, percent_encoding::NON_ALPHANUMERIC)
                    .to_string();
            format!("?invite={encoded}")
        })
        .unwrap_or_default();

    let media: Vec<MediaItemResponse> = media_rows
        .into_iter()
        .map(|row| {
            let asset_id: Uuid = row.get("id");
            let filename: String = row.get("filename");
            let stored_mime: String = row.get("mime_type");
            MediaItemResponse {
                id: asset_id,
                mime_type: sanitize_media_mime(&stored_mime, &filename),
                filename,
                size_bytes: row.get("size_bytes"),
                stream_url: format!("/api/reports/{report_id}/media/{asset_id}{invite_suffix}"),
            }
        })
        .collect();

    let markdown = render_markdown(&loaded.session);

    Json(ReportResponse {
        id: report_id,
        title: loaded.title,
        visibility: loaded.visibility,
        owner_id: loaded.owner_id,
        allowed_emails: if requester.as_ref().is_some_and(|u| u.user_id == loaded.owner_id) {
            loaded.allowed_emails
        } else {
            Vec::new()
        },
        session: loaded.session,
        markdown,
        media,
        created_at: loaded.created_at,
    })
    .into_response()
}

async fn update_report_access(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(report_id): Path<Uuid>,
    Json(req): Json<UpdateAccessRequest>,
) -> Response {
    let user = match require_user(&state, &headers).await {
        Ok(u) => u,
        Err(resp) => return resp,
    };

    if req.allowed_emails.len() > 50 {
        return json_error(StatusCode::BAD_REQUEST, "Limite máximo de 50 e-mails autorizados por relatório.");
    }

    let row = sqlx::query("SELECT owner_id FROM reports WHERE id = $1")
        .bind(report_id)
        .fetch_optional(&state.pool)
        .await;

    let Ok(Some(row)) = row else {
        return json_error(StatusCode::NOT_FOUND, "Relatório não encontrado.");
    };
    let owner_id: Uuid = row.get("owner_id");
    if owner_id != user.user_id {
        return json_error(StatusCode::FORBIDDEN, "Apenas o criador do relatório pode alterar o acesso.");
    }

    if let Some(vis) = req.visibility {
        if vis == Visibility::Local {
            return json_error(
                StatusCode::BAD_REQUEST,
                "Não é possível alterar um relatório já hospedado para 'local'. Exclua-o se desejar removê-lo do servidor.",
            );
        }
        let _ = sqlx::query("UPDATE reports SET visibility = $1, updated_at = NOW() WHERE id = $2")
            .bind(vis.as_str())
            .bind(report_id)
            .execute(&state.pool)
            .await;
    }

    let _ = sqlx::query("DELETE FROM report_access WHERE report_id = $1")
        .bind(report_id)
        .execute(&state.pool)
        .await;

    let clean_emails: Vec<String> = req
        .allowed_emails
        .into_iter()
        .map(|e| e.trim().to_lowercase())
        .filter(|e| is_valid_email_shape(e))
        .collect();

    for email in &clean_emails {
        let _ = sqlx::query(
            "INSERT INTO report_access (report_id, email) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(report_id)
        .bind(email)
        .execute(&state.pool)
        .await;
    }

    Json(serde_json::json!({
        "ok": true,
        "report_id": report_id,
        "allowed_emails": clean_emails,
    }))
    .into_response()
}

async fn upload_media(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(report_id): Path<Uuid>,
    mut multipart: Multipart,
) -> Response {
    let user = match require_user(&state, &headers).await {
        Ok(u) => u,
        Err(resp) => return resp,
    };

    let row = sqlx::query("SELECT owner_id FROM reports WHERE id = $1")
        .bind(report_id)
        .fetch_optional(&state.pool)
        .await;

    let Ok(Some(row)) = row else {
        return json_error(StatusCode::NOT_FOUND, "Relatório não encontrado.");
    };
    let owner_id: Uuid = row.get("owner_id");
    if owner_id != user.user_id {
        return json_error(StatusCode::FORBIDDEN, "Apenas o criador pode enviar vídeos ou anexos.");
    }

    while let Ok(Some(field)) = multipart.next_field().await {
        let raw_filename = field
            .file_name()
            .map(str::to_string)
            .unwrap_or_else(|| "video.webm".to_string());
        let filename = sanitize_disposition_filename(&raw_filename);
        let raw_mime = field.content_type().unwrap_or("");
        let mime_type = sanitize_media_mime(raw_mime, &filename);

        let data = match field.bytes().await {
            Ok(b) => b,
            Err(_) => return json_error(StatusCode::BAD_REQUEST, "Falha ao ler o arquivo enviado (verifique o tamanho máximo)."),
        };

        if data.is_empty() {
            return json_error(StatusCode::BAD_REQUEST, "O arquivo enviado está vazio.");
        }

        let asset_id = Uuid::new_v4();
        let storage_key = match state
            .storage
            .save(&report_id.to_string(), &asset_id.to_string(), &filename, &data)
            .await
        {
            Ok(k) => k,
            Err(e) => {
                tracing::error!("Erro de storage ao salvar mídia: {e}");
                return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Erro ao armazenar arquivo de mídia.");
            }
        };

        let insert = sqlx::query(
            "INSERT INTO media_assets (id, report_id, filename, mime_type, size_bytes, storage_backend, storage_key)
             VALUES ($1, $2, $3, $4, $5, 'local_disk', $6)",
        )
        .bind(asset_id)
        .bind(report_id)
        .bind(&filename)
        .bind(&mime_type)
        .bind(data.len() as i64)
        .bind(&storage_key)
        .execute(&state.pool)
        .await;

        if let Err(err) = insert {
            tracing::error!("Erro ao registrar mídia no banco: {err}");
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Erro ao registrar mídia no banco de dados.",
            );
        }

        return (
            StatusCode::CREATED,
            Json(MediaItemResponse {
                id: asset_id,
                filename,
                mime_type,
                size_bytes: data.len() as i64,
                stream_url: format!("/api/reports/{report_id}/media/{asset_id}"),
            }),
        )
            .into_response();
    }

    json_error(StatusCode::BAD_REQUEST, "Nenhum arquivo encontrado no formulário multipart.")
}

async fn stream_media(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((report_id, asset_id)): Path<(Uuid, Uuid)>,
    Query(query): Query<InviteQuery>,
) -> Response {
    let requester = optional_user(&state, &headers).await;
    if let Err(resp) = load_and_authorize(&state, report_id, requester.as_ref(), query.invite.as_deref()).await {
        return resp;
    }

    let row = sqlx::query(
        "SELECT filename, mime_type, size_bytes, storage_key FROM media_assets WHERE id = $1 AND report_id = $2",
    )
    .bind(asset_id)
    .bind(report_id)
    .fetch_optional(&state.pool)
    .await;

    let Ok(Some(row)) = row else {
        return json_error(StatusCode::NOT_FOUND, "Arquivo de mídia não encontrado.");
    };

    let raw_filename: String = row.get("filename");
    let raw_mime: String = row.get("mime_type");
    let safe_filename = sanitize_disposition_filename(&raw_filename);
    let safe_mime = sanitize_media_mime(&raw_mime, &safe_filename);
    let disposition = if safe_mime == "application/octet-stream" {
        format!("attachment; filename=\"{safe_filename}\"")
    } else {
        format!("inline; filename=\"{safe_filename}\"")
    };
    let media_csp = "default-src 'none'; media-src 'self'; img-src 'self'; sandbox";

    let size_bytes: i64 = row.get("size_bytes");
    let storage_key: String = row.get("storage_key");
    let total = size_bytes.max(0) as u64;

    // Support HTTP Range requests so HTML5 `<video>` seeks smoothly on desktop and mobile.
    if let Some(range_hdr) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
        if let Some((start, end)) = parse_byte_range(range_hdr, total) {
            if let Ok(chunk) = state.storage.read_range(&storage_key, start, end).await {
                let content_range = format!("bytes {start}-{end}/{total}");
                return Response::builder()
                    .status(StatusCode::PARTIAL_CONTENT)
                    .header(header::CONTENT_TYPE, &safe_mime)
                    .header(header::CONTENT_DISPOSITION, &disposition)
                    .header(header::CONTENT_SECURITY_POLICY, media_csp)
                    .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
                    .header(header::ACCEPT_RANGES, "bytes")
                    .header(header::CONTENT_RANGE, content_range)
                    .header(header::CONTENT_LENGTH, chunk.len())
                    .body(Body::from(chunk))
                    .unwrap();
            }
        }
    }

    match state.storage.read_all(&storage_key).await {
        Ok(bytes) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, &safe_mime)
            .header(header::CONTENT_DISPOSITION, &disposition)
            .header(header::CONTENT_SECURITY_POLICY, media_csp)
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::CONTENT_LENGTH, bytes.len())
            .body(Body::from(bytes))
            .unwrap(),
        Err(_) => json_error(StatusCode::NOT_FOUND, "Arquivo de mídia não encontrado."),
    }
}

struct LoadedReport {
    title: String,
    visibility: Visibility,
    owner_id: Uuid,
    allowed_emails: Vec<String>,
    session: BugSession,
    created_at: String,
}

async fn load_and_authorize(
    state: &AppState,
    report_id: Uuid,
    requester: Option<&Requester>,
    invite: Option<&str>,
) -> Result<LoadedReport, Response> {
    let row = sqlx::query(
        "SELECT owner_id, title, visibility, share_token, session_json, created_at
         FROM reports WHERE id = $1",
    )
    .bind(report_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| {
        tracing::error!("Erro de banco ao carregar relatório {report_id}: {e}");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "Erro interno ao carregar relatório.")
    })?;

    let Some(row) = row else {
        return Err(json_error(StatusCode::NOT_FOUND, "Relatório não encontrado."));
    };

    let owner_id: Uuid = row.get("owner_id");
    let title: String = row.get("title");
    let vis_str: String = row.get("visibility");
    let share_token: String = row.get("share_token");
    let session_json: serde_json::Value = row.get("session_json");
    let created_at: chrono::DateTime<chrono::Utc> = row.get("created_at");

    let visibility = match vis_str.as_str() {
        "public" => Visibility::Public,
        "private" => Visibility::Private,
        _ => Visibility::Local,
    };

    let allowed_rows = sqlx::query("SELECT email FROM report_access WHERE report_id = $1")
        .bind(report_id)
        .fetch_all(&state.pool)
        .await
        .unwrap_or_default();

    let allowed_emails: Vec<String> = allowed_rows
        .into_iter()
        .map(|r| r.get::<String, _>("email"))
        .collect();

    if !can_view_report(
        visibility,
        owner_id,
        &allowed_emails,
        &share_token,
        requester,
        invite,
    ) {
        return Err(json_error(
            StatusCode::FORBIDDEN,
            "Acesso restrito. Faça login com uma conta autorizada ou use um link de convite válido.",
        ));
    }

    let session: BugSession = serde_json::from_value(session_json).map_err(|e| {
        tracing::error!("Sessão JSON inválida no banco ({report_id}): {e}");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "Dados do relatório inválidos.")
    })?;

    Ok(LoadedReport {
        title,
        visibility,
        owner_id,
        allowed_emails,
        session,
        created_at: created_at.to_rfc3339(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Explicit, isolated PostgreSQL only. Never loads the real project .env.
    #[tokio::test]
    #[ignore = "requires disposable PostgreSQL via BUGBRIEF_TEST_DATABASE_URL"]
    async fn password_login_postgres_integration() {
        let url=std::env::var("BUGBRIEF_TEST_DATABASE_URL").expect("use disposable test database");
        let pool=sqlx::postgres::PgPoolOptions::new().max_connections(5).connect(&url).await.unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        let state=Arc::new(AppState::new(pool.clone(),LocalMediaStorage::new("./target/auth-test-media"),crate::auth::generate_csprng_secret(),"http://localhost".into(),1024));
        let id=Uuid::new_v4(); let email=format!("{id}@example.invalid"); let password="valid-test-password";
        sqlx::query("INSERT INTO users(id,email,name,password_hash,email_verified_at) VALUES($1,$2,'Test',$3,NOW())")
            .bind(id).bind(&email).bind(hash_password(password).unwrap()).execute(&pool).await.unwrap();
        async fn json(r:Response)->(StatusCode,serde_json::Value){
            let status=r.status();
            let bytes=axum::body::to_bytes(r.into_body(),65536).await.unwrap();
            (status,serde_json::from_slice(&bytes).unwrap())
        }
        let wrong=login(State(state.clone()),HeaderMap::new(),Json(LoginRequest{email:email.clone(),password:"wrong-password".into()})).await;
        assert_eq!(wrong.status(),StatusCode::UNAUTHORIZED);
        let (status,data)=json(login(State(state.clone()),HeaderMap::new(),Json(LoginRequest{email:email.clone(),password:password.into()})).await).await;
        assert_eq!(status,StatusCode::OK);
        assert!(data.get("challenge").is_none());
        assert_eq!(data["email"], email);
        let mut headers=HeaderMap::new();
        headers.insert(header::AUTHORIZATION,HeaderValue::from_str(&format!("Bearer {}",data["token"].as_str().unwrap())).unwrap());
        assert!(verify_active_requester(&state,&headers).await.is_some());
        let count:i64=sqlx::query_scalar("SELECT COUNT(*) FROM auth_challenges WHERE user_id=$1").bind(id).fetch_one(&pool).await.unwrap();
        assert_eq!(count,0);
        sqlx::query("DELETE FROM users WHERE id=$1").bind(id).execute(&pool).await.unwrap();
        // Unconfirmed email ownership must not be treated as verified.
        let id=Uuid::new_v4(); let email=format!("{id}@example.invalid");
        sqlx::query("INSERT INTO users(id,email,name,password_hash) VALUES($1,$2,'Test',$3)")
            .bind(id).bind(&email).bind(hash_password(password).unwrap()).execute(&pool).await.unwrap();
        let mut tx=pool.begin().await.unwrap();
        let code=crate::twofa::issue_code(&mut tx,&state.jwt_secret,id,"register").await.unwrap().unwrap();
        tx.commit().await.unwrap();
        let (status,data)=json(login(State(state.clone()),HeaderMap::new(),Json(LoginRequest{email:email.clone(),password:password.into()})).await).await;
        assert_eq!(status,StatusCode::ACCEPTED);
        assert_eq!(data["verification_required"],true);
        assert!(data.get("token").is_none());
        let challenge=data["challenge"].as_str().unwrap().to_owned();
        let (status,data)=json(finish_code(&state,VerifyCodeRequest{challenge,code}).await.unwrap()).await;
        assert_eq!(status,StatusCode::OK);
        assert!(crate::auth::verify_token(&state.jwt_secret,data["token"].as_str().unwrap()).is_some());
        let (status,data)=json(login(State(state.clone()),HeaderMap::new(),Json(LoginRequest{email:email.clone(),password:password.into()})).await).await;
        assert_eq!(status,StatusCode::OK);
        assert!(data.get("challenge").is_none());
        sqlx::query("DELETE FROM users WHERE id=$1").bind(id).execute(&pool).await.unwrap();
    }
    #[test]
    fn session_configuration_requires_private_values() {
        use crate::auth::{generate_csprng_secret, valid_session_secret};
        assert!(valid_session_secret(&generate_csprng_secret()));
        assert!(!valid_session_secret("troque-por-um-segredo-aleatorio-forte"));
        assert!(!valid_session_secret("  "));
    }

    #[test]
    fn otp_endpoints_require_a_password_proven_challenge() {
        assert!(serde_json::from_value::<VerifyCodeRequest>(serde_json::json!({"email":"test@example.invalid","code":"123456"})).is_err());
        assert!(serde_json::from_value::<ResendCodeRequest>(serde_json::json!({"email":"test@example.invalid","purpose":"login"})).is_err());
    }
    #[tokio::test]
    async fn ai_requires_authentication_before_provider_call() {
        let pool=sqlx::postgres::PgPoolOptions::new().connect_lazy("postgresql://test:test@127.0.0.1:1/test").unwrap();
        let state=Arc::new(AppState::new(pool,LocalMediaStorage::new("./target/ai-test-media"),crate::auth::generate_csprng_secret(),"http://localhost".into(),1024));
        let request=serde_json::from_value(serde_json::json!({"question":"help"})).unwrap();
        let response=ai_chat(State(state),HeaderMap::new(),Path(Uuid::new_v4()),Query(InviteQuery{invite:None}),Json(request)).await;
        assert_eq!(response.status(),StatusCode::UNAUTHORIZED);
    }

    #[test]
    fn ai_assets_appear_only_in_report_comments() {
        for html in [app_html(),explore_html()] {
            assert!(!html.contains("data-ai-open"));
            assert!(!html.contains("call-report-ai"));
        }
        let html=viewer_html(&Uuid::new_v4().to_string());
        assert!(html.contains("call-report-ai"));
        assert!(html.contains("/comments/ai"));
        assert!(!html.contains(".bb-ai-dialog"));
        assert!(!html.contains("OPENROUTER_API_KEY"));
    }

    #[tokio::test]
    async fn ui_scripts_match_each_response_policy() {
        let mut nonces = std::collections::HashSet::new();
        for response in [
            app_page().await,
            app_page().await,
            explore_page().await,
            report_viewer_page(Path(Uuid::new_v4().to_string())).await,
            not_found("/missing".parse().unwrap()).await,
        ] {
            let policy = response.headers()[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
            let nonce = policy.split("script-src 'nonce-").nth(1).unwrap().split('\'').next().unwrap().to_owned();
            assert!(nonces.insert(nonce.clone()));
            let bytes = axum::body::to_bytes(response.into_body(), 2 * 1024 * 1024).await.unwrap();
            let html = std::str::from_utf8(&bytes).unwrap();
            let count = html.matches("<script").count();
            assert!(count > 0);
            assert_eq!(html.matches(&format!(r#"<script nonce="{nonce}">"#)).count(), count);
        }
    }

    #[tokio::test]
    async fn internal_errors_return_a_generic_message() {
        let response = json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal detail");
        let bytes = axum::body::to_bytes(response.into_body(), 1024).await.unwrap();
        let payload: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(payload["error"], "Erro interno do servidor.");
    }

    #[test]
    fn blocks_xss_mime_types_on_media_uploads() {
        assert_eq!(
            sanitize_media_mime("text/html; charset=utf-8", "exploit.html"),
            "application/octet-stream"
        );
        assert_eq!(
            sanitize_media_mime("image/svg+xml", "xss.svg"),
            "application/octet-stream"
        );
        assert_eq!(
            sanitize_media_mime("application/javascript", "payload.js"),
            "application/octet-stream"
        );
        assert_eq!(
            sanitize_media_mime("video/webm; codecs=vp9", "bug.webm"),
            "video/webm"
        );
        assert_eq!(
            sanitize_media_mime("image/png", "shot.png"),
            "image/png"
        );
    }

    #[test]
    fn sanitizes_header_filenames_and_like_wildcards() {
        assert_eq!(
            sanitize_disposition_filename("../../evil\"\r\nSet-Cookie: a=b.mp4"),
            "evilSet-Cookieab.mp4"
        );
        assert_eq!(escape_like_pattern("100%_bug\\test"), r"100\%\_bug\\test");
    }

    #[test]
    fn rate_limits_excessive_auth_attempts() {
        let limiter = AuthRateLimiter::default();
        for _ in 0..AUTH_MAX_ATTEMPTS_PER_WINDOW {
            assert!(limiter.check_and_record("127.0.0.1:user@test.com"));
        }
        assert!(!limiter.check_and_record("127.0.0.1:user@test.com"));
        assert!(limiter.check_and_record("127.0.0.1:other@test.com"));
    }

    #[test]
    fn avatar_magic_bytes_block_svg_html_and_spoofed_files() {
        assert_eq!(
            detect_safe_avatar_image(b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR"),
            Some(("image/png", "png"))
        );
        assert_eq!(
            detect_safe_avatar_image(&[0xFF, 0xD8, 0xFF, 0xE0, 0x00]),
            Some(("image/jpeg", "jpg"))
        );
        assert_eq!(
            detect_safe_avatar_image(b"GIF89a\x01\x00"),
            Some(("image/gif", "gif"))
        );
        assert_eq!(
            detect_safe_avatar_image(b"RIFF\x10\x00\x00\x00WEBP"),
            Some(("image/webp", "webp"))
        );
        // Must reject SVG XSS, HTML scripts, and polyglot headers
        assert_eq!(detect_safe_avatar_image(b"<svg onload=alert(1)>"), None);
        assert_eq!(detect_safe_avatar_image(b"<!doctype html><script>alert(1)</script>"), None);
        assert_eq!(detect_safe_avatar_image(b"#!/bin/sh\nrm -rf /"), None);
    }

    #[test]
    fn website_and_profile_sanitizers_block_xss_and_redact_secrets() {
        assert_eq!(sanitize_website_url("").unwrap(), "");
        assert_eq!(
            sanitize_website_url("https://bugbrief.pages.dev/sobre").unwrap(),
            "https://bugbrief.pages.dev/sobre"
        );
        assert!(sanitize_website_url("javascript:alert(1)").is_err());
        assert!(sanitize_website_url("data:text/html,<script>alert(1)</script>").is_err());
        assert!(sanitize_website_url("https://user:pass@evil.com").is_err());
        assert!(sanitize_website_url("ftp://files.exemplo.com").is_err());
        assert!(sanitize_website_url("https://site com espaco.com").is_err());

        let bio = sanitize_profile_bio("Dev Rust | token=ghp_1234567890abcdefghij123456").unwrap();
        assert!(!bio.contains("ghp_1234567890"));
        assert!(sanitize_profile_name("   \r\n  ").is_err());
        assert_eq!(sanitize_profile_name("Ana\nSilva").unwrap(), "AnaSilva");
    }

    #[test]
    fn rate_limit_cannot_be_bypassed_by_spoofing_x_forwarded_for() {
        let limiter = AuthRateLimiter::default();
        for i in 0..AUTH_MAX_ATTEMPTS_PER_WINDOW {
            let mut headers = HeaderMap::new();
            headers.insert(
                "x-forwarded-for",
                HeaderValue::from_str(&format!("10.0.0.{i}")).unwrap(),
            );
            assert!(check_auth_rate_limit(&limiter, &headers, "login", "victim@corp.com").is_ok());
        }
        let mut spoofed = HeaderMap::new();
        spoofed.insert("x-forwarded-for", HeaderValue::from_static("203.0.113.99"));
        assert!(check_auth_rate_limit(&limiter, &spoofed, "login", "victim@corp.com").is_err());
    }

    #[test]
    fn search_treats_wildcards_as_literal_text() {
        let query = ExploreQuery { q: Some("  botão   100%_ok ".to_owned()) };
        assert_eq!(search_terms(query), vec!["%botão%", r"%100\%\_ok%"]);
        assert!(search_terms(ExploreQuery { q: None }).is_empty());
    }

    #[test]
    fn limited_requests_return_remaining_time_and_recover() {
        let limiter = AuthRateLimiter::default();
        let key = "comment:test";
        assert_eq!(limiter.record(key, 1), Ok(()));
        let wait = limiter.record(key, 1).unwrap_err();
        assert!((1..=60).contains(&wait));
        let response = rate_limited(wait);
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(response.headers()[header::RETRY_AFTER], wait.to_string());
        limiter.buckets.lock().unwrap().get_mut(key).unwrap()[0] -= RATE_WINDOW;
        assert_eq!(limiter.record(key, 1), Ok(()));
    }

    #[tokio::test]
    async fn missing_pages_and_api_routes_have_distinct_responses() {
        for (path, mime) in [("/missing", "text/html"), ("/api/missing", "application/json")] {
            let response = not_found(path.parse().unwrap()).await;
            assert_eq!(response.status(), StatusCode::NOT_FOUND);
            assert!(response.headers()[header::CONTENT_TYPE].to_str().unwrap().starts_with(mime));
        }
    }
}
