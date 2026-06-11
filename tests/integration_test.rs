use food_picker_rs::{AppState, build_app};
use reqwest::{StatusCode, multipart};
use serde_json::{Value, json};
use std::sync::Arc;
use tempfile::NamedTempFile;
use tokio::sync::Mutex;

const SEED_TOML: &str = r#"
categories = ["Cat A", "Cat B"]

[[places]]
name = "Place One"
categories = ["Cat A"]

[[places]]
name = "Place Two"
categories = ["Cat B"]

[[places]]
name = "Place Three"
categories = ["Cat A", "Cat B"]
"#;

const EMPTY_TOML: &str = r#"
categories = []
"#;

async fn spawn_app(initial_toml: &str) -> (String, NamedTempFile) {
    let tmp = NamedTempFile::new().unwrap();
    std::fs::write(tmp.path(), initial_toml).unwrap();
    let state = AppState {
        places_file: tmp.path().to_owned(),
        write_lock: Arc::new(Mutex::new(())),
    };
    let app = build_app(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://{addr}"), tmp)
}

// ---------------------------------------------------------------------------
// About
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_about() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .get(format!("{base}/api/about"))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert!(body["name"].is_string());
    assert!(body["description"].is_string());
    assert!(body["repo"].as_str().unwrap().starts_with("https://"));
    assert!(body["tech"].is_array());
}

// ---------------------------------------------------------------------------
// Categories — happy path
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_list_categories() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .get(format!("{base}/api/categories"))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Vec<String> = res.json().await.unwrap();
    assert_eq!(body, vec!["Cat A", "Cat B"]);
}

#[tokio::test]
async fn test_add_category() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .post(format!("{base}/api/categories"))
        .json(&json!({"name": "Cat C"}))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);

    let cats: Vec<String> = client
        .get(format!("{base}/api/categories"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(cats.contains(&"Cat C".to_string()));
}

#[tokio::test]
async fn test_rename_category_cascades_to_places() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .put(format!("{base}/api/categories/Cat%20A"))
        .json(&json!({"name": "Cat Alpha"}))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let places: Vec<Value> = client
        .get(format!("{base}/api/places"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();

    let place_one = places.iter().find(|p| p["name"] == "Place One").unwrap();
    assert!(
        place_one["categories"]
            .as_array()
            .unwrap()
            .contains(&json!("Cat Alpha"))
    );

    let place_three = places.iter().find(|p| p["name"] == "Place Three").unwrap();
    assert!(
        place_three["categories"]
            .as_array()
            .unwrap()
            .contains(&json!("Cat Alpha"))
    );
}

#[tokio::test]
async fn test_delete_category_cascades() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();

    let res = client
        .delete(format!("{base}/api/categories/Cat%20B"))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let cats: Vec<String> = client
        .get(format!("{base}/api/categories"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(!cats.contains(&"Cat B".to_string()));

    let places: Vec<Value> = client
        .get(format!("{base}/api/places"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();

    // Place Two had only Cat B → removed
    assert!(!places.iter().any(|p| p["name"] == "Place Two"));
    // Place Three had Cat A + Cat B → still exists with just Cat A
    let three = places.iter().find(|p| p["name"] == "Place Three").unwrap();
    let cats_three = three["categories"].as_array().unwrap();
    assert_eq!(cats_three.len(), 1);
    assert!(cats_three.contains(&json!("Cat A")));
}

#[tokio::test]
async fn test_reorder_categories() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();

    let res = client
        .put(format!("{base}/api/categories"))
        .json(&json!({"categories": ["Cat B", "Cat A"]}))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Vec<String> = res.json().await.unwrap();
    assert_eq!(body, vec!["Cat B", "Cat A"]);

    let cats: Vec<String> = client
        .get(format!("{base}/api/categories"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(cats, vec!["Cat B", "Cat A"]);
}

// ---------------------------------------------------------------------------
// Categories — error cases
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_add_duplicate_category() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .post(format!("{base}/api/categories"))
        .json(&json!({"name": "Cat A"}))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body: Value = res.json().await.unwrap();
    assert!(body["error"].is_string());
}

#[tokio::test]
async fn test_rename_nonexistent_category() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .put(format!("{base}/api/categories/Ghost"))
        .json(&json!({"name": "Whatever"}))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_delete_nonexistent_category() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .delete(format!("{base}/api/categories/Ghost"))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_reorder_categories_mismatched_list() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .put(format!("{base}/api/categories"))
        .json(&json!({"categories": ["Cat A", "Cat Z"]}))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

// ---------------------------------------------------------------------------
// Places — happy path
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_list_places() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .get(format!("{base}/api/places"))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Vec<Value> = res.json().await.unwrap();
    assert_eq!(body.len(), 3);
    assert!(body[0]["name"].is_string());
    assert!(body[0]["categories"].is_array());
}

#[tokio::test]
async fn test_list_places_filtered_by_category() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .get(format!("{base}/api/places?categories=Cat+A"))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Vec<Value> = res.json().await.unwrap();
    // Place One (Cat A) and Place Three (Cat A + Cat B)
    assert_eq!(body.len(), 2);
    assert!(body.iter().all(|p| {
        p["categories"]
            .as_array()
            .unwrap()
            .contains(&json!("Cat A"))
    }));
}

#[tokio::test]
async fn test_add_place() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .post(format!("{base}/api/places"))
        .json(&json!({"name": "Place Four", "categories": ["Cat B"]}))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);

    let places: Vec<Value> = client
        .get(format!("{base}/api/places"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(places.iter().any(|p| p["name"] == "Place Four"));
}

#[tokio::test]
async fn test_update_place() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .put(format!("{base}/api/places/Place%20One"))
        .json(&json!({"name": "Place One Renamed", "categories": ["Cat B"]}))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert_eq!(body["name"], "Place One Renamed");
    assert_eq!(body["categories"], json!(["Cat B"]));
}

#[tokio::test]
async fn test_delete_place() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .delete(format!("{base}/api/places/Place%20One"))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let places: Vec<Value> = client
        .get(format!("{base}/api/places"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(!places.iter().any(|p| p["name"] == "Place One"));
}

// ---------------------------------------------------------------------------
// Places — error cases
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_add_duplicate_place() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .post(format!("{base}/api/places"))
        .json(&json!({"name": "Place One", "categories": ["Cat A"]}))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn test_add_place_unknown_category() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .post(format!("{base}/api/places"))
        .json(&json!({"name": "New Place", "categories": ["Nonexistent"]}))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn test_add_place_missing_name() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .post(format!("{base}/api/places"))
        .json(&json!({"categories": ["Cat A"]}))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn test_update_nonexistent_place() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .put(format!("{base}/api/places/Ghost"))
        .json(&json!({"categories": ["Cat A"]}))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_delete_nonexistent_place() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .delete(format!("{base}/api/places/Ghost"))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

// ---------------------------------------------------------------------------
// Pick
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_pick_returns_valid_place() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client.get(format!("{base}/api/pick")).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    let name = body["name"].as_str().unwrap();
    assert!(["Place One", "Place Two", "Place Three"].contains(&name));
}

#[tokio::test]
async fn test_pick_respects_category_filter() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .get(format!("{base}/api/pick?categories=Cat+A"))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    let name = body["name"].as_str().unwrap();
    // Only Place One and Place Three are in Cat A
    assert!(["Place One", "Place Three"].contains(&name));
}

#[tokio::test]
async fn test_pick_all_vetoed_returns_conflict() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .get(format!(
            "{base}/api/pick?vetoed=Place+One&vetoed=Place+Two&vetoed=Place+Three"
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CONFLICT);
    let body: Value = res.json().await.unwrap();
    assert!(body["error"].is_string());
}

#[tokio::test]
async fn test_pick_empty_data_returns_conflict() {
    let (base, _tmp) = spawn_app(EMPTY_TOML).await;
    let client = reqwest::Client::new();
    let res = client.get(format!("{base}/api/pick")).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::CONFLICT);
}

// ---------------------------------------------------------------------------
// Export / Import
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_export_toml() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .get(format!("{base}/api/export?format=toml"))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let disposition = res
        .headers()
        .get("content-disposition")
        .unwrap()
        .to_str()
        .unwrap();
    assert!(disposition.contains("attachment"));
    assert!(disposition.contains("places.toml"));
    let body = res.text().await.unwrap();
    // Parseable as TOML and contains our data
    let parsed: toml::Value = toml::from_str(&body).unwrap();
    assert!(parsed.get("places").is_some());
}

#[tokio::test]
async fn test_export_json() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();
    let res = client
        .get(format!("{base}/api/export?format=json"))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert!(body["places"].is_array());
    assert!(body["categories"].is_array());
}

#[tokio::test]
async fn test_import_toml() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();

    let new_toml = r#"
categories = ["Imported"]
[[places]]
name = "Imported Place"
categories = ["Imported"]
"#;

    let form = multipart::Form::new().part(
        "file",
        multipart::Part::bytes(new_toml.as_bytes().to_vec())
            .file_name("places.toml")
            .mime_str("application/toml")
            .unwrap(),
    );

    let res = client
        .post(format!("{base}/api/import"))
        .multipart(form)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let places: Vec<Value> = client
        .get(format!("{base}/api/places"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(places.len(), 1);
    assert_eq!(places[0]["name"], "Imported Place");
}

#[tokio::test]
async fn test_import_json() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();

    let new_json = json!({
        "categories": ["Imported"],
        "places": [{"name": "JSON Place", "categories": ["Imported"]}]
    })
    .to_string();

    let form = multipart::Form::new().part(
        "file",
        multipart::Part::bytes(new_json.into_bytes())
            .file_name("places.json")
            .mime_str("application/json")
            .unwrap(),
    );

    let res = client
        .post(format!("{base}/api/import"))
        .multipart(form)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let places: Vec<Value> = client
        .get(format!("{base}/api/places"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(places.len(), 1);
    assert_eq!(places[0]["name"], "JSON Place");
}

#[tokio::test]
async fn test_import_unsupported_format() {
    let (base, _tmp) = spawn_app(SEED_TOML).await;
    let client = reqwest::Client::new();

    let form = multipart::Form::new().part(
        "file",
        multipart::Part::bytes(b"garbage".to_vec())
            .file_name("places.csv")
            .mime_str("text/csv")
            .unwrap(),
    );

    let res = client
        .post(format!("{base}/api/import"))
        .multipart(form)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}
