//! Python 数据管线桥：以子进程运行 `pipelines/public/pipeline_main.py`，串行执行，默认 600 秒超时。

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;

/// 管线入口脚本；台账导入用同目录下的 [`IMPORT_ENTRY`]。
const ENTRY: &str = "pipeline_main.py";
const IMPORT_ENTRY: &str = "import_upload.py";

#[derive(Debug, thiserror::Error)]
pub enum PipelineError {
    #[error("spawn: {0}")]
    Spawn(#[from] std::io::Error),
    #[error("timeout after {0}s")]
    Timeout(u64),
    #[error("WB_PIPELINE_ARGS 里没有 pipeline_main.py，无法推断导入脚本的位置")]
    NoImportScript,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Ingest,
    Quotes,
    Positions,
    Reco,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Ingest => "ingest",
            Mode::Quotes => "quotes",
            Mode::Positions => "positions",
            Mode::Reco => "reco",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PipelineConfig {
    pub program: String,
    pub args: Vec<String>,
    pub timeout: Duration,
}

impl PipelineConfig {
    /// 默认命令：`python3 <pipeline_dir>/pipeline_main.py --mode {mode}`（Windows 上是 `python`）。
    ///
    /// - `WB_PIPELINE_PROGRAM`：换解释器，例如虚拟环境里的 `.venv/bin/python`；
    /// - `WB_PIPELINE_ARGS`：换整串参数，分号分隔，支持 `{mode}` 占位。
    pub fn from_env(pipeline_dir: &Path) -> Self {
        let args = match std::env::var("WB_PIPELINE_ARGS") {
            Ok(v) if !v.trim().is_empty() => v
                .split(';')
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect(),
            _ => default_args(pipeline_dir),
        };
        Self {
            program: std::env::var("WB_PIPELINE_PROGRAM")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| default_program().to_string()),
            args,
            timeout: timeout_from_env(),
        }
    }
}

fn timeout_from_env() -> Duration {
    std::env::var("WB_PIPELINE_TIMEOUT")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .map(Duration::from_secs)
        .unwrap_or(Duration::from_secs(600))
}

fn default_program() -> &'static str {
    if cfg!(windows) { "python" } else { "python3" }
}

fn default_args(pipeline_dir: &Path) -> Vec<String> {
    vec![
        pipeline_dir.join(ENTRY).to_string_lossy().into_owned(),
        "--mode".into(),
        "{mode}".into(),
    ]
}

#[derive(Debug, Clone)]
pub struct RunOutput {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
    pub tail: String,
}

/// 管线桥：单例 + 串行锁。
#[derive(Debug, Clone)]
pub struct Pipeline {
    config: PipelineConfig,
    out_dir: Option<PathBuf>,
    lock: Arc<Mutex<()>>,
}

impl Pipeline {
    /// 读环境变量；`out_dir` 会传给子进程，保证 Python 写的目录就是服务读的目录。
    pub fn from_env(pipeline_dir: &Path, out_dir: PathBuf) -> Self {
        Self {
            out_dir: Some(out_dir),
            ..Self::new(PipelineConfig::from_env(pipeline_dir))
        }
    }

    pub fn new(config: PipelineConfig) -> Self {
        Self {
            config,
            out_dir: None,
            lock: Arc::new(Mutex::new(())),
        }
    }

    pub fn config(&self) -> &PipelineConfig {
        &self.config
    }

    /// 运行一次管线（串行；超时 kill）。
    pub async fn run(&self, mode: Mode) -> Result<RunOutput, PipelineError> {
        let args: Vec<String> = self
            .config
            .args
            .iter()
            .map(|a| a.replace("{mode}", mode.as_str()))
            .collect();
        self.run_args(args).await
    }

    /// 运行 `import_upload.py`（台账导入解析）。
    pub async fn run_import(&self) -> Result<RunOutput, PipelineError> {
        let mut args = self.config.args.clone();
        let Some(script) = args.iter_mut().find(|a| a.ends_with(ENTRY)) else {
            return Err(PipelineError::NoImportScript);
        };
        *script = script.replace(ENTRY, IMPORT_ENTRY);
        if let Some(pos) = args.iter().position(|a| a == "--mode") {
            let end = (pos + 2).min(args.len());
            args.drain(pos..end);
        }
        self.run_args(args).await
    }

    async fn run_args(&self, args: Vec<String>) -> Result<RunOutput, PipelineError> {
        let _guard = self.lock.lock().await;

        let mut cmd = tokio::process::Command::new(&self.config.program);
        if let Some(dir) = &self.out_dir {
            cmd.env("WB1_HOST_OUT_DIR", dir);
        }
        let child = cmd
            .args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;

        let timeout = self.config.timeout;
        let wait = child.wait_with_output();
        match tokio::time::timeout(timeout, wait).await {
            Ok(Ok(output)) => {
                let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                let tail = build_tail(&stdout, &stderr);
                Ok(RunOutput {
                    code: output.status.code().unwrap_or(-1),
                    stdout,
                    stderr,
                    tail,
                })
            }
            Ok(Err(e)) => Err(PipelineError::Spawn(e)),
            Err(_) => Err(PipelineError::Timeout(timeout.as_secs())),
        }
    }
}

fn build_tail(stdout: &str, stderr: &str) -> String {
    let stdout_lines: Vec<&str> = stdout.lines().filter(|l| !l.trim().is_empty()).collect();
    let start = stdout_lines.len().saturating_sub(3);
    let mut tail = stdout_lines[start..].join("\n");
    if !stderr.is_empty() {
        let s: String = stderr
            .chars()
            .rev()
            .take(400)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        if !tail.is_empty() {
            tail.push('\n');
        }
        tail.push_str(&s);
    }
    tail
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_ok() -> PipelineConfig {
        #[cfg(windows)]
        {
            PipelineConfig {
                program: "cmd".into(),
                args: vec!["/C".into(), "echo".into(), "ok".into()],
                timeout: Duration::from_secs(10),
            }
        }
        #[cfg(not(windows))]
        {
            PipelineConfig {
                program: "sh".into(),
                args: vec!["-c".into(), "echo ok".into()],
                timeout: Duration::from_secs(10),
            }
        }
    }

    fn fake_fail() -> PipelineConfig {
        #[cfg(windows)]
        {
            PipelineConfig {
                program: "cmd".into(),
                args: vec!["/C".into(), "exit".into(), "7".into()],
                timeout: Duration::from_secs(10),
            }
        }
        #[cfg(not(windows))]
        {
            PipelineConfig {
                program: "sh".into(),
                args: vec!["-c".into(), "exit 7".into()],
                timeout: Duration::from_secs(10),
            }
        }
    }

    #[test]
    fn mode_strings() {
        assert_eq!(Mode::Ingest.as_str(), "ingest");
        assert_eq!(Mode::Reco.as_str(), "reco");
    }

    #[tokio::test]
    async fn runs_and_captures_output() {
        let p = Pipeline::new(fake_ok());
        let out = p.run(Mode::Ingest).await.unwrap();
        assert_eq!(out.code, 0);
        assert!(out.stdout.contains("ok"));
    }

    #[tokio::test]
    async fn propagates_nonzero_code() {
        let p = Pipeline::new(fake_fail());
        let out = p.run(Mode::Reco).await.unwrap();
        assert_eq!(out.code, 7);
    }
    #[test]
    fn default_command_points_at_pipeline_dir() {
        let args = default_args(Path::new("pipelines/public"));
        assert!(args[0].ends_with(ENTRY));
        assert_eq!(args[1..], ["--mode", "{mode}"]);
    }

    #[tokio::test]
    async fn import_without_known_script_is_an_error() {
        let p = Pipeline::new(fake_ok());
        assert!(matches!(
            p.run_import().await,
            Err(PipelineError::NoImportScript)
        ));
    }

    #[cfg(not(windows))]
    #[tokio::test]
    async fn passes_out_dir_to_child() {
        let mut p = Pipeline::new(PipelineConfig {
            program: "sh".into(),
            args: vec!["-c".into(), "echo $WB1_HOST_OUT_DIR".into()],
            timeout: Duration::from_secs(10),
        });
        p.out_dir = Some(PathBuf::from("/tmp/smts-out"));
        let out = p.run(Mode::Quotes).await.unwrap();
        assert_eq!(out.stdout.trim(), "/tmp/smts-out");
    }
}
