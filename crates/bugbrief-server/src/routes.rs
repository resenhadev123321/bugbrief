use crate::access::{can_view_report, Requester};
use crate::auth::{
    extract_bearer_requester, generate_share_token, hash_password, sign_token,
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
    routing::{delete, get, post},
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

const AUTH_RATE_WINDOW: Duration = Duration::from_secs(60);
const AUTH_MAX_ATTEMPTS_PER_WINDOW: usize = 10;
const JSON_BODY_LIMIT_BYTES: usize = 2 * 1024 * 1024; // 2 MiB max for JSON endpoints

#[derive(Default)]
pub struct AuthRateLimiter {
    buckets: Mutex<HashMap<String, Vec<Instant>>>,
}

impl AuthRateLimiter {
    pub fn check_and_record(&self, key: &str) -> bool {
        let now = Instant::now();
        let mut map = self.buckets.lock().unwrap_or_else(|e| e.into_inner());

        // Periodic bounded cleanup so memory never grows unboundedly
        if map.len() > 2048 {
            map.retain(|_, hits| {
                hits.retain(|t| now.duration_since(*t) < AUTH_RATE_WINDOW);
                !hits.is_empty()
            });
        }

        let hits = map.entry(key.to_string()).or_default();
        hits.retain(|t| now.duration_since(*t) < AUTH_RATE_WINDOW);
        if hits.len() >= AUTH_MAX_ATTEMPTS_PER_WINDOW {
            return false;
        }
        hits.push(now);
        true
    }
}

pub struct AppState {
    pub pool: PgPool,
    pub storage: LocalMediaStorage,
    pub jwt_secret: String,
    pub public_base_url: String,
    pub max_upload_bytes: usize,
    pub auth_limiter: AuthRateLimiter,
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
    let mut allowed: Vec<String> = vec![
        public_base_url.trim_end_matches('/').to_string(),
        "http://localhost:8787".to_string(),
        "http://127.0.0.1:8787".to_string(),
    ];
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
            let norm = orig_str.trim_end_matches('/');
            allowed.iter().any(|a| a.eq_ignore_ascii_case(norm))
                || norm.starts_with("http://127.0.0.1:")
                || norm.starts_with("http://localhost:")
        }))
        .allow_methods([Method::GET, Method::POST, Method::DELETE, Method::OPTIONS])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            header::ACCEPT,
            header::RANGE,
        ])
}

async fn security_headers_middleware(req: Request, next: Next) -> Response {
    let mut resp = next.run(req).await;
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
        // Auth API
        .route("/api/auth/register", post(register))
        .route("/api/auth/login", post(login))
        // Reports + Access Control + Community Comments API
        .route("/api/reports", post(create_report).get(list_my_reports))
        .route("/api/reports/:id", get(get_report))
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
        .merge(media_upload_router)
        .layer(middleware::from_fn(security_headers_middleware))
        .layer(cors)
        .with_state(state)
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok",
        "service": "bugbrief-server",
        "database": "neon-postgres"
    }))
}

async fn app_page() -> Html<&'static str> {
    Html(app_html())
}

async fn explore_page() -> Html<&'static str> {
    Html(explore_html())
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

async fn report_viewer_page(Path(id): Path<Uuid>) -> Html<String> {
    Html(viewer_html(&id.to_string()))
}

fn json_error(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(serde_json::json!({ "error": msg.into() }))).into_response()
}

fn require_user(state: &AppState, headers: &HeaderMap) -> Result<Requester, Response> {
    let auth_header = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok());
    extract_bearer_requester(&state.jwt_secret, auth_header)
        .ok_or_else(|| json_error(StatusCode::UNAUTHORIZED, "Autenticação necessária (Bearer token)."))
}

fn optional_user(state: &AppState, headers: &HeaderMap) -> Option<Requester> {
    let auth_header = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok());
    extract_bearer_requester(&state.jwt_secret, auth_header)
}

fn client_rate_key(headers: &HeaderMap, email: &str) -> String {
    let ip = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(str::trim)
        .unwrap_or("local");
    format!("{ip}:{email}")
}

fn is_valid_email_shape(email: &str) -> bool {
    if email.len() < 5 || email.len() > 254 {
        return false;
    }
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
}

async fn register(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<RegisterRequest>,
) -> Response {
    let email = req.email.trim().to_lowercase();
    let name = req.name.trim().to_string();

    if !state.auth_limiter.check_and_record(&client_rate_key(&headers, &email)) {
        return json_error(
            StatusCode::TOO_MANY_REQUESTS,
            "Muitas tentativas de autenticação. Aguarde um minuto e tente novamente.",
        );
    }

    if !is_valid_email_shape(&email)
        || req.password.chars().count() < MIN_PASSWORD_CHARS
        || req.password.len() > MAX_PASSWORD_BYTES
        || name.is_empty()
        || name.chars().count() > 100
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
        "INSERT INTO users (id, email, name, password_hash) VALUES ($1, $2, $3, $4)",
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

    let token = match sign_token(&state.jwt_secret, user_id, &email, 60 * 60 * 24 * 7) {
        Ok(t) => t,
        Err(_) => return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Erro ao emitir sessão."),
    };

    (
        StatusCode::CREATED,
        Json(AuthResponse {
            token,
            user_id,
            email,
            name,
        }),
    )
        .into_response()
}

async fn login(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> Response {
    let email = req.email.trim().to_lowercase();

    if !state.auth_limiter.check_and_record(&client_rate_key(&headers, &email)) {
        return json_error(
            StatusCode::TOO_MANY_REQUESTS,
            "Muitas tentativas de login. Aguarde um minuto e tente novamente.",
        );
    }

    if req.password.len() > MAX_PASSWORD_BYTES || !is_valid_email_shape(&email) {
        verify_dummy_password(&req.password);
        return json_error(StatusCode::UNAUTHORIZED, "E-mail ou senha inválidos.");
    }

    let row = sqlx::query("SELECT id, name, password_hash FROM users WHERE email = $1")
        .bind(&email)
        .fetch_optional(&state.pool)
        .await;

    let Ok(Some(row)) = row else {
        verify_dummy_password(&req.password);
        return json_error(StatusCode::UNAUTHORIZED, "E-mail ou senha inválidos.");
    };

    let user_id: Uuid = row.get("id");
    let name: String = row.get("name");
    let hash: String = row.get("password_hash");

    if !verify_password(&req.password, &hash) {
        return json_error(StatusCode::UNAUTHORIZED, "E-mail ou senha inválidos.");
    }

    let token = match sign_token(&state.jwt_secret, user_id, &email, 60 * 60 * 24 * 7) {
        Ok(t) => t,
        Err(_) => return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Erro ao emitir sessão."),
    };

    Json(AuthResponse {
        token,
        user_id,
        email,
        name,
    })
    .into_response()
}

async fn create_report(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<CreateReportRequest>,
) -> Response {
    let user = match require_user(&state, &headers) {
        Ok(u) => u,
        Err(resp) => return resp,
    };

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

async fn list_my_reports(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let user = match require_user(&state, &headers) {
        Ok(u) => u,
        Err(resp) => return resp,
    };

    let rows = sqlx::query(
        "SELECT DISTINCT r.id, r.title, r.visibility, r.created_at,
                (r.owner_id = $1) AS is_owner
         FROM reports r
         LEFT JOIN report_access ra ON ra.report_id = r.id
         WHERE r.owner_id = $1 OR ra.email = $2
         ORDER BY r.created_at DESC
         LIMIT 50",
    )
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
    let q = query.q.unwrap_or_default().trim().to_lowercase();
    let escaped = escape_like_pattern(&q);
    let pattern = format!("%{escaped}%");

    let rows = if q.is_empty() {
        sqlx::query(
            "SELECT r.id, r.title, r.created_at,
                    COALESCE(r.session_json->>'description', '') AS description,
                    EXISTS(SELECT 1 FROM media_assets m WHERE m.report_id = r.id AND m.mime_type LIKE 'video/%') AS has_video,
                    (SELECT COUNT(*) FROM media_assets m WHERE m.report_id = r.id) AS media_count,
                    (SELECT COUNT(*) FROM report_comments c WHERE c.report_id = r.id) AS comment_count,
                    EXISTS(SELECT 1 FROM report_comments c WHERE c.report_id = r.id AND c.is_solution = TRUE) AS has_solution
             FROM reports r
             WHERE r.visibility = 'public'
             ORDER BY r.created_at DESC
             LIMIT 60",
        )
        .fetch_all(&state.pool)
        .await
    } else {
        sqlx::query(
            r#"SELECT r.id, r.title, r.created_at,
                    COALESCE(r.session_json->>'description', '') AS description,
                    EXISTS(SELECT 1 FROM media_assets m WHERE m.report_id = r.id AND m.mime_type LIKE 'video/%') AS has_video,
                    (SELECT COUNT(*) FROM media_assets m WHERE m.report_id = r.id) AS media_count,
                    (SELECT COUNT(*) FROM report_comments c WHERE c.report_id = r.id) AS comment_count,
                    EXISTS(SELECT 1 FROM report_comments c WHERE c.report_id = r.id AND c.is_solution = TRUE) AS has_solution
             FROM reports r
             WHERE r.visibility = 'public'
               AND (
                   LOWER(r.title) LIKE $1 ESCAPE '\'
                   OR LOWER(COALESCE(r.session_json->>'description', '')) LIKE $1 ESCAPE '\'
               )
             ORDER BY r.created_at DESC
             LIMIT 60"#,
        )
        .bind(&pattern)
        .fetch_all(&state.pool)
        .await
    };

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
    let requester = optional_user(&state, &headers);
    let loaded = match load_and_authorize(&state, report_id, requester.as_ref(), query.invite.as_deref()).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };

    let rows = sqlx::query(
        "SELECT id, report_id, author_id, author_name, body, video_timestamp_sec, is_solution, created_at
         FROM report_comments
         WHERE report_id = $1
         ORDER BY is_solution DESC, created_at ASC",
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
            let created_at: chrono::DateTime<chrono::Utc> = row.get("created_at");
            CommentResponse {
                id: row.get("id"),
                report_id: row.get("report_id"),
                author_id,
                author_name: row.get("author_name"),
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
    let user = match require_user(&state, &headers) {
        Ok(u) => u,
        Err(resp) => return resp,
    };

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

    let author_name: String = sqlx::query_scalar("SELECT name FROM users WHERE id = $1")
        .bind(user.user_id)
        .fetch_optional(&state.pool)
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| user.email.clone());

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
    let user = match require_user(&state, &headers) {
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

async fn delete_comment(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((report_id, comment_id)): Path<(Uuid, Uuid)>,
) -> Response {
    let user = match require_user(&state, &headers) {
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
    let requester = optional_user(&state, &headers);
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
    let user = match require_user(&state, &headers) {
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
    let user = match require_user(&state, &headers) {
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
    let requester = optional_user(&state, &headers);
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
}
