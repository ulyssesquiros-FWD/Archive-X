use std::collections::HashSet;
use std::sync::OnceLock;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use sqlx::PgPool;
use tokio::sync::Mutex;
use tower::ServiceExt;

use archive_x::config::AppConfig;
use archive_x::models::case_file::{CaseCategory, CaseClassification, CaseFormInput, CaseStatus};
use archive_x::security;
use archive_x::services::case_service;
use archive_x::{AppState, build_router, database};

const TEST_ADMIN_PASSWORD: &str = "archive-x-test-clearance-99";
const TEST_SESSION_SECRET: &str =
    "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

static DB_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

fn test_lock() -> &'static Mutex<()> {
    DB_LOCK.get_or_init(|| Mutex::new(()))
}

fn test_database_url() -> String {
    std::env::var("TEST_DATABASE_URL")
        .or_else(|_| std::env::var("DATABASE_URL"))
        .unwrap_or_else(|_| {
            "postgres://archivex:archivex_test@127.0.0.1:5439/archive_x_test".to_string()
        })
}

async fn setup_app() -> (PgPool, AppConfig, axum::Router) {
    let db_url = test_database_url();
    let pool = database::create_pool(&db_url)
        .await
        .expect("Failed to connect to PostgreSQL test database");
    database::run_migrations(&pool)
        .await
        .expect("Failed to run SQLx migrations");

    sqlx::query("TRUNCATE TABLE case_files, admin_sessions RESTART IDENTITY")
        .execute(&pool)
        .await
        .expect("Failed to clean test tables");

    sqlx::query("ALTER SEQUENCE case_code_seq RESTART WITH 1")
        .execute(&pool)
        .await
        .expect("Failed to reset case_code_seq");

    let password_hash =
        security::hash_password(TEST_ADMIN_PASSWORD).expect("Failed to hash test admin password");

    let config = AppConfig {
        database_url: db_url,
        admin_password_hash: password_hash,
        session_secret: TEST_SESSION_SECRET.to_string(),
        port: 0,
        is_production: false,
    };

    let router = build_router(AppState {
        pool: pool.clone(),
        config: config.clone(),
    });

    (pool, config, router)
}

async fn body_string(res: axum::response::Response) -> String {
    let bytes = res
        .into_body()
        .collect()
        .await
        .expect("Failed to read response body")
        .to_bytes();
    String::from_utf8_lossy(&bytes).to_string()
}

fn extract_input_value(html: &str, name: &str) -> Option<String> {
    let needle = format!("name=\"{name}\" value=\"");
    let start = html.find(&needle)? + needle.len();
    let end = html[start..].find('"')?;
    Some(html[start..start + end].to_string())
}

fn extract_cookie(res: &axum::response::Response) -> Option<(String, String)> {
    for val in res.headers().get_all(header::SET_COOKIE) {
        if let Ok(s) = val.to_str()
            && let Some(pair) = s.split(';').next()
            && let Some((k, v)) = pair.split_once('=')
            && k == security::SESSION_COOKIE_NAME
        {
            return Some((format!("{k}={v}"), s.to_string()));
        }
    }
    None
}

async fn login_admin(app: &axum::Router) -> (String, String) {
    let login_page = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/login")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login_page.status(), StatusCode::OK);
    let html = body_string(login_page).await;
    let login_csrf =
        extract_input_value(&html, "csrf_token").expect("Missing login CSRF token in login.html");

    let body = form_urlencoded(&[
        ("password", TEST_ADMIN_PASSWORD),
        ("csrf_token", &login_csrf),
        ("next", "/"),
    ]);

    let login_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/login")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login_res.status(), StatusCode::SEE_OTHER);

    let (cookie_pair, raw_set_cookie) =
        extract_cookie(&login_res).expect("Expected ax_session cookie after login");
    assert!(raw_set_cookie.contains("HttpOnly"));
    assert!(raw_set_cookie.contains("SameSite=Lax"));

    let new_form = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/cases/new")
                .header(header::COOKIE, &cookie_pair)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(new_form.status(), StatusCode::OK);
    let form_html = body_string(new_form).await;
    let session_csrf =
        extract_input_value(&form_html, "csrf_token").expect("Missing session CSRF token");

    (cookie_pair, session_csrf)
}

fn form_urlencoded(fields: &[(&str, &str)]) -> String {
    url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields.iter().copied())
        .finish()
}

fn valid_form_input(title: &str, category: CaseCategory, location: &str) -> CaseFormInput {
    CaseFormInput {
        csrf_token: String::new(),
        title: title.to_string(),
        category: category.as_db_str().to_string(),
        location: location.to_string(),
        incident_date: "2026-07-15".to_string(),
        summary: "Fictional electromagnetic reading logged at automated monitoring post."
            .to_string(),
        description:
            "Detailed fictional telemetry log describing sustained narrowband anomaly activity."
                .to_string(),
        evidence_url: "https://example.org/archive-x/case-evidence".to_string(),
        status: CaseStatus::Open.as_db_str().to_string(),
        classification: CaseClassification::Restricted.as_db_str().to_string(),
    }
}

#[tokio::test]
async fn test_health_and_security_headers() {
    let _guard = test_lock().lock().await;
    let (pool, _cfg, app) = setup_app().await;

    let response = app
        .oneshot(
            Request::builder()
                .uri("/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let headers = response.headers().clone();
    assert_eq!(
        headers.get(header::X_CONTENT_TYPE_OPTIONS).unwrap(),
        "nosniff"
    );
    assert_eq!(headers.get(header::X_FRAME_OPTIONS).unwrap(), "DENY");
    assert!(headers.contains_key(header::CONTENT_SECURITY_POLICY));

    let body = body_string(response).await;
    assert!(body.contains("\"database\":\"connected\""));
    pool.close().await;
}

#[tokio::test]
async fn test_admin_auth_route_protection_and_csrf() {
    let _guard = test_lock().lock().await;
    let (pool, _cfg, app) = setup_app().await;

    // Protected GET redirects to login
    let unauth_new = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/cases/new")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth_new.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        unauth_new.headers().get(header::LOCATION).unwrap(),
        "/login?next=/cases/new"
    );

    // Protected POST rejects unauthenticated caller
    let unauth_post = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/cases")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("title=Unauthorized"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth_post.status(), StatusCode::UNAUTHORIZED);

    // Invalid password rejected
    let login_page = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/login")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let login_html = body_string(login_page).await;
    let login_csrf = extract_input_value(&login_html, "csrf_token").unwrap();

    let bad_login = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/login")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(form_urlencoded(&[
                    ("password", "wrong-passphrase"),
                    ("csrf_token", &login_csrf),
                ])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_login.status(), StatusCode::UNAUTHORIZED);

    // Valid login + bad CSRF rejected with 403
    let (cookie, csrf) = login_admin(&app).await;
    let bad_csrf_post = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/cases")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(form_urlencoded(&[
                    ("csrf_token", "invalid-csrf-token"),
                    ("title", "Blocked Payload"),
                ])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_csrf_post.status(), StatusCode::FORBIDDEN);

    // Logout invalidates session
    let logout_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/logout")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(form_urlencoded(&[("csrf_token", &csrf)])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(logout_res.status(), StatusCode::SEE_OTHER);

    let after_logout = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/cases")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(form_urlencoded(&[("csrf_token", &csrf)])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(after_logout.status(), StatusCode::UNAUTHORIZED);
    pool.close().await;
}

#[tokio::test]
async fn test_full_crud_and_server_validation() {
    let _guard = test_lock().lock().await;
    let (pool, _cfg, app) = setup_app().await;
    let (cookie, csrf) = login_admin(&app).await;

    // Invalid evidence URL & short title rejected with 422
    let invalid_body = form_urlencoded(&[
        ("csrf_token", &csrf),
        ("title", "X"),
        ("category", "INVALID_CAT"),
        ("location", "A"),
        ("incident_date", "not-a-date"),
        ("summary", "short"),
        ("description", "short"),
        ("evidence_url", "javascript:alert(1)"),
        ("status", "OPEN"),
        ("classification", "PUBLIC"),
    ]);

    let invalid_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/cases")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(invalid_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(invalid_res.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Create valid case
    let create_body = form_urlencoded(&[
        ("csrf_token", &csrf),
        ("title", "Ionized Beacon Over Boreal Trench"),
        ("category", "UNKNOWN_SIGNAL"),
        ("location", "Boreal Trench Array 7"),
        ("incident_date", "2026-10-04"),
        (
            "summary",
            "Recurring low-frequency burst detected over automated trench buoys.",
        ),
        (
            "description",
            "Automated telemetry recorded repeated pulsed emissions for twenty-two minutes.",
        ),
        ("evidence_url", "https://example.org/archive-x/buoy-7"),
        ("status", "INVESTIGATING"),
        ("classification", "CLASSIFIED"),
    ]);

    let create_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/cases")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(create_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_res.status(), StatusCode::SEE_OTHER);
    let location_hdr = create_res
        .headers()
        .get(header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let case_path = location_hdr.split('?').next().unwrap().to_string();

    // Read detail
    let detail_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(&case_path)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(detail_res.status(), StatusCode::OK);
    let detail_html = body_string(detail_res).await;
    assert!(detail_html.contains("Ionized Beacon Over Boreal Trench"));
    assert!(detail_html.contains("AX-"));

    // Read dashboard
    let dash_res = app
        .clone()
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(dash_res.status(), StatusCode::OK);
    let dash_html = body_string(dash_res).await;
    assert!(dash_html.contains("Ionized Beacon Over Boreal Trench"));

    // Update case
    let update_body = form_urlencoded(&[
        ("csrf_token", &csrf),
        ("title", "Ionized Beacon Over Boreal Trench (Updated)"),
        ("category", "UNKNOWN_SIGNAL"),
        ("location", "Boreal Trench Array 7"),
        ("incident_date", "2026-10-04"),
        (
            "summary",
            "Updated fictional telemetry log confirming signal cessation.",
        ),
        (
            "description",
            "Post-event diagnostics concluded emissions ceased without external damage.",
        ),
        ("evidence_url", ""),
        ("status", "RESOLVED"),
        ("classification", "PUBLIC"),
    ]);
    let update_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(&case_path)
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(update_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(update_res.status(), StatusCode::SEE_OTHER);

    let updated_detail = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(&case_path)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let updated_html = body_string(updated_detail).await;
    assert!(updated_html.contains("Ionized Beacon Over Boreal Trench (Updated)"));
    assert!(updated_html.contains("RESOLVED"));

    // Delete case
    let delete_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("{case_path}/delete"))
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(form_urlencoded(&[("csrf_token", &csrf)])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(delete_res.status(), StatusCode::SEE_OTHER);

    let after_delete = app
        .oneshot(
            Request::builder()
                .uri(&case_path)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(after_delete.status(), StatusCode::NOT_FOUND);
    pool.close().await;
}

#[tokio::test]
async fn test_concurrent_unique_case_code_generation() {
    let _guard = test_lock().lock().await;
    let (pool, _cfg, _app) = setup_app().await;

    let mut handles = Vec::new();
    for idx in 0..12 {
        let pool_clone = pool.clone();
        handles.push(tokio::spawn(async move {
            let input = valid_form_input(
                &format!("Concurrent Anomaly Event {idx}"),
                CaseCategory::TemporalAnomaly,
                "Sector Delta-4",
            );
            let validated = case_service::validate_case_form(&input).unwrap();
            case_service::create_case(&pool_clone, &validated)
                .await
                .unwrap()
        }));
    }

    let mut codes = HashSet::new();
    for handle in handles {
        let created = handle.await.unwrap();
        assert!(created.case_code.starts_with("AX-"));
        assert!(
            codes.insert(created.case_code.clone()),
            "Duplicate case_code detected: {}",
            created.case_code
        );
    }
    assert_eq!(codes.len(), 12);
    pool.close().await;
}

#[tokio::test]
async fn test_search_filters_sorting_and_enums() {
    let _guard = test_lock().lock().await;
    let (pool, _cfg, app) = setup_app().await;

    let mut codes = Vec::new();
    for (idx, cat) in CaseCategory::ALL.iter().enumerate() {
        let mut input = valid_form_input(
            &format!("Catalog Entry {idx} {}", cat.as_db_str()),
            *cat,
            "Outpost Meridian",
        );
        input.incident_date = format!("2026-01-{:02}", idx + 10);
        input.status = CaseStatus::ALL[idx % CaseStatus::ALL.len()]
            .as_db_str()
            .to_string();
        input.classification = CaseClassification::ALL[idx % CaseClassification::ALL.len()]
            .as_db_str()
            .to_string();
        let validated = case_service::validate_case_form(&input).unwrap();
        let created = case_service::create_case(&pool, &validated).await.unwrap();
        codes.push(created.case_code);
    }

    // Search by case_code
    let by_code = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/?q={}", codes[0]))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let by_code_html = body_string(by_code).await;
    assert!(by_code_html.contains(&codes[0]));
    assert!(!by_code_html.contains(&codes[1]));

    // Filter by category, status, classification
    let filtered = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/?category=TEMPORAL_ANOMALY&status=INVESTIGATING&classification=RESTRICTED")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let filtered_html = body_string(filtered).await;
    assert!(filtered_html.contains("Catalog Entry 1 TEMPORAL_ANOMALY"));

    // Empty state on unmatched search
    let empty_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/?q=NON_EXISTENT_SIGNAL_999")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let empty_html = body_string(empty_res).await;
    assert!(empty_html.contains("No Dossiers Match Current Parameters"));

    // Sort by incident date ascending vs descending
    let sort_asc = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/?sort=incident_asc")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let asc_html = body_string(sort_asc).await;
    let first_pos = asc_html.find("Catalog Entry 0").unwrap();
    let last_pos = asc_html.find("Catalog Entry 6").unwrap();
    assert!(first_pos < last_pos);

    pool.close().await;
}

#[tokio::test]
async fn test_related_files_matching() {
    let _guard = test_lock().lock().await;
    let (pool, _cfg, app) = setup_app().await;

    let target = case_service::create_case(
        &pool,
        &case_service::validate_case_form(&valid_form_input(
            "Target Anomaly Alpha",
            CaseCategory::StrangeSighting,
            "Basin Sector Zero",
        ))
        .unwrap(),
    )
    .await
    .unwrap();

    let same_cat = case_service::create_case(
        &pool,
        &case_service::validate_case_form(&valid_form_input(
            "Related By Category Only",
            CaseCategory::StrangeSighting,
            "Different Peninsula",
        ))
        .unwrap(),
    )
    .await
    .unwrap();

    let same_loc = case_service::create_case(
        &pool,
        &case_service::validate_case_form(&valid_form_input(
            "Related By Location Only",
            CaseCategory::EnvironmentalEvent,
            "basin sector zero",
        ))
        .unwrap(),
    )
    .await
    .unwrap();

    let unrelated = case_service::create_case(
        &pool,
        &case_service::validate_case_form(&valid_form_input(
            "Completely Unrelated Case",
            CaseCategory::Other,
            "Remote Glacier 9",
        ))
        .unwrap(),
    )
    .await
    .unwrap();

    let detail_res = app
        .oneshot(
            Request::builder()
                .uri(format!("/cases/{}", target.id))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(detail_res.status(), StatusCode::OK);
    let html = body_string(detail_res).await;

    assert!(html.contains("RELATED FILES"));
    assert!(html.contains("These files share one or more classification attributes."));
    assert!(html.contains(&same_cat.case_code));
    assert!(html.contains(&same_loc.case_code));
    assert!(!html.contains(&unrelated.case_code));

    pool.close().await;
}

#[tokio::test]
async fn test_edit_form_protection_and_idempotent_seed() {
    let _guard = test_lock().lock().await;
    let (pool, _cfg, app) = setup_app().await;

    // Running migration 0003 seed SQL on empty DB inserts 5 fictional cases idempotently
    let seed_sql = include_str!("../migrations/0003_seed_fictional_cases.sql");
    sqlx::raw_sql(seed_sql).execute(&pool).await.unwrap();
    sqlx::raw_sql(seed_sql).execute(&pool).await.unwrap();

    let count: (i64,) = sqlx::query_as("SELECT COUNT(*)::bigint FROM case_files")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count.0, 5);

    let first_id: (uuid::Uuid,) =
        sqlx::query_as("SELECT id FROM case_files ORDER BY created_at ASC LIMIT 1")
            .fetch_one(&pool)
            .await
            .unwrap();

    // Unauthenticated GET /cases/{id}/edit redirects to login
    let unauth_edit = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/cases/{}/edit", first_id.0))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth_edit.status(), StatusCode::SEE_OTHER);

    // Authenticated GET /cases/{id}/edit renders prefilled edit form
    let (cookie, _csrf) = login_admin(&app).await;
    let auth_edit = app
        .oneshot(
            Request::builder()
                .uri(format!("/cases/{}/edit", first_id.0))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(auth_edit.status(), StatusCode::OK);
    let html = body_string(auth_edit).await;
    assert!(html.contains("Edit Case Dossier"));
    assert!(html.contains("SAVE CASE"));

    pool.close().await;
}
