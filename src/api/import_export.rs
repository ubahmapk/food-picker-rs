use axum::{
    Json,
    extract::{Multipart, Query, State},
    http::{HeaderMap, HeaderValue, header},
    response::IntoResponse,
};
use serde::Deserialize;
use serde_json::json;

use crate::{AppState, error::AppError, store};

pub fn router() -> axum::Router<AppState> {
    use axum::routing::{get, post};
    axum::Router::new()
        .route("/api/export", get(export))
        .route("/api/import", post(import))
}

#[derive(Deserialize)]
struct ExportParams {
    format: Option<String>,
}

async fn export(
    State(state): State<AppState>,
    Query(params): Query<ExportParams>,
) -> Result<impl IntoResponse, AppError> {
    let format = params.format.as_deref().unwrap_or("toml");
    let data = store::load_places(&state.places_file);

    let (body, content_type, filename) = match format {
        "toml" => (
            store::export_toml(&data)?,
            "application/toml",
            "places.toml",
        ),
        "json" => (
            store::export_json(&data)?,
            "application/json",
            "places.json",
        ),
        _ => return Err(AppError::Validation("unsupported format".into())),
    };

    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static(if filename == "places.toml" {
            "attachment; filename=\"places.toml\""
        } else {
            "attachment; filename=\"places.json\""
        }),
    );

    Ok((headers, body))
}

async fn import(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<impl IntoResponse, AppError> {
    let field = multipart
        .next_field()
        .await
        .map_err(|e| AppError::Parse(e.to_string()))?
        .ok_or_else(|| AppError::Parse("file is required".into()))?;

    if field.name() != Some("file") {
        return Err(AppError::Parse("expected field named 'file'".into()));
    }

    let filename = field.file_name().unwrap_or("").to_string();

    let format = if filename.ends_with(".toml") {
        "toml"
    } else if filename.ends_with(".json") {
        "json"
    } else {
        return Err(AppError::Parse("unsupported file type".into()));
    };

    let bytes = field
        .bytes()
        .await
        .map_err(|e| AppError::Parse(e.to_string()))?;

    let _guard = state.write_lock.lock().await;
    let imported = store::import_data(&bytes, format)?;
    store::save_places(&state.places_file, &imported)?;

    Ok(Json(json!({"status": "imported"})))
}
