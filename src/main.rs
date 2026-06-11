use food_picker_rs::{AppState, build_app};
use std::{path::PathBuf, sync::Arc};
use tokio::sync::Mutex;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    let places_file = std::env::var("PLACES_FILE")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/app/places.toml"));

    let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8000".to_string());

    let state = AppState {
        places_file,
        write_lock: Arc::new(Mutex::new(())),
    };

    let app = build_app(state);
    let listener = tokio::net::TcpListener::bind(&bind_addr).await.unwrap();
    tracing::info!("listening on {}", listener.local_addr().unwrap());
    if let Err(e) = axum::serve(listener, app).await {
        tracing::error!("server error: {e}");
    }
}
