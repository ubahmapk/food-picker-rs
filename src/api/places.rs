use axum::{
    Json,
    extract::{Path, Request, State},
    http::StatusCode,
    response::IntoResponse,
};
use serde::Deserialize;
use serde_json::json;

use crate::{AppState, error::AppError, models::Place, store};

pub fn router() -> axum::Router<AppState> {
    use axum::routing::{get, put};
    axum::Router::new()
        .route("/api/places", get(list).post(create))
        .route("/api/places/:name", put(update).delete(delete_place))
}

fn parse_multi_param(query: Option<&str>, key: &str) -> Vec<String> {
    let Some(q) = query else { return vec![] };
    form_urlencoded::parse(q.as_bytes())
        .filter(|(k, _): &(std::borrow::Cow<str>, std::borrow::Cow<str>)| k == key)
        .map(|(_, v)| v.into_owned())
        .collect()
}

async fn list(State(state): State<AppState>, req: Request) -> impl IntoResponse {
    let categories = parse_multi_param(req.uri().query(), "categories");
    let data = store::load_places(&state.places_file);

    let places: Vec<Place> = if categories.is_empty() {
        data.places
    } else {
        data.places
            .into_iter()
            .filter(|p| p.categories.iter().any(|c| categories.contains(c)))
            .collect()
    };

    Json(places)
}

#[derive(Deserialize)]
struct CreateBody {
    name: Option<String>,
    categories: Option<serde_json::Value>,
}

async fn create(
    State(state): State<AppState>,
    Json(body): Json<CreateBody>,
) -> Result<impl IntoResponse, AppError> {
    let name = body
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::Validation("name is required".into()))?
        .to_string();

    let categories = parse_categories_value(body.categories)?;

    let _guard = state.write_lock.lock().await;
    let mut data = store::load_places(&state.places_file);

    if data.places.iter().any(|p| p.name == name) {
        return Err(AppError::Validation("place already exists".into()));
    }

    for cat in &categories {
        if !data.categories.iter().any(|c| c == cat) {
            return Err(AppError::Validation(format!(
                "category '{cat}' does not exist"
            )));
        }
    }

    let place = Place { name, categories };
    data.places.push(place.clone());
    store::save_places(&state.places_file, &data)?;
    Ok((StatusCode::CREATED, Json(place)))
}

#[derive(Deserialize)]
struct UpdateBody {
    name: Option<String>,
    categories: Option<serde_json::Value>,
}

async fn update(
    State(state): State<AppState>,
    Path(old_name): Path<String>,
    Json(body): Json<UpdateBody>,
) -> Result<impl IntoResponse, AppError> {
    let _guard = state.write_lock.lock().await;
    let mut data = store::load_places(&state.places_file);

    let idx = data
        .places
        .iter()
        .position(|p| p.name == old_name)
        .ok_or_else(|| AppError::NotFound("place not found".into()))?;

    if let Some(ref raw_name) = body.name {
        let trimmed = raw_name.trim();
        if trimmed.is_empty() {
            return Err(AppError::Validation("name cannot be empty".into()));
        }
        if trimmed != old_name && data.places.iter().any(|p| p.name == trimmed) {
            return Err(AppError::Validation("place already exists".into()));
        }
        data.places[idx].name = trimmed.to_string();
    }

    if body.categories.is_some() {
        let categories = parse_categories_value(body.categories)?;
        for cat in &categories {
            if !data.categories.iter().any(|c| c == cat) {
                return Err(AppError::Validation(format!(
                    "category '{cat}' does not exist"
                )));
            }
        }
        data.places[idx].categories = categories;
    }

    let place = data.places[idx].clone();
    store::save_places(&state.places_file, &data)?;
    Ok(Json(place))
}

async fn delete_place(
    State(state): State<AppState>,
    Path(name): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let _guard = state.write_lock.lock().await;
    let mut data = store::load_places(&state.places_file);

    if !data.places.iter().any(|p| p.name == name) {
        return Err(AppError::NotFound("place not found".into()));
    }

    data.places.retain(|p| p.name != name);
    store::save_places(&state.places_file, &data)?;
    Ok(Json(json!({"status": "deleted"})))
}

fn parse_categories_value(val: Option<serde_json::Value>) -> Result<Vec<String>, AppError> {
    match val {
        Some(serde_json::Value::Array(arr)) if !arr.is_empty() => {
            let cats: Vec<String> = arr
                .into_iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
            if cats.is_empty() {
                Err(AppError::Validation(
                    "categories must be a non-empty list".into(),
                ))
            } else {
                Ok(cats)
            }
        }
        Some(serde_json::Value::Array(_)) => Err(AppError::Validation(
            "categories must be a non-empty list".into(),
        )),
        _ => Err(AppError::Validation(
            "categories must be a non-empty list".into(),
        )),
    }
}
