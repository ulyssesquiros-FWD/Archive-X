use std::str::FromStr;

use chrono::NaiveDate;
use sqlx::PgPool;
use url::Url;
use uuid::Uuid;

use crate::errors::AppError;
use crate::models::case_file::{
    CaseCategory, CaseClassification, CaseFile, CaseFilter, CaseFormInput, CaseStatus,
    DashboardStats, ValidatedCaseInput,
};
use crate::repositories::case_repository;

const RELATED_FILES_LIMIT: i64 = 6;

/// Validates and normalizes HTML form payloads on the server.
pub fn validate_case_form(input: &CaseFormInput) -> Result<ValidatedCaseInput, Vec<String>> {
    let mut errors = Vec::new();

    let title = input.title.trim().to_string();
    let title_len = title.chars().count();
    if !(3..=180).contains(&title_len) {
        errors.push("Title must be between 3 and 180 characters.".to_string());
    }

    let category = match CaseCategory::from_str(&input.category) {
        Ok(val) => Some(val),
        Err(()) => {
            errors.push("Selected category is not valid.".to_string());
            None
        }
    };

    let location = input.location.trim().to_string();
    let location_len = location.chars().count();
    if !(2..=160).contains(&location_len) {
        errors.push("Location must be between 2 and 160 characters.".to_string());
    }

    let incident_date = match NaiveDate::parse_from_str(input.incident_date.trim(), "%Y-%m-%d") {
        Ok(date) => Some(date),
        Err(_) => {
            errors.push("Incident date must follow YYYY-MM-DD format.".to_string());
            None
        }
    };

    let summary = input.summary.trim().to_string();
    let summary_len = summary.chars().count();
    if !(10..=500).contains(&summary_len) {
        errors.push("Summary must be between 10 and 500 characters.".to_string());
    }

    let description = input.description.trim().to_string();
    let description_len = description.chars().count();
    if !(10..=10_000).contains(&description_len) {
        errors.push("Full description must be between 10 and 10,000 characters.".to_string());
    }

    let trimmed_url = input.evidence_url.trim();
    let evidence_url = if trimmed_url.is_empty() {
        None
    } else {
        match Url::parse(trimmed_url) {
            Ok(parsed) if matches!(parsed.scheme(), "http" | "https") && parsed.has_host() => {
                Some(parsed.to_string())
            }
            _ => {
                errors.push(
                    "Evidence URL must be a valid http:// or https:// web address.".to_string(),
                );
                None
            }
        }
    };

    let status = match CaseStatus::from_str(&input.status) {
        Ok(val) => Some(val),
        Err(()) => {
            errors.push("Selected status is not valid.".to_string());
            None
        }
    };

    let classification = match CaseClassification::from_str(&input.classification) {
        Ok(val) => Some(val),
        Err(()) => {
            errors.push("Selected classification level is not valid.".to_string());
            None
        }
    };

    if !errors.is_empty() {
        return Err(errors);
    }

    Ok(ValidatedCaseInput {
        title,
        category: category.expect("checked above"),
        location,
        incident_date: incident_date.expect("checked above"),
        summary,
        description,
        evidence_url,
        status: status.expect("checked above"),
        classification: classification.expect("checked above"),
    })
}

pub async fn get_dashboard_data(
    pool: &PgPool,
    filter: &CaseFilter,
) -> Result<(DashboardStats, Vec<CaseFile>), AppError> {
    let stats = case_repository::get_stats(pool).await?;
    let cases = case_repository::list(pool, filter).await?;
    Ok((stats, cases))
}

pub async fn get_dossier_with_related(
    pool: &PgPool,
    id: Uuid,
) -> Result<(CaseFile, Vec<CaseFile>), AppError> {
    let case_file = case_repository::find_by_id(pool, id)
        .await?
        .ok_or(AppError::NotFound)?;
    let related = case_repository::find_related(pool, &case_file, RELATED_FILES_LIMIT).await?;
    Ok((case_file, related))
}

pub async fn get_case_by_id(pool: &PgPool, id: Uuid) -> Result<CaseFile, AppError> {
    case_repository::find_by_id(pool, id)
        .await?
        .ok_or(AppError::NotFound)
}

pub async fn create_case(pool: &PgPool, input: &ValidatedCaseInput) -> Result<CaseFile, AppError> {
    case_repository::create(pool, input).await
}

pub async fn update_case(
    pool: &PgPool,
    id: Uuid,
    input: &ValidatedCaseInput,
) -> Result<CaseFile, AppError> {
    case_repository::update(pool, id, input)
        .await?
        .ok_or(AppError::NotFound)
}

pub async fn delete_case(pool: &PgPool, id: Uuid) -> Result<(), AppError> {
    let deleted = case_repository::delete(pool, id).await?;
    if !deleted {
        return Err(AppError::NotFound);
    }
    Ok(())
}
