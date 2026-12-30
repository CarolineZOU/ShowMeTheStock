//! 宏观「政策与制度环境」外部指标：新浪 hq（DINIW / hf_* / int_nikkei / gb_ewy）。

use serde::Serialize;

/// 6 个核心外部指标（名称、代码、分类）。
pub const EXTERNAL: [(&str, &str, &str); 6] = [
    ("美元指数", "DINIW", "汇率"),
    ("布伦特原油", "hf_OIL", "商品"),
    ("Comex 黄金", "hf_GC", "商品"),
    ("美铜", "hf_HG", "商品"),
    ("日经225", "int_nikkei", "亚太"),
    ("韩国综合(EWY 代理)", "gb_ewy", "亚太"),
];

#[derive(Debug, Clone, Serialize)]
pub struct ExternalItem {
    pub name: &'static str,
    pub code: &'static str,
    pub kind: &'static str,
    pub close: Option<f64>,
    pub pct: Option<f64>,
    pub prev: Option<f64>,
    pub ts: Option<String>,
    pub date: Option<String>,
}

fn num(s: &str) -> Option<f64> {
    s.replace([',', '%'], "")
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
}

fn pct(close: Option<f64>, prev: Option<f64>) -> Option<f64> {
    match (close, prev) {
        (Some(c), Some(p)) if p != 0.0 => Some(((c - p) / p * 10000.0).round() / 100.0),
        _ => None,
    }
}

/// 解析新浪 hq 文本（已按 GBK 解码）。
pub fn parse_external(text: &str) -> Vec<ExternalItem> {
    let mut out = Vec::new();
    for (name, code, kind) in EXTERNAL {
        let needle = format!("hq_str_{code}=\"");
        let Some(line) = text.lines().find(|l| l.contains(&needle)) else {
            continue;
        };
        let Some(payload) = line.split("=\"").nth(1) else {
            continue;
        };
        let payload = payload.trim_end_matches(';').trim_end_matches('"');
        let p: Vec<&str> = payload.split(',').collect();
        let mut row = ExternalItem {
            name,
            code,
            kind,
            close: None,
            pct: None,
            prev: None,
            ts: None,
            date: None,
        };
        if code == "int_nikkei" {
            row.close = p.get(1).and_then(|v| num(v));
            let chg = p.get(2).and_then(|v| num(v)).unwrap_or(0.0);
            row.prev = row.close.map(|c| c - chg);
            row.pct = p.get(3).and_then(|v| num(v));
        } else if code == "gb_ewy" {
            row.close = p.get(1).and_then(|v| num(v));
            row.pct = p.get(2).and_then(|v| num(v));
            row.ts = p.get(3).map(|v| v.trim_matches('"').to_string());
            let chg = p.get(4).and_then(|v| num(v));
            row.prev = match (row.close, chg) {
                (Some(c), Some(d)) => Some(c - d),
                _ => None,
            };
        } else if code.starts_with("hf_") {
            row.close = p.first().and_then(|v| num(v));
            row.prev = p.get(7).and_then(|v| num(v));
            row.ts = p.get(6).map(|v| v.trim_matches('"').to_string());
            row.date = p.get(12).map(|v| v.trim_matches('"').to_string());
            row.pct = pct(row.close, row.prev);
        } else {
            row.close = p.get(1).and_then(|v| num(v));
            row.prev = p.get(3).and_then(|v| num(v));
            row.ts = p.first().map(|v| v.trim_matches('"').to_string());
            row.date = p.last().map(|v| v.trim_matches('"').to_string());
            row.pct = pct(row.close, row.prev);
        }
        out.push(row);
    }
    out
}

/// 抓取 6 个外部指标（GBK 解码）。
pub async fn fetch(client: &reqwest::Client) -> Result<Vec<ExternalItem>, String> {
    let codes: Vec<&str> = EXTERNAL.iter().map(|(_, c, _)| *c).collect();
    let url = format!("https://hq.sinajs.cn/list={}", codes.join(","));
    let bytes = client
        .get(url)
        .header(reqwest::header::USER_AGENT, "Mozilla/5.0")
        .header(reqwest::header::REFERER, "https://finance.sina.com.cn/")
        .timeout(std::time::Duration::from_secs(6))
        .send()
        .await
        .map_err(|e| format!("http: {e}"))?
        .error_for_status()
        .map_err(|e| format!("status: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("body: {e}"))?;
    let text = encoding_rs::GBK.decode(&bytes).0;
    let items = parse_external(&text);
    if items.is_empty() {
        return Err("empty external".to_string());
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sina_external() {
        let text = concat!(
            "var hq_str_DINIW=\"09:30:00,104.12,0,103.80,0,0,0,0,0,0,2026-10-17\";\n",
            "var hq_str_hf_OIL=\"65.10,0,0,65.00,65.50,64.90,09:30:00,64.20,0,0,0,0,2026-10-17,布伦特原油\";\n",
            "var hq_str_hf_GC=\"4000.0,0,0,3990,4010,3980,09:30:00,3950.0,0,0,0,0,2026-10-17,COMEX黄金\";\n",
            "var hq_str_hf_HG=\"4.80,0,0,4.79,4.82,4.78,09:30:00,4.75,0,0,0,0,2026-10-17,COMEX铜\";\n",
            "var hq_str_int_nikkei=\"日经225,45000.0,300.0,0.67\";\n",
            "var hq_str_gb_ewy=\"韩国EWY,60.00,1.20,23:59:00,0.71\";\n",
        );
        let items = parse_external(text);
        assert_eq!(items.len(), 6);
        let dxy = &items[0];
        assert_eq!(dxy.name, "美元指数");
        assert!(dxy.close.is_some());
        let nikkei = items.iter().find(|x| x.code == "int_nikkei").unwrap();
        assert_eq!(nikkei.pct, Some(0.67));
        assert_eq!(nikkei.prev, Some(44700.0));
        let ewy = items.iter().find(|x| x.code == "gb_ewy").unwrap();
        assert_eq!(ewy.close, Some(60.0));
        assert_eq!(ewy.pct, Some(1.2));
    }
}
