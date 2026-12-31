#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use bugbrief_server::{build_router, AppState, LocalMediaStorage};
use sqlx::postgres::PgPoolOptions;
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

            let jwt_secret = std::env::var("JWT_SECRET")
                .unwrap_or_else(|_| "bugbrief-local-desktop-secret-change-me".into());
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

            // Bind 0.0.0.0:8787 so mobile APK on the same Wi-Fi can also connect to this PC server.
            let listener = match tokio::net::TcpListener::bind("0.0.0.0:8787").await {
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

            let state = Arc::new(AppState {
                pool,
                storage,
                jwt_secret,
                public_base_url: std::env::var("PUBLIC_BASE_URL").unwrap_or_else(|_| local_url.clone()),
                max_upload_bytes: max_upload_mb * 1024 * 1024,
            });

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

    // If a local server is already up on 127.0.0.1:8787, connect to it directly;
    // otherwise spawn the embedded server right inside the desktop app.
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
