use serde::de::DeserializeOwned;
use serde::Serialize;
use wb_model::{Latest, Series};

fn roundtrip<T: DeserializeOwned + Serialize>(json: &str) -> (T, serde_json::Value) {
    let v: serde_json::Value = serde_json::from_str(json).unwrap();
    let t: T = serde_json::from_str(json).unwrap();
    let s = serde_json::to_string(&t).unwrap();
    let t2: T = serde_json::from_str(&s).unwrap();
    assert_eq!(serde_json::to_string(&t).unwrap(), s);
    assert_eq!(serde_json::to_string(&t2).unwrap(), s);
    (t, v)
}

#[test]
fn latest_roundtrip() {
    let json = r#"{
      "meta": {
        "generated_at": "2026-10-17 12:32:25",
        "mode": "ingest",
        "trade_date": "2026-10-16",
        "framework_note": "滚动 5 年分位",
        "ingest_ts": "2026-10-17 12:32:25",
        "quotes_ts": "2026-10-17 12:32:25",
        "notes": ["全市场宽度已启用"]
      },
      "weather": {
        "items": [
          {"name": "纳指", "code": ".IXIC", "close": 26140.03, "pct": -2.14, "date": "2026-10-16", "trans": 0.166},
          {"name": "道指", "code": ".DJI", "close": 52002.41, "pct": -0.34, "date": "2026-10-16", "trans": null}
        ],
        "summary": "最近收盘口径"
      },
      "ashare": {
        "indices": [
          {"code": "sh000001", "name": "上证指数", "close": 3716.2842, "chg": 8.8082, "pct": 0.24, "amt_yi": 7324.8}
        ],
        "amt_total_yi": 15554.2,
        "liangbi20": 0.914,
        "analysis": {
          "asof": "2026-10-17 12:33:09",
          "basis": "上证指数日K+成交额",
          "price": {"last": 3742.66, "chg_1d": 0.95, "chg_5d": -1.87, "chg_20d": -4.87, "chg_yoy": -2.23, "pos20_pct": 10.0, "pos60_pct": 3.3, "asof": "2026-10-16"},
          "volume": {"amt_now_yi": 4454, "amt20_yi": 8015, "amt120_yi": 11669, "vs20": 0.56, "liangbi": 0.687},
          "breadth": {"up": 3301, "down": 2127, "up_pct": 59.2, "ratio": 1.55, "zt": 84, "dt": 27, "degraded": false, "source": "新浪 hs_a 全市场"},
          "structure": {"strongest": "飞机制造 +4.20%", "weakest": "医疗器械 -1.31%", "divergence": 5.5, "up": 35, "down": 14},
          "forecast": {"label": "中性偏空", "net_votes": -2, "votes": 6, "method": "因子投票", "points": ["缩量"], "points_all": ["缩量"]}
        }
      },
      "liquidity": {
        "index": 28.0,
        "asof": "2026-10-16",
        "band": {"label": "收缩", "cls": "dn"},
        "factors": [
          {"name": "10Y 国债收益率(水平,逆)", "value": "1.660%", "updated": "2026-10-16", "score": 94.7, "weight": 0.2, "direction": "逆"}
        ],
        "daily": {"asof": "2026-10-16", "amt20_yi": 8015, "amt120_yi": 11669, "liangbi": 0.687, "margin_ts": "2026-10-16", "margin_gap_days": 0, "cn10y_ts": "2026-10-16", "note": "日频代理"},
        "status_rows": [{"k": "两融余额 60日变化", "v": "-13.33%"}]
      },
      "prosperity": {
        "index": 27.2,
        "band": {"label": "承压", "cls": "dn"},
        "factors": [
          {"name": "M1同比 3个月变化", "value": "-1.5%", "updated": "2026-10-16", "score": 26.3, "weight": 0.25, "direction": "正"}
        ],
        "daily": {"asof": "2026-10-16", "m1_ts": "2026-10-16", "m1_gap_days": 0, "note": "月频已对齐"},
        "context_rows": [{"name": "官方制造业 PMI", "value": "50.1", "period": "2026-09-30", "note": "位置展示"}]
      },
      "position_ref": {"score": 28.0, "anchor": 2.8, "band": "0–3 成", "yoy_pp": -6.1, "yoy_base": "2025-10-16", "date": "2026-10-16", "basis": "仓位推荐", "source": "流动性指数"},
      "sources": [
        {"name": "两融余额", "status": "warn", "ts": "2026-10-16", "note": "T+1", "fallback": "交易所口径", "fallback_tried": true, "fallback_ok": true, "fallback_result": "替补源 12769 亿"}
      ],
      "breadth": {
        "up": 3301, "down": 2127, "flat": 148, "total": 5576, "ratio": 1.55, "up_pct": 59.2, "zt": 84, "dt": 27, "up5": 242, "dn5": 163, "pages": 56, "ts": "2026-10-17 12:33:09",
        "boards": {"up": 35, "down": 14, "total": 49, "divergence": 5.5, "strongest": "飞机制造 +4.20%", "weakest": "医疗器械 -1.31%", "list": [{"name": "飞机制造", "pct": 4.2}], "top": [{"name": "飞机制造", "pct": 4.2}], "bottom": [{"name": "医疗器械", "pct": -1.31}], "ts": "2026-10-17 12:33:09"}
      },
      "policy": {
        "asof": "2026-10-17",
        "source": "FRED + akshare",
        "notes": ["FRED 不可用"],
        "china_monthly": [{"name": "官方制造业 PMI", "value": "50.1", "period": "2026-09-30", "note": "位置展示"}],
        "external": [{"name": "美元指数", "code": "DINIW", "kind": "汇率", "close": 101.7827, "pct": -0.19, "prev": 101.9743, "ts": "05:21:27", "date": "2026-10-17"}],
        "events": [{"date": "2024-09-19", "region": "美国", "name": "FOMC 基准利率", "value": 5.0, "prev": 5.5, "forecast": 5.25, "released": true, "title": "美国 FOMC 基准利率", "detail": "低于预期", "level": "red", "surprise": "低于预期", "direction": "down", "asof": "2024-09-19"}],
        "upcoming": [{"date": "2025-09-05", "region": "美国", "name": "非农就业(新增)", "value": null, "prev": 7.3, "forecast": 7.5, "released": false, "title": "美国 非农就业(新增)（待公布）", "detail": "尚未公布", "level": "yellow", "surprise": null, "direction": "flat", "asof": "2025-09-05"}],
        "industry": {
          "asof": "2026-10-17",
          "source": "新浪行业板块(49 个)",
          "leaders": [{"name": "飞机制造", "pct": 4.2, "amount": 10420931796.0, "leader": "sh600316 7.293"}],
          "laggards": [{"name": "医疗器械", "pct": -1.31, "amount": 5719104291.0, "leader": "sz002614 10.038"}],
          "spread": 5.5,
          "up": 35,
          "down": 14,
          "holdings": [{"name": "示例消费", "code": "999001", "style": "防御", "style_sub": "食品加工", "close": 20.0, "pct": 1.0, "industry": null, "industry_pct": null}]
        }
      }
    }"#;
    let _ = roundtrip::<Latest>(json);
}

#[test]
fn series_roundtrip() {
    let json = r#"{
      "meta": {"generated_at": "2026-10-17 12:34:16", "note": "滚动5年分位回放"},
      "景气": {"dates": ["2011-04-11", "2011-04-12"], "v": [53.5, 24.1]},
      "流动性": {"dates": ["2010-01-04", "2010-01-05"], "v": [24.0, 25.0]},
      "scores": {
        "M1同比": {"dates": ["2011-04-11", "2011-04-12"], "v": [1.0, 0.5]},
        "信用脉冲": {"dates": ["2011-04-11", "2011-04-12"], "v": [0.2, 0.1]},
        "两融60": {"dates": ["2011-04-11", "2011-04-12"], "v": [10.0, 9.0]},
        "量能比": {"dates": ["2011-04-11", "2011-04-12"], "v": [0.7, 0.687]},
        "cn10y": {"dates": ["2011-04-11", "2011-04-12"], "v": [1.6, 1.66]}
      }
    }"#;
    let _ = roundtrip::<Series>(json);
}

#[test]
fn default_and_partial() {
    let json = r#"{
      "meta": {"generated_at": "2026-10-17 12:32:25", "mode": "ingest", "trade_date": "2026-10-16", "framework_note": "", "ingest_ts": "2026-10-17 12:32:25", "quotes_ts": "2026-10-17 12:32:25"},
      "weather": {"items": [], "summary": ""},
      "ashare": {"indices": [], "amt_total_yi": 0.0, "liangbi20": 0.0, "analysis": {"asof": "", "basis": "", "price": {"last": 0.0, "chg_1d": 0.0, "chg_5d": 0.0, "chg_20d": 0.0, "chg_yoy": 0.0, "pos20_pct": 0.0, "pos60_pct": 0.0, "asof": ""}, "volume": {"amt_now_yi": 0.0, "amt20_yi": 0.0, "amt120_yi": 0.0, "vs20": 0.0, "liangbi": 0.0}, "breadth": {"up": 0, "down": 0, "up_pct": 0.0, "ratio": 0.0, "zt": 0, "dt": 0, "degraded": false, "source": ""}, "structure": {"strongest": "", "weakest": "", "divergence": 0.0, "up": 0, "down": 0}, "forecast": {"label": "", "net_votes": 0, "votes": 0, "method": "", "points": [], "points_all": []}}},
      "liquidity": {"index": 0.0, "asof": "", "band": {"label": "", "cls": ""}, "factors": [], "daily": {"asof": "", "amt20_yi": 0.0, "amt120_yi": 0.0, "liangbi": 0.0, "margin_ts": "", "margin_gap_days": 0, "cn10y_ts": "", "note": ""}, "status_rows": []},
      "prosperity": {"index": 0.0, "band": {"label": "", "cls": ""}, "factors": [], "daily": {"asof": "", "m1_ts": "", "m1_gap_days": 0, "note": ""}, "context_rows": []},
      "position_ref": {"score": 0.0, "anchor": 0.0, "band": "", "yoy_pp": 0.0, "yoy_base": "", "date": "", "basis": "", "source": ""},
      "sources": [],
      "breadth": {"up": 0, "down": 0, "flat": 0, "total": 0, "ratio": 0.0, "up_pct": 0.0, "zt": 0, "dt": 0, "up5": 0, "dn5": 0, "pages": 0, "ts": "", "boards": {"up": 0, "down": 0, "total": 0, "divergence": 0.0, "strongest": "", "weakest": "", "list": [], "top": [], "bottom": [], "ts": ""}},
      "policy": {"asof": "", "source": "", "notes": [], "china_monthly": [], "external": [], "events": [], "upcoming": [], "industry": {"asof": "", "source": "", "leaders": [], "laggards": [], "spread": 0.0, "up": 0, "down": 0, "holdings": []}}
    }"#;
    let _ = roundtrip::<Latest>(json);
}
