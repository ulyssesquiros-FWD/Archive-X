-- ARCHIVE X — Core CaseFile table and concurrent code sequence

CREATE SEQUENCE IF NOT EXISTS case_code_seq START WITH 1 INCREMENT BY 1;

CREATE TABLE IF NOT EXISTS case_files (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    case_code VARCHAR(32) NOT NULL UNIQUE,
    title VARCHAR(180) NOT NULL CHECK (char_length(btrim(title)) >= 3),
    category VARCHAR(40) NOT NULL CHECK (
        category IN (
            'UNKNOWN_SIGNAL',
            'TEMPORAL_ANOMALY',
            'UNIDENTIFIED_OBJECT',
            'STRANGE_SIGHTING',
            'ENVIRONMENTAL_EVENT',
            'UNEXPLAINED_TESTIMONY',
            'OTHER'
        )
    ),
    location VARCHAR(160) NOT NULL CHECK (char_length(btrim(location)) >= 2),
    incident_date DATE NOT NULL,
    summary VARCHAR(500) NOT NULL CHECK (char_length(btrim(summary)) >= 10),
    description TEXT NOT NULL CHECK (char_length(btrim(description)) >= 10),
    evidence_url TEXT NULL CHECK (evidence_url IS NULL OR evidence_url ~ '^https?://'),
    status VARCHAR(24) NOT NULL CHECK (
        status IN ('OPEN', 'INVESTIGATING', 'ARCHIVED', 'RESOLVED')
    ),
    classification VARCHAR(24) NOT NULL CHECK (
        classification IN ('PUBLIC', 'RESTRICTED', 'CLASSIFIED')
    ),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_case_files_category ON case_files (category);
CREATE INDEX IF NOT EXISTS idx_case_files_status ON case_files (status);
CREATE INDEX IF NOT EXISTS idx_case_files_classification ON case_files (classification);
CREATE INDEX IF NOT EXISTS idx_case_files_location_lower ON case_files (LOWER(location));
CREATE INDEX IF NOT EXISTS idx_case_files_incident_date_desc ON case_files (incident_date DESC);
CREATE INDEX IF NOT EXISTS idx_case_files_created_at_desc ON case_files (created_at DESC);
