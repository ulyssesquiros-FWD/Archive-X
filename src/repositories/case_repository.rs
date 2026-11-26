use sqlx::{PgPool, Postgres, QueryBuilder};
use uuid::Uuid;

use crate::errors::AppError;
use crate::models::case_file::{
    CaseFile, CaseFilter, DashboardStats, SortOrder, ValidatedCaseInput,
};

/// Computes dashboard telemetry counts directly in PostgreSQL.
pub async fn get_stats(pool: &PgPool) -> Result<DashboardStats, AppError> {
    let stats = sqlx::query_as::<_, DashboardStats>(
        r#"
        SELECT
            COUNT(*)::bigint AS total_cases,
            COUNT(*) FILTER (WHERE status = 'OPEN')::bigint AS open_cases,
            COUNT(*) FILTER (WHERE status = 'INVESTIGATING')::bigint AS investigating_cases,
            COUNT(*) FILTER (WHERE status = 'RESOLVED')::bigint AS resolved_cases
        FROM case_files
        "#,
    )
    .fetch_one(pool)
    .await?;

    Ok(stats)
}

/// Lists dossiers using parameterized search/filters and an allow-listed sort order.
pub async fn list(pool: &PgPool, filter: &CaseFilter) -> Result<Vec<CaseFile>, AppError> {
    let mut qb: QueryBuilder<Postgres> = QueryBuilder::new(
        "SELECT id, case_code, title, category, location, incident_date, summary, description, evidence_url, status, classification, created_at, updated_at FROM case_files WHERE 1=1",
    );

    if let Some(search) = &filter.search {
        let pattern = format!("%{search}%");
        qb.push(" AND (title ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR case_code ILIKE ");
        qb.push_bind(pattern);
        qb.push(")");
    }

    if let Some(category) = filter.category {
        qb.push(" AND category = ");
        qb.push_bind(category.as_db_str());
    }

    if let Some(status) = filter.status {
        qb.push(" AND status = ");
        qb.push_bind(status.as_db_str());
    }

    if let Some(classification) = filter.classification {
        qb.push(" AND classification = ");
        qb.push_bind(classification.as_db_str());
    }

    let order_clause = match filter.sort {
        SortOrder::CreatedDesc => " ORDER BY created_at DESC, case_code DESC",
        SortOrder::CreatedAsc => " ORDER BY created_at ASC, case_code ASC",
        SortOrder::IncidentDesc => " ORDER BY incident_date DESC, created_at DESC",
        SortOrder::IncidentAsc => " ORDER BY incident_date ASC, created_at ASC",
    };
    qb.push(order_clause);

    let cases = qb.build_query_as::<CaseFile>().fetch_all(pool).await?;
    Ok(cases)
}

/// Fetches a single dossier by its UUID.
pub async fn find_by_id(pool: &PgPool, id: Uuid) -> Result<Option<CaseFile>, AppError> {
    let case_file = sqlx::query_as::<_, CaseFile>(
        r#"
        SELECT id, case_code, title, category, location, incident_date, summary, description, evidence_url, status, classification, created_at, updated_at
        FROM case_files
        WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;

    Ok(case_file)
}

/// Finds other dossiers sharing category or location using PostgreSQL matching.
pub async fn find_related(
    pool: &PgPool,
    case_file: &CaseFile,
    limit: i64,
) -> Result<Vec<CaseFile>, AppError> {
    let related = sqlx::query_as::<_, CaseFile>(
        r#"
        SELECT id, case_code, title, category, location, incident_date, summary, description, evidence_url, status, classification, created_at, updated_at
        FROM case_files
        WHERE id <> $1
          AND (category = $2 OR LOWER(location) = LOWER($3))
        ORDER BY
            CASE
                WHEN category = $2 AND LOWER(location) = LOWER($3) THEN 0
                ELSE 1
            END,
            incident_date DESC,
            created_at DESC
        LIMIT $4
        "#,
    )
    .bind(case_file.id)
    .bind(&case_file.category)
    .bind(&case_file.location)
    .bind(limit)
    .fetch_all(pool)
    .await?;

    Ok(related)
}

/// Inserts a new CaseFile with an atomic, concurrency-safe PostgreSQL sequence case_code.
pub async fn create(pool: &PgPool, input: &ValidatedCaseInput) -> Result<CaseFile, AppError> {
    let created = sqlx::query_as::<_, CaseFile>(
        r#"
        INSERT INTO case_files (
            case_code,
            title,
            category,
            location,
            incident_date,
            summary,
            description,
            evidence_url,
            status,
            classification
        )
        VALUES (
            'AX-' || TO_CHAR(CURRENT_DATE, 'YYYY') || '-' || LPAD(nextval('case_code_seq')::text, 4, '0'),
            $1,
            $2,
            $3,
            $4,
            $5,
            $6,
            $7,
            $8,
            $9
        )
        RETURNING id, case_code, title, category, location, incident_date, summary, description, evidence_url, status, classification, created_at, updated_at
        "#,
    )
    .bind(&input.title)
    .bind(input.category.as_db_str())
    .bind(&input.location)
    .bind(input.incident_date)
    .bind(&input.summary)
    .bind(&input.description)
    .bind(&input.evidence_url)
    .bind(input.status.as_db_str())
    .bind(input.classification.as_db_str())
    .fetch_one(pool)
    .await?;

    Ok(created)
}

/// Updates an existing CaseFile and refreshes updated_at.
pub async fn update(
    pool: &PgPool,
    id: Uuid,
    input: &ValidatedCaseInput,
) -> Result<Option<CaseFile>, AppError> {
    let updated = sqlx::query_as::<_, CaseFile>(
        r#"
        UPDATE case_files
        SET
            title = $2,
            category = $3,
            location = $4,
            incident_date = $5,
            summary = $6,
            description = $7,
            evidence_url = $8,
            status = $9,
            classification = $10,
            updated_at = NOW()
        WHERE id = $1
        RETURNING id, case_code, title, category, location, incident_date, summary, description, evidence_url, status, classification, created_at, updated_at
        "#,
    )
    .bind(id)
    .bind(&input.title)
    .bind(input.category.as_db_str())
    .bind(&input.location)
    .bind(input.incident_date)
    .bind(&input.summary)
    .bind(&input.description)
    .bind(&input.evidence_url)
    .bind(input.status.as_db_str())
    .bind(input.classification.as_db_str())
    .fetch_optional(pool)
    .await?;

    Ok(updated)
}

/// Deletes a CaseFile by UUID. Returns true if a record was deleted.
pub async fn delete(pool: &PgPool, id: Uuid) -> Result<bool, AppError> {
    let result = sqlx::query("DELETE FROM case_files WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;

    Ok(result.rows_affected() > 0)
}
