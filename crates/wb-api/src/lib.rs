//! HTTP 服务与静态资源（P1 只读 API）。

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use wb_pipeline::{Mode, Pipeline};
use wb_store::Store;

/// 运行时状态（路径来自 `wb-config`，测试可注入临时目录）。
#[derive(Clone)]
pub struct AppState {
    pub out_dir: PathBuf,
    pub report_dir: PathBuf,
    pub ledger_src: PathBuf,
    /// 轮动实时缓存（TTL + singleflight）
    pub live_cache: Arc<tokio::sync::Mutex<Option<(std::time::Instant, Value)>>>,
    pub http_client: reqwest::Client,
    pub watchlist_src: PathBuf,
    pub store: Store,
    pub pipeline: Pipeline,
}

impl AppState {
    pub fn from_config() -> Self {
        Self {
            out_dir: wb_config::out_dir(),
            report_dir: wb_config::report_dir(),
            ledger_src: wb_config::ledger_src(),
            live_cache: Arc::new(tokio::sync::Mutex::new(None)),
            http_client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(8))
                .build()
                .unwrap_or_else(|_| reqwest::Client::new()),
            watchlist_src: wb_config::watchlist_src(),
            store: Store::new(wb_config::data_dir()),
            pipeline: Pipeline::from_env(&wb_config::pipeline_dir(), wb_config::out_dir()),
        }
    }
}

fn with_headers(status: StatusCode, content_type: &'static str, body: Body) -> Response {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CACHE_CONTROL, "no-store")
        .body(body)
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn no_store(content_type: &'static str, body: Body) -> Response {
    with_headers(StatusCode::OK, content_type, body)
}

fn json_body(value: Value) -> Response {
    no_store(
        "application/json; charset=utf-8",
        Body::from(serde_json::to_vec(&value).unwrap_or_default()),
    )
}

fn json_bytes(bytes: Vec<u8>) -> Response {
    no_store("application/json; charset=utf-8", Body::from(bytes))
}

fn error_response(status: StatusCode, message: &str) -> Response {
    with_headers(
        status,
        "application/json; charset=utf-8",
        Body::from(serde_json::to_vec(&json!({ "error": message })).unwrap_or_default()),
    )
}

fn not_found(message: &str) -> Response {
    error_response(StatusCode::NOT_FOUND, message)
}

fn internal(message: &str) -> Response {
    error_response(StatusCode::INTERNAL_SERVER_ERROR, message)
}

async fn read_out_file(state: &AppState, name: &str, missing: &str) -> Response {
    let path = state.out_dir.join(name);
    match tokio::fs::read(&path).await {
        Ok(bytes) => json_bytes(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => not_found(missing),
        Err(e) => internal(&format!("读取 {name} 失败: {e}")),
    }
}

// ------------------------- 静态资源 -------------------------

const DECK: &str = include_str!("../../../assets/deck.html");
const INDEX: &str = include_str!("../../../assets/index.html");
const ROTATION: &str = include_str!("../../../assets/rotation.html");
const POSITIONS: &str = include_str!("../../../assets/positions.html");
const RECO: &str = include_str!("../../../assets/reco.html");
const ALPHAS_HTML: &str = include_str!("../../../assets/alphas.html");
const SETTINGS_JS: &str = include_str!("../../../assets/settings.js");
const ALPHAS_JSON: &str = include_str!("../../../assets/alphas.json");
const LEADERS_POOL: &str = include_str!("../../../assets/leaders_pool.json");

async fn deck() -> Response {
    no_store("text/html; charset=utf-8", Body::from(DECK))
}
async fn index() -> Response {
    no_store("text/html; charset=utf-8", Body::from(INDEX))
}
async fn rotation() -> Response {
    no_store("text/html; charset=utf-8", Body::from(ROTATION))
}
async fn positions() -> Response {
    no_store("text/html; charset=utf-8", Body::from(POSITIONS))
}
async fn reco() -> Response {
    no_store("text/html; charset=utf-8", Body::from(RECO))
}
async fn alphas_html() -> Response {
    no_store("text/html; charset=utf-8", Body::from(ALPHAS_HTML))
}
async fn settings_js() -> Response {
    no_store(
        "application/javascript; charset=utf-8",
        Body::from(SETTINGS_JS),
    )
}
async fn leaders_pool_asset() -> Response {
    no_store("application/json; charset=utf-8", Body::from(LEADERS_POOL))
}

// ------------------------- 只读 JSON 端点 -------------------------

async fn state_today(State(state): State<AppState>) -> Response {
    let path = state.out_dir.join("latest.json");
    let bytes = match tokio::fs::read(&path).await {
        Ok(b) => b,
        Err(_) => {
            return error_response(
                StatusCode::NOT_FOUND,
                "latest.json 不存在，请先点击「数据录入」",
            );
        }
    };
    let mut value: Value = match serde_json::from_slice(&bytes) {
        Ok(v) => v,
        Err(e) => return internal(&format!("latest.json 解析失败: {e}")),
    };
    let has_external = value
        .pointer("/policy/external")
        .and_then(|v| v.as_array())
        .map(|a| !a.is_empty())
        .unwrap_or(false);
    let external_enabled = std::env::var("WB_EXTERNAL_FETCH").is_ok_and(|v| v != "0");
    if external_enabled && !has_external {
        match wb_upstream::external::fetch(&state.http_client).await {
            Ok(items) if !items.is_empty() => {
                if !value.get("policy").is_some_and(|p| p.is_object()) {
                    value["policy"] = json!({});
                }
                if let Some(policy) = value.get_mut("policy") {
                    policy["external"] = serde_json::to_value(&items).unwrap_or_else(|_| json!([]));
                    policy["source"] = json!("sina:hq");
                    policy["asof"] =
                        json!(chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
                }
            }
            Ok(_) => {}
            Err(e) => tracing::warn!("external indicators unavailable: {e}"),
        }
    }
    json_body(value)
}
async fn history_series(State(state): State<AppState>) -> Response {
    read_out_file(
        &state,
        "series.json",
        "series.json 不存在，请先点击「数据录入」",
    )
    .await
}
async fn positions_state(State(state): State<AppState>) -> Response {
    read_out_file(
        &state,
        "positions.json",
        "positions.json 不存在，请先点击「数据录入」",
    )
    .await
}
async fn reco_state(State(state): State<AppState>) -> Response {
    read_out_file(
        &state,
        "reco.json",
        "reco.json 不存在，请先点击「数据录入」",
    )
    .await
}
async fn alphas() -> Response {
    match serde_json::from_str::<Value>(ALPHAS_JSON) {
        Ok(v) => json_body(v),
        Err(e) => internal(&format!("alphas.json 解析失败: {e}")),
    }
}

async fn alphas_combo(State(state): State<AppState>) -> Response {
    let path = state.out_dir.join("alpha_combo.json");
    match tokio::fs::read(&path).await {
        Ok(bytes) => json_bytes(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => json_body(json!({
            "builtin": ["量价原则", "ATR突破"],
            "alphas": [],
            "strategies": []
        })),
        Err(e) => internal(&format!("读取 alpha_combo.json 失败: {e}")),
    }
}

async fn ledger(State(state): State<AppState>) -> Response {
    match tokio::fs::read(&state.ledger_src).await {
        Ok(bytes) => json_bytes(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => not_found("台账不存在"),
        Err(e) => internal(&format!("读取台账失败: {e}")),
    }
}

/// 目录里最新的一份日报；目录不存在时按“没有日报”处理。
fn latest_report(dir: &std::path::Path) -> std::io::Result<Option<PathBuf>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut names: Vec<String> = Vec::new();
    for entry in entries {
        let name = entry?.file_name().to_string_lossy().to_string();
        if name.starts_with("宏观分析日报-") && name.ends_with(".html") {
            names.push(name);
        }
    }
    Ok(names.into_iter().max().map(|n| dir.join(n)))
}

async fn report_today(State(state): State<AppState>) -> Response {
    let dir = state.report_dir.clone();
    let result = tokio::task::spawn_blocking(move || latest_report(&dir)).await;

    match result {
        Ok(Ok(Some(path))) => match tokio::fs::read(&path).await {
            Ok(bytes) => no_store("text/html; charset=utf-8", Body::from(bytes)),
            Err(e) => internal(&format!("读取日报失败: {e}")),
        },
        Ok(Ok(None)) => with_headers(
            StatusCode::NOT_FOUND,
            "application/json; charset=utf-8",
            Body::from("no report"),
        ),
        Ok(Err(e)) => internal(&format!("读取日报目录失败: {e}")),
        Err(e) => internal(&format!("日报任务失败: {e}")),
    }
}

// ------------------------- rotation/live -------------------------

fn parse_force(value: Option<&String>) -> bool {
    value
        .map(|v| {
            let v = v.trim().to_ascii_lowercase();
            v == "1" || v == "true" || v == "yes"
        })
        .unwrap_or(false)
}

async fn rotation_live(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let force = parse_force(params.get("force"));
    let ttl = wb_config::live_ttl_secs();

    let mut guard = state.live_cache.lock().await;
    if !force && let Some((at, value)) = guard.as_ref() {
        let age = at.elapsed().as_secs_f64();
        if age < ttl {
            let mut cached = value.clone();
            cached["cached"] = Value::Bool(true);
            cached["cache_age_s"] = serde_json::json!((age * 10.0).round() / 10.0);
            return json_body(cached);
        }
    }

    if std::env::var("WB_EXTERNAL_FETCH").is_ok_and(|v| v == "0") {
        return error_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "外网抓取已关闭（WB_EXTERNAL_FETCH=0）",
        );
    }

    match wb_upstream::rotation::fetch(&state.http_client).await {
        Ok(snap) => {
            let value = snap.to_value();
            *guard = Some((std::time::Instant::now(), value.clone()));
            json_body(value)
        }
        Err(e) => error_response(StatusCode::BAD_GATEWAY, &format!("实时源不可达: {e}")),
    }
}

// ------------------------- P2 写接口 -------------------------

#[allow(clippy::result_large_err)]
fn parse_body(bytes: &Bytes) -> Result<Value, Response> {
    serde_json::from_slice(bytes).map_err(|e| internal(&format!("请求体解析失败: {e}")))
}

fn bad_request(message: &str) -> Response {
    error_response(StatusCode::BAD_REQUEST, message)
}

fn backup_value(outcome: &wb_store::WriteOutcome) -> Value {
    outcome
        .backup
        .as_ref()
        .map(|p| Value::String(p.display().to_string()))
        .unwrap_or(Value::Null)
}

async fn read_json_or_default(path: &std::path::Path, default: Value) -> Value {
    match tokio::fs::read(path).await {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or(default),
        Err(_) => default,
    }
}

async fn positions_save(State(state): State<AppState>, body: Bytes) -> Response {
    let value = match parse_body(&body) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let Some(positions) = value.get("positions").and_then(|p| p.as_array()) else {
        return bad_request("positions 必须是数组");
    };
    let payload = json!({
        "positions": positions,
        "capital": value.get("capital").cloned().unwrap_or(Value::Null),
    });
    let count = positions.len();
    let outcome = match state.store.write_json(&state.watchlist_src, &payload, None) {
        Ok(o) => o,
        Err(e) => return internal(&format!("保存失败: {e}")),
    };
    let _ = state
        .store
        .write_json(&state.out_dir.join("watchlist.json"), &payload, None);
    json_body(json!({"ok": true, "backup": backup_value(&outcome), "count": count}))
}

async fn ledger_save(State(state): State<AppState>, body: Bytes) -> Response {
    let value = match parse_body(&body) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let Some(trades) = value.get("trades").and_then(|t| t.as_array()) else {
        return bad_request("trades 必须是数组");
    };
    let payload = json!({
        "capital": value.get("capital").cloned().unwrap_or(Value::Null),
        "trades": trades,
        "params": value.get("params").cloned().unwrap_or_else(|| json!({})),
    });
    let count = trades.len();
    let outcome = match state.store.write_json(&state.ledger_src, &payload, None) {
        Ok(o) => o,
        Err(e) => return internal(&format!("台账保存失败: {e}")),
    };
    let _ = state
        .store
        .write_json(&state.out_dir.join("ledger.json"), &payload, None);
    json_body(json!({"ok": true, "backup": backup_value(&outcome), "count": count}))
}

async fn ledger_import(State(state): State<AppState>, body: Bytes) -> Response {
    let value = match parse_body(&body) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let name = value
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("upload.bin");
    let Some(data) = value.get("data").and_then(|v| v.as_str()) else {
        return bad_request("data(base64) 缺失");
    };
    use base64::Engine;
    let bytes = match base64::engine::general_purpose::STANDARD.decode(data) {
        Ok(b) => b,
        Err(e) => return bad_request(&format!("base64 解析失败: {e}")),
    };
    if bytes.len() > 20 * 1024 * 1024 {
        return error_response(StatusCode::PAYLOAD_TOO_LARGE, "文件超过 20MB");
    }
    if let Err(e) = tokio::fs::create_dir_all(&state.out_dir).await {
        return internal(&format!("创建输出目录失败: {e}"));
    }
    let _ = tokio::fs::write(state.out_dir.join("upload_bin"), &bytes).await;
    let _ = state.store.write_json(
        &state.out_dir.join("upload_meta.json"),
        &json!({"name": name}),
        None,
    );

    match state.pipeline.run_import().await {
        Ok(out) if out.code != 0 => {
            return error_with_log(StatusCode::INTERNAL_SERVER_ERROR, "解析失败", &out.tail);
        }
        Ok(_) => {}
        Err(e) => {
            return error_with_log(
                StatusCode::INTERNAL_SERVER_ERROR,
                "解析失败",
                &e.to_string(),
            );
        }
    }
    match tokio::fs::read(state.out_dir.join("upload_parsed.json")).await {
        Ok(bytes) => json_bytes(bytes),
        Err(e) => internal(&format!("导入失败: {e}")),
    }
}

fn trunc_str(value: Option<&Value>, n: usize) -> Option<String> {
    value
        .and_then(|v| v.as_str())
        .map(|s| s.trim().chars().take(n).collect::<String>())
        .filter(|s| !s.is_empty())
}

fn trunc_list(value: Option<&Value>, max: usize, n: usize) -> Vec<String> {
    value
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str())
                .take(max)
                .map(|s| s.chars().take(n).collect::<String>())
                .collect()
        })
        .unwrap_or_default()
}

fn trunc_ints(value: Option<&Value>, max: usize) -> Vec<i64> {
    value
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|x| x.as_i64()).take(max).collect())
        .unwrap_or_default()
}

async fn reco_settings(State(state): State<AppState>, body: Bytes) -> Response {
    let value = match parse_body(&body) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let path = state.out_dir.join("reco_settings.json");
    let mut st = read_json_or_default(&path, json!({})).await;
    let Some(obj) = value.as_object() else {
        return bad_request("body 必须是 JSON 对象");
    };

    if let Some(v) = obj.get("start_date") {
        st["start_date"] = v.clone();
    }
    if let Some(v) = obj.get("replay_ranges") {
        let mut clean = Vec::new();
        if let Some(arr) = v.as_array() {
            for (i, rg) in arr.iter().take(8).enumerate() {
                let Some(rg) = rg.as_object() else { continue };
                clean.push(json!({
                    "id": trunc_str(rg.get("id"), 24).unwrap_or_else(|| format!("r{}", i + 1)),
                    "label": trunc_str(rg.get("label"), 40).unwrap_or_else(|| format!("区间{}", i + 1)),
                    "strategies": trunc_list(rg.get("strategies"), 8, 24),
                    "alphas": trunc_ints(rg.get("alphas"), 12),
                    "start": trunc_str(rg.get("start"), 10),
                    "end": trunc_str(rg.get("end"), 10),
                }));
            }
        }
        st["replay_ranges"] = json!(clean);
    }
    if let Some(v) = obj.get("remove_replay").and_then(|v| v.as_str()) {
        let lp = state.out_dir.join("leader_history.json");
        let hist = read_json_or_default(&lp, json!([])).await;
        if let Some(arr) = hist.as_array() {
            let kept: Vec<Value> = arr
                .iter()
                .filter(|t| t.get("date").and_then(|d| d.as_str()) != Some(v))
                .cloned()
                .collect();
            let _ = state.store.write_json(&lp, &json!(kept), None);
        }
    }
    if let Some(key) = obj.get("remove_leg").and_then(|v| v.as_str()) {
        let key: String = key.chars().take(64).collect();
        if !key.is_empty() {
            let mut dl: Vec<String> = st
                .get("deleted_legs")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str())
                        .map(|s| s.chars().take(64).collect())
                        .collect()
                })
                .unwrap_or_default();
            if obj.get("restore").and_then(|v| v.as_bool()) == Some(true) {
                dl.retain(|x| x != &key);
            } else if !dl.contains(&key) {
                dl.push(key);
            }
            if dl.len() > 200 {
                dl.drain(0..dl.len() - 200);
            }
            st["deleted_legs"] = json!(dl);
        }
    }
    if let Some(src) = obj.get("clear_tracking").and_then(|v| v.as_str()) {
        for name in ["reco_history.json", "leader_history.json"] {
            let fp = state.out_dir.join(name);
            let hist = read_json_or_default(&fp, json!([])).await;
            if let Some(arr) = hist.as_array() {
                let kept: Vec<Value> = if src == "all" {
                    Vec::new()
                } else {
                    arr.iter()
                        .filter(|t| {
                            t.get("source")
                                .and_then(|s| s.as_str())
                                .unwrap_or("etf_momentum")
                                != src
                        })
                        .cloned()
                        .collect()
                };
                let _ = state.store.write_json(&fp, &json!(kept), None);
            }
        }
        let mut dt: Vec<Value> = st
            .get("deleted_tracking")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        dt.push(Value::String(src.to_string()));
        st["deleted_tracking"] = json!(dt);
    }

    let outcome = match state.store.write_json(&path, &st, None) {
        Ok(o) => o,
        Err(e) => return internal(&format!("保存设置失败: {e}")),
    };
    json_body(json!({"ok": true, "backup": backup_value(&outcome), "settings": st}))
}

fn valid_date(s: &str) -> bool {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
}

async fn tracking_add(State(state): State<AppState>, body: Bytes) -> Response {
    let value = match parse_body(&body) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let Some(code) = value.get("code").and_then(|v| v.as_str()) else {
        return bad_request("code 必须是 6 位数字");
    };
    if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
        return bad_request("code 必须是 6 位数字");
    }
    let Some(date) = value.get("date").and_then(|v| v.as_str()) else {
        return bad_request("date 必须是 YYYY-MM-DD");
    };
    if !valid_date(date) {
        return bad_request("date 必须是 YYYY-MM-DD");
    }
    let Some(price) = value.get("price").and_then(|v| v.as_f64()) else {
        return bad_request("price 必须是数值");
    };

    let path = state.out_dir.join("leader_history.json");
    let mut hist = read_json_or_default(&path, json!([])).await;
    if !hist.is_array() {
        hist = json!([]);
    }
    let pick = json!({
        "code": code,
        "name": value.get("name").and_then(|v| v.as_str()).unwrap_or("").chars().take(20).collect::<String>(),
        "industry": value.get("industry").and_then(|v| v.as_str()).unwrap_or("").chars().take(20).collect::<String>(),
        "price": price,
    });
    if let Some(arr) = hist.as_array_mut() {
        if let Some(day) = arr
            .iter_mut()
            .find(|d| d.get("date").and_then(|v| v.as_str()) == Some(date))
        {
            if day.get("picks").and_then(|p| p.as_array()).is_none() {
                day["picks"] = json!([]);
            }
            if let Some(picks) = day.get_mut("picks").and_then(|p| p.as_array_mut())
                && !picks
                    .iter()
                    .any(|p| p.get("code").and_then(|c| c.as_str()) == Some(code))
            {
                picks.push(pick);
            }
        } else {
            arr.push(json!({"date": date, "picks": [pick]}));
        }
    }
    if let Err(e) = state.store.write_json(&path, &hist, None) {
        return internal(&format!("保存跟踪失败: {e}"));
    }
    json_body(json!({"ok": true}))
}

async fn tracking_remove(State(state): State<AppState>, body: Bytes) -> Response {
    let value = match parse_body(&body) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let date = value.get("date").and_then(|v| v.as_str()).unwrap_or("");
    let code = value.get("code").and_then(|v| v.as_str()).unwrap_or("");
    let path = state.out_dir.join("leader_history.json");
    let hist = read_json_or_default(&path, json!([])).await;
    if let Some(arr) = hist.as_array() {
        let mut kept: Vec<Value> = Vec::new();
        for day in arr {
            if day.get("date").and_then(|v| v.as_str()) != Some(date) {
                kept.push(day.clone());
                continue;
            }
            let mut day = day.clone();
            if let Some(picks) = day.get_mut("picks").and_then(|p| p.as_array_mut()) {
                picks.retain(|p| p.get("code").and_then(|c| c.as_str()) != Some(code));
                if !picks.is_empty() {
                    kept.push(day);
                }
            } else {
                kept.push(day);
            }
        }
        if let Err(e) = state.store.write_json(&path, &json!(kept), None) {
            return internal(&format!("删除跟踪失败: {e}"));
        }
    }
    json_body(json!({"ok": true}))
}

async fn alphas_combo_save(State(state): State<AppState>, body: Bytes) -> Response {
    let value = match parse_body(&body) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    for key in ["builtin", "alphas", "strategies"] {
        if let Some(v) = value.get(key)
            && !v.is_array()
        {
            return bad_request(&format!("{key} 必须是数组"));
        }
    }
    if let Some(alphas) = value.get("alphas").and_then(|v| v.as_array())
        && alphas.iter().any(|v| v.as_i64().is_none())
    {
        return bad_request("alphas 必须是整数数组");
    }
    let payload = json!({
        "builtin": value.get("builtin").cloned().unwrap_or_else(|| json!([])),
        "alphas": value.get("alphas").cloned().unwrap_or_else(|| json!([])),
        "strategies": value.get("strategies").cloned().unwrap_or_else(|| json!([])),
    });
    let path = state.out_dir.join("alpha_combo.json");
    let outcome = match state.store.write_json(&path, &payload, Some(5)) {
        Ok(o) => o,
        Err(e) => return internal(&format!("保存组合失败: {e}")),
    };
    json_body(json!({
        "ok": true,
        "alphas": payload["alphas"],
        "backup": backup_value(&outcome),
    }))
}

async fn sync_ledger(state: &AppState) {
    if let Ok(bytes) = tokio::fs::read(&state.ledger_src).await {
        let _ = state
            .store
            .write_bytes(&state.out_dir.join("ledger.json"), &bytes);
    }
}

// ------------------------- P4 管线触发 -------------------------

fn error_with_log(status: StatusCode, message: &str, log: &str) -> Response {
    with_headers(
        status,
        "application/json; charset=utf-8",
        Body::from(serde_json::to_vec(&json!({"error": message, "log": log})).unwrap_or_default()),
    )
}

async fn run_ingest_like(state: &AppState, mode: Mode) -> Response {
    match state.pipeline.run(mode).await {
        Ok(out) if out.code != 0 => {
            error_with_log(StatusCode::INTERNAL_SERVER_ERROR, "管线执行失败", &out.tail)
        }
        Ok(out) => {
            let path = state.out_dir.join("latest.json");
            let bytes = match tokio::fs::read(&path).await {
                Ok(b) => b,
                Err(_) => return json_body(json!({"error": "无输出"})),
            };
            match serde_json::from_slice::<Value>(&bytes) {
                Ok(mut value) => {
                    value["pipeline_log"] = Value::String(out.tail);
                    json_body(value)
                }
                Err(e) => json_body(json!({
                    "error": format!("输出解析失败: {e}"),
                    "pipeline_log": out.tail,
                })),
            }
        }
        Err(e) => error_with_log(
            StatusCode::INTERNAL_SERVER_ERROR,
            "管线执行失败",
            &e.to_string(),
        ),
    }
}

async fn run_output_pipeline(state: &AppState, mode: Mode, file: &str, label: &str) -> Response {
    match state.pipeline.run(mode).await {
        Ok(out) if out.code != 0 => {
            error_with_log(StatusCode::INTERNAL_SERVER_ERROR, label, &out.tail)
        }
        Ok(_) => match tokio::fs::read(state.out_dir.join(file)).await {
            Ok(bytes) => json_bytes(bytes),
            Err(_) => json_body(json!({"error": "无输出"})),
        },
        Err(e) => error_with_log(StatusCode::INTERNAL_SERVER_ERROR, label, &e.to_string()),
    }
}

async fn pipeline_ingest(State(state): State<AppState>) -> Response {
    run_ingest_like(&state, Mode::Ingest).await
}

async fn pipeline_quotes(State(state): State<AppState>) -> Response {
    run_ingest_like(&state, Mode::Quotes).await
}

async fn pipeline_reco(State(state): State<AppState>) -> Response {
    run_output_pipeline(&state, Mode::Reco, "reco.json", "推荐池刷新失败").await
}

async fn pipeline_positions(State(state): State<AppState>) -> Response {
    sync_ledger(&state).await;
    run_output_pipeline(&state, Mode::Positions, "positions.json", "持仓管线失败").await
}

// ------------------------- 安全中间件 -------------------------

fn origin_allowed(origin: &str) -> bool {
    origin.starts_with("http://127.0.0.1:")
        || origin.starts_with("http://localhost:")
        || origin == "tauri://localhost"
        || origin == "https://tauri.localhost"
}

async fn origin_guard(req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    if req.method() == axum::http::Method::POST {
        let origin = req
            .headers()
            .get(axum::http::header::ORIGIN)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());
        if let Some(origin) = origin
            && !origin_allowed(&origin)
        {
            return error_response(StatusCode::FORBIDDEN, "origin not allowed");
        }
    }
    next.run(req).await
}

// ------------------------- health -------------------------

/// 健康检查 JSON（版本/配置/数据新鲜度）。
pub fn health_json(state: &AppState) -> Value {
    let mut issues: Vec<String> = Vec::new();

    let latest = state.out_dir.join("latest.json");
    let mut data_age_h: Option<f64> = None;
    match std::fs::metadata(&latest) {
        Ok(meta) => {
            if let Ok(modified) = meta.modified()
                && let Ok(elapsed) = modified.elapsed()
            {
                data_age_h = Some((elapsed.as_secs_f64() / 3600.0 * 10.0).round() / 10.0);
            }
        }
        Err(_) => issues.push("latest.json 缺失（未执行 ingest？）".to_string()),
    }
    if let Some(age) = data_age_h
        && age > 72.0
    {
        issues.push(format!("latest.json 已 {age} 小时未更新（>72h）"));
    }
    if wb_config::validate().is_err() {
        issues.push("数据目录指向旧版 _wb 目录".to_string());
    }

    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "ok": issues.is_empty(),
        "issues": issues,
        "config": wb_config::describe(),
        "data_age_h": data_age_h,
        "report": latest_report(&state.report_dir).is_ok_and(|p| p.is_some()),
    })
}

async fn health(State(state): State<AppState>) -> Response {
    json_body(health_json(&state))
}

// ------------------------- 组装 -------------------------

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/", get(deck))
        .route("/deck", get(deck))
        .route("/deck.html", get(deck))
        .route("/workbench", get(index))
        .route("/index.html", get(index))
        .route("/rotation", get(rotation))
        .route("/rotation.html", get(rotation))
        .route("/positions", get(positions))
        .route("/positions.html", get(positions))
        .route("/reco", get(reco))
        .route("/reco.html", get(reco))
        .route("/alphas", get(alphas_html))
        .route("/alphas.html", get(alphas_html))
        .route("/settings.js", get(settings_js))
        .route("/leaders_pool.json", get(leaders_pool_asset))
        .route("/api/pipeline/ingest", axum::routing::post(pipeline_ingest))
        .route("/api/refresh/quotes", axum::routing::post(pipeline_quotes))
        .route("/api/pipeline/reco", axum::routing::post(pipeline_reco))
        .route(
            "/api/pipeline/positions",
            axum::routing::post(pipeline_positions),
        )
        .route("/api/positions/save", axum::routing::post(positions_save))
        .route("/api/ledger/save", axum::routing::post(ledger_save))
        .route("/api/ledger/import", axum::routing::post(ledger_import))
        .route("/api/reco/settings", axum::routing::post(reco_settings))
        .route("/api/tracking/add", axum::routing::post(tracking_add))
        .route("/api/tracking/remove", axum::routing::post(tracking_remove))
        .route("/api/alphas/combo", axum::routing::post(alphas_combo_save))
        .route("/api/rotation/live", get(rotation_live))
        .route("/api/health", get(health))
        .route("/api/state/today", get(state_today))
        .route("/api/history/series", get(history_series))
        .route("/api/positions/state", get(positions_state))
        .route("/api/reco/state", get(reco_state))
        .route("/api/alphas", get(alphas))
        .route("/api/alphas/combo", get(alphas_combo))
        .route("/api/ledger", get(ledger))
        .route("/api/report/today", get(report_today))
        .layer(axum::middleware::from_fn(origin_guard))
        .with_state(state)
}

/// 在 127.0.0.1:port 上启动服务（仅回环）。
pub async fn serve(port: u16) -> std::io::Result<()> {
    // 生产模式下按需补抓宏观外部指标（测试不启动 serve，避免联网）
    if std::env::var_os("WB_EXTERNAL_FETCH").is_none() {
        // SAFETY: serve 启动早期单线程写入；之后只读。
        unsafe { std::env::set_var("WB_EXTERNAL_FETCH", "1") };
    }
    let state = AppState::from_config();
    let _ = wb_config::ensure_dirs();
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    axum::serve(listener, app(state)).await
}
