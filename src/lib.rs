pub mod api;
pub mod error;
pub mod models;
pub mod store;

use std::{path::PathBuf, sync::Arc};

use axum::{
    extract::DefaultBodyLimit,
    http::{HeaderValue, header},
};
use tokio::sync::Mutex;
use tower_http::{cors::CorsLayer, services::ServeDir, set_header::SetResponseHeaderLayer};

#[derive(Clone)]
pub struct AppState {
    pub places_file: PathBuf,
    pub write_lock: Arc<Mutex<()>>,
}

pub fn build_app(state: AppState) -> axum::Router {
    api::router()
        .fallback_service(ServeDir::new("static").append_index_html_on_directories(true))
        .layer(DefaultBodyLimit::max(1024 * 1024))
        .layer(CorsLayer::permissive())
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .with_state(state)
}
