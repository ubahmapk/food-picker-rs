use axum::{Json, response::IntoResponse};
use serde_json::json;

use crate::AppState;

mod categories;
mod import_export;
mod pick;
mod places;

pub fn router() -> axum::Router<AppState> {
    axum::Router::new()
        .route("/api/about", axum::routing::get(about))
        .merge(categories::router())
        .merge(places::router())
        .merge(pick::router())
        .merge(import_export::router())
}

async fn about() -> impl IntoResponse {
    Json(json!({
        "name": "Food Picker",
        "description": "Randomly pick a place to eat from your personal list.",
        "repo": "https://github.com/ubahmapk/food-picker-rs",
        "tech": ["Rust", "Axum", "Tokio", "Pico CSS", "Vanilla JS", "TOML"]
    }))
}
