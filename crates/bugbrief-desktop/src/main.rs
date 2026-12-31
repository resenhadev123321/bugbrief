#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use bugbrief_server::{
    auth::{generate_csprng_secret, MIN_JWT_SECRET_BYTES},
    build_router, AppState, LocalMediaStorage,
};
use sqlx::postgres::PgPoolOptions;
use std::fs;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::WindowBuilder,
};
use tokio::sync::oneshot;
use tracing_subscriber::EnvFilter;
use wry::WebViewBuilder;

fn load_env_files() {
    // 1. Check .env next to the executable (ideal for portable Windows .exe)
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let exe_env = dir.join(".env");
            if exe_env.exists() {
                let _ = dotenvy::from_path(&exe_env);
            }
        }
    }
    // 2. Check ~/.bugbrief/.env (%USERPROFILE%\.bugbrief\.env on Windows)
    if let Some(home) = dirs::home_dir() {
        let user_env = home.join(".bugbrief").join(".env");
        if user_env.exists() {
            let _ = dotenvy::from_path(&user_env);
        }
    }
    // 3. Check current working directory
    let _ = dotenvy::dotenv();
}

fn default_storage_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("STORAGE_DIR") {
        let p = PathBuf::from(dir);
        if p.is_absolute() {
            return p;
        }
    }
    dirs::home_dir()
        .map(|h| h.join(".bugbrief").join("media"))
        .unwrap_or_else(|| PathBuf::from("./data/media"))
}

/// Loads `JWT_SECRET` from env or creates a unique per-device 256-bit CSPRNG secret in
/// `~/.bugbrief/jwt_secret` (mode 0600 on Unix), never falling back to a hardcoded secret.
fn resolve_desktop_jwt_secret() -> String {
    if let Ok(val) = std::env::var("JWT_SECRET") {
        if val.trim().len() >= MIN_JWT_SECRET_BYTES {
            return val.trim().to_string();
        }
    }

    if let Some(home) = dirs::home_dir() {
        let base = home.join(".bugbrief");
        let _ = fs::create_dir_all(&base);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&base, fs::Permissions::from_mode(0o700));
        }

        let secret_file = base.join("jwt_secret");
        if let Ok(existing) = fs::read_to_string(&secret_file) {
            if existing.trim().len() >= MIN_JWT_SECRET_BYTES {
                return existing.trim().to_string();
            }
        }

        let generated = generate_csprng_secret();
        if fs::write(&secret_file, &generated).is_ok() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&secret_file, fs::Permissions::from_mode(0o600));
            }
            return generated;
        }
    }

    generate_csprng_secret()
}

fn resolve_desktop_bind_host() -> &'static str {
    // Bind loopback (127.0.0.1) by default so public Wi-Fi peers cannot probe the local app;
    // opt-in to LAN access via BUGBRIEF_ALLOW_LAN=1 when pairing a local phone on trusted Wi-Fi.
    if std::env::var("BUGBRIEF_ALLOW_LAN")
        .map(|v| matches!(v.trim(), "1" | "true" | "TRUE" | "yes"))
        .unwrap_or(false)
    {
        "0.0.0.0"
    } else {
        "127.0.0.1"
    }
}

fn spawn_embedded_server() -> Result<String, String> {
    let (tx, rx) = oneshot::channel::<Result<String, String>>();

    std::thread::spawn(move || {
        let rt = match tokio::runtime::Runtime::new() {
            Ok(rt) => rt,
            Err(e) => {
                let _ = tx.send(Err(format!("Falha ao iniciar runtime Tokio: {e}")));
                return;
            }
        };

        rt.block_on(async move {
            let Ok(database_url) = std::env::var("DATABASE_URL") else {
                let _ = tx.send(Err(
                    "DATABASE_URL não configurada. Coloque seu .env em ~/.bugbrief/.env.".into(),
                ));
                return;
            };

            let jwt_secret = resolve_desktop_jwt_secret();
            let storage_dir = default_storage_dir();
            let max_upload_mb: usize = std::env::var("MAX_UPLOAD_MB")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(100);

            let storage = LocalMediaStorage::new(&storage_dir);
            if let Err(e) = storage.ensure_ready().await {
                let _ = tx.send(Err(e));
                return;
            }

            let host = resolve_desktop_bind_host();
            let primary_bind = format!("{host}:8787");
            let listener = match tokio::net::TcpListener::bind(&primary_bind).await {
                Ok(l) => l,
                Err(_) => match tokio::net::TcpListener::bind("127.0.0.1:0").await {
                    Ok(l) => l,
                    Err(e) => {
                        let _ = tx.send(Err(format!("Falha ao abrir porta local: {e}")));
                        return;
                    }
                },
            };

            let addr: SocketAddr = match listener.local_addr() {
                Ok(a) => a,
                Err(e) => {
                    let _ = tx.send(Err(format!("Erro ao ler porta local: {e}")));
                    return;
                }
            };
            let local_url = format!("http://127.0.0.1:{}", addr.port());

            tracing::info!("Conectando ao Neon PostgreSQL...");
            let pool = match PgPoolOptions::new()
                .max_connections(5)
                .connect(&database_url)
                .await
            {
                Ok(p) => p,
                Err(e) => {
                    let _ = tx.send(Err(format!("Erro ao conectar no Neon: {e}")));
                    return;
                }
            };

            if let Err(e) = sqlx::migrate!("../bugbrief-server/migrations")
                .run(&pool)
                .await
            {
                let _ = tx.send(Err(format!("Erro nas migrations SQL: {e}")));
                return;
            }

            let state = Arc::new(AppState::new(
                pool,
                storage,
                jwt_secret,
                std::env::var("PUBLIC_BASE_URL").unwrap_or_else(|_| local_url.clone()),
                max_upload_mb * 1024 * 1024,
            ));

            let app = build_router(state);
            let _ = tx.send(Ok(format!("{local_url}/app")));

            if let Err(e) = axum::serve(listener, app).await {
                tracing::error!("Servidor embutido encerrado com erro: {e}");
            }
        });
    });

    rx.blocking_recv()
        .map_err(|_| "Thread do servidor encerrou inesperadamente.".to_string())?
}

fn main() {
    load_env_files();
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let target_url = if std::net::TcpStream::connect("127.0.0.1:8787").is_ok() {
        "http://127.0.0.1:8787/app".to_string()
    } else {
        match spawn_embedded_server() {
            Ok(url) => url,
            Err(err) => {
                eprintln!("BugBrief Desktop: {err}");
                std::process::exit(1);
            }
        }
    };

    let event_loop = EventLoop::new();
    let window = WindowBuilder::new()
        .with_title("BugBrief")
        .with_inner_size(LogicalSize::new(1240.0, 820.0))
        .with_min_inner_size(LogicalSize::new(760.0, 560.0))
        .build(&event_loop)
        .expect("Falha ao criar janela do BugBrief");

    #[cfg(target_os = "linux")]
    let _webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        let vbox = window
            .default_vbox()
            .expect("Falha ao obter container GTK da janela");
        WebViewBuilder::new()
            .with_url(&target_url)
            .build_gtk(vbox)
            .expect("Falha ao inicializar WebView GTK")
    };

    #[cfg(not(target_os = "linux"))]
    let _webview = WebViewBuilder::new()
        .with_url(&target_url)
        .build(&window)
        .expect("Falha ao inicializar WebView");

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            *control_flow = ControlFlow::Exit;
        }
    });
}
