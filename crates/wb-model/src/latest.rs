//! `latest.json` 的 Serde 结构。

use serde::{Deserialize, Serialize};

/// 全局最新快照。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Latest {
    pub meta: LatestMeta,
    pub weather: LatestWeather,
    pub ashare: Ashare,
    pub liquidity: Liquidity,
    pub prosperity: Prosperity,
    pub position_ref: PositionRef,
    pub sources: Vec<Source>,
    pub breadth: Breadth,
    pub policy: Policy,
}

/// 快照元信息。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LatestMeta {
    #[serde(default)]
    pub generated_at: String,
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub trade_date: String,
    #[serde(default)]
    pub framework_note: String,
    #[serde(default)]
    pub ingest_ts: String,
    #[serde(default)]
    pub quotes_ts: String,
    #[serde(default)]
    pub notes: Vec<String>,
}

/// 天气/风向标模块。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LatestWeather {
    pub items: Vec<WeatherItem>,
    pub summary: String,
}

/// 单个风向标条目。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WeatherItem {
    pub name: String,
    pub code: String,
    pub close: f64,
    pub pct: f64,
    pub date: String,
    pub trans: Option<f64>,
}

/// A 股指数模块。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Ashare {
    pub indices: Vec<AshareIndex>,
    pub amt_total_yi: f64,
    pub liangbi20: f64,
    pub analysis: AshareAnalysis,
}

/// 单个 A 股指数。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AshareIndex {
    pub code: String,
    pub name: String,
    pub close: f64,
    pub chg: f64,
    pub pct: f64,
    pub amt_yi: f64,
}

/// 指数分析。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AshareAnalysis {
    pub asof: String,
    pub basis: String,
    pub price: AsharePrice,
    pub volume: AshareVolume,
    pub breadth: AshareBreadth,
    pub structure: AshareStructure,
    pub forecast: AshareForecast,
}

/// 价格快照。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AsharePrice {
    pub last: f64,
    pub chg_1d: f64,
    pub chg_5d: f64,
    pub chg_20d: f64,
    pub chg_yoy: f64,
    pub pos20_pct: f64,
    pub pos60_pct: f64,
    pub asof: String,
}

/// 成交量快照。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AshareVolume {
    pub amt_now_yi: f64,
    pub amt20_yi: f64,
    pub amt120_yi: f64,
    pub vs20: f64,
    pub liangbi: f64,
}

/// 全市场宽度。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AshareBreadth {
    pub up: i64,
    pub down: i64,
    pub up_pct: f64,
    pub ratio: f64,
    pub zt: i64,
    pub dt: i64,
    pub degraded: bool,
    pub source: String,
}

/// 行业结构。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AshareStructure {
    pub strongest: String,
    pub weakest: String,
    pub divergence: f64,
    pub up: i64,
    pub down: i64,
}

/// 因子投票。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AshareForecast {
    pub label: String,
    pub net_votes: i64,
    pub votes: i64,
    pub method: String,
    pub points: Vec<String>,
    pub points_all: Vec<String>,
}

/// 流动性模块。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Liquidity {
    pub index: f64,
    pub asof: String,
    pub band: LiquidityBand,
    pub factors: Vec<LiquidityFactor>,
    pub daily: LiquidityDaily,
    pub status_rows: Vec<LiquidityStatusRow>,
}

/// 流动性区间标签。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LiquidityBand {
    pub label: String,
    pub cls: String,
}

/// 流动性因子。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LiquidityFactor {
    pub name: String,
    pub value: String,
    pub updated: String,
    pub score: f64,
    pub weight: f64,
    pub direction: String,
}

/// 流动性日频。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LiquidityDaily {
    pub asof: String,
    pub amt20_yi: f64,
    pub amt120_yi: f64,
    pub liangbi: f64,
    pub margin_ts: String,
    pub margin_gap_days: i64,
    pub cn10y_ts: String,
    pub note: String,
}

/// 流动性状态行。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LiquidityStatusRow {
    pub k: String,
    pub v: String,
}

/// 景气模块。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Prosperity {
    pub index: f64,
    pub band: ProsperityBand,
    pub factors: Vec<ProsperityFactor>,
    pub daily: ProsperityDaily,
    pub context_rows: Vec<ContextRow>,
}

/// 景气区间标签。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProsperityBand {
    pub label: String,
    pub cls: String,
}

/// 景气因子。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProsperityFactor {
    pub name: String,
    pub value: String,
    pub updated: String,
    pub score: f64,
    pub weight: f64,
    pub direction: String,
}

/// 景气日频。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProsperityDaily {
    pub asof: String,
    pub m1_ts: String,
    pub m1_gap_days: i64,
    pub note: String,
}

/// 上下文行（位置展示，不进分）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ContextRow {
    pub name: String,
    pub value: String,
    pub period: String,
    pub note: String,
}

/// 仓位参考：流动性指数 ÷ 10，单位为成。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PositionRef {
    pub score: f64,
    pub anchor: f64,
    pub band: String,
    pub yoy_pp: Option<f64>,
    pub yoy_base: String,
    pub date: String,
    pub basis: String,
    pub source: String,
}

/// 数据源清单。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Source {
    pub name: String,
    pub status: String,
    pub ts: String,
    pub note: String,
    pub fallback: String,
    pub fallback_tried: bool,
    pub fallback_ok: bool,
    pub fallback_result: String,
}

/// 全市场宽度（与 ashare.analysis.breadth 同源）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Breadth {
    pub up: i64,
    pub down: i64,
    pub flat: i64,
    pub total: i64,
    pub ratio: f64,
    pub up_pct: f64,
    pub zt: i64,
    pub dt: i64,
    pub up5: i64,
    pub dn5: i64,
    pub pages: i64,
    pub ts: String,
    pub boards: BreadthBoards,
}

/// 行业宽度汇总。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BreadthBoards {
    pub up: i64,
    pub down: i64,
    pub total: i64,
    pub divergence: f64,
    pub strongest: String,
    pub weakest: String,
    pub list: Vec<BreadthIndustry>,
    pub top: Vec<BreadthIndustry>,
    pub bottom: Vec<BreadthIndustry>,
    pub ts: String,
}

/// 单个行业宽度。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BreadthIndustry {
    pub name: String,
    pub pct: f64,
}

/// 政策与制度环境。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Policy {
    pub asof: String,
    pub source: String,
    pub notes: Vec<String>,
    pub china_monthly: Vec<PolicyChinaMonthly>,
    pub external: Vec<PolicyExternal>,
    pub events: Vec<PolicyEvent>,
    pub upcoming: Vec<PolicyEvent>,
    pub industry: PolicyIndustry,
}

/// 外部指标。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PolicyExternal {
    pub name: String,
    pub code: String,
    pub kind: String,
    pub close: f64,
    pub pct: f64,
    pub prev: f64,
    pub ts: Option<String>,
    pub date: Option<String>,
}

/// 政策事件。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PolicyEvent {
    pub date: String,
    pub region: String,
    pub name: String,
    pub value: Option<f64>,
    pub prev: Option<f64>,
    pub forecast: Option<f64>,
    pub released: bool,
    pub title: String,
    pub detail: String,
    pub level: String,
    pub surprise: Option<String>,
    pub direction: String,
    pub asof: String,
    pub five_year: Option<f64>,
}

/// 中国月度指标。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PolicyChinaMonthly {
    pub name: String,
    pub value: String,
    pub period: String,
    pub note: String,
}

/// 行业板块。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PolicyIndustry {
    pub asof: String,
    pub source: String,
    pub leaders: Vec<IndustryLeader>,
    pub laggards: Vec<IndustryLaggard>,
    pub spread: f64,
    pub up: i64,
    pub down: i64,
    pub holdings: Vec<IndustryHolding>,
}

/// 行业领涨。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IndustryLeader {
    pub name: String,
    pub pct: f64,
    pub amount: f64,
    pub leader: String,
}

/// 行业领跌。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IndustryLaggard {
    pub name: String,
    pub pct: f64,
    pub amount: f64,
    pub leader: String,
}

/// 持仓展示。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IndustryHolding {
    pub name: String,
    pub code: String,
    pub style: String,
    pub style_sub: String,
    pub close: f64,
    pub pct: f64,
    pub industry: Option<String>,
    pub industry_pct: Option<f64>,
}
