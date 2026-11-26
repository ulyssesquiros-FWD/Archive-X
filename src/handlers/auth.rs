use askama::Template;
use askama_web::WebTemplate;
use axum::{
    extract::{Form, Query, State},
    http::StatusCode,
    response::{IntoResponse, Redirect, Response},
};
use axum_extra::extract::CookieJar;
use serde::Deserialize;

use crate::AppState;
use crate::errors::AppError;
use crate::repositories::session_repository;
use crate::security;

#[derive(Debug, Default, Deserialize)]
pub struct LoginQuery {
    #[serde(default)]
    pub next: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct LoginForm {
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub csrf_token: String,
    #[serde(default)]
    pub next: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct LogoutForm {
    #[serde(default)]
    pub csrf_token: String,
}

#[derive(Template, WebTemplate)]
#[template(path = "login.html")]
pub struct LoginTemplate {
    pub next_path: String,
    pub login_csrf_token: String,
    pub error: Option<String>,
    pub is_authenticated: bool,
    pub csrf_token: String,
    pub flash: Option<String>,
}

/// GET /login — Renders the single-administrator clearance screen.
pub async fn login_form(
    State(state): State<AppState>,
    jar: CookieJar,
    Query(query): Query<LoginQuery>,
) -> Result<Response, AppError> {
    let next_path = security::sanitize_next_path(&query.next);
    if security::current_session(&state.pool, &state.config, &jar)
        .await?
        .is_some()
    {
        return Ok(Redirect::to(&next_path).into_response());
    }

    let login_csrf_token = security::generate_login_csrf_token(&state.config.session_secret);
    let tpl = LoginTemplate {
        next_path,
        login_csrf_token,
        error: None,
        is_authenticated: false,
        csrf_token: String::new(),
        flash: None,
    };

    Ok(tpl.into_response())
}

/// POST /login — Verifies Argon2id administrator credentials and issues HttpOnly session cookie.
pub async fn login_submit(
    State(state): State<AppState>,
    jar: CookieJar,
    Form(form): Form<LoginForm>,
) -> Result<Response, AppError> {
    let next_path = security::sanitize_next_path(&form.next);

    if !security::verify_login_csrf_token(&form.csrf_token, &state.config.session_secret) {
        return Err(AppError::Forbidden);
    }

    if !security::verify_password(&form.password, &state.config.admin_password_hash) {
        let tpl = LoginTemplate {
            next_path,
            login_csrf_token: security::generate_login_csrf_token(&state.config.session_secret),
            error: Some("Invalid clearance passphrase. Access denied.".to_string()),
            is_authenticated: false,
            csrf_token: String::new(),
            flash: None,
        };
        return Ok((StatusCode::UNAUTHORIZED, tpl).into_response());
    }

    let (raw_token, _session) = security::create_admin_session(&state.pool, &state.config).await?;
    let cookie = security::build_session_cookie(raw_token, state.config.is_production);
    let updated_jar = jar.add(cookie);

    let redirect_target = if next_path == "/" {
        "/?notice=login".to_string()
    } else {
        next_path
    };

    Ok((updated_jar, Redirect::to(&redirect_target)).into_response())
}

/// POST /logout — Terminates the persisted session and clears the cookie.
pub async fn logout(
    State(state): State<AppState>,
    jar: CookieJar,
    Form(form): Form<LogoutForm>,
) -> Result<Response, AppError> {
    let session = security::require_admin(&state.pool, &state.config, &jar).await?;
    security::verify_session_csrf(&session, &form.csrf_token)?;

    if let Some(cookie) = jar.get(security::SESSION_COOKIE_NAME) {
        let token_hash = security::hash_session_token(cookie.value(), &state.config.session_secret);
        session_repository::delete_by_hash(&state.pool, &token_hash).await?;
    }

    let updated_jar = jar.add(security::build_clear_session_cookie(
        state.config.is_production,
    ));

    Ok((updated_jar, Redirect::to("/?notice=logout")).into_response())
}
