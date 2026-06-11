# Plan: Rust Port of food-picker

## Context

This is a port of the Python/Flask `food-picker` app to Rust. The original app is a REST API-first web app for randomly selecting a restaurant from a user-managed list stored in a TOML file, with a vanilla JS single-page frontend.

The Rust version maintains API and data format parity with the Python version so the frontend remains unchanged. This document captures all architectural decisions and implementation order.

---

## Framework Evaluation

### Web Framework: Axum

**Choice: Axum** (built by the Tokio team)
- Best-in-class async ergonomics in Rust
- Extractor pattern mirrors Flask's request context cleanly
- `tower-http` provides production-ready static file serving, CORS, tracing
- Lightweight (no runtime reflection, no macros for routing)
- Widely used, actively maintained, excellent docs

Rejected alternatives:
- **Actix-web**: Faster benchmarks but actor model adds cognitive overhead; less idiomatic for this scope
- **Rocket**: Ergonomic but macro-heavy; async was a late addition
- **Warp**: Filter combinators get unwieldy for a full CRUD API

### Supporting Crates

| Role | Crate | Reason |
|------|-------|--------|
| Async runtime | `tokio` | Required by Axum |
| Serialization | `serde` + `serde_json` | Standard; JSON request/response bodies |
| TOML read/write | `toml` | Pure Rust; replaces `tomllib` + `tomli-w` from Python |
| Validation | `validator` + derive macros | Closest to Pydantic v2 validators |
| Error handling | `thiserror` | Typed errors; map to HTTP status codes |
| Logging/tracing | `tracing` + `tracing-subscriber` | Structured logging; Axum native |
| Random selection | `rand` with `getrandom` | `secrets.choice()` equivalent |
| Static files | `tower-http::services::ServeDir` | Serve `static/` directory with SPA fallback |

---

## Architecture

Idiomatic Rust layout — not a naive mirror of the Python structure. Key differences are noted below.

```
food-picker-rs/
├── src/
│   ├── main.rs           # tokio main, AppState, router wiring, ServeDir
│   ├── error.rs          # AppError enum + IntoResponse impl
│   ├── models.rs         # Place, PlacesData structs with serde + validation
│   ├── store.rs          # load_places(), save_places(), import/export, atomic write
│   └── api/
│       ├── mod.rs        # Merges resource routers; GET /api/about inline here
│       ├── places.rs     # GET/POST/PUT/DELETE /api/places + pub fn router()
│       ├── categories.rs # GET/POST/PUT/DELETE /api/categories + pub fn router()
│       ├── pick.rs       # GET /api/pick + pub fn router()
│       └── import_export.rs # GET /api/export, POST /api/import + pub fn router()
├── static/               # Copy from Python project — API contract is identical
│   ├── index.html
│   ├── app.js
│   └── style.css
├── places.toml           # Same format, same schema
├── Cargo.toml
├── Dockerfile
├── docker-compose.yml
└── Caddyfile             # Copy from Python project (Caddy config is app-agnostic)
```

### Differences from the Python structure and why

| Python | Rust | Reason |
|--------|------|--------|
| `web/routes.py` blueprint | Eliminated | `tower_http::ServeDir` in `main.rs` handles the SPA — no handler module needed |
| `data.py` | `store.rs` | Renamed: `store` clearly signals persistence; `data` is ambiguous in Rust |
| No explicit error type | `error.rs` at crate root | All handler modules return `AppError`; `store.rs` converts IO/parse errors into it — must be a shared root-level module to avoid circular imports |
| `get_places_file()` per handler | `AppState` via `State<T>` extractor | Eliminates per-request env reads; makes handlers testable without env vars |
| Blueprint registration in `__init__.py` | Each module exports `pub fn router() -> Router<AppState>` | Idiomatic Axum pattern; `api/mod.rs` merges them with `Router::merge()` |
| `about` has its own route file | Inline in `api/mod.rs` | Trivial handler with no logic — doesn't warrant its own file |

### Key invariants

- **Same API surface** — all `/api/*` routes, request/response shapes, and status codes match the Python version exactly. The frontend can be reused unchanged.
- **Atomic writes** — write to `.tmp` path, then `std::fs::rename()` to atomically move into place.
- **State injection** — `AppState { places_file: PathBuf }` is `Clone` and passed to handlers via Axum's `State<AppState>` extractor.
- **Error handling** — all handlers return `Result<impl IntoResponse, AppError>`.
- **AppError variants**: `NotFound`, `Conflict`, `Validation`, `Io`, `Parse` — each maps to an HTTP status code (404, 409, 422, 500, 400 respectively).

---

## Implementation Steps

1. **Add dependencies to `Cargo.toml`**
   - `axum`, `tokio`, `serde`, `serde_json`, `toml`, `thiserror`, `tracing`, `tracing-subscriber`, `tower-http`, `rand`

2. **Models** (`src/models.rs`)
   - `Place { name: String, categories: Vec<String> }` with serde + manual validation (non-empty name, non-empty categories)
   - `PlacesData { categories: Vec<String>, places: Vec<Place> }`
   - Reference: `/Users/ubahmapk/github/food-picker/app/models.py`

3. **Error type** (`src/error.rs`)
   - `AppError` enum with variants: `NotFound(String)`, `Conflict(String)`, `Validation(String)`, `Io(std::io::Error)`, `Parse(String)`
   - `impl IntoResponse for AppError` with appropriate status codes

4. **Store layer** (`src/store.rs`)
   - `load_places(path: &Path) -> PlacesData` (graceful fallback to empty `PlacesData` on missing or malformed file)
   - `save_places(path: &Path, data: &PlacesData) -> Result<(), AppError>` with atomic write (write `.tmp`, rename)
   - `export_toml(data: &PlacesData) -> Vec<u8>`
   - `export_json(data: &PlacesData) -> Vec<u8>`
   - `import_data(bytes: &[u8], format: &str) -> Result<PlacesData, AppError>`
   - Reference: `/Users/ubahmapk/github/food-picker/app/data.py`

5. **App state + router** (`src/main.rs`)
   - `#[derive(Clone)]` struct `AppState { places_file: PathBuf }`
   - Read `PLACES_FILE` env var (default `/app/places.toml`)
   - Build router: `Router::new().nest("/api", api::router()).fallback_service(ServeDir::new("static").append_index_html_on_directories(true)).with_state(state)`
   - Bind to `0.0.0.0:8000` and serve with `axum::serve`

6. **API handlers** — implement each module in `src/api/`, matching Python behavior exactly:
   - **`about.rs`** — hardcoded metadata response (name, description, repo, tech stack updated to Rust)
   - **`categories.rs`** — full CRUD + rename + reorder
   - **`places.rs`** — full CRUD with category validation
   - **`pick.rs`** — query params `?categories=` + `?vetoed=` (comma-separated), use `rand::seq::SliceRandom::choose()`
   - **`import_export.rs`** — multipart form upload for import, `Content-Disposition` headers for export
   - **`api/mod.rs`** — merges all routers with `Router::merge()`; implements `GET /api/about` inline
   - Reference: `/Users/ubahmapk/github/food-picker/app/api/routes.py` (all logic in one file, ~300 lines)

7. **Static frontend** — copy unchanged from Python project:
   - Copy `/Users/ubahmapk/github/food-picker/app/static/` to `static/`
   - Copy `/Users/ubahmapk/github/food-picker/app/templates/index.html` to `static/index.html`

8. **Docker + deployment** — adapt from Python project:
   - `Dockerfile` — multi-stage build with `cargo-chef` for layer caching (or simple `cargo build --release` if complexity not needed)
   - Copy `docker-compose.yml` and `Caddyfile` unchanged (Caddy config is app-agnostic)

9. **Tests** (`tests/integration_test.rs`)
   - Integration tests mirroring Python test suite
   - Use `axum::serve` with a bound `TcpListener` on port 0 (automatic port)
   - Use `reqwest` as the HTTP client
   - Mirror test structure from `/Users/ubahmapk/github/food-picker/tests/`

---

## Verification

### Manual testing
- `cargo build` compiles cleanly with no warnings
- `PLACES_FILE=./places.toml cargo run` starts server on port 8000
- Hit `/api/about`, `/api/categories`, `/api/places`, `/api/pick` manually with `curl`
- Frontend at `http://localhost:8000` loads and UI renders
- Pick/veto/manage flows work end-to-end in the browser
- Export as TOML/JSON works; import roundtrips correctly

### Automated testing
- `cargo test` passes
- All endpoints return expected status codes and response shapes
- Atomic write verified (no partial writes on crash/interrupt scenarios)

### Docker verification
- `docker build -t food-picker-rs .` builds successfully
- `docker run -p 8000:8000 -e PLACES_FILE=/data/places.toml -v $(pwd)/places.toml:/data/places.toml food-picker-rs` runs and serves
- Frontend loads and API works inside the container

---

## Notes for Implementation

- **Query parameters**: The Python Flask app uses `request.args.getlist()` for multi-valued query params like `categories[]` and `vetoed[]`. In Axum, extract these with custom extractors or use `serde_qs` for compatibility, or parse manually from `Query<String>`.
- **Multipart upload**: For `POST /api/import`, use `axum::extract::multipart::Multipart` for form parsing.
- **Atomic write pattern**: Write to `places.toml.tmp`, then use `std::fs::rename(tmp_path, actual_path)` which is atomic on Unix; on Windows it's not atomic but close enough for this use case.
- **Error mapping**: All domain errors (validation, not found, conflicts) should be converted to `AppError` variants that have a clear HTTP status code.
- **Frontend compatibility**: The existing frontend makes the same API calls to the Python version. Ensure request/response shapes match exactly to avoid surprises.
