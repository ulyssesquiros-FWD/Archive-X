use askama::Template;
use askama_web::WebTemplate;
use axum::{
    Json,
    extract::{Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use axum_extra::extract::CookieJar;
use serde_json::json;

use crate::AppState;
use crate::database;
use crate::errors::AppError;
use crate::models::case_file::{
    CaseCategory, CaseClassification, CaseFile, CaseFilter, CaseStatus, DashboardQuery,
    DashboardStats,
};
use crate::security;
use crate::services::case_service;

#[derive(Template, WebTemplate)]
#[template(path = "dashboard.html")]
pub struct DashboardTemplate {
    pub stats: DashboardStats,
    pub cases: Vec<CaseFile>,
    pub query_q: String,
    pub query_category: String,
    pub query_status: String,
    pub query_classification: String,
    pub query_sort: String,
    pub has_active_filters: bool,
    pub categories: &'static [CaseCategory],
    pub statuses: &'static [CaseStatus],
    pub classifications: &'static [CaseClassification],
    pub is_authenticated: bool,
    pub csrf_token: String,
    pub flash: Option<String>,
}

fn resolve_notice(code: &str) -> Option<String> {
    match code.trim() {
        "created" => Some("Dossier registered and assigned a unique archive code.".to_string()),
        "updated" => Some("Dossier record updated successfully.".to_string()),
        "deleted" => Some("Dossier permanently purged from active archive.".to_string()),
        "login" => Some("Administrative clearance verified.".to_string()),
        "logout" => Some("Administrative session terminated.".to_string()),
        _ => None,
    }
}

/// GET / — Pantalla 1: Investigation Dashboard.
pub async fn index(
    State(state): State<AppState>,
    jar: CookieJar,
    Query(query): Query<DashboardQuery>,
) -> Result<DashboardTemplate, AppError> {
    let session = security::current_session(&state.pool, &state.config, &jar).await?;
    let filter = CaseFilter::from_query(&query);
    let (stats, cases) = case_service::get_dashboard_data(&state.pool, &filter).await?;

    Ok(DashboardTemplate {
        stats,
        cases,
        query_q: query.q.trim().to_string(),
        query_category: filter
            .category
            .map(|c| c.as_db_str().to_string())
            .unwrap_or_default(),
        query_status: filter
            .status
            .map(|s| s.as_db_str().to_string())
            .unwrap_or_default(),
        query_classification: filter
            .classification
            .map(|c| c.as_db_str().to_string())
            .unwrap_or_default(),
        query_sort: filter.sort.as_param().to_string(),
        has_active_filters: filter.has_active_filters(),
        categories: &CaseCategory::ALL,
        statuses: &CaseStatus::ALL,
        classifications: &CaseClassification::ALL,
        is_authenticated: session.is_some(),
        csrf_token: session.map(|s| s.csrf_token).unwrap_or_default(),
        flash: resolve_notice(&query.notice),
    })
}

/// GET /health — Readiness probe checking PostgreSQL connectivity.
pub async fn health(State(state): State<AppState>) -> impl IntoResponse {
    match database::check_health(&state.pool).await {
        Ok(()) => (
            StatusCode::OK,
            Json(json!({
                "status": "ok",
                "service": "archive-x",
                "database": "connected"
            })),
        ),
        Err(err) => {
            tracing::error!(error = %err, "Health check failed against PostgreSQL");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({
                    "status": "degraded",
                    "service": "archive-x",
                    "database": "unavailable"
                })),
            )
        }
    }
}
