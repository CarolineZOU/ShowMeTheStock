use serde::de::DeserializeOwned;
use serde::Serialize;
use wb_model::reco::Reco;

fn roundtrip<T: DeserializeOwned + Serialize>(json: &str) -> T {
    let t: T = serde_json::from_str(json).unwrap();
    let s = serde_json::to_string(&t).unwrap();
    let t2: T = serde_json::from_str(&s).unwrap();
    let s2 = serde_json::to_string(&t2).unwrap();
    assert_eq!(s, s2);
    t
}

#[test]
fn reco_roundtrip() {
    let json = r#"{
      "meta": {
        "generated_at": "2026-10-17 14:09:57",
        "pool": ["酒ETF", "医疗ETF"],
        "rule": "动量复合分 Top3 等权",
        "note": "池=行业 ETF"
      },
      "current": {
        "date": "2026-10-16",
        "picks": [
          {"code": "159928", "name": "消费ETF", "score": 0.6, "price": 0.667, "date": "2026-10-16"}
        ]
      },
      "tracking": {"rows": [], "since": "2026-10-17", "cap_days": 92},
      "backtest": {"legs": []},
      "leaders": {
        "pool": {"industries": 15, "stocks": 27},
        "combo": {
          "builtin": ["量价原则"],
          "alphas": ["1", "2"],
          "computable": [1, 2, 3],
          "active": false,
          "strategies": ["W双底"],
          "health": {"1": "constant", "2": "ok"}
        },
        "rotation": {
          "asof": "2026-10-16",
          "source": "em",
          "weight": 8.0,
          "rule": "z 分",
          "industries": {"煤炭": {"pct": 1.2, "inflow": 3.4, "z": 0.8}}
        },
        "picks": [
          {
            "code": "601088",
            "name": "中国神华",
            "industry": "煤炭",
            "close": 50.98,
            "hh20_prev": 51.2,
            "vr20": 1.1,
            "atr": 1.2,
            "breakout": true,
            "vol_ok": true,
            "strength": 0.7,
            "score": 0.8,
            "passed": true,
            "date": "2026-10-16",
            "strat_hits": ["W双底"],
            "strat_scores": [16.2],
            "strat_combo": "W双底",
            "rot_pct": 1.2,
            "rot_inflow": 3.4,
            "rot_z": 0.8,
            "_sort": 0.9,
            "near": false
          }
        ],
        "near": [],
        "tracking": {"rows": [], "since": "2026-10-17", "cap_days": 92},
        "backtest": {
          "legs": [
            {
              "from": "2025-09-29",
              "to": "2026-10-16",
              "strat_combo": "W双底",
              "picks": ["601088"],
              "strat": 12.3,
              "bench": 8.1,
              "excess": 4.2,
              "cash": 0.0,
              "range_id": "r1",
              "range_label": "默认区间",
              "cum_strat": 1.23,
              "cum_bench": 1.08
            }
          ],
          "ranges": [
            {
              "id": "r1",
              "label": "默认区间",
              "strategies": ["W双底"],
              "alphas": [],
              "start": null,
              "end": null,
              "win": ["2025-09-29", "2026-10-16"],
              "combo_desc": "W双底",
              "legs": []
            }
          ]
        }
      },
      "settings": {
        "start_date": null,
        "replay_ranges": [
          {"id": "r1", "label": "默认区间", "strategies": ["W双底"], "alphas": [], "start": null, "end": null}
        ],
        "deleted_legs": []
      }
    }"#;
    let r = roundtrip::<Reco>(json);
    assert_eq!(r.leaders.unwrap().picks.unwrap().len(), 1);
}
