//! Positions model for `positions.json`.
//!
//! Mirrors the real file field-for-field: `meta`, `macro`, `portfolio`,
//! `rows[]`, with per-row `tech`, `check` and `plan`.

use serde::{Deserialize, Serialize};

/// Top-level document.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Positions {
    /// Meta information about the snapshot.
    #[serde(default)]
    pub meta: Option<Meta>,
    /// Macro / market context.
    #[serde(default)]
    #[serde(rename = "macro")]
    pub macro_ctx: Option<Macro>,
    /// Portfolio summary.
    #[serde(default)]
    pub portfolio: Option<Portfolio>,
    /// Position rows.
    #[serde(default)]
    pub rows: Vec<Row>,
}

/// Snapshot metadata.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Meta {
    /// Snapshot timestamp.
    pub generated_at: String,
    /// Trade date.
    pub trade_date: String,
    /// Kline source.
    pub kline_source: String,
    /// Number of trades.
    pub trades: i64,
    /// Realized P&L.
    pub realized: f64,
    /// Provenance note.
    pub source: String,
}

/// Macro / market context.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Macro {
    /// Liquidity index.
    pub jq: f64,
    /// Liquidity label.
    pub jq_label: String,
    /// Trend index.
    pub ld: f64,
    /// Trend label.
    pub ld_label: String,
    /// As-of date.
    pub asof: String,
    /// Policy as-of date.
    pub policy_asof: String,
    /// Recommendation block.
    #[serde(default)]
    pub reco: Option<Reco>,
    /// Narrative lines.
    #[serde(default)]
    pub lines: Vec<String>,
    /// Policy notes.
    #[serde(default)]
    pub pol_notes: Vec<String>,
}

/// Recommendation block.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Reco {
    /// Recommendation score.
    pub score: f64,
    /// Anchor.
    pub anchor: f64,
    /// Band label.
    pub band: String,
    /// Year-over-year change in percentage points.
    pub yoy_pp: f64,
    /// Year-over-year base date.
    pub yoy_base: String,
    /// Date.
    pub date: String,
    /// Basis note.
    pub basis: String,
    /// Source note.
    pub source: String,
}

/// Portfolio summary.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Portfolio {
    /// Capital.
    pub capital: f64,
    /// Market value.
    pub mv: f64,
    /// Cost.
    pub cost: f64,
    /// P&L.
    pub pnl: f64,
    /// P&L percentage.
    pub pnl_pct: f64,
    /// Weight.
    pub weight: f64,
    /// Breached rules.
    #[serde(default)]
    pub breach: Vec<String>,
    /// Realized P&L.
    pub realized: f64,
}

/// A single position row.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Row {
    /// Position name.
    pub name: String,
    /// Stock code.
    pub code: String,
    /// Verdict.
    pub verdict: String,
    /// Verdict text.
    pub vtxt: String,
    /// Style.
    pub style: String,
    /// Style sub.
    #[serde(default)]
    pub style_sub: Option<String>,
    /// Close price.
    pub close: f64,
    /// Day change percentage.
    pub pct: f64,
    /// Cost price.
    pub cost: f64,
    /// Shares.
    pub shares: f64,
    /// Market value.
    pub mv: f64,
    /// P&L percentage.
    pub pnl_pct: f64,
    /// Weight.
    pub weight: f64,
    /// Technical block.
    #[serde(default)]
    pub tech: Option<Tech>,
    /// Check block.
    #[serde(default)]
    pub check: Option<Check>,
    /// Kline date.
    pub kdate: String,
    /// AI auto summary.
    pub ai_auto: String,
    /// AI auto timestamp.
    pub ai_auto_at: String,
}

/// Technical indicators.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tech {
    /// MA5.
    pub ma5: f64,
    /// MA10.
    pub ma10: f64,
    /// MA20.
    pub ma20: f64,
    /// MA60.
    pub ma60: f64,
    /// MA60 slope.
    pub ma60_slope: f64,
    /// Position in 20-day range.
    pub pos20: f64,
    /// Position in 60-day range.
    pub pos60: f64,
    /// MACD diff.
    pub dif: f64,
    /// MACD DEA.
    pub dea: f64,
    /// MACD histogram.
    pub hist: f64,
    /// MACD histogram previous.
    pub hist_prev: f64,
    /// RSI6.
    pub rsi6: f64,
    /// RSI14.
    pub rsi14: f64,
    /// VR20.
    pub vr20: f64,
    /// Low 20.
    pub lo20: f64,
    /// High 20.
    pub hi20: f64,
    /// Low 60.
    pub lo60: f64,
    /// High 60.
    pub hi60: f64,
    /// Last 5 closes.
    #[serde(default)]
    pub closes5: Vec<f64>,
    /// Last 20 closes.
    #[serde(default)]
    pub closes20: Vec<f64>,
    /// Last 20 dates.
    #[serde(default)]
    pub dates20: Vec<String>,
}

/// Risk check block.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Check {
    /// Gates.
    #[serde(default)]
    pub gates: Vec<(String, bool, String)>,
    /// Exit signal.
    pub exit_sig: bool,
    /// Stop note.
    pub stop_note: String,
    /// Stop class.
    pub stop_cls: String,
    /// Dividend text (optional).
    #[serde(default)]
    pub div_txt: Option<String>,
    /// Volume text.
    pub vol_txt: String,
    /// Verdict.
    pub verdict: String,
    /// Verdict text.
    pub vtxt: String,
    /// Advice.
    #[serde(default)]
    pub advice: Vec<String>,
    /// Plan block.
    #[serde(default)]
    pub plan: Option<Plan>,
}

/// A single gate.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Gate {
    /// Gate description.
    pub desc: String,
    /// Gate result.
    pub ok: bool,
    /// Gate detail.
    pub detail: String,
}

/// Execution plan block.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Plan {
    /// Watch line.
    pub watch_line: f64,
    /// Stop reference.
    pub stop_ref: f64,
    /// Stop discipline.
    pub stop_discipline: String,
    /// First target.
    pub target1: f64,
    /// Target note.
    pub target_note: String,
    /// Risk budget.
    pub risk_budget: f64,
    /// Risk quantity.
    pub risk_qty: f64,
    /// Risk note.
    pub risk_note: String,
    /// Checklist.
    #[serde(default)]
    pub checklist: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    // 样例由 tools/make_sample_fixtures.py 生成，全部为虚构数据。
    const SAMPLE: &str = include_str!("../../../fixtures/sample/positions.json");

    #[test]
    fn roundtrip_positions() {
        let parsed: Positions = serde_json::from_str(SAMPLE).unwrap();
        let first = serde_json::to_string(&parsed).unwrap();
        let reparsed: Positions = serde_json::from_str(&first).unwrap();
        assert_eq!(first, serde_json::to_string(&reparsed).unwrap());
    }

    #[test]
    fn sample_values_are_parsed() {
        let parsed: Positions = serde_json::from_str(SAMPLE).unwrap();
        assert_eq!(parsed.rows.len(), 3);
        assert_eq!(parsed.portfolio.as_ref().unwrap().capital, 100000.0);
        let macro_ctx = parsed.macro_ctx.as_ref().unwrap();
        assert!(macro_ctx.reco.is_some());
        assert_eq!(macro_ctx.pol_notes.len(), 1);

        let row = &parsed.rows[0];
        assert_eq!(row.code, "999001");
        assert_eq!(row.style_sub.as_deref(), Some("食品加工"));
        let tech = row.tech.as_ref().unwrap();
        assert_eq!(tech.closes20.len(), 20);
        assert_eq!(tech.dates20.len(), 20);
        assert_eq!(tech.closes20.last(), Some(&row.close));
        let check = row.check.as_ref().unwrap();
        assert_eq!(check.gates.len(), 3);
        assert!(check.plan.as_ref().unwrap().risk_qty > 0.0);
        assert!(!check.exit_sig);
        assert!(parsed.rows[2].check.as_ref().unwrap().exit_sig);
    }
}
