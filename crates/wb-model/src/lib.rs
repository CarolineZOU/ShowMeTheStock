//! Serde 模型结构：`latest.json`、`series.json` 等文件的纯数据层。
//!
//! 本 crate 只做反序列化/序列化，不访问网络、不读写文件、不含 `unsafe`。

pub mod latest;
pub mod positions;
pub mod reco;
pub mod series;

pub use latest::AshareAnalysis;
pub use latest::AshareBreadth;
pub use latest::AshareForecast;
pub use latest::AshareIndex;
pub use latest::AsharePrice;
pub use latest::AshareStructure;
pub use latest::AshareVolume;
pub use latest::BreadthBoards;
pub use latest::BreadthIndustry;
pub use latest::ContextRow;
pub use latest::IndustryHolding;
pub use latest::IndustryLaggard;
pub use latest::IndustryLeader;
pub use latest::Latest;
pub use latest::LatestMeta;
pub use latest::LatestWeather;
pub use latest::LiquidityDaily;
pub use latest::LiquidityFactor;
pub use latest::PolicyChinaMonthly;
pub use latest::PolicyEvent;
pub use latest::PolicyExternal;
pub use latest::PositionRef;
pub use latest::ProsperityDaily;
pub use latest::ProsperityFactor;
pub use latest::Source;
pub use latest::WeatherItem;
pub use series::Series;
pub use series::SeriesMeta;
pub use series::SeriesScores;
pub use series::SeriesTrack;
