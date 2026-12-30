use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Reco {
    #[serde(default)]
    pub meta: Option<Meta>,
    #[serde(default)]
    pub current: Option<Current>,
    #[serde(default)]
    pub tracking: Option<Tracking>,
    #[serde(default)]
    pub backtest: Option<Backtest>,
    #[serde(default)]
    pub leaders: Option<Leaders>,
    #[serde(default)]
    pub settings: Option<Settings>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Meta {
    #[serde(default)]
    pub generated_at: Option<String>,
    #[serde(default)]
    pub pool: Option<Vec<String>>,
    #[serde(default)]
    pub rule: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Current {
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub picks: Option<Vec<Pick>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Pick {
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub score: Option<f64>,
    #[serde(default)]
    pub price: Option<f64>,
    #[serde(default)]
    pub date: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Tracking {
    #[serde(default)]
    pub rows: Option<Vec<TrackRow>>,
    #[serde(default)]
    pub since: Option<String>,
    #[serde(default)]
    pub cap_days: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrackRow {
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub industry: Option<String>,
    #[serde(default)]
    pub px0: Option<f64>,
    #[serde(default)]
    pub px1: Option<f64>,
    #[serde(default)]
    pub ret: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Backtest {
    #[serde(default)]
    pub legs: Option<Vec<BacktestLeg>>,
    #[serde(default)]
    pub ranges: Option<Vec<BacktestRange>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BacktestRange {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub strategies: Option<Vec<String>>,
    #[serde(default)]
    pub alphas: Option<Vec<String>>,
    #[serde(default)]
    pub start: Option<String>,
    #[serde(default)]
    pub end: Option<String>,
    #[serde(default)]
    pub win: Option<Vec<String>>,
    #[serde(default)]
    pub combo_desc: Option<String>,
    #[serde(default)]
    pub legs: Option<Vec<BacktestLeg>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BacktestLeg {
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
    #[serde(default)]
    pub picks: Option<Vec<String>>,
    #[serde(default)]
    pub strat: Option<f64>,
    #[serde(default)]
    pub bench: Option<f64>,
    #[serde(default)]
    pub excess: Option<f64>,
    #[serde(default)]
    pub cum_strat: Option<f64>,
    #[serde(default)]
    pub cum_bench: Option<f64>,
    #[serde(default)]
    pub cash: Option<f64>,
    #[serde(default)]
    pub range_id: Option<String>,
    #[serde(default)]
    pub range_label: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Leaders {
    #[serde(default)]
    pub pool: Option<Pool>,
    #[serde(default)]
    pub combo: Option<Combo>,
    #[serde(default)]
    pub rotation: Option<Rotation>,
    #[serde(default)]
    pub picks: Option<Vec<Leader>>,
    #[serde(default)]
    pub near: Option<Vec<Leader>>,
    #[serde(default)]
    pub tracking: Option<Tracking>,
    #[serde(default)]
    pub backtest: Option<Backtest>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Pool {
    #[serde(default)]
    pub industries: Option<i64>,
    #[serde(default)]
    pub stocks: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Combo {
    #[serde(default)]
    pub builtin: Option<Vec<String>>,
    #[serde(default)]
    pub alphas: Option<Vec<String>>,
    #[serde(default)]
    pub computable: Option<Vec<i64>>,
    #[serde(default)]
    pub active: Option<bool>,
    #[serde(default)]
    pub strategies: Option<Vec<String>>,
    #[serde(default)]
    pub health: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Health {
    #[serde(flatten)]
    pub map: Option<std::collections::BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Rotation {
    #[serde(default)]
    pub asof: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub weight: Option<f64>,
    #[serde(default)]
    pub rule: Option<String>,
    #[serde(default)]
    pub industries: Option<std::collections::BTreeMap<String, RotationIndustry>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RotationIndustry {
    #[serde(default)]
    pub pct: Option<f64>,
    #[serde(default)]
    pub inflow: Option<f64>,
    #[serde(default)]
    pub z: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Leader {
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub industry: Option<String>,
    #[serde(default)]
    pub close: Option<f64>,
    #[serde(default)]
    pub hh20_prev: Option<f64>,
    #[serde(default)]
    pub vr20: Option<f64>,
    #[serde(default)]
    pub atr: Option<f64>,
    #[serde(default)]
    pub breakout: Option<bool>,
    #[serde(default)]
    pub vol_ok: Option<bool>,
    #[serde(default)]
    pub strength: Option<f64>,
    #[serde(default)]
    pub score: Option<f64>,
    #[serde(default)]
    pub passed: Option<bool>,
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub strat_hits: Option<Vec<String>>,
    #[serde(default)]
    pub strat_scores: Option<Vec<f64>>,
    #[serde(default)]
    pub strat_combo: Option<String>,
    #[serde(default)]
    pub rot_pct: Option<f64>,
    #[serde(default)]
    pub rot_inflow: Option<f64>,
    #[serde(default)]
    pub rot_z: Option<f64>,
    #[serde(default)]
    pub _sort: Option<f64>,
    #[serde(default)]
    pub near: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub start_date: Option<String>,
    #[serde(default)]
    pub replay_ranges: Option<Vec<ReplayRange>>,
    #[serde(default)]
    pub deleted_legs: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReplayRange {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub strategies: Option<Vec<String>>,
    #[serde(default)]
    pub alphas: Option<Vec<String>>,
    #[serde(default)]
    pub start: Option<String>,
    #[serde(default)]
    pub end: Option<String>,
}
