//! 只读端点 parity：用公开合成 fixtures 校验响应与文件一致。

use axum::body::Body;
use axum::http::{Request, StatusCode};
use std::sync::Arc;
use tower::ServiceExt;

fn sample_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/sample")
        .canonicalize()
        .unwrap()
}

fn state() -> wb_api::AppState {
    let dir = sample_dir();
    wb_api::AppState {
        out_dir: dir.clone(),
        report_dir: dir.join("reports"),
        ledger_src: dir.join("ledger.json"),
        live_cache: Arc::new(tokio::sync::Mutex::new(None)),
        http_client: reqwest::Client::new(),
        watchlist_src: dir.join("持仓名单.json"),
        store: wb_store::Store::new(dir.clone()),
        pipeline: wb_pipeline::Pipeline::new(wb_pipeline::PipelineConfig {
            program: "echo".to_string(),
            args: vec![],
            timeout: std::time::Duration::from_secs(5),
        }),
    }
}

async fn body_json(resp: axum::response::Response) -> serde_json::Value {
    let bytes = axum::body::to_bytes(resp.into_body(), 20 * 1024 * 1024)
        .await
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn read_endpoints_match_fixtures() {
    let app = wb_api::app(state());
    let cases = [
        ("/api/state/today", "latest.json"),
        ("/api/history/series", "series.json"),
        ("/api/positions/state", "positions.json"),
        ("/api/reco/state", "reco.json"),
        ("/api/alphas/combo", "alpha_combo.json"),
    ];
    for (url, file) in cases {
        let resp = app
            .clone()
            .oneshot(Request::get(url).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "url={url}");
        let got = body_json(resp).await;
        let expected: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(sample_dir().join(file)).unwrap())
                .unwrap();
        assert_eq!(got, expected, "url={url}");
    }
}

#[tokio::test]
async fn static_pages_and_alphas() {
    let app = wb_api::app(state());
    for path in [
        "/",
        "/rotation",
        "/positions",
        "/reco",
        "/alphas",
        "/settings.js",
    ] {
        let resp = app
            .clone()
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "path={path}");
    }
    let resp = app
        .oneshot(Request::get("/api/alphas").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let v = body_json(resp).await;
    assert!(
        v["alphas"]
            .as_array()
            .map(|a| a.len() >= 100)
            .unwrap_or(false)
    );
}

#[tokio::test]
async fn health_and_report_behaviour() {
    let app = wb_api::app(state());
    let resp = app
        .clone()
        .oneshot(Request::get("/api/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let v = body_json(resp).await;
    assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(v["report"], false);

    let resp = app
        .oneshot(
            Request::get("/api/report/today")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    let bytes = axum::body::to_bytes(resp.into_body(), 1024).await.unwrap();
    assert_eq!(&bytes[..], b"no report");
}
