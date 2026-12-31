use bugbrief_server::{build_router, AppState, LocalMediaStorage};
use sqlx::postgres::PgPoolOptions;
use std::net::SocketAddr;
use std::sync::Arc;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let database_url = std::env::var("DATABASE_URL").expect(
        "DATABASE_URL é obrigatório (ex.: postgresql://user:pass@ep-xxx.neon.tech/neondb?sslmode=require)",
    );
    let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8787".into());
    let public_base_url =
        std::env::var("PUBLIC_BASE_URL").unwrap_or_else(|_| format!("http://localhost:8787"));
    let jwt_secret = std::env::var("JWT_SECRET").unwrap_or_else(|_| {
        tracing::warn!("JWT_SECRET não definido! Usando segredo temporário de desenvolvimento.");
        "bugbrief-dev-secret-change-in-production".into()
    });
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

    let state = Arc::new(AppState {
        pool,
        storage,
        jwt_secret,
        public_base_url: public_base_url.clone(),
        max_upload_bytes: max_upload_mb * 1024 * 1024,
    });

    let app = build_router(state);
    let addr: SocketAddr = bind_addr.parse().expect("BIND_ADDR inválido");
    tracing::info!("BugBrief Server rodando em http://{addr} (App PWA em {public_base_url}/app)");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Falha ao abrir porta TCP");
    axum::serve(listener, app).await.expect("Servidor encerrado com erro");
}
