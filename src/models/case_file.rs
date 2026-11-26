use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

/// Valid anomaly categories enforced by both backend validation and PostgreSQL CHECK constraints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaseCategory {
    UnknownSignal,
    TemporalAnomaly,
    UnidentifiedObject,
    StrangeSighting,
    EnvironmentalEvent,
    UnexplainedTestimony,
    Other,
}

impl CaseCategory {
    pub const ALL: [CaseCategory; 7] = [
        CaseCategory::UnknownSignal,
        CaseCategory::TemporalAnomaly,
        CaseCategory::UnidentifiedObject,
        CaseCategory::StrangeSighting,
        CaseCategory::EnvironmentalEvent,
        CaseCategory::UnexplainedTestimony,
        CaseCategory::Other,
    ];

    pub const fn as_db_str(&self) -> &'static str {
        match self {
            CaseCategory::UnknownSignal => "UNKNOWN_SIGNAL",
            CaseCategory::TemporalAnomaly => "TEMPORAL_ANOMALY",
            CaseCategory::UnidentifiedObject => "UNIDENTIFIED_OBJECT",
            CaseCategory::StrangeSighting => "STRANGE_SIGHTING",
            CaseCategory::EnvironmentalEvent => "ENVIRONMENTAL_EVENT",
            CaseCategory::UnexplainedTestimony => "UNEXPLAINED_TESTIMONY",
            CaseCategory::Other => "OTHER",
        }
    }

    pub const fn label(&self) -> &'static str {
        match self {
            CaseCategory::UnknownSignal => "UNKNOWN SIGNAL",
            CaseCategory::TemporalAnomaly => "TEMPORAL ANOMALY",
            CaseCategory::UnidentifiedObject => "UNIDENTIFIED OBJECT",
            CaseCategory::StrangeSighting => "STRANGE SIGHTING",
            CaseCategory::EnvironmentalEvent => "ENVIRONMENTAL EVENT",
            CaseCategory::UnexplainedTestimony => "UNEXPLAINED TESTIMONY",
            CaseCategory::Other => "OTHER",
        }
    }
}

impl fmt::Display for CaseCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_db_str())
    }
}

impl FromStr for CaseCategory {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim() {
            "UNKNOWN_SIGNAL" => Ok(CaseCategory::UnknownSignal),
            "TEMPORAL_ANOMALY" => Ok(CaseCategory::TemporalAnomaly),
            "UNIDENTIFIED_OBJECT" => Ok(CaseCategory::UnidentifiedObject),
            "STRANGE_SIGHTING" => Ok(CaseCategory::StrangeSighting),
            "ENVIRONMENTAL_EVENT" => Ok(CaseCategory::EnvironmentalEvent),
            "UNEXPLAINED_TESTIMONY" => Ok(CaseCategory::UnexplainedTestimony),
            "OTHER" => Ok(CaseCategory::Other),
            _ => Err(()),
        }
    }
}

/// Investigation lifecycle states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaseStatus {
    Open,
    Investigating,
    Archived,
    Resolved,
}

impl CaseStatus {
    pub const ALL: [CaseStatus; 4] = [
        CaseStatus::Open,
        CaseStatus::Investigating,
        CaseStatus::Archived,
        CaseStatus::Resolved,
    ];

    pub const fn as_db_str(&self) -> &'static str {
        match self {
            CaseStatus::Open => "OPEN",
            CaseStatus::Investigating => "INVESTIGATING",
            CaseStatus::Archived => "ARCHIVED",
            CaseStatus::Resolved => "RESOLVED",
        }
    }

    pub const fn css_modifier(&self) -> &'static str {
        match self {
            CaseStatus::Open => "status-open",
            CaseStatus::Investigating => "status-investigating",
            CaseStatus::Archived => "status-archived",
            CaseStatus::Resolved => "status-resolved",
        }
    }
}

impl fmt::Display for CaseStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_db_str())
    }
}

impl FromStr for CaseStatus {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim() {
            "OPEN" => Ok(CaseStatus::Open),
            "INVESTIGATING" => Ok(CaseStatus::Investigating),
            "ARCHIVED" => Ok(CaseStatus::Archived),
            "RESOLVED" => Ok(CaseStatus::Resolved),
            _ => Err(()),
        }
    }
}

/// Dossier security classification levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaseClassification {
    Public,
    Restricted,
    Classified,
}

impl CaseClassification {
    pub const ALL: [CaseClassification; 3] = [
        CaseClassification::Public,
        CaseClassification::Restricted,
        CaseClassification::Classified,
    ];

    pub const fn as_db_str(&self) -> &'static str {
        match self {
            CaseClassification::Public => "PUBLIC",
            CaseClassification::Restricted => "RESTRICTED",
            CaseClassification::Classified => "CLASSIFIED",
        }
    }

    pub const fn css_modifier(&self) -> &'static str {
        match self {
            CaseClassification::Public => "class-public",
            CaseClassification::Restricted => "class-restricted",
            CaseClassification::Classified => "class-classified",
        }
    }
}

impl fmt::Display for CaseClassification {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_db_str())
    }
}

impl FromStr for CaseClassification {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim() {
            "PUBLIC" => Ok(CaseClassification::Public),
            "RESTRICTED" => Ok(CaseClassification::Restricted),
            "CLASSIFIED" => Ok(CaseClassification::Classified),
            _ => Err(()),
        }
    }
}

/// Primary persisted entity representing a fictional anomaly dossier.
#[derive(Debug, Clone, FromRow, Serialize)]
pub struct CaseFile {
    pub id: Uuid,
    pub case_code: String,
    pub title: String,
    pub category: String,
    pub location: String,
    pub incident_date: NaiveDate,
    pub summary: String,
    pub description: String,
    pub evidence_url: Option<String>,
    pub status: String,
    pub classification: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl CaseFile {
    pub fn category_label(&self) -> &'static str {
        CaseCategory::from_str(&self.category)
            .map(|c| c.label())
            .unwrap_or("OTHER")
    }

    pub fn status_modifier(&self) -> &'static str {
        CaseStatus::from_str(&self.status)
            .map(|s| s.css_modifier())
            .unwrap_or("status-open")
    }

    pub fn classification_modifier(&self) -> &'static str {
        CaseClassification::from_str(&self.classification)
            .map(|c| c.css_modifier())
            .unwrap_or("class-restricted")
    }

    pub fn incident_date_formatted(&self) -> String {
        self.incident_date.format("%Y-%m-%d").to_string()
    }

    pub fn created_at_formatted(&self) -> String {
        self.created_at.format("%Y-%m-%d %H:%M UTC").to_string()
    }

    pub fn updated_at_formatted(&self) -> String {
        self.updated_at.format("%Y-%m-%d %H:%M UTC").to_string()
    }

    pub fn has_evidence(&self) -> bool {
        self.evidence_url
            .as_deref()
            .is_some_and(|u| !u.trim().is_empty())
    }

    pub fn evidence_href(&self) -> &str {
        self.evidence_url.as_deref().unwrap_or("")
    }
}

/// Aggregate telemetry counts calculated directly in PostgreSQL.
#[derive(Debug, Clone, Default, FromRow)]
pub struct DashboardStats {
    pub total_cases: i64,
    pub open_cases: i64,
    pub investigating_cases: i64,
    pub resolved_cases: i64,
}

/// Supported dashboard sort orders (strictly allow-listed in SQL).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortOrder {
    #[default]
    CreatedDesc,
    CreatedAsc,
    IncidentDesc,
    IncidentAsc,
}

impl SortOrder {
    pub fn parse(raw: Option<&str>) -> Self {
        match raw.map(str::trim) {
            Some("created_asc") => SortOrder::CreatedAsc,
            Some("incident_desc") => SortOrder::IncidentDesc,
            Some("incident_asc") => SortOrder::IncidentAsc,
            _ => SortOrder::CreatedDesc,
        }
    }

    pub const fn as_param(&self) -> &'static str {
        match self {
            SortOrder::CreatedDesc => "created_desc",
            SortOrder::CreatedAsc => "created_asc",
            SortOrder::IncidentDesc => "incident_desc",
            SortOrder::IncidentAsc => "incident_asc",
        }
    }
}

/// Query parameters accepted by the dashboard route.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct DashboardQuery {
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub classification: String,
    #[serde(default)]
    pub sort: String,
    #[serde(default)]
    pub notice: String,
}

/// Normalized filter object passed to the repository.
#[derive(Debug, Clone, Default)]
pub struct CaseFilter {
    pub search: Option<String>,
    pub category: Option<CaseCategory>,
    pub status: Option<CaseStatus>,
    pub classification: Option<CaseClassification>,
    pub sort: SortOrder,
}

impl CaseFilter {
    pub fn from_query(query: &DashboardQuery) -> Self {
        let search = {
            let trimmed = query.q.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        };

        Self {
            search,
            category: CaseCategory::from_str(&query.category).ok(),
            status: CaseStatus::from_str(&query.status).ok(),
            classification: CaseClassification::from_str(&query.classification).ok(),
            sort: SortOrder::parse(Some(&query.sort)),
        }
    }

    pub fn has_active_filters(&self) -> bool {
        self.search.is_some()
            || self.category.is_some()
            || self.status.is_some()
            || self.classification.is_some()
    }
}

/// Raw HTML form payload for creating or updating a CaseFile.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct CaseFormInput {
    #[serde(default)]
    pub csrf_token: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub incident_date: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub evidence_url: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub classification: String,
}

impl CaseFormInput {
    pub fn from_case(case: &CaseFile) -> Self {
        Self {
            csrf_token: String::new(),
            title: case.title.clone(),
            category: case.category.clone(),
            location: case.location.clone(),
            incident_date: case.incident_date_formatted(),
            summary: case.summary.clone(),
            description: case.description.clone(),
            evidence_url: case.evidence_url.clone().unwrap_or_default(),
            status: case.status.clone(),
            classification: case.classification.clone(),
        }
    }
}

/// Validated, sanitized input ready for persistence.
#[derive(Debug, Clone)]
pub struct ValidatedCaseInput {
    pub title: String,
    pub category: CaseCategory,
    pub location: String,
    pub incident_date: NaiveDate,
    pub summary: String,
    pub description: String,
    pub evidence_url: Option<String>,
    pub status: CaseStatus,
    pub classification: CaseClassification,
}
