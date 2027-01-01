use bugbrief_server::{
    auth::{generate_csprng_secret, valid_session_secret},
    build_router, AppState, LocalMediaStorage,
};
use sqlx::postgres::PgPoolOptions;
use std::net::SocketAddr;
use std::sync::Arc;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();
    // A local NTFS project may not support private Unix permissions.
    // Fall back to a private per-user configuration; explicit environment wins.
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let _ = dotenvy::from_path(std::path::PathBuf::from(home).join(".bugbrief").join(".env"));
    }
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let database_url = std::env::var("DATABASE_URL").expect(
        "DATABASE_URL é obrigatório (ex.: postgresql://user:pass@ep-xxx.neon.tech/neondb?sslmode=require)",
    );
    let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8787".into());
    let public_base_url =
        std::env::var("PUBLIC_BASE_URL").unwrap_or_else(|_| "http://localhost:8787".to_string());

    let jwt_secret = match std::env::var("JWT_SECRET") {
        Ok(val) if valid_session_secret(&val) => val.trim().to_string(),
        _ => {
            tracing::warn!(
                "JWT_SECRET ausente ou inválido! Gerando segredo aleatório CSPRNG efêmero para esta execução."
            );
            generate_csprng_secret()
        }
    };

    let storage_dir = std::env::var("STORAGE_DIR").unwrap_or_else(|_| "./data/media".into());
    let max_upload_mb: usize = std::env::var("MAX_UPLOAD_MB")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100);

    let storage = LocalMediaStorage::new(&storage_dir);
    storage
        .ensure_ready()
        .await
        .expect("Falha ao preparar STORAGE_DIR");

    tracing::info!("Conectando ao PostgreSQL (Neon / self-hosted)...");
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .expect("Falha ao conectar ao banco PostgreSQL (verifique DATABASE_URL e ?sslmode=require no Neon)");

    tracing::info!("Aplicando migrations SQL...");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("Falha ao rodar migrations");

    let state = Arc::new(AppState::new(
        pool,
        storage,
        jwt_secret,
        public_base_url.clone(),
        max_upload_mb * 1024 * 1024,
    ));

    let app = build_router(state);
    let addr: SocketAddr = bind_addr.parse().expect("BIND_ADDR inválido");
    tracing::info!("BugBrief Server rodando em http://{addr} (App PWA em {public_base_url}/app)");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Falha ao abrir porta TCP");
    axum::serve(listener, app).await.expect("Servidor encerrado com erro");
}
