use std::env;

/// Runtime configuration loaded from environment variables.
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub database_url: String,
    pub admin_password_hash: String,
    pub session_secret: String,
    pub port: u16,
    pub is_production: bool,
}

impl AppConfig {
    /// Parses required and optional environment variables.
    pub fn from_env() -> Result<Self, String> {
        let database_url = env::var("DATABASE_URL")
            .map_err(|_| "DATABASE_URL environment variable is required".to_string())?;
        if database_url.trim().is_empty() {
            return Err("DATABASE_URL must not be empty".to_string());
        }

        let admin_password_hash = env::var("ADMIN_PASSWORD_HASH")
            .map_err(|_| "ADMIN_PASSWORD_HASH environment variable is required".to_string())?;
        if !admin_password_hash.starts_with("$argon2") {
            return Err("ADMIN_PASSWORD_HASH must be a valid Argon2 PHC hash".to_string());
        }

        let session_secret = env::var("SESSION_SECRET")
            .map_err(|_| "SESSION_SECRET environment variable is required".to_string())?;
        if session_secret.trim().len() < 32 {
            return Err("SESSION_SECRET must be at least 32 characters long".to_string());
        }

        let port = match env::var("PORT") {
            Ok(raw) if !raw.trim().is_empty() => raw
                .trim()
                .parse::<u16>()
                .map_err(|_| format!("PORT must be a valid u16 port number, got '{raw}'"))?,
            _ => 8080,
        };

        let app_env = env::var("APP_ENV").unwrap_or_else(|_| "development".to_string());
        let is_production = app_env.eq_ignore_ascii_case("production");

        Ok(Self {
            database_url,
            admin_password_hash,
            session_secret,
            port,
            is_production,
        })
    }
}
