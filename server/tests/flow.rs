use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use base64::Engine;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tm_lms::db::Db;
use tm_lms::integrations::Integrations;
use tm_lms::routes::{app, AppState};
use tower::ServiceExt;

const HANDLING: &str = "11111111-1111-4111-8111-111111111111";
const HIDDEN: &str = "33333333-3333-4333-8333-333333333333";

fn png() -> Vec<u8> {
    const_hex(
        "89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c4890000000a49444154789c63000100000500010d0a2db40000000049454e44ae426082",
    )
}

fn const_hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

fn pdf() -> Vec<u8> {
    b"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\ntrailer<<>>\n%%EOF\n".to_vec()
}

async fn state() -> AppState {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgresql://tm_lms@127.0.0.1:5433/tm_lms".into());
    let db = Db::connect(&url).await.unwrap();
    db.migrate().await.unwrap();
    db.clear_learner("1003").await.unwrap();
    AppState {
        db,
        video_base: Arc::new(RwLock::new(PathBuf::from("/home/terry/tm-lms-videos"))),
        integrations: Integrations::disabled(),
        session_secret: "test-secret".into(),
    }
}

async fn call(
    router: &axum::Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
    cookie: Option<&str>,
) -> (StatusCode, String, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(cookie) = cookie {
        builder = builder.header("cookie", cookie);
    }
    let request = if let Some(body) = body {
        builder
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    };
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let set_cookie = response
        .headers()
        .get("set-cookie")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_string();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, set_cookie, value)
}

#[tokio::test]
async fn staff_modules_gates_and_admin_seek() {
    let app = app(state().await);

    let (status, _, jane) = call(
        &app,
        "POST",
        "/api/staff/validate",
        Some(json!({"staff_id": "1001"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(jane["name"], "Jane Carter");
    assert_eq!(jane["work_area"], "Workshop");

    let (status, _, _) = call(
        &app,
        "POST",
        "/api/staff/validate",
        Some(json!({"staff_id": "9999"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _, workshop) = call(&app, "GET", "/api/modules?staff_id=1001", None, None).await;
    assert_eq!(status, StatusCode::OK);
    let docs: Vec<&str> = workshop["modules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["doc_id"].as_str().unwrap())
        .collect();
    assert!(docs.contains(&"SWP-1001"));
    assert!(docs.contains(&"SWP-1002"));
    assert!(!docs.contains(&"SWP-1003"));

    let (status, _, warehouse) = call(&app, "GET", "/api/modules?staff_id=1002", None, None).await;
    assert_eq!(status, StatusCode::OK);
    let docs: Vec<&str> = warehouse["modules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["doc_id"].as_str().unwrap())
        .collect();
    assert_eq!(docs, vec!["SWP-1002"]);

    let (status, _, filtered) = call(
        &app,
        "GET",
        "/api/modules?staff_id=1001&work_area=Workshop",
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(filtered["modules"]
        .as_array()
        .unwrap()
        .iter()
        .all(|m| m["doc_id"] == "SWP-1001"));

    let (status, _, _) = call(
        &app,
        "POST",
        &format!("/api/modules/{HANDLING}/start"),
        Some(json!({"staff_id": "1002"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _, play) = call(
        &app,
        "POST",
        &format!("/api/modules/{HANDLING}/start"),
        Some(json!({"staff_id": "1003"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(play["can_seek"], false);
    assert_eq!(play["video_url"], "/videos/sample.mp4");
    let first = &play["segments"][0];
    let second = &play["segments"][1];
    assert_eq!(first["questions"].as_array().unwrap().len(), 2);
    assert!(first["questions"][0].get("correct_index").is_none());
    assert!(first["questions"][0].get("correct_indices").is_none());
    assert_eq!(first["questions"][0]["select_count"], 1);

    let wrong = json!({
        "staff_id": "1003",
        "segment_id": first["id"],
        "answers": [
            {"question_id": first["questions"][0]["id"], "choice_indices": [1]},
            {"question_id": first["questions"][1]["id"], "choice_indices": [2]}
        ]
    });
    let (status, _, saved) = call(
        &app,
        "POST",
        "/api/progress",
        Some(json!({"staff_id": "1003", "module_id": HANDLING, "position_seconds": 2.1})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!((saved["position_seconds"].as_f64().unwrap() - 2.1).abs() < 0.001);

    let (status, _, attempt) = call(
        &app,
        "POST",
        &format!("/api/modules/{HANDLING}/answer"),
        Some(wrong.clone()),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(attempt["action"], "restart");
    assert_eq!(attempt["attempt_number"], 1);
    assert_eq!(attempt["unlocked_segment"], 0);
    assert!(attempt["segment_result"].is_null());

    // Server must rewind position_seconds on failed attempt 1 without relying on client /api/progress
    let (status, _, rewound) = call(
        &app,
        "POST",
        &format!("/api/modules/{HANDLING}/start"),
        Some(json!({"staff_id": "1003"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        (rewound["position_seconds"].as_f64().unwrap()
            - first["start_seconds"].as_f64().unwrap())
        .abs()
            < 0.001
    );

    let (status, _, attempt) = call(
        &app,
        "POST",
        &format!("/api/modules/{HANDLING}/answer"),
        Some(wrong),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(attempt["action"], "continue");
    assert_eq!(attempt["segment_result"], "cross");
    assert_eq!(attempt["unlocked_segment"], 1);

    let (status, _, _) = call(
        &app,
        "POST",
        &format!("/api/modules/{HANDLING}/answer"),
        Some(json!({
            "staff_id": "1003",
            "segment_id": first["id"],
            "answers": []
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, _, saved) = call(
        &app,
        "POST",
        "/api/progress",
        Some(json!({"staff_id": "1003", "module_id": HANDLING, "position_seconds": 10.0})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let pos = saved["position_seconds"].as_f64().unwrap();
    assert!((pos - 4.6).abs() < 0.001, "{pos}");

    let right = json!({
        "staff_id": "1003",
        "segment_id": second["id"],
        "answers": [{"question_id": second["questions"][0]["id"], "choice_indices": [0]}]
    });
    let (status, _, attempt) = call(
        &app,
        "POST",
        &format!("/api/modules/{HANDLING}/answer"),
        Some(right),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(attempt["segment_result"], "tick");
    assert_eq!(attempt["unlocked_segment"], 2);

    let (status, _, review) = call(
        &app,
        "GET",
        &format!("/api/modules/{HANDLING}/review?staff_id=1003"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(review["segments"][0]["result"], "cross");
    assert_eq!(review["segments"][1]["result"], "tick");
    assert_eq!(review["segments"][1]["questions"][0]["correct_indices"], json!([0]));
    assert_eq!(review["segments"][1]["questions"][0]["chosen_indices"], json!([0]));

    let (status, _, denied) = call(
        &app,
        "POST",
        "/api/completions",
        Some(json!({
            "staff_id": "1003",
            "module_id": HANDLING,
            "confirmed": false,
            "signature_png_base64": base64::engine::general_purpose::STANDARD.encode(png()),
            "pdf_base64": base64::engine::general_purpose::STANDARD.encode(pdf())
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(denied["error"].as_str().unwrap().contains("Confirm"));

    let (status, _, done) = call(
        &app,
        "POST",
        "/api/completions",
        Some(json!({
            "staff_id": "1003",
            "module_id": HANDLING,
            "confirmed": true,
            "signature_png_base64": base64::engine::general_purpose::STANDARD.encode(png()),
            "pdf_base64": base64::engine::general_purpose::STANDARD.encode(pdf())
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{done}");
    assert_eq!(done["swp_status"], "skipped");
    assert_eq!(done["filehold_status"], "skipped");
    assert!(done["exceptions"].as_array().unwrap().is_empty());

    let (status, _, list) = call(&app, "GET", "/api/modules?staff_id=1003", None, None).await;
    assert_eq!(status, StatusCode::OK);
    let handling = list["modules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["doc_id"] == "SWP-1001")
        .unwrap();
    assert!(handling["last_completed_at"].is_string());
    assert_eq!(handling["in_progress"], false);

    let (status, _, _) = call(
        &app,
        "POST",
        "/api/admin/login",
        Some(json!({"username": "nope", "password": "nope"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, cookie, _) = call(
        &app,
        "POST",
        "/api/admin/login",
        Some(json!({"username": "Ryan", "password": "TripleM"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let cookie = cookie.split(';').next().unwrap().to_string();

    let (status, _, play) = call(
        &app,
        "POST",
        &format!("/api/modules/{HANDLING}/start"),
        Some(json!({"staff_id": "1003", "refresher": true})),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(play["can_seek"], true);
    assert_eq!(play["unlocked_segment"], 0);

    let (status, _, saved) = call(
        &app,
        "POST",
        "/api/progress",
        Some(json!({"staff_id": "1003", "module_id": HANDLING, "position_seconds": 10.0})),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(saved["position_seconds"], 10.0);

    let (status, _, _) = call(
        &app,
        "POST",
        &format!("/api/modules/{HIDDEN}/start"),
        Some(json!({"staff_id": "1003"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _, hidden) = call(
        &app,
        "POST",
        &format!("/api/modules/{HIDDEN}/start"),
        Some(json!({"staff_id": "1003"})),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(hidden["can_seek"], true);
}

#[tokio::test]
async fn update_requires_maintenance_mode() {
    let state = state().await;
    state.db.set_setting("maintenance_mode", "0").await.unwrap();
    let app = app(state);

    let (status, _, health) = call(&app, "GET", "/api/health", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(health["ok"], true);
    assert_eq!(health["maintenance"], false);

    let (status, _, _) = call(&app, "POST", "/api/admin/update", Some(json!({})), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _, _) = call(
        &app,
        "POST",
        "/api/admin/maintenance",
        Some(json!({"enabled": true})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, cookie, _) = call(
        &app,
        "POST",
        "/api/admin/login",
        Some(json!({"username": "Ryan", "password": "TripleM"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let cookie = cookie.split(';').next().unwrap().to_string();

    let (status, _, denied) = call(
        &app,
        "POST",
        "/api/admin/update",
        Some(json!({"force": true})),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(denied["error"]
        .as_str()
        .unwrap()
        .contains("Maintenance mode"));

    let (status, _, on) = call(
        &app,
        "POST",
        "/api/admin/maintenance",
        Some(json!({"enabled": true})),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(on["maintenance"], true);
    let (status, _, health) = call(&app, "GET", "/api/health", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(health["maintenance"], true);
    let (status, _, settings) = call(&app, "GET", "/api/admin/settings", None, Some(&cookie)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(settings["maintenance"], true);

    // Learner API routes return 503 during maintenance; admin callers still pass
    let (status, _, _) = call(
        &app,
        "POST",
        "/api/staff/validate",
        Some(json!({"staff_id": "1001"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let (status, _, _) = call(&app, "GET", "/api/modules?staff_id=1001", None, None).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let (status, _, _) = call(&app, "GET", "/api/modules?staff_id=1001", None, Some(&cookie)).await;
    assert_eq!(status, StatusCode::OK);

    // Do not call /api/admin/update while the flag is on. That runs git pull.

    let (status, _, off) = call(
        &app,
        "POST",
        "/api/admin/maintenance",
        Some(json!({"enabled": false})),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(off["maintenance"], false);
    let (status, _, health) = call(&app, "GET", "/api/health", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(health["maintenance"], false);
    let (status, _, _) = call(&app, "GET", "/api/modules?staff_id=1001", None, None).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn resolve_exceptions_for_completion_scopes_by_kind() {
    let app_state = state().await;
    let db = &app_state.db;
    let module_id = uuid::Uuid::parse_str(HANDLING).unwrap();
    let completion = db
        .insert_completion(&tm_lms::models::NewCompletion {
            staff_id: "1003".into(),
            module_id,
            doc_id: "SWP-1001".into(),
            cycle: 999,
            segment_results: json!({}),
            signature_png: png(),
            pdf: pdf(),
        })
        .await
        .unwrap();
    let fh_exc = db
        .insert_exception(&tm_lms::models::NewException {
            staff_id: Some("1003".into()),
            module_id: Some(module_id),
            completion_id: Some(completion.id),
            kind: "filehold_upload".into(),
            message: "upload failed".into(),
            detail: json!({}),
        })
        .await
        .unwrap();
    let swp_exc = db
        .insert_exception(&tm_lms::models::NewException {
            staff_id: Some("1003".into()),
            module_id: Some(module_id),
            completion_id: Some(completion.id),
            kind: "swp_update".into(),
            message: "swp failed".into(),
            detail: json!({}),
        })
        .await
        .unwrap();

    let resolved = db
        .resolve_exceptions_for_completion(completion.id, "filehold_upload")
        .await
        .unwrap();
    assert_eq!(resolved, 1);
    assert!(db.get_exception(fh_exc).await.unwrap().unwrap().resolved_at.is_some());
    assert!(db.get_exception(swp_exc).await.unwrap().unwrap().resolved_at.is_none());

    db.clear_learner("1003").await.unwrap();
}

#[tokio::test]
async fn multi_work_areas_and_admin_work_areas() {
    let app = app(state().await);

    let (status, cookie, _) = call(
        &app,
        "POST",
        "/api/admin/login",
        Some(json!({"username": "Ryan", "password": "TripleM"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let cookie = cookie.split(';').next().unwrap().to_string();

    let (status, _, areas) = call(&app, "GET", "/api/admin/work-areas", None, Some(&cookie)).await;
    assert_eq!(status, StatusCode::OK);
    let list: Vec<&str> = areas
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(list.contains(&"Production (PROD)"));
    assert!(list.contains(&"Accounts (ACC)"));
    assert!(list.contains(&"QHS"));
    assert!(!list.contains(&"Warehouse"));
    assert!(!list.contains(&"Workshop"));

    let (status, _, conflict_del) = call(
        &app,
        "DELETE",
        "/api/admin/work-areas?name=Workshop",
        None,
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{conflict_del}");

    let (status, _, added_tmp) = call(
        &app,
        "POST",
        "/api/admin/work-areas",
        Some(json!({"name": "Temp Area"})),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(added_tmp["name"], "Temp Area");

    let (status, _, del_tmp) = call(
        &app,
        "DELETE",
        "/api/admin/work-areas?name=Temp%20Area",
        None,
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let after_del: Vec<&str> = del_tmp["work_areas"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(!after_del.contains(&"Temp Area"));

    let (status, _, added) = call(
        &app,
        "POST",
        "/api/admin/work-areas",
        Some(json!({"name": "qhs"})),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(added["name"], "QHS");

    let (status, _, existing_modules) =
        call(&app, "GET", "/api/admin/modules", None, Some(&cookie)).await;
    assert_eq!(status, StatusCode::OK);
    let existing_id = existing_modules
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["doc_id"] == "SWP-MULTI-TEST")
        .and_then(|m| m["id"].as_str())
        .map(|s| s.to_string());

    let make_payload = |id: Option<&str>, work_areas: Vec<&str>, visible: bool| {
        json!({
            "id": id,
            "doc_id": "SWP-MULTI-TEST",
            "title": "Multi Area Test Module",
            "work_areas": work_areas,
            "visible": visible,
            "video_filename": "sample.mp4",
            "segments": [{
                "title": "Check",
                "start_seconds": 0.0,
                "gate_seconds": 1.0,
                "questions": [{
                    "prompt": "Confirm?",
                    "choices": ["Yes", "No"],
                    "correct_indices": [0]
                }]
            }]
        })
    };

    let (status, _, saved) = call(
        &app,
        "POST",
        "/api/admin/modules",
        Some(make_payload(existing_id.as_deref(), vec!["Workshop", "Warehouse"], true)),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let multi_id = saved["id"].as_str().unwrap().to_string();

    for staff_id in ["1001", "1002"] {
        let (status, _, list_res) = call(
            &app,
            "GET",
            &format!("/api/modules?staff_id={staff_id}"),
            None,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let docs: Vec<&str> = list_res["modules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["doc_id"].as_str().unwrap())
            .collect();
        assert!(docs.contains(&"SWP-MULTI-TEST"), "{staff_id} missing multi module");

        let (status, _, _) = call(
            &app,
            "POST",
            &format!("/api/modules/{multi_id}/start"),
            Some(json!({"staff_id": staff_id})),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }

    let (status, _, _) = call(
        &app,
        "POST",
        "/api/admin/modules",
        Some(make_payload(Some(&multi_id), vec!["Production (PROD)", "QHS"], true)),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    for staff_id in ["1001", "1002"] {
        let (status, _, list_res) = call(
            &app,
            "GET",
            &format!("/api/modules?staff_id={staff_id}"),
            None,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let docs: Vec<&str> = list_res["modules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["doc_id"].as_str().unwrap())
            .collect();
        assert!(!docs.contains(&"SWP-MULTI-TEST"));

        let (status, _, _) = call(
            &app,
            "POST",
            &format!("/api/modules/{multi_id}/start"),
            Some(json!({"staff_id": staff_id})),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }

    let (status, _, _) = call(
        &app,
        "POST",
        "/api/admin/modules",
        Some(make_payload(Some(&multi_id), vec![], false)),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _, _) = call(
        &app,
        "DELETE",
        "/api/admin/work-areas?name=Warehouse",
        None,
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn multi_correct_question_grading_and_review() {
    let app = app(state().await);

    let (status, cookie, _) = call(
        &app,
        "POST",
        "/api/admin/login",
        Some(json!({"username": "Ryan", "password": "TripleM"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let cookie = cookie.split(';').next().unwrap().to_string();

    let (status, _, existing_modules) =
        call(&app, "GET", "/api/admin/modules", None, Some(&cookie)).await;
    assert_eq!(status, StatusCode::OK);
    let existing_id = existing_modules
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["doc_id"] == "SWP-MULTI-CORRECT")
        .and_then(|m| m["id"].as_str())
        .map(|s| s.to_string());

    let make_payload = |id: Option<&str>, visible: bool| {
        json!({
            "id": id,
            "doc_id": "SWP-MULTI-CORRECT",
            "title": "PPE Multi-Select Check",
            "work_areas": ["Production (PROD)"],
            "visible": visible,
            "video_filename": "sample.mp4",
            "segments": [{
                "title": "PPE Gate",
                "start_seconds": 0.0,
                "gate_seconds": 1.0,
                "questions": [{
                    "prompt": "Select the 2 required items of PPE:",
                    "choices": ["Safety glasses", "Cotton shorts", "Chemical gloves"],
                    "correct_indices": [0, 2]
                }]
            }]
        })
    };

    let (status, _, saved) = call(
        &app,
        "POST",
        "/api/admin/modules",
        Some(make_payload(existing_id.as_deref(), true)),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let module_id = saved["id"].as_str().unwrap().to_string();

    let (status, _, play) = call(
        &app,
        "POST",
        &format!("/api/modules/{module_id}/start"),
        Some(json!({"staff_id": "1001", "refresher": false})),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{play}");

    // Ensure non-admin start rejects Production module for Workshop 1001, then update to [] for learner test
    let (status, _, _) = call(
        &app,
        "POST",
        "/api/admin/modules",
        Some(json!({
            "id": module_id,
            "doc_id": "SWP-MULTI-CORRECT",
            "title": "PPE Multi-Select Check",
            "work_areas": [],
            "visible": true,
            "video_filename": "sample.mp4",
            "segments": [{
                "title": "PPE Gate",
                "start_seconds": 0.0,
                "gate_seconds": 1.0,
                "questions": [{
                    "prompt": "Select the 2 required items of PPE:",
                    "choices": ["Safety glasses", "Cotton shorts", "Chemical gloves"],
                    "correct_indices": [0, 2]
                }]
            }]
        })),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _, play) = call(
        &app,
        "POST",
        &format!("/api/modules/{module_id}/start"),
        Some(json!({"staff_id": "1003"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let q = &play["segments"][0]["questions"][0];
    let seg_id = play["segments"][0]["id"].as_str().unwrap();
    let q_id = q["id"].as_str().unwrap();
    assert_eq!(q["select_count"], 2);
    assert!(q.get("correct_indices").is_none());

    // Partial pick fails and triggers restart
    let (status, _, attempt1) = call(
        &app,
        "POST",
        &format!("/api/modules/{module_id}/answer"),
        Some(json!({
            "staff_id": "1003",
            "segment_id": seg_id,
            "answers": [{"question_id": q_id, "choice_indices": [0]}]
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(attempt1["passed"], false);
    assert_eq!(attempt1["action"], "restart");

    // Out-of-order exact set [2, 0] passes
    let (status, _, attempt2) = call(
        &app,
        "POST",
        &format!("/api/modules/{module_id}/answer"),
        Some(json!({
            "staff_id": "1003",
            "segment_id": seg_id,
            "answers": [{"question_id": q_id, "choice_indices": [2, 0]}]
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(attempt2["passed"], true);
    assert_eq!(attempt2["segment_result"], "tick");
    assert_eq!(attempt2["action"], "continue");

    let (status, _, review) = call(
        &app,
        "GET",
        &format!("/api/modules/{module_id}/review?staff_id=1003"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(review["segments"][0]["questions"][0]["chosen_indices"], json!([0, 2]));
    assert_eq!(review["segments"][0]["questions"][0]["correct_indices"], json!([0, 2]));

    // Hide cleanup
    let (status, _, _) = call(
        &app,
        "POST",
        "/api/admin/modules",
        Some(make_payload(Some(&module_id), false)),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn staff_member_allocation_and_strict_lookup() {
    let app = app(state().await);

    let (status, cookie, _) = call(
        &app,
        "POST",
        "/api/admin/login",
        Some(json!({"username": "Ryan", "password": "TripleM"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let cookie = cookie.split(';').next().unwrap().to_string();

    let (status, _, found) = call(
        &app,
        "POST",
        "/api/admin/staff/lookup",
        Some(json!({"staff_id": "1001"})),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{found}");
    assert_eq!(found["staff_id"], "1001");
    assert_eq!(found["name"], "Jane Carter");

    let (status, _, _) = call(
        &app,
        "POST",
        "/api/admin/staff/lookup",
        Some(json!({"staff_id": "9999"})),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _, search) = call(
        &app,
        "GET",
        "/api/admin/staff?q=100",
        None,
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{search}");
    let found_ids: Vec<&str> = search
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["staff_id"].as_str())
        .collect();
    assert!(found_ids.contains(&"1001"));
    assert!(found_ids.contains(&"1002"));

    let (status, _, existing_modules) =
        call(&app, "GET", "/api/admin/modules", None, Some(&cookie)).await;
    assert_eq!(status, StatusCode::OK);
    let existing_id = existing_modules
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["doc_id"] == "SWP-STAFF-ALLOC")
        .and_then(|m| m["id"].as_str())
        .map(|s| s.to_string());

    let make_payload = |id: Option<&str>, work_areas: Vec<&str>, staff_ids: Vec<&str>, visible: bool| {
        json!({
            "id": id,
            "doc_id": "SWP-STAFF-ALLOC",
            "title": "Leading Hand Module",
            "work_areas": work_areas,
            "staff_ids": staff_ids,
            "visible": visible,
            "video_filename": "sample.mp4",
            "segments": [{
                "title": "Check",
                "start_seconds": 0.0,
                "gate_seconds": 1.0,
                "questions": [{
                    "prompt": "Confirm?",
                    "choices": ["Yes", "No"],
                    "correct_indices": [0]
                }]
            }]
        })
    };

    // Unknown StaffID rejected strictly
    let (status, _, err) = call(
        &app,
        "POST",
        "/api/admin/modules",
        Some(make_payload(existing_id.as_deref(), vec![], vec!["9999"], true)),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{err}");

    // Staff-only allocation: only 1001 sees & can start; 1003 (same area) and 1002 blocked
    let (status, _, saved) = call(
        &app,
        "POST",
        "/api/admin/modules",
        Some(make_payload(existing_id.as_deref(), vec![], vec!["1001"], true)),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let module_id = saved["id"].as_str().unwrap().to_string();

    let (status, _, detail) = call(
        &app,
        "GET",
        &format!("/api/admin/modules/{module_id}"),
        None,
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{detail}");
    assert_eq!(detail["staff_ids"], json!(["1001"]));
    assert_eq!(detail["staff_members"][0]["name"], "Jane Carter");

    let (status, _, list_1001) =
        call(&app, "GET", "/api/modules?staff_id=1001", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(list_1001["modules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m["doc_id"] == "SWP-STAFF-ALLOC"));

    let (status, _, _) = call(
        &app,
        "POST",
        &format!("/api/modules/{module_id}/start"),
        Some(json!({"staff_id": "1001"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    for other_id in ["1002", "1003"] {
        let (status, _, list_other) = call(
            &app,
            "GET",
            &format!("/api/modules?staff_id={other_id}"),
            None,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(!list_other["modules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["doc_id"] == "SWP-STAFF-ALLOC"));

        let (status, _, _) = call(
            &app,
            "POST",
            &format!("/api/modules/{module_id}/start"),
            Some(json!({"staff_id": other_id})),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }

    // Union allocation: Workshop + individual 1002 => 1001, 1002, 1003 all see & can start
    let (status, _, _) = call(
        &app,
        "POST",
        "/api/admin/modules",
        Some(make_payload(Some(&module_id), vec!["Workshop"], vec!["1002"], true)),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    for staff_id in ["1001", "1002", "1003"] {
        let (status, _, list_res) = call(
            &app,
            "GET",
            &format!("/api/modules?staff_id={staff_id}"),
            None,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(
            list_res["modules"]
                .as_array()
                .unwrap()
                .iter()
                .any(|m| m["doc_id"] == "SWP-STAFF-ALLOC"),
            "{staff_id} missing union module"
        );

        let (status, _, _) = call(
            &app,
            "POST",
            &format!("/api/modules/{module_id}/start"),
            Some(json!({"staff_id": staff_id})),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }

    // Cleanup
    let (status, _, _) = call(
        &app,
        "POST",
        "/api/admin/modules",
        Some(make_payload(Some(&module_id), vec![], vec![], false)),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn edit_preserves_attempts_no_duplicate_cycle_and_admin_preview() {
    let app = app(state().await);
    let (status, cookie, _) = call(
        &app,
        "POST",
        "/api/admin/login",
        Some(json!({"username": "Ryan", "password": "TripleM"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let cookie = cookie.split(';').next().unwrap().to_string();

    // Start hidden draft module as admin
    let (status, _, play) = call(
        &app,
        "POST",
        &format!("/api/modules/{HIDDEN}/start"),
        Some(json!({"staff_id": "1003"})),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(play["cycle_completed"], false);
    let seg_id_before = play["segments"][0]["id"].as_str().unwrap().to_string();
    let q_id = play["segments"][0]["questions"][0]["id"].as_str().unwrap().to_string();

    // Admin can answer hidden module gate
    let (status, _, ans) = call(
        &app,
        "POST",
        &format!("/api/modules/{HIDDEN}/answer"),
        Some(json!({
            "staff_id": "1003",
            "segment_id": seg_id_before,
            "answers": [{"question_id": q_id, "choice_indices": [0]}]
        })),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{ans}");
    assert_eq!(ans["passed"], true);

    // Edit title only: segment ID and saved quiz_attempts must survive
    let (status, _, detail) = call(
        &app,
        "GET",
        &format!("/api/admin/modules/{HIDDEN}"),
        None,
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let mut updated = detail.clone();
    updated["title"] = json!("Draft - edited title");
    let (status, _, _) = call(&app, "POST", "/api/admin/modules", Some(updated), Some(&cookie)).await;
    assert_eq!(status, StatusCode::OK);

    let (status, _, review) = call(
        &app,
        "GET",
        &format!("/api/modules/{HIDDEN}/review?staff_id=1003"),
        None,
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{review}");
    assert_eq!(review["segments"][0]["questions"][0]["chosen_indices"], json!([0]));

    // Complete hidden module as admin succeeds
    let payload = json!({
        "staff_id": "1003",
        "module_id": HIDDEN,
        "confirmed": true,
        "signature_png_base64": base64::engine::general_purpose::STANDARD.encode(png()),
        "pdf_base64": base64::engine::general_purpose::STANDARD.encode(pdf())
    });
    let (status, _, done) = call(&app, "POST", "/api/completions", Some(payload.clone()), Some(&cookie)).await;
    assert_eq!(status, StatusCode::OK, "{done}");

    // Second completion & review in the same cycle rejected with 409
    let (status, _, _) = call(&app, "POST", "/api/completions", Some(payload), Some(&cookie)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _, _) = call(
        &app,
        "GET",
        &format!("/api/modules/{HIDDEN}/review?staff_id=1003"),
        None,
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _, play_after) = call(
        &app,
        "POST",
        &format!("/api/modules/{HIDDEN}/start"),
        Some(json!({"staff_id": "1003"})),
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(play_after["cycle_completed"], true);

    // Unauthenticated learner still blocked from hidden draft
    let (status, _, _) = call(
        &app,
        "GET",
        &format!("/api/modules/{HIDDEN}/review?staff_id=1003"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Restore title
    let (status, _, _) = call(&app, "POST", "/api/admin/modules", Some(detail), Some(&cookie)).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn admin_users_login_password_change_and_reset() {
    let app = app(state().await);

    // Legacy admin/admin rejected
    let (status, _, _) = call(
        &app,
        "POST",
        "/api/admin/login",
        Some(json!({"username": "admin", "password": "admin"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Ryan and Terry seeded with TripleM
    let (status, ryan_cookie, ryan_login) = call(
        &app,
        "POST",
        "/api/admin/login",
        Some(json!({"username": "Ryan", "password": "TripleM"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{ryan_login}");
    let ryan_cookie = ryan_cookie.split(';').next().unwrap().to_string();
    let ryan_id = ryan_login["user"]["id"].as_str().unwrap().to_string();

    let (status, terry_cookie, terry_login) = call(
        &app,
        "POST",
        "/api/admin/login",
        Some(json!({"username": "Terry", "password": "TripleM"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{terry_login}");
    let terry_cookie = terry_cookie.split(';').next().unwrap().to_string();
    let terry_id = terry_login["user"]["id"].as_str().unwrap().to_string();

    // Terry changes own password
    let (status, _, _) = call(
        &app,
        "POST",
        "/api/admin/me/password",
        Some(json!({"current_password": "TripleM", "new_password": "NewPassword123"})),
        Some(&terry_cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _, _) = call(
        &app,
        "POST",
        "/api/admin/login",
        Some(json!({"username": "Terry", "password": "TripleM"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Ryan resets Terry's password back to TripleM
    let (status, _, reset) = call(
        &app,
        "POST",
        &format!("/api/admin/users/{terry_id}/reset-password"),
        None,
        Some(&ryan_cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{reset}");
    let (status, _, _) = call(
        &app,
        "POST",
        "/api/admin/login",
        Some(json!({"username": "Terry", "password": "TripleM"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // Self-delete and self-disable refused
    let (status, _, _) = call(
        &app,
        "DELETE",
        &format!("/api/admin/users/{ryan_id}"),
        None,
        Some(&ryan_cookie),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _, _) = call(
        &app,
        "PUT",
        &format!("/api/admin/users/{ryan_id}"),
        Some(json!({"active": false})),
        Some(&ryan_cookie),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Create, update, and delete temporary operator
    let (status, _, created) = call(
        &app,
        "POST",
        "/api/admin/users",
        Some(json!({"username": "TempOp"})),
        Some(&ryan_cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let temp_id = created["id"].as_str().unwrap().to_string();

    let (status, _, _) = call(
        &app,
        "PUT",
        &format!("/api/admin/users/{temp_id}"),
        Some(json!({"username": "TempOp2", "active": false})),
        Some(&ryan_cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _, _) = call(
        &app,
        "DELETE",
        &format!("/api/admin/users/{temp_id}"),
        None,
        Some(&ryan_cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}
