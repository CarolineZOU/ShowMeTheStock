//! 轮动实时数据：东财 push2（指数 ulist + 行业 clist）→ 单一指数注册表。

use serde_json::{Value, json};

/// 8 个宽基指数：东财 secid（市场.代码）、显示代码、名称。
pub const INDICES: [(&str, &str, &str); 8] = [
    ("1.000001", "000001", "上证指数"),
    ("0.399001", "399001", "深证成指"),
    ("0.399006", "399006", "创业板指"),
    ("1.000688", "000688", "科创50"),
    ("1.000300", "000300", "沪深300"),
    ("1.000016", "000016", "上证50"),
    ("0.399852", "399852", "中证1000"),
    ("1.000922", "000922", "中证红利"),
];

/// 东财 31 个一级行业板块：代码、名称。
///
/// 按代码逐个取，不用板块列表接口：列表把一二三级行业混在一起，且每页最多 100 条，
/// 按涨幅排序时会漏掉跌幅大的行业。
pub const INDUSTRIES: [(&str, &str); 31] = [
    ("BK0433", "农林牧渔"),
    ("BK1206", "基础化工"),
    ("BK0479", "钢铁"),
    ("BK0478", "有色金属"),
    ("BK1201", "电子"),
    ("BK0456", "家用电器"),
    ("BK0438", "食品饮料"),
    ("BK0436", "纺织服饰"),
    ("BK1212", "轻工制造"),
    ("BK1216", "医药生物"),
    ("BK0427", "公用事业"),
    ("BK1210", "交通运输"),
    ("BK1202", "房地产"),
    ("BK1213", "商贸零售"),
    ("BK1214", "社会服务"),
    ("BK1217", "综合"),
    ("BK1208", "建筑材料"),
    ("BK1209", "建筑装饰"),
    ("BK1200", "电力设备"),
    ("BK1204", "国防军工"),
    ("BK1207", "计算机"),
    ("BK0486", "传媒"),
    ("BK1215", "通信"),
    ("BK1283", "银行"),
    ("BK1203", "非银金融"),
    ("BK1211", "汽车"),
    ("BK1205", "机械设备"),
    ("BK0437", "煤炭"),
    ("BK0464", "石油石化"),
    ("BK0728", "环保"),
    ("BK1035", "美容护理"),
];

const EM_UT: &str = "fa5fd1943c7b386f172d6893dbfba10b";
/// 主站连不上时换延时行情站，字段相同。
const EM_HOSTS: [&str; 2] = ["push2.eastmoney.com", "push2delay.eastmoney.com"];

#[derive(Debug, thiserror::Error)]
pub enum UpstreamError {
    #[error("http: {0}")]
    Http(#[from] reqwest::Error),
    #[error("parse: {0}")]
    Parse(String),
    #[error("upstream empty: {0}")]
    Empty(String),
}

/// 轮动页消费的实时快照。
#[derive(Debug, Clone)]
pub struct LiveSnapshot {
    pub source: String,
    pub asof: String,
    pub trading_date: String,
    pub idx: Value,
    pub bk: Value,
    pub missing: Vec<String>,
}

impl LiveSnapshot {
    pub fn to_value(&self) -> Value {
        json!({
            "source": self.source,
            "asof": self.asof,
            "trading_date": self.trading_date,
            "idx": self.idx,
            "bk": self.bk,
            "missing": self.missing,
            "cached": false,
            "cache_age_s": 0,
        })
    }
}

fn em_index_url(host: &str) -> String {
    let secids = INDICES.map(|(secid, _, _)| secid).join(",");
    format!(
        "https://{host}/api/qt/ulist.np/get?fltt=2&secids={secids}&fields=f2,f3,f4,f6,f12,f14,f104,f105,f124&ut={EM_UT}"
    )
}

/// f3 当日、f109 5 日、f110 20 日、f24 60 日涨跌幅，f62 主力净额。
fn em_industry_url(host: &str) -> String {
    let secids = INDUSTRIES.map(|(code, _)| format!("90.{code}")).join(",");
    format!(
        "https://{host}/api/qt/ulist.np/get?fltt=2&secids={secids}&fields=f3,f12,f14,f24,f62,f109,f110&ut={EM_UT}"
    )
}

/// 解析 ulist 响应：返回 `{"total":n,"diff":[...]}` 与缺失代码列表。
pub fn parse_em_indices(v: &Value) -> Result<(Value, Vec<String>), UpstreamError> {
    let data = v
        .get("data")
        .ok_or_else(|| UpstreamError::Parse("missing data".into()))?;
    let diff = data
        .get("diff")
        .and_then(|d| d.as_array())
        .ok_or_else(|| UpstreamError::Parse("missing data.diff".into()))?;
    if diff.is_empty() {
        return Err(UpstreamError::Empty("ulist.diff empty".into()));
    }
    let mut present: Vec<String> = Vec::new();
    for row in diff {
        if let Some(code) = row.get("f12").and_then(|c| c.as_str()) {
            present.push(code.to_string());
        }
    }
    let missing: Vec<String> = INDICES
        .iter()
        .filter(|(_, code, _)| !present.iter().any(|c| c == code))
        .map(|(_, code, _)| code.to_string())
        .collect();
    Ok((json!({ "total": diff.len(), "diff": diff }), missing))
}

/// 解析行业响应：返回 `{"total":n,"diff":[...]}`。
pub fn parse_em_boards(v: &Value) -> Result<Value, UpstreamError> {
    let data = v
        .get("data")
        .ok_or_else(|| UpstreamError::Parse("missing data".into()))?;
    let diff = data
        .get("diff")
        .and_then(|d| d.as_array())
        .ok_or_else(|| UpstreamError::Parse("missing data.diff".into()))?;
    if diff.is_empty() {
        return Err(UpstreamError::Empty("industry diff empty".into()));
    }
    Ok(json!({ "total": diff.len(), "diff": diff }))
}

/// 抓取一次实时快照：东财 → 新浪兜底。
pub async fn fetch(client: &reqwest::Client) -> Result<LiveSnapshot, UpstreamError> {
    for host in EM_HOSTS {
        match fetch_em(client, host).await {
            Ok(snap) => return Ok(snap),
            Err(e) => tracing::warn!("{host} rotation failed: {e}"),
        }
    }
    fetch_sina(client).await
}

async fn em_get(client: &reqwest::Client, url: String) -> Result<Value, UpstreamError> {
    Ok(client
        .get(url)
        .header(reqwest::header::USER_AGENT, "Mozilla/5.0")
        .header(reqwest::header::REFERER, "https://quote.eastmoney.com/")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?)
}

async fn fetch_em(client: &reqwest::Client, host: &str) -> Result<LiveSnapshot, UpstreamError> {
    let (idx, missing) = parse_em_indices(&em_get(client, em_index_url(host)).await?)?;
    let bk = parse_em_boards(&em_get(client, em_industry_url(host)).await?)?;

    let ts = idx
        .get("diff")
        .and_then(|d| d.as_array())
        .and_then(|a| {
            a.iter()
                .filter_map(|r| r.get("f124").and_then(|v| v.as_i64()))
                .max()
        })
        .and_then(|secs| chrono::DateTime::from_timestamp(secs, 0));
    let (asof, trading_date) = match ts {
        Some(dt) => {
            let local = dt.with_timezone(&beijing());
            (
                local.format("%Y-%m-%d %H:%M:%S").to_string(),
                local.format("%Y-%m-%d").to_string(),
            )
        }
        None => now_pair(),
    };

    Ok(LiveSnapshot {
        source: "em".to_string(),
        asof,
        trading_date,
        idx,
        bk,
        missing,
    })
}

/// A 股按北京时间记，不跟随本机时区。
fn beijing() -> chrono::FixedOffset {
    chrono::FixedOffset::east_opt(8 * 3600).expect("UTC+8 是合法时区")
}

fn now_pair() -> (String, String) {
    let now = chrono::Utc::now().with_timezone(&beijing());
    (
        now.format("%Y-%m-%d %H:%M:%S").to_string(),
        now.format("%Y-%m-%d").to_string(),
    )
}

const SINA_SYMS: &str =
    "s_sh000001,s_sz399001,s_sz399006,s_sh000688,s_sh000300,s_sh000016,s_sz399852,s_sh000922";

async fn fetch_sina(client: &reqwest::Client) -> Result<LiveSnapshot, UpstreamError> {
    // 行业板块（GBK JS 对象）
    let hy_bytes = client
        .get("https://vip.stock.finance.sina.com.cn/q/view/newSinaHy.php")
        .header(reqwest::header::USER_AGENT, "Mozilla/5.0")
        .header(reqwest::header::REFERER, "https://finance.sina.com.cn/")
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    let hy_text = encoding_rs::GBK.decode(&hy_bytes).0.to_string();
    let bk = parse_sina_boards(&hy_text)?;

    // 指数行情（GBK 文本）
    let qt_bytes = client
        .get(format!("https://hq.sinajs.cn/list={SINA_SYMS}"))
        .header(reqwest::header::USER_AGENT, "Mozilla/5.0")
        .header(reqwest::header::REFERER, "https://finance.sina.com.cn/")
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    let qt_text = encoding_rs::GBK.decode(&qt_bytes).0.to_string();
    let (idx, missing) = parse_sina_indices(&qt_text)?;

    let (asof, trading_date) = now_pair();
    Ok(LiveSnapshot {
        source: "sina".to_string(),
        asof,
        trading_date,
        idx,
        bk,
        missing,
    })
}

/// 解析新浪 `newSinaHy.php`（GBK 解码后的 JS 对象文本）。
pub fn parse_sina_boards(text: &str) -> Result<Value, UpstreamError> {
    let body = text
        .find('{')
        .map(|i| &text[i..])
        .ok_or_else(|| UpstreamError::Parse("sina hy: missing {".into()))?;
    let body = body.trim().trim_end_matches(';');
    let map: std::collections::BTreeMap<String, String> =
        serde_json::from_str(body).map_err(|e| UpstreamError::Parse(format!("sina hy: {e}")))?;
    let diff: Vec<Value> = map
        .iter()
        .map(|(code, value)| {
            let parts: Vec<&str> = value.split(',').collect();
            let name = parts.get(1).copied().unwrap_or("");
            let pct = parts
                .get(5)
                .and_then(|s| s.trim().parse::<f64>().ok())
                .map(|v| (v * 100.0).round() / 100.0)
                .unwrap_or(0.0);
            json!({"f12": code, "f14": name, "f3": pct, "f62": Value::Null})
        })
        .collect();
    if diff.is_empty() {
        return Err(UpstreamError::Empty("sina hy empty".into()));
    }
    Ok(json!({"total": diff.len(), "diff": diff}))
}

/// 解析新浪 `hq.sinajs.cn/list=s_...`（GBK 解码后的文本）。
pub fn parse_sina_indices(text: &str) -> Result<(Value, Vec<String>), UpstreamError> {
    let mut rows = Vec::new();
    for line in text.lines() {
        let Some(pos) = line.find("=\"") else {
            continue;
        };
        let symbol = line[..pos].rsplit('_').next().unwrap_or("");
        let code = match symbol {
            "sh000001" => "000001",
            "sz399001" => "399001",
            "sz399006" => "399006",
            "sh000688" => "000688",
            "sh000300" => "000300",
            "sh000016" => "000016",
            "sz399852" => "399852",
            "sh000922" => "000922",
            _ => continue,
        };
        let payload = line[pos + 2..].trim_end_matches('"').trim_end_matches(';');
        let p: Vec<&str> = payload.split(',').collect();
        if p.len() < 6 {
            continue;
        }
        let name = p[0];
        let close = p[1].trim().parse::<f64>().unwrap_or(0.0);
        let chg = p[2].trim().parse::<f64>().unwrap_or(0.0);
        let pct = p[3].trim().parse::<f64>().unwrap_or(0.0);
        let amt = p[5].trim().parse::<f64>().unwrap_or(0.0) * 1e4;
        let f14 = INDICES
            .iter()
            .find(|(_, c, _)| *c == code)
            .map(|(_, _, n)| *n)
            .unwrap_or(name);
        rows.push(json!({
            "f2": close, "f3": pct, "f4": chg, "f6": amt, "f12": code, "f14": f14,
        }));
    }
    if rows.is_empty() {
        return Err(UpstreamError::Empty("sina indices empty".into()));
    }
    let present: Vec<&str> = rows
        .iter()
        .filter_map(|r| r.get("f12").and_then(|c| c.as_str()))
        .collect();
    let missing: Vec<String> = INDICES
        .iter()
        .filter(|(_, c, _)| !present.contains(c))
        .map(|(_, c, _)| c.to_string())
        .collect();
    Ok((json!({"total": rows.len(), "diff": rows}), missing))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_ulist(missing_last: bool) -> Value {
        let mut rows = Vec::new();
        for (i, (_, code, name)) in INDICES.iter().enumerate() {
            if missing_last && i == INDICES.len() - 1 {
                continue;
            }
            rows.push(json!({
                "f2": 1000.0 + i as f64,
                "f3": 0.5,
                "f4": 5.0,
                "f6": 1e9,
                "f12": code,
                "f14": name,
                "f124": 1_700_000_000 + i as i64,
            }));
        }
        json!({"data": {"total": rows.len(), "diff": rows}})
    }

    #[test]
    fn parses_all_eight() {
        let (idx, missing) = parse_em_indices(&sample_ulist(false)).unwrap();
        assert_eq!(missing.len(), 0);
        assert_eq!(idx["diff"].as_array().unwrap().len(), 8);

        let (_, missing) = parse_em_indices(&sample_ulist(true)).unwrap();
        assert_eq!(missing, vec!["000922".to_string()]);
    }

    #[test]
    fn rejects_empty_diff() {
        let v = json!({"data": {"diff": []}});
        assert!(matches!(parse_em_indices(&v), Err(UpstreamError::Empty(_))));
    }

    #[test]
    fn parses_boards() {
        let v = json!({"data": {"total": 2, "diff": [
            {"f12": "BK1305", "f14": "燃料电池", "f3": 1.2, "f62": 3.4e8},
            {"f12": "BK0475", "f14": "银行", "f3": -0.3, "f62": -1.0e8}
        ]}});
        let out = parse_em_boards(&v).unwrap();
        assert_eq!(out["diff"].as_array().unwrap().len(), 2);
        assert_eq!(out["diff"][0]["f12"], "BK1305");
    }
}

#[cfg(test)]
mod sina_tests {
    use super::*;

    #[test]
    fn parses_sina_indices() {
        let text = concat!(
            "var hq_str_s_sh000001=\"上证指数,3716.28,8.8,0.24,123,73247.5\";\n",
            "var hq_str_s_sz399001=\"深证成指,11802.46,-14.33,-0.12,456,82294.5\";\n",
            "var hq_str_s_sz399006=\"创业板指,2772.38,-10.79,-0.39,789,39622.5\";\n",
            "var hq_str_s_sh000688=\"科创50,1200.0,1.0,0.08,1,100.0\";\n",
            "var hq_str_s_sh000300=\"沪深300,4500.0,2.0,0.04,1,200.0\";\n",
            "var hq_str_s_sh000016=\"上证50,3000.0,3.0,0.10,1,300.0\";\n",
            "var hq_str_s_sz399852=\"中证1000,6000.0,4.0,0.07,1,400.0\";\n",
            "var hq_str_s_sh000922=\"中证红利,1000.0,5.0,0.50,1,500.0\";\n",
        );
        let (idx, missing) = parse_sina_indices(text).unwrap();
        assert_eq!(missing.len(), 0);
        assert_eq!(idx["diff"].as_array().unwrap().len(), 8);
        assert_eq!(idx["diff"][0]["f12"], "000001");
    }

    #[test]
    fn parses_sina_boards() {
        let text = r#"var S_Finance_bankuai_sinaindustry = {"new_dlhy":"x,银行,0,0,0,1.23","new_dlhy2":"y,煤炭,0,0,0,-0.5"};"#;
        let bk = parse_sina_boards(text).unwrap();
        assert_eq!(bk["diff"].as_array().unwrap().len(), 2);
        let first = &bk["diff"][0];
        assert_eq!(first["f14"], "银行");
        assert_eq!(first["f62"], serde_json::Value::Null);
    }
}
