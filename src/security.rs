use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{SaltString, rand_core::OsRng as ArgonOsRng},
};
use axum::{
    extract::Request,
    http::{HeaderValue, header},
    middleware::Next,
    response::Response,
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use chrono::{Duration, Utc};
use rand::RngCore;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use subtle::ConstantTimeEq;

use crate::config::AppConfig;
use crate::errors::AppError;
use crate::repositories::session_repository::{self, AdminSession};

pub const SESSION_COOKIE_NAME: &str = "ax_session";
const SESSION_TTL_HOURS: i64 = 12;

/// Hashes an administrator password using Argon2id with a random salt.
pub fn hash_password(plain_password: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut ArgonOsRng);
    let hash = Argon2::default()
        .hash_password(plain_password.as_bytes(), &salt)
        .map_err(|err| AppError::Internal(format!("Password hashing failed: {err}")))?;
    Ok(hash.to_string())
}

/// Verifies a candidate password against an Argon2 PHC string.
pub fn verify_password(plain_password: &str, phc_hash: &str) -> bool {
    let Ok(parsed_hash) = PasswordHash::new(phc_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(plain_password.as_bytes(), &parsed_hash)
        .is_ok()
}

/// Generates a 256-bit cryptographically random hex token.
pub fn generate_random_hex_token() -> String {
    let mut bytes = [0_u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Computes a keyed SHA-256 digest of a raw session token using SESSION_SECRET.
pub fn hash_session_token(raw_token: &str, session_secret: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(session_secret.as_bytes());
    hasher.update(b":session:");
    hasher.update(raw_token.as_bytes());
    hex::encode(hasher.finalize())
}

/// Generates a stateless signed CSRF token for the pre-authentication login form.
pub fn generate_login_csrf_token(session_secret: &str) -> String {
    let mut nonce = [0_u8; 16];
    rand::rngs::OsRng.fill_bytes(&mut nonce);
    let nonce_hex = hex::encode(nonce);
    let sig = sign_login_nonce(&nonce_hex, session_secret);
    format!("{nonce_hex}.{sig}")
}

/// Validates a stateless login CSRF token in constant time.
pub fn verify_login_csrf_token(token: &str, session_secret: &str) -> bool {
    let Some((nonce_hex, provided_sig)) = token.split_once('.') else {
        return false;
    };
    if nonce_hex.len() != 32 || provided_sig.len() != 64 {
        return false;
    }
    let expected_sig = sign_login_nonce(nonce_hex, session_secret);
    constant_time_eq(provided_sig, &expected_sig)
}

fn sign_login_nonce(nonce_hex: &str, session_secret: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(session_secret.as_bytes());
    hasher.update(b":login_csrf:");
    hasher.update(nonce_hex.as_bytes());
    hex::encode(hasher.finalize())
}

/// Compares two strings in constant time to prevent timing side-channels on CSRF checks.
pub fn constant_time_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

/// Creates a new persisted admin session and returns (raw_cookie_token, session_record).
pub async fn create_admin_session(
    pool: &PgPool,
    config: &AppConfig,
) -> Result<(String, AdminSession), AppError> {
    let _ = session_repository::purge_expired(pool).await;
    let raw_token = generate_random_hex_token();
    let token_hash = hash_session_token(&raw_token, &config.session_secret);
    let csrf_token = generate_random_hex_token();
    let expires_at = Utc::now() + Duration::hours(SESSION_TTL_HOURS);
    let session = session_repository::create(pool, &token_hash, &csrf_token, expires_at).await?;
    Ok((raw_token, session))
}

/// Resolves the current valid AdminSession from the request CookieJar, if any.
pub async fn current_session(
    pool: &PgPool,
    config: &AppConfig,
    jar: &CookieJar,
) -> Result<Option<AdminSession>, AppError> {
    let Some(cookie) = jar.get(SESSION_COOKIE_NAME) else {
        return Ok(None);
    };
    let raw_token = cookie.value();
    if raw_token.is_empty() {
        return Ok(None);
    }
    let token_hash = hash_session_token(raw_token, &config.session_secret);
    session_repository::find_valid(pool, &token_hash).await
}

/// Requires an authenticated AdminSession, returning AppError::Unauthorized otherwise.
pub async fn require_admin(
    pool: &PgPool,
    config: &AppConfig,
    jar: &CookieJar,
) -> Result<AdminSession, AppError> {
    current_session(pool, config, jar)
        .await?
        .ok_or(AppError::Unauthorized)
}

/// Validates that the submitted CSRF token matches the active AdminSession's token.
pub fn verify_session_csrf(session: &AdminSession, submitted_token: &str) -> Result<(), AppError> {
    if submitted_token.is_empty() || !constant_time_eq(&session.csrf_token, submitted_token) {
        return Err(AppError::Forbidden);
    }
    Ok(())
}

/// Builds a hardened HttpOnly session cookie.
pub fn build_session_cookie(raw_token: String, is_production: bool) -> Cookie<'static> {
    Cookie::build((SESSION_COOKIE_NAME, raw_token))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(is_production)
        .max_age(cookie_duration_hours(SESSION_TTL_HOURS))
        .build()
}

/// Builds an expired cookie to clear the browser session cleanly.
pub fn build_clear_session_cookie(is_production: bool) -> Cookie<'static> {
    Cookie::build((SESSION_COOKIE_NAME, ""))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(is_production)
        .max_age(time::Duration::ZERO)
        .build()
}

fn cookie_duration_hours(hours: i64) -> time::Duration {
    time::Duration::hours(hours)
}

/// Prevents open-redirect attacks by permitting only relative local paths.
pub fn sanitize_next_path(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with('/') && !trimmed.starts_with("//") && !trimmed.contains('\\') {
        trimmed.to_string()
    } else {
        "/".to_string()
    }
}

/// Middleware applying defensive HTTP security headers to all responses.
pub async fn security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();

    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        header::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'self'; style-src 'self' https://fonts.googleapis.com; font-src 'self' https://fonts.gstatic.com; script-src 'self'; img-src 'self' data:; form-action 'self'; base-uri 'self'; frame-ancestors 'none'",
        ),
    );

    response
}
