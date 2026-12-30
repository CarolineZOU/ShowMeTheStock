use axum::body::Body;
use axum::http::{Request, StatusCode};
use std::sync::Arc;
use tempfile::TempDir;
use tower::ServiceExt;

fn fake_pipeline_config(ok: bool) -> wb_pipeline::PipelineConfig {
    #[cfg(windows)]
    let (program, args) = if ok {
        ("cmd", vec!["/C", "echo ok", "pipeline_main.py"])
    } else {
        ("cmd", vec!["/C", "exit 7"])
    };
    #[cfg(not(windows))]
    let (program, args) = if ok {
        ("sh", vec!["-c", "echo ok", "pipeline_main.py"])
    } else {
        ("sh", vec!["-c", "exit 7"])
    };
    wb_pipeline::PipelineConfig {
        program: program.to_string(),
        args: args.into_iter().map(|s| s.to_string()).collect(),
        timeout: std::time::Duration::from_secs(10),
    }
}

fn state(dir: &TempDir) -> wb_api::AppState {
    let root = dir.path().to_path_buf();
    wb_api::AppState {
        out_dir: root.join("out"),
        report_dir: root.join("reports"),
        ledger_src: root.join("操盘台账.json"),
        live_cache: Arc::new(tokio::sync::Mutex::new(None)),
        http_client: reqwest::Client::new(),
        watchlist_src: root.join("持仓名单.json"),
        store: wb_store::Store::new(root.clone()),
        pipeline: wb_pipeline::Pipeline::new(fake_pipeline_config(true)),
    }
}

async fn body_text(resp: axum::response::Response) -> String {
    let bytes = axum::body::to_bytes(resp.into_body(), 10 * 1024 * 1024)
        .await
        .unwrap();
    String::from_utf8_lossy(&bytes).to_string()
}

#[tokio::test]
async fn static_deck_ok() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("out")).unwrap();
    let app = wb_api::app(state(&dir));

    for path in ["/", "/deck", "/index.html", "/settings.js"] {
        let resp = app
            .clone()
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "path={path}");
        let ct = resp
            .headers()
            .get("content-type")
            .unwrap()
            .to_str()
            .unwrap();
        assert!(ct.contains("charset=utf-8"), "path={path} ct={ct}");
    }
}

#[tokio::test]
async fn state_today_missing_then_present() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("out")).unwrap();
    let app = wb_api::app(state(&dir));

    let resp = app
        .clone()
        .oneshot(
            Request::get("/api/state/today")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    let text = body_text(resp).await;
    assert!(text.contains("latest.json 不存在"), "body={text}");

    std::fs::write(dir.path().join("out/latest.json"), r#"{"meta":{}}"#).unwrap();
    let resp = app
        .oneshot(
            Request::get("/api/state/today")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let text = body_text(resp).await;
    assert_eq!(text, r#"{"meta":{}}"#);
}

#[tokio::test]
async fn health_ok_shape() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("out")).unwrap();
    std::fs::write(dir.path().join("out/latest.json"), "{}").unwrap();
    let app = wb_api::app(state(&dir));

    let resp = app
        .oneshot(Request::get("/api/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let text = body_text(resp).await;
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
    assert!(v["issues"].is_array());
    assert!(v["config"].is_object());
}

#[tokio::test]
async fn alphas_combo_default_and_ledger_missing() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("out")).unwrap();
    let app = wb_api::app(state(&dir));

    let resp = app
        .clone()
        .oneshot(
            Request::get("/api/alphas/combo")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let v: serde_json::Value = serde_json::from_str(&body_text(resp).await).unwrap();
    assert!(v["builtin"].is_array());

    let resp = app
        .oneshot(Request::get("/api/ledger").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    assert!(body_text(resp).await.contains("台账不存在"));
}

#[tokio::test]
async fn alphas_metadata_is_101() {
    let dir = TempDir::new().unwrap();
    let app = wb_api::app(state(&dir));
    let resp = app
        .oneshot(Request::get("/api/alphas").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let v: serde_json::Value = serde_json::from_str(&body_text(resp).await).unwrap();
    let n = v["alphas"].as_array().map(|a| a.len()).unwrap_or(0);
    assert!(n >= 100, "alphas len={n}");
}

#[tokio::test]
async fn rotation_live_cache_hit() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("out")).unwrap();
    let st = state(&dir);
    {
        let mut guard = st.live_cache.lock().await;
        *guard = Some((
            std::time::Instant::now(),
            serde_json::json!({
                "source": "em",
                "asof": "2026-10-18 10:00:00",
                "trading_date": "2026-10-18",
                "idx": {"diff": []},
                "bk": {"diff": []},
                "missing": []
            }),
        ));
    }
    let app = wb_api::app(st);
    let resp = app
        .oneshot(
            Request::get("/api/rotation/live")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let v: serde_json::Value = serde_json::from_str(&body_text(resp).await).unwrap();
    assert_eq!(v["cached"], true);
    assert_eq!(v["source"], "em");
}

fn post(path: &str, body: &str) -> Request<Body> {
    Request::post(path)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

#[tokio::test]
async fn positions_save_writes_and_backs_up() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("out")).unwrap();
    let app = wb_api::app(state(&dir));

    let resp = app
        .clone()
        .oneshot(post(
            "/api/positions/save",
            r#"{"positions":[{"code":"900001"}],"capital":1000}"#,
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let v: serde_json::Value = serde_json::from_str(&body_text(resp).await).unwrap();
    assert_eq!(v["count"], 1);

    // 第二次写应产生备份
    let resp = app
        .oneshot(post(
            "/api/positions/save",
            r#"{"positions":[],"capital":1000}"#,
        ))
        .await
        .unwrap();
    let v: serde_json::Value = serde_json::from_str(&body_text(resp).await).unwrap();
    assert!(!v["backup"].is_null(), "backup={}", v["backup"]);
}

#[tokio::test]
async fn ledger_save_and_tracking_validation() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("out")).unwrap();
    let app = wb_api::app(state(&dir));

    let resp = app
        .clone()
        .oneshot(post("/api/ledger/save", r#"{"trades":[{"date":"2026-10-18","code":"900001","side":"buy","price":1.0,"qty":100}],"params":{},"capital":100000}"#))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    let resp = app
        .clone()
        .oneshot(post(
            "/api/tracking/add",
            r#"{"code":"90001","date":"2026-10-18","price":1.0}"#,
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    let resp = app
        .clone()
        .oneshot(post(
            "/api/tracking/add",
            r#"{"code":"900001","date":"2026-10-18","price":1.0}"#,
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    let resp = app
        .oneshot(post(
            "/api/tracking/remove",
            r#"{"date":"2026-10-18","code":"900001"}"#,
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn alphas_combo_save_validates_and_writes() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("out")).unwrap();
    let app = wb_api::app(state(&dir));

    let resp = app
        .clone()
        .oneshot(post(
            "/api/alphas/combo",
            r#"{"builtin":["x"],"alphas":["1"],"strategies":[]}"#,
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    let resp = app
        .oneshot(post(
            "/api/alphas/combo",
            r#"{"builtin":["x"],"alphas":[1],"strategies":["W双底"]}"#,
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(dir.path().join("out/alpha_combo.json").exists());
}

#[tokio::test]
async fn origin_guard_blocks_cross_origin_post() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("out")).unwrap();
    let app = wb_api::app(state(&dir));

    let req = Request::post("/api/positions/save")
        .header("origin", "https://evil.example")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"positions":[]}"#))
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    let req = Request::post("/api/positions/save")
        .header("origin", "http://127.0.0.1:8321")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"positions":[]}"#))
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn pipeline_ingest_no_output_is_200_error() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("out")).unwrap();
    let app = wb_api::app(state(&dir));
    let resp = app
        .oneshot(
            Request::post("/api/pipeline/ingest")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let v: serde_json::Value = serde_json::from_str(&body_text(resp).await).unwrap();
    assert_eq!(v["error"], "无输出");
}

#[tokio::test]
async fn pipeline_ingest_injects_log() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("out")).unwrap();
    std::fs::write(dir.path().join("out/latest.json"), r#"{"meta":{}}"#).unwrap();
    let app = wb_api::app(state(&dir));
    let resp = app
        .oneshot(
            Request::post("/api/pipeline/ingest")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let v: serde_json::Value = serde_json::from_str(&body_text(resp).await).unwrap();
    assert!(v["pipeline_log"].as_str().unwrap().contains("ok"));
}

#[tokio::test]
async fn pipeline_failure_returns_500_with_log() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("out")).unwrap();
    let mut st = state(&dir);
    st.pipeline = wb_pipeline::Pipeline::new(fake_pipeline_config(false));
    let app = wb_api::app(st);
    let resp = app
        .oneshot(
            Request::post("/api/pipeline/reco")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let v: serde_json::Value = serde_json::from_str(&body_text(resp).await).unwrap();
    assert_eq!(v["error"], "推荐池刷新失败");
    assert!(v.get("log").is_some());
}

#[tokio::test]
async fn pipeline_without_output_is_200_error() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("out")).unwrap();
    let app = wb_api::app(state(&dir));
    let resp = app
        .oneshot(
            Request::post("/api/pipeline/reco")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let v: serde_json::Value = serde_json::from_str(&body_text(resp).await).unwrap();
    assert_eq!(v["error"], "无输出");
}

#[tokio::test]
async fn ledger_import_reads_parsed_output() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("out")).unwrap();
    std::fs::write(
        dir.path().join("out/upload_parsed.json"),
        r#"{"rows":[{"code":"900001","date":"2026-10-18","price":1.0}],"count":1,"skipped":null}"#,
    )
    .unwrap();
    let app = wb_api::app(state(&dir));
    let body = serde_json::json!({"name":"t.csv","data":"eA=="}).to_string();
    let resp = app
        .oneshot(post("/api/ledger/import", &body))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let v: serde_json::Value = serde_json::from_str(&body_text(resp).await).unwrap();
    assert_eq!(v["count"], 1);
}

#[tokio::test]
async fn tracking_add_uses_legacy_day_array_shape() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("out")).unwrap();
    let app = wb_api::app(state(&dir));
    let resp = app
        .oneshot(post(
            "/api/tracking/add",
            r#"{"code":"900001","date":"2026-10-18","price":1.0}"#,
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let text = std::fs::read_to_string(dir.path().join("out/leader_history.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(v.is_array());
    assert_eq!(v[0]["date"], "2026-10-18");
    assert_eq!(v[0]["picks"][0]["code"], "900001");
}
