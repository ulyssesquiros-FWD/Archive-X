pub mod config;
pub mod database;
pub mod errors;
pub mod handlers;
pub mod models;
pub mod repositories;
pub mod security;
pub mod services;

use axum::{
    Router, middleware,
    routing::{get, post},
};
use sqlx::PgPool;
use tower_http::{
    compression::CompressionLayer, limit::RequestBodyLimitLayer, services::ServeDir,
    trace::TraceLayer,
};

use crate::config::AppConfig;

/// Shared application state injected into Axum handlers.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: AppConfig,
}

/// Builds the complete Axum router with routes, static assets, limits, and security headers.
pub fn build_router(state: AppState) -> Router {
    let static_service = ServeDir::new("static");

    Router::new()
        .route("/", get(handlers::dashboard::index))
        .route("/health", get(handlers::dashboard::health))
        .route(
            "/login",
            get(handlers::auth::login_form).post(handlers::auth::login_submit),
        )
        .route("/logout", post(handlers::auth::logout))
        .route("/cases", post(handlers::cases::create))
        .route("/cases/new", get(handlers::cases::new_form))
        .route(
            "/cases/{id}",
            get(handlers::cases::show).post(handlers::cases::update),
        )
        .route("/cases/{id}/edit", get(handlers::cases::edit_form))
        .route("/cases/{id}/delete", post(handlers::cases::delete))
        .nest_service("/static", static_service)
        .layer(middleware::from_fn(security::security_headers))
        .layer(RequestBodyLimitLayer::new(1024 * 1024))
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
