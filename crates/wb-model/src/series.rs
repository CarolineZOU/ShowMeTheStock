//! `series.json` 的 Serde 结构（历史序列回放）。

use serde::{Deserialize, Serialize};

/// 历史序列文件。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Series {
    #[serde(rename = "meta")]
    pub meta: SeriesMeta,
    #[serde(rename = "景气")]
    pub prosperity: SeriesTrack,
    #[serde(rename = "流动性")]
    pub liquidity: SeriesTrack,
    #[serde(rename = "scores")]
    pub scores: SeriesScores,
}

/// 序列元信息。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SeriesMeta {
    #[serde(default)]
    pub generated_at: String,
    #[serde(default)]
    pub note: String,
}

/// 单条序列（dates / v）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SeriesTrack {
    #[serde(default)]
    pub dates: Vec<String>,
    #[serde(default)]
    pub v: Vec<f64>,
}

/// 因子序列集合（中文键用 `rename` 映射）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SeriesScores {
    #[serde(rename = "M1同比", default)]
    pub m1_yoy: SeriesTrack,
    #[serde(rename = "信用脉冲", default)]
    pub credit_pulse: SeriesTrack,
    #[serde(rename = "两融60", default)]
    pub margin60: SeriesTrack,
    #[serde(rename = "量能比", default)]
    pub liangbi: SeriesTrack,
    #[serde(rename = "cn10y", default)]
    pub cn10y: SeriesTrack,
}
