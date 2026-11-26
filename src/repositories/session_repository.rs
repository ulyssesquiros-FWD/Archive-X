use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::errors::AppError;

/// Active administrative session persisted in PostgreSQL.
#[derive(Debug, Clone, FromRow)]
pub struct AdminSession {
    pub id: Uuid,
    pub token_hash: String,
    pub csrf_token: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

/// Persists a newly issued hashed session token and CSRF token.
pub async fn create(
    pool: &PgPool,
    token_hash: &str,
    csrf_token: &str,
    expires_at: DateTime<Utc>,
) -> Result<AdminSession, AppError> {
    let session = sqlx::query_as::<_, AdminSession>(
        r#"
        INSERT INTO admin_sessions (token_hash, csrf_token, expires_at)
        VALUES ($1, $2, $3)
        RETURNING id, token_hash, csrf_token, created_at, expires_at
        "#,
    )
    .bind(token_hash)
    .bind(csrf_token)
    .bind(expires_at)
    .fetch_one(pool)
    .await?;

    Ok(session)
}

/// Finds a non-expired session matching the hashed token.
pub async fn find_valid(pool: &PgPool, token_hash: &str) -> Result<Option<AdminSession>, AppError> {
    let session = sqlx::query_as::<_, AdminSession>(
        r#"
        SELECT id, token_hash, csrf_token, created_at, expires_at
        FROM admin_sessions
        WHERE token_hash = $1 AND expires_at > NOW()
        "#,
    )
    .bind(token_hash)
    .fetch_optional(pool)
    .await?;

    Ok(session)
}

/// Invalidates a session on logout.
pub async fn delete_by_hash(pool: &PgPool, token_hash: &str) -> Result<(), AppError> {
    sqlx::query("DELETE FROM admin_sessions WHERE token_hash = $1")
        .bind(token_hash)
        .execute(pool)
        .await?;

    Ok(())
}

/// Removes expired sessions to keep the auxiliary table compact.
pub async fn purge_expired(pool: &PgPool) -> Result<u64, AppError> {
    let result = sqlx::query("DELETE FROM admin_sessions WHERE expires_at <= NOW()")
        .execute(pool)
        .await?;

    Ok(result.rows_affected())
}
