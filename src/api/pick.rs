use axum::{
    Json,
    extract::{Request, State},
    response::IntoResponse,
};
use rand::seq::SliceRandom;
use serde_json::json;

use crate::{AppState, error::AppError, store};

pub fn router() -> axum::Router<AppState> {
    axum::Router::new().route("/api/pick", axum::routing::get(pick))
}

fn parse_multi_param(query: Option<&str>, key: &str) -> Vec<String> {
    let Some(q) = query else { return vec![] };
    form_urlencoded::parse(q.as_bytes())
        .filter(|(k, _): &(std::borrow::Cow<str>, std::borrow::Cow<str>)| k == key)
        .map(|(_, v)| v.into_owned())
        .collect()
}

async fn pick(State(state): State<AppState>, req: Request) -> Result<impl IntoResponse, AppError> {
    let categories = parse_multi_param(req.uri().query(), "categories");
    let vetoed = parse_multi_param(req.uri().query(), "vetoed");

    let data = store::load_places(&state.places_file);

    let pool: Vec<&str> = data
        .places
        .iter()
        .filter(|p| {
            let cat_ok =
                categories.is_empty() || p.categories.iter().any(|c| categories.contains(c));
            let not_vetoed = !vetoed.contains(&p.name);
            cat_ok && not_vetoed
        })
        .map(|p| p.name.as_str())
        .collect();

    let chosen = pool
        .choose(&mut rand::thread_rng())
        .copied()
        .ok_or_else(|| AppError::Conflict("no options remaining".into()))?;

    Ok(Json(json!({"name": chosen})))
}
