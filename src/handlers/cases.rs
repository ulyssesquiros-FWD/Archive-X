use askama::Template;
use askama_web::WebTemplate;
use axum::{
    extract::{Form, Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Redirect, Response},
};
use axum_extra::extract::CookieJar;
use serde::Deserialize;
use uuid::Uuid;

use crate::AppState;
use crate::errors::AppError;
use crate::models::case_file::{
    CaseCategory, CaseClassification, CaseFile, CaseFormInput, CaseStatus,
};
use crate::security;
use crate::services::case_service;

#[derive(Debug, Default, Deserialize)]
pub struct DetailQuery {
    #[serde(default)]
    pub notice: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct CsrfOnlyForm {
    #[serde(default)]
    pub csrf_token: String,
}

#[derive(Template, WebTemplate)]
#[template(path = "case_detail.html")]
pub struct CaseDetailTemplate {
    pub case_file: CaseFile,
    pub related_files: Vec<CaseFile>,
    pub is_authenticated: bool,
    pub csrf_token: String,
    pub flash: Option<String>,
}

#[derive(Template, WebTemplate)]
#[template(path = "case_form.html")]
pub struct CaseFormTemplate {
    pub is_edit: bool,
    pub case_id: String,
    pub case_code: Option<String>,
    pub form_action: String,
    pub cancel_url: String,
    pub form: CaseFormInput,
    pub errors: Vec<String>,
    pub categories: &'static [CaseCategory],
    pub statuses: &'static [CaseStatus],
    pub classifications: &'static [CaseClassification],
    pub is_authenticated: bool,
    pub csrf_token: String,
    pub flash: Option<String>,
}

fn detail_notice(code: &str) -> Option<String> {
    match code.trim() {
        "created" => {
            Some("New dossier classified and committed to PostgreSQL archive.".to_string())
        }
        "updated" => Some("Dossier updates saved successfully.".to_string()),
        _ => None,
    }
}

/// GET /cases/{id} — Pantalla 2: Case Dossier + Related Files.
pub async fn show(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(id): Path<Uuid>,
    Query(query): Query<DetailQuery>,
) -> Result<CaseDetailTemplate, AppError> {
    let session = security::current_session(&state.pool, &state.config, &jar).await?;
    let (case_file, related_files) =
        case_service::get_dossier_with_related(&state.pool, id).await?;

    Ok(CaseDetailTemplate {
        case_file,
        related_files,
        is_authenticated: session.is_some(),
        csrf_token: session.map(|s| s.csrf_token).unwrap_or_default(),
        flash: detail_notice(&query.notice),
    })
}

/// GET /cases/new — Pantalla 3 (Create mode, requires admin session).
pub async fn new_form(State(state): State<AppState>, jar: CookieJar) -> Result<Response, AppError> {
    let Some(session) = security::current_session(&state.pool, &state.config, &jar).await? else {
        return Ok(Redirect::to("/login?next=/cases/new").into_response());
    };

    let form = CaseFormInput {
        category: CaseCategory::UnknownSignal.as_db_str().to_string(),
        status: CaseStatus::Open.as_db_str().to_string(),
        classification: CaseClassification::Restricted.as_db_str().to_string(),
        ..Default::default()
    };

    let tpl = CaseFormTemplate {
        is_edit: false,
        case_id: String::new(),
        case_code: None,
        form_action: "/cases".to_string(),
        cancel_url: "/".to_string(),
        form,
        errors: Vec::new(),
        categories: &CaseCategory::ALL,
        statuses: &CaseStatus::ALL,
        classifications: &CaseClassification::ALL,
        is_authenticated: true,
        csrf_token: session.csrf_token,
        flash: None,
    };

    Ok(tpl.into_response())
}

/// POST /cases — Creates a new dossier (requires admin session + CSRF).
pub async fn create(
    State(state): State<AppState>,
    jar: CookieJar,
    Form(input): Form<CaseFormInput>,
) -> Result<Response, AppError> {
    let session = security::require_admin(&state.pool, &state.config, &jar).await?;
    security::verify_session_csrf(&session, &input.csrf_token)?;

    match case_service::validate_case_form(&input) {
        Ok(validated) => {
            let created = case_service::create_case(&state.pool, &validated).await?;
            Ok(Redirect::to(&format!("/cases/{}?notice=created", created.id)).into_response())
        }
        Err(errors) => {
            let tpl = CaseFormTemplate {
                is_edit: false,
                case_id: String::new(),
                case_code: None,
                form_action: "/cases".to_string(),
                cancel_url: "/".to_string(),
                form: input,
                errors,
                categories: &CaseCategory::ALL,
                statuses: &CaseStatus::ALL,
                classifications: &CaseClassification::ALL,
                is_authenticated: true,
                csrf_token: session.csrf_token,
                flash: None,
            };
            Ok((StatusCode::UNPROCESSABLE_ENTITY, tpl).into_response())
        }
    }
}

/// GET /cases/{id}/edit — Pantalla 3 (Edit mode, requires admin session).
pub async fn edit_form(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(id): Path<Uuid>,
) -> Result<Response, AppError> {
    let Some(session) = security::current_session(&state.pool, &state.config, &jar).await? else {
        return Ok(Redirect::to(&format!("/login?next=/cases/{id}/edit")).into_response());
    };

    let case_file = case_service::get_case_by_id(&state.pool, id).await?;
    let form = CaseFormInput::from_case(&case_file);

    let tpl = CaseFormTemplate {
        is_edit: true,
        case_id: case_file.id.to_string(),
        case_code: Some(case_file.case_code),
        form_action: format!("/cases/{id}"),
        cancel_url: format!("/cases/{id}"),
        form,
        errors: Vec::new(),
        categories: &CaseCategory::ALL,
        statuses: &CaseStatus::ALL,
        classifications: &CaseClassification::ALL,
        is_authenticated: true,
        csrf_token: session.csrf_token,
        flash: None,
    };

    Ok(tpl.into_response())
}

/// POST /cases/{id} — Updates an existing dossier (requires admin session + CSRF).
pub async fn update(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(id): Path<Uuid>,
    Form(input): Form<CaseFormInput>,
) -> Result<Response, AppError> {
    let session = security::require_admin(&state.pool, &state.config, &jar).await?;
    security::verify_session_csrf(&session, &input.csrf_token)?;

    let existing = case_service::get_case_by_id(&state.pool, id).await?;

    match case_service::validate_case_form(&input) {
        Ok(validated) => {
            let updated = case_service::update_case(&state.pool, id, &validated).await?;
            Ok(Redirect::to(&format!("/cases/{}?notice=updated", updated.id)).into_response())
        }
        Err(errors) => {
            let tpl = CaseFormTemplate {
                is_edit: true,
                case_id: existing.id.to_string(),
                case_code: Some(existing.case_code),
                form_action: format!("/cases/{id}"),
                cancel_url: format!("/cases/{id}"),
                form: input,
                errors,
                categories: &CaseCategory::ALL,
                statuses: &CaseStatus::ALL,
                classifications: &CaseClassification::ALL,
                is_authenticated: true,
                csrf_token: session.csrf_token,
                flash: None,
            };
            Ok((StatusCode::UNPROCESSABLE_ENTITY, tpl).into_response())
        }
    }
}

/// POST /cases/{id}/delete — Permanently removes a dossier (requires admin session + CSRF).
pub async fn delete(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(id): Path<Uuid>,
    Form(input): Form<CsrfOnlyForm>,
) -> Result<Redirect, AppError> {
    let session = security::require_admin(&state.pool, &state.config, &jar).await?;
    security::verify_session_csrf(&session, &input.csrf_token)?;

    case_service::delete_case(&state.pool, id).await?;
    Ok(Redirect::to("/?notice=deleted"))
}
