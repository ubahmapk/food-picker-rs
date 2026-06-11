# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-06-10

### Added

- Rust/Axum port of the Python/Flask food-picker app
- Full REST API: places, categories, pick, import/export, about
- Vanilla JS SPA frontend (Pico CSS) with category filtering, veto, and management UI
- TOML-based persistence with atomic writes
- Integration test suite (29 tests) covering all API endpoints and error paths
- Multi-stage Docker build targeting `debian:bookworm-slim`
- `docker-compose.yml` for local container development
- GitHub Actions CI workflow: `cargo fmt`, `cargo clippy`, `cargo test` on push/PR to main
- GitHub Actions release workflow: semver-tagged Docker image pushed to GHCR on `v*` tag

[Unreleased]: https://github.com/ubahmapk/food-picker-rs/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/ubahmapk/food-picker-rs/releases/tag/v0.1.0
