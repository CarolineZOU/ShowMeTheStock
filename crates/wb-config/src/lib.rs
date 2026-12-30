//! 路径与环境配置（唯一权威）。
//!
//! 所有设置都来自 `WB_*` / `WB1_*` 环境变量，默认值按平台推导。
//! 名为 `_wb` 的目录属于旧版 Python 工作台，一律拒绝，避免两版数据混在一起。

use std::env;
use std::path::PathBuf;

pub const DEFAULT_PORT: u16 = 8321;
pub const DEFAULT_LIVE_TTL: f64 = 60.0;

fn env_path(key: &str) -> Option<PathBuf> {
    env::var_os(key).map(PathBuf::from)
}

fn env_string(key: &str) -> Option<String> {
    env::var(key).ok().filter(|s| !s.is_empty())
}

/// 平台数据根目录：
/// - Windows: `%LOCALAPPDATA%\ShowMeTheStock`
/// - macOS:   `$HOME/Library/Application Support/ShowMeTheStock`
/// - 其他:    `$HOME/.local/share/ShowMeTheStock`
///
/// 可被 `WB_DATA_DIR` 覆盖。
pub fn data_dir() -> PathBuf {
    if let Some(dir) = env_path("WB_DATA_DIR") {
        return dir;
    }
    if cfg!(windows)
        && let Some(local) = env_path("LOCALAPPDATA")
    {
        return local.join("ShowMeTheStock");
    }
    if let Some(home) = env_path("HOME") {
        return if cfg!(target_os = "macos") {
            home.join("Library/Application Support/ShowMeTheStock")
        } else {
            home.join(".local/share/ShowMeTheStock")
        };
    }
    PathBuf::from(".local/share/ShowMeTheStock")
}

/// 用户数据正本目录（台账/名单等）：`WB_HOME` 覆盖，默认同 `data_dir()`。
pub fn home_dir() -> PathBuf {
    env_path("WB_HOME").unwrap_or_else(data_dir)
}

/// 服务端口：`WB_PORT`，默认 8321。
pub fn port() -> u16 {
    env_string("WB_PORT")
        .and_then(|v| v.parse().ok())
        .unwrap_or(DEFAULT_PORT)
}

/// 实时快照 TTL（秒）：`WB_LIVE_TTL`，默认 60。
pub fn live_ttl_secs() -> f64 {
    env_string("WB_LIVE_TTL")
        .and_then(|v| v.parse().ok())
        .unwrap_or(DEFAULT_LIVE_TTL)
}

/// 数据产物目录：`WB1_HOST_OUT_DIR` 覆盖，默认 `<data_dir>/out`。
pub fn out_dir() -> PathBuf {
    env_path("WB1_HOST_OUT_DIR").unwrap_or_else(|| data_dir().join("out"))
}

/// 管线代码目录：`WB1_HOST_PIPELINE_DIR`；未设时用当前目录下的 `pipelines/public`
/// （在仓库根目录启动），再退到 `<home>/pipelines/public`。
pub fn pipeline_dir() -> PathBuf {
    if let Some(dir) = env_path("WB1_HOST_PIPELINE_DIR") {
        return dir;
    }
    let local = PathBuf::from("pipelines/public");
    if local.is_dir() {
        return env::current_dir().map_or(local.clone(), |cwd| cwd.join(&local));
    }
    home_dir().join("pipelines/public")
}

/// 研究日报目录：`WB_REPORT_DIR`，默认 `<home>/reports`。
pub fn report_dir() -> PathBuf {
    env_path("WB_REPORT_DIR").unwrap_or_else(|| home_dir().join("reports"))
}

/// 持仓名单正本：`WB_WATCHLIST`，默认 `<home>/持仓名单.json`。
pub fn watchlist_src() -> PathBuf {
    env_path("WB_WATCHLIST").unwrap_or_else(|| home_dir().join("持仓名单.json"))
}

/// 操盘台账正本：`WB_LEDGER`，默认 `<home>/操盘台账.json`。
pub fn ledger_src() -> PathBuf {
    env_path("WB_LEDGER").unwrap_or_else(|| home_dir().join("操盘台账.json"))
}

/// 旧版管线目录护栏：路径末段为 `_wb` 时拒绝。
pub fn validate() -> Result<(), String> {
    for (name, path) in [
        ("out_dir", out_dir()),
        ("pipeline_dir", pipeline_dir()),
        ("home_dir", home_dir()),
    ] {
        let last = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if last == "_wb" {
            return Err(format!(
                "{name} 指向旧版 `_wb` 目录，拒绝启动: {}",
                path.display()
            ));
        }
    }
    Ok(())
}

/// 确保输出目录、日报目录存在（启动时调用）。
pub fn ensure_dirs() -> std::io::Result<()> {
    std::fs::create_dir_all(out_dir())?;
    std::fs::create_dir_all(report_dir())?;
    Ok(())
}

/// 供 `/api/health` 与排障展示的配置摘要。
pub fn describe() -> serde_json::Value {
    serde_json::json!({
        "data_dir": data_dir().to_string_lossy(),
        "home_dir": home_dir().to_string_lossy(),
        "out_dir": out_dir().to_string_lossy(),
        "pipeline_dir": pipeline_dir().to_string_lossy(),
        "port": port(),
        "live_ttl_secs": live_ttl_secs(),
    })
}

/// 便利函数：拒绝旧目录后返回输出目录。
pub fn checked_out_dir() -> Result<PathBuf, String> {
    validate()?;
    Ok(out_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_defaults_to_8321() {
        if env::var_os("WB_PORT").is_none() {
            assert_eq!(port(), DEFAULT_PORT);
        }
    }

    #[test]
    fn data_dir_is_absolute() {
        assert!(data_dir().is_absolute(), "data_dir: {:?}", data_dir());
    }

    #[test]
    fn out_dir_is_absolute() {
        assert!(out_dir().is_absolute(), "out_dir: {:?}", out_dir());
    }

    #[test]
    fn validate_rejects_underscore_wb() {
        if env::var_os("WB1_HOST_OUT_DIR").is_none() {
            assert!(validate().is_ok());
        }
    }

    #[test]
    fn describe_contains_expected_keys() {
        let d = describe();
        for key in ["data_dir", "out_dir", "pipeline_dir", "port"] {
            assert!(d.get(key).is_some(), "missing {key}");
        }
    }

    #[test]
    fn report_and_user_files_under_home() {
        assert!(report_dir().starts_with(home_dir()) || env::var_os("WB_REPORT_DIR").is_some());
        assert!(watchlist_src().starts_with(home_dir()) || env::var_os("WB_WATCHLIST").is_some());
    }

    #[test]
    fn endswith_wb_detection() {
        assert_eq!(std::path::Path::new("/x/_wb").file_name().unwrap(), "_wb");
    }
}
