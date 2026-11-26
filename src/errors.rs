use askama::Template;
use axum::{
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};
use thiserror::Error;

/// Unified application error type that never exposes internal traces or SQL details to clients.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("Requested dossier or resource was not found")]
    NotFound,

    #[error("Authentication required")]
    Unauthorized,

    #[error("Security clearance or CSRF verification failed")]
    Forbidden,

    #[error("{0}")]
    BadRequest(String),

    #[error("Validation error")]
    Validation(Vec<String>),

    #[error("Database operation failed")]
    Database(#[from] sqlx::Error),

    #[error("Internal system error")]
    Internal(String),
}

#[derive(Template)]
#[template(path = "error.html")]
struct ErrorTemplate {
    status_code: u16,
    error_code: &'static str,
    headline: &'static str,
    message: String,
    is_authenticated: bool,
    csrf_token: String,
    flash: Option<String>,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, error_code, headline, public_message) = match &self {
            AppError::NotFound => (
                StatusCode::NOT_FOUND,
                "AX-ERR-404",
                "DOSSIER NOT FOUND",
                "The requested classified record does not exist or has been purged from active containment.".to_string(),
            ),
            AppError::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                "AX-ERR-401",
                "CLEARANCE REQUIRED",
                "Administrative clearance is required to perform this archive operation.".to_string(),
            ),
            AppError::Forbidden => (
                StatusCode::FORBIDDEN,
                "AX-ERR-403",
                "SECURITY PROTOCOL VIOLATION",
                "Session token or CSRF verification failed. Reload the terminal and retry.".to_string(),
            ),
            AppError::BadRequest(msg) => (
                StatusCode::BAD_REQUEST,
                "AX-ERR-400",
                "MALFORMED TRANSMISSION",
                msg.clone(),
            ),
            AppError::Validation(errors) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "AX-ERR-422",
                "VALIDATION FAILURE",
                errors.join(" "),
            ),
            AppError::Database(err) => {
                tracing::error!(error = %err, "PostgreSQL error intercepted");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "AX-ERR-500",
                    "ARCHIVE STORAGE FAULT",
                    "Unable to complete the database operation at this time. Please retry shortly."
                        .to_string(),
                )
            }
            AppError::Internal(err) => {
                tracing::error!(error = %err, "Internal application error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "AX-ERR-500",
                    "SYSTEM ANOMALY",
                    "An unexpected internal error occurred while processing the request."
                        .to_string(),
                )
            }
        };

        let tpl = ErrorTemplate {
            status_code: status.as_u16(),
            error_code,
            headline,
            message: public_message,
            is_authenticated: false,
            csrf_token: String::new(),
            flash: None,
        };

        match tpl.render() {
            Ok(body) => (status, Html(body)).into_response(),
            Err(render_err) => {
                tracing::error!(error = %render_err, "Failed to render error template");
                (status, "ARCHIVE X — System error").into_response()
            }
        }
    }
}
