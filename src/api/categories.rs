use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use serde::Deserialize;
use serde_json::json;

use crate::{AppState, error::AppError, store};

pub fn router() -> axum::Router<AppState> {
    use axum::routing::{get, put};
    axum::Router::new()
        .route("/api/categories", get(list).post(create).put(reorder))
        .route("/api/categories/:name", put(rename).delete(delete_category))
}

async fn list(State(state): State<AppState>) -> impl IntoResponse {
    let data = store::load_places(&state.places_file);
    Json(data.categories)
}

#[derive(Deserialize)]
struct NameBody {
    name: Option<String>,
}

async fn create(
    State(state): State<AppState>,
    Json(body): Json<NameBody>,
) -> Result<impl IntoResponse, AppError> {
    let name = body
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::Validation("name is required".into()))?
        .to_string();

    let _guard = state.write_lock.lock().await;
    let mut data = store::load_places(&state.places_file);

    if data.categories.iter().any(|c| c == &name) {
        return Err(AppError::Validation("category already exists".into()));
    }

    data.categories.push(name);
    store::save_places(&state.places_file, &data)?;
    Ok((StatusCode::CREATED, Json(data.categories)))
}

#[derive(Deserialize)]
struct ReorderBody {
    categories: Option<serde_json::Value>,
}

async fn reorder(
    State(state): State<AppState>,
    Json(body): Json<ReorderBody>,
) -> Result<impl IntoResponse, AppError> {
    let new_order: Vec<String> = match body.categories {
        Some(serde_json::Value::Array(arr)) => arr
            .into_iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect(),
        _ => return Err(AppError::Validation("categories must be a list".into())),
    };

    let _guard = state.write_lock.lock().await;
    let mut data = store::load_places(&state.places_file);

    let mut existing = data.categories.clone();
    existing.sort();
    let mut incoming = new_order.clone();
    incoming.sort();
    if existing != incoming {
        return Err(AppError::Validation("category list mismatch".into()));
    }

    data.categories = new_order.clone();
    store::save_places(&state.places_file, &data)?;
    Ok(Json(new_order))
}

async fn rename(
    State(state): State<AppState>,
    Path(old_name): Path<String>,
    Json(body): Json<NameBody>,
) -> Result<impl IntoResponse, AppError> {
    let new_name = body
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::Validation("name is required".into()))?
        .to_string();

    let _guard = state.write_lock.lock().await;
    let mut data = store::load_places(&state.places_file);

    let idx = data
        .categories
        .iter()
        .position(|c| c == &old_name)
        .ok_or_else(|| AppError::NotFound("category not found".into()))?;

    if new_name != old_name && data.categories.iter().any(|c| c == &new_name) {
        return Err(AppError::Conflict("category already exists".into()));
    }

    data.categories[idx] = new_name.clone();
    for place in &mut data.places {
        for cat in &mut place.categories {
            if cat == &old_name {
                *cat = new_name.clone();
            }
        }
    }

    store::save_places(&state.places_file, &data)?;
    Ok(Json(json!({"name": new_name})))
}

async fn delete_category(
    State(state): State<AppState>,
    Path(name): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let _guard = state.write_lock.lock().await;
    let mut data = store::load_places(&state.places_file);

    if !data.categories.iter().any(|c| c == &name) {
        return Err(AppError::NotFound("category not found".into()));
    }

    data.categories.retain(|c| c != &name);
    for place in &mut data.places {
        place.categories.retain(|c| c != &name);
    }
    data.places.retain(|p| !p.categories.is_empty());

    store::save_places(&state.places_file, &data)?;
    Ok(Json(json!({"status": "deleted"})))
}
