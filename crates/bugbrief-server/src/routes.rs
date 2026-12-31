use crate::access::{can_view_report, Requester};
use crate::auth::{extract_bearer_requester, generate_share_token, hash_password, sign_token, verify_password};
use crate::storage::{parse_byte_range, LocalMediaStorage};
use crate::viewer::{app_html, explore_html, logo_192_png, logo_512_png, manifest_json, service_worker_js, viewer_html};
use axum::{
    body::Body,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use bugbrief_core::{redact_session, redact_text, render_markdown, BugSession, Visibility};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use uuid::Uuid;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub storage: LocalMediaStorage,
    pub jwt_secret: String,
    pub public_base_url: String,
    pub max_upload_bytes: usize,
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

pub fn build_router(state: Arc<AppState>) -> Router {
    let max_bytes = state.max_upload_bytes;
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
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
        // Reports + Video Upload + Access Control + Community Comments API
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
        .route(
            "/api/reports/:id/media",
            post(upload_media).layer(DefaultBodyLimit::max(max_bytes)),
        )
        .route("/api/reports/:id/media/:asset_id", get(stream_media))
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

async fn register(
    State(state): State<Arc<AppState>>,
    Json(req): Json<RegisterRequest>,
) -> Response {
    let email = req.email.trim().to_lowercase();
    let name = req.name.trim().to_string();
    if !email.contains('@') || req.password.len() < 8 || name.is_empty() {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Informe nome, e-mail válido e senha com pelo menos 8 caracteres.",
        );
    }

    let hash = match hash_password(&req.password) {
        Ok(h) => h,
        Err(e) => return json_error(StatusCode::INTERNAL_SERVER_ERROR, e),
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
        return json_error(
            StatusCode::CONFLICT,
            format!("Não foi possível criar conta (e-mail já cadastrado?): {err}"),
        );
    }

    let token = match sign_token(&state.jwt_secret, user_id, &email, 60 * 60 * 24 * 30) {
        Ok(t) => t,
        Err(e) => return json_error(StatusCode::INTERNAL_SERVER_ERROR, e),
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

async fn login(State(state): State<Arc<AppState>>, Json(req): Json<LoginRequest>) -> Response {
    let email = req.email.trim().to_lowercase();
    let row = sqlx::query("SELECT id, name, password_hash FROM users WHERE email = $1")
        .bind(&email)
        .fetch_optional(&state.pool)
        .await;

    let Ok(Some(row)) = row else {
        return json_error(StatusCode::UNAUTHORIZED, "E-mail ou senha inválidos.");
    };

    let user_id: Uuid = row.get("id");
    let name: String = row.get("name");
    let hash: String = row.get("password_hash");

    if !verify_password(&req.password, &hash) {
        return json_error(StatusCode::UNAUTHORIZED, "E-mail ou senha inválidos.");
    }

    let token = match sign_token(&state.jwt_secret, user_id, &email, 60 * 60 * 24 * 30) {
        Ok(t) => t,
        Err(e) => return json_error(StatusCode::INTERNAL_SERVER_ERROR, e),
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

    // Always redact on the server as defense-in-depth before storing in Neon.
    let mut clean_session = redact_session(&req.session);
    clean_session.visibility = req.visibility;

    let report_id = Uuid::new_v4();
    let share_token = generate_share_token();
    let title = clean_session.effective_title();
    let session_json = match serde_json::to_value(&clean_session) {
        Ok(v) => v,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, format!("JSON inválido: {e}")),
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
        return json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Erro ao salvar relatório no banco Neon: {err}"),
        );
    }

    for email in req
        .allowed_emails
        .iter()
        .map(|e| e.trim().to_lowercase())
        .filter(|e| e.contains('@'))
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
    let q = query
        .q
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let pattern = format!("%{q}%");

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
            "SELECT r.id, r.title, r.created_at,
                    COALESCE(r.session_json->>'description', '') AS description,
                    EXISTS(SELECT 1 FROM media_assets m WHERE m.report_id = r.id AND m.mime_type LIKE 'video/%') AS has_video,
                    (SELECT COUNT(*) FROM media_assets m WHERE m.report_id = r.id) AS media_count,
                    (SELECT COUNT(*) FROM report_comments c WHERE c.report_id = r.id) AS comment_count,
                    EXISTS(SELECT 1 FROM report_comments c WHERE c.report_id = r.id AND c.is_solution = TRUE) AS has_solution
             FROM reports r
             WHERE r.visibility = 'public'
               AND (
                   LOWER(r.title) LIKE $1
                   OR LOWER(COALESCE(r.session_json->>'description', '')) LIKE $1
               )
             ORDER BY r.created_at DESC
             LIMIT 60",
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
    let ts_sec = req.video_timestamp_sec.filter(|&s| s >= 0);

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
        return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Erro ao salvar comentário no Neon.");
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
        .map(|tok| format!("?invite={tok}"))
        .unwrap_or_default();

    let media: Vec<MediaItemResponse> = media_rows
        .into_iter()
        .map(|row| {
            let asset_id: Uuid = row.get("id");
            MediaItemResponse {
                id: asset_id,
                filename: row.get("filename"),
                mime_type: row.get("mime_type"),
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
        .filter(|e| e.contains('@'))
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
        let filename = field
            .file_name()
            .map(str::to_string)
            .unwrap_or_else(|| "video.webm".to_string());
        let mime_type = field
            .content_type()
            .map(str::to_string)
            .unwrap_or_else(|| {
                mime_guess::from_path(&filename)
                    .first_or_octet_stream()
                    .essence_str()
                    .to_string()
            });

        let data = match field.bytes().await {
            Ok(b) => b,
            Err(e) => return json_error(StatusCode::BAD_REQUEST, format!("Erro no upload: {e}")),
        };

        let asset_id = Uuid::new_v4();
        let storage_key = match state
            .storage
            .save(&report_id.to_string(), &asset_id.to_string(), &filename, &data)
            .await
        {
            Ok(k) => k,
            Err(e) => return json_error(StatusCode::INTERNAL_SERVER_ERROR, e),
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
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Erro ao registrar mídia no banco Neon: {err}"),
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

    let mime_type: String = row.get("mime_type");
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
                    .header(header::CONTENT_TYPE, mime_type)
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
            .header(header::CONTENT_TYPE, mime_type)
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::CONTENT_LENGTH, bytes.len())
            .body(Body::from(bytes))
            .unwrap(),
        Err(e) => json_error(StatusCode::NOT_FOUND, e),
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
    .map_err(|e| json_error(StatusCode::INTERNAL_SERVER_ERROR, format!("Erro no banco: {e}")))?;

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

    let session: BugSession = serde_json::from_value(session_json)
        .map_err(|e| json_error(StatusCode::INTERNAL_SERVER_ERROR, format!("Sessão inválida: {e}")))?;

    Ok(LoadedReport {
        title,
        visibility,
        owner_id,
        allowed_emails,
        session,
        created_at: created_at.to_rfc3339(),
    })
}
