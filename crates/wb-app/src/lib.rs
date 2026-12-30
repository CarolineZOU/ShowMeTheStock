//! ShowMeTheStock 桌面壳 + 启动器。
//!
//! - 端口 8321：已有同版本健康服务则复用；被占时向后探测 8322..
//! - 启动本地 axum 服务（同进程线程），再打开 Tauri 窗口。
//! - 子命令：`--status` / `--stop` / `--restart` / `--serve` / `--doctor` / `--pipeline <mode>`。

use serde_json::Value;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Duration;

const BASE_PORT: u16 = 8321;
const MAX_PORT: u16 = 8335;

pub fn main_entry() {
    load_local_env();
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("--status") => {
            print_status();
            return;
        }
        Some("--stop") => {
            stop_server();
            return;
        }
        Some("--restart") => {
            stop_server();
            match spawn_detached_serve() {
                Ok(port) => println!("restarted on 127.0.0.1:{port}"),
                Err(e) => {
                    eprintln!("restart failed: {e}");
                    std::process::exit(1);
                }
            }
            return;
        }
        Some("--doctor") => {
            doctor();
            return;
        }
        Some("--pipeline") => {
            run_pipeline_cli(args.get(2).map(|s| s.as_str()));
            return;
        }
        Some("--serve") => match ensure_server() {
            Ok(port) => {
                println!("serving on 127.0.0.1:{port}");
                loop {
                    std::thread::sleep(Duration::from_secs(3600));
                }
            }
            Err(e) => {
                eprintln!("serve failed: {e}");
                std::process::exit(1);
            }
        },
        _ => {}
    }

    log(&format!("main start args={args:?}"));
    if !acquire_single_instance() {
        log("single instance: already running, exit");
        println!("already running");
        return;
    }
    log("single instance acquired");

    match ensure_server() {
        Ok(port) => {
            log(&format!("ensure_server ok port={port}"));
            run_gui(port);
            log("run_gui returned");
        }
        Err(e) => {
            log(&format!("ensure_server failed: {e}"));
            eprintln!("无法启动服务: {e}");
            std::process::exit(1);
        }
    }
}

/// 读取 exe 同目录的 `pipeline.env.bat`，把 `set "KEY=VALUE"` 注入进程环境。
/// 用于直接双击 wb-app.exe 时也能复用本机 Python 管线（无需经 Start bat）。
fn load_local_env() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = exe.parent() else { return };
    // 兼容 exe 在 diagnostics/ 子目录、pipeline.env.bat 在上一级的布局。
    apply_env_file(&dir.join("pipeline.env.bat"));
    if let Some(parent) = dir.parent() {
        apply_env_file(&parent.join("pipeline.env.bat"));
    }
}

fn apply_env_file(path: &std::path::Path) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    for line in text.lines() {
        let line = line.trim();
        let lower = line.to_ascii_lowercase();
        if !lower.starts_with("set ") {
            continue;
        }
        let rest = line[4..].trim().trim_matches('"');
        if let Some((key, value)) = rest.split_once('=') {
            let key = key.trim();
            if !key.is_empty() {
                // SAFETY: 启动早期、单线程阶段写入环境变量；之后只读。
                unsafe { std::env::set_var(key, value.trim()) };
            }
        }
    }
}

// ------------------------- 基础路径/日志 -------------------------

fn data_dir() -> PathBuf {
    let dir = wb_config::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn pid_file() -> PathBuf {
    data_dir().join("server.pid")
}
fn port_file() -> PathBuf {
    data_dir().join("server.port")
}
fn lock_file() -> PathBuf {
    data_dir().join("instance.lock")
}

fn log(msg: &str) {
    let path = data_dir().join("startup.log");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        use std::io::Write as _;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = writeln!(f, "[{stamp}] {msg}");
    }
}

// ------------------------- 健康/端口 -------------------------

fn http_health(port: u16) -> Option<Value> {
    let addr = format!("127.0.0.1:{port}");
    let mut stream =
        TcpStream::connect_timeout(&addr.parse().ok()?, Duration::from_millis(200)).ok()?;
    stream
        .set_read_timeout(Some(Duration::from_millis(400)))
        .ok()?;
    let req =
        format!("GET /api/health HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).ok()?;
    let mut buf = String::new();
    let _ = stream.read_to_string(&mut buf);
    let body = buf.split("\r\n\r\n").nth(1)?;
    serde_json::from_str(body).ok()
}

fn port_free(port: u16) -> bool {
    std::net::TcpListener::bind(("127.0.0.1", port)).is_ok()
}

fn version_matches(health: &Value) -> bool {
    health.get("version").and_then(|v| v.as_str()) == Some(env!("CARGO_PKG_VERSION"))
}

fn running_port() -> Option<(u16, Value)> {
    if let Ok(text) = std::fs::read_to_string(port_file())
        && let Ok(port) = text.trim().parse::<u16>()
        && let Some(health) = http_health(port)
    {
        return Some((port, health));
    }
    for port in BASE_PORT..=MAX_PORT {
        if let Some(health) = http_health(port) {
            return Some((port, health));
        }
    }
    None
}

// ------------------------- 单实例 -------------------------

fn pid_alive(pid: u32) -> bool {
    #[cfg(windows)]
    {
        let out = std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output();
        match out {
            Ok(o) => String::from_utf8_lossy(&o.stdout).contains(&pid.to_string()),
            Err(_) => false,
        }
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
}

fn acquire_single_instance() -> bool {
    let path = lock_file();
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
    {
        let _ = f.write_all(std::process::id().to_string().as_bytes());
        return true;
    }
    let alive = std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
        .map(pid_alive)
        .unwrap_or(false);
    if alive {
        return false;
    }
    let _ = std::fs::remove_file(&path);
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map(|mut f| {
            let _ = f.write_all(std::process::id().to_string().as_bytes());
            true
        })
        .unwrap_or(false)
}

// ------------------------- 启动服务 -------------------------

fn start_server(port: u16) -> Result<(), String> {
    std::thread::spawn(move || {
        let rt = match tokio::runtime::Runtime::new() {
            Ok(rt) => rt,
            Err(e) => {
                log(&format!("tokio runtime error: {e}"));
                return;
            }
        };
        log(&format!("server thread starting on {port}"));
        if let Err(e) = rt.block_on(wb_api::serve(port)) {
            log(&format!("server error: {e}"));
        }
    });
    std::fs::write(pid_file(), std::process::id().to_string())
        .map_err(|e| format!("写 pid 失败: {e}"))?;
    let _ = std::fs::write(port_file(), port.to_string());
    for _ in 0..30 {
        if http_health(port).is_some() {
            log(&format!("server healthy on {port}"));
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("服务未在 3s 内就绪".to_string())
}

fn ensure_server() -> Result<u16, String> {
    log("ensure_server: begin");
    if let Some((port, health)) = running_port()
        && version_matches(&health)
    {
        log(&format!("ensure_server: reuse {port}"));
        return Ok(port);
    }
    if port_free(BASE_PORT) {
        start_server(BASE_PORT)?;
        return Ok(BASE_PORT);
    }
    for port in (BASE_PORT + 1)..=MAX_PORT {
        if let Some(health) = http_health(port)
            && version_matches(&health)
        {
            return Ok(port);
        }
        if port_free(port) {
            start_server(port)?;
            return Ok(port);
        }
    }
    Err(format!("没有可用端口（{BASE_PORT}-{MAX_PORT}）"))
}

fn spawn_detached_serve() -> Result<u16, String> {
    let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("--serve");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.spawn().map_err(|e| format!("spawn: {e}"))?;
    for _ in 0..50 {
        std::thread::sleep(Duration::from_millis(100));
        if let Some((port, _)) = running_port() {
            return Ok(port);
        }
    }
    Err("服务未在 5s 内就绪".to_string())
}

// ------------------------- 状态/停止 -------------------------

fn print_status() {
    match running_port() {
        Some((port, health)) => {
            let pid = std::fs::read_to_string(pid_file())
                .ok()
                .and_then(|s| s.trim().parse::<u32>().ok());
            println!(
                "running: yes\nport: {port}\npid: {}\nversion: {}",
                pid.map(|p| p.to_string()).unwrap_or_else(|| "?".into()),
                health
                    .get("version")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
            );
        }
        None => println!("running: no"),
    }
}

fn stop_server() {
    if let Ok(text) = std::fs::read_to_string(pid_file())
        && let Ok(pid) = text.trim().parse::<u32>()
    {
        #[cfg(windows)]
        {
            let _ = std::process::Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/F"])
                .output();
        }
        #[cfg(not(windows))]
        {
            let _ = std::process::Command::new("kill")
                .arg(pid.to_string())
                .output();
        }
        let _ = std::fs::remove_file(pid_file());
        let _ = std::fs::remove_file(port_file());
        let _ = std::fs::remove_file(lock_file());
        println!("stopped pid {pid}");
        return;
    }
    println!("not running (no pid file)");
}

// ------------------------- doctor / pipeline CLI -------------------------

fn find_program(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.CMD;.BAT".to_string())
            .split(';')
            .map(|s| s.to_string())
            .collect()
    } else {
        vec![String::new()]
    };
    #[cfg(windows)]
    if program.eq_ignore_ascii_case("docker") {
        for candidate in [
            r"C:\Program Files\Docker\Docker\resources\bin\docker.exe",
            r"C:\Program Files\Docker\Docker\resources\bin\docker.EXE",
        ] {
            let p = std::path::Path::new(candidate);
            if p.is_file() {
                return Some(p.to_path_buf());
            }
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let p = std::path::PathBuf::from(local)
                .join("Programs/Docker/Docker/resources/bin/docker.exe");
            if p.is_file() {
                return Some(p);
            }
        }
    }
    for dir in std::env::split_paths(&path) {
        for ext in &exts {
            let candidate = dir.join(format!("{program}{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        let candidate = dir.join(program);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn doctor() {
    println!("== ShowMeTheStock doctor ==");
    println!("version: {}", env!("CARGO_PKG_VERSION"));
    println!(
        "config:\n{}",
        serde_json::to_string_pretty(&wb_config::describe()).unwrap_or_default()
    );

    let cfg = wb_pipeline::PipelineConfig::from_env(&wb_config::pipeline_dir());
    println!("pipeline.program: {}", cfg.program);
    println!("pipeline.args: {:?}", cfg.args);
    println!("pipeline.timeout: {:?}", cfg.timeout);
    match find_program(&cfg.program) {
        Some(path) => println!("pipeline.program found: {}", path.display()),
        None => {
            println!("pipeline.program NOT FOUND in PATH: {}", cfg.program);
            println!(
                "hint: install Python 3 (make sure `{}` is in PATH), or point WB_PIPELINE_PROGRAM at a virtualenv python",
                cfg.program
            );
        }
    }

    let latest = wb_config::out_dir().join("latest.json");
    match std::fs::metadata(&latest) {
        Ok(meta) => {
            let age_h = meta
                .modified()
                .ok()
                .and_then(|t| t.elapsed().ok())
                .map(|d| (d.as_secs_f64() / 3600.0 * 10.0).round() / 10.0);
            println!(
                "latest.json: {} (age {} h)",
                latest.display(),
                age_h.map(|v| v.to_string()).unwrap_or_else(|| "?".into())
            );
        }
        Err(_) => println!("latest.json: MISSING ({})", latest.display()),
    }

    match running_port() {
        Some((port, health)) => {
            println!("server: running on 127.0.0.1:{port}");
            println!(
                "health: {}",
                serde_json::to_string(&health).unwrap_or_default()
            );
        }
        None => println!("server: not running"),
    }
}

fn parse_mode(name: &str) -> Option<wb_pipeline::Mode> {
    match name {
        "ingest" => Some(wb_pipeline::Mode::Ingest),
        "quotes" => Some(wb_pipeline::Mode::Quotes),
        "positions" => Some(wb_pipeline::Mode::Positions),
        "reco" => Some(wb_pipeline::Mode::Reco),
        _ => None,
    }
}

fn run_pipeline_cli(mode: Option<&str>) {
    let Some(mode) = mode.and_then(parse_mode) else {
        eprintln!("usage: wb-app --pipeline <ingest|quotes|positions|reco>");
        std::process::exit(2);
    };
    let pipeline =
        wb_pipeline::Pipeline::from_env(&wb_config::pipeline_dir(), wb_config::out_dir());
    let rt = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("runtime: {e}");
            std::process::exit(1);
        }
    };
    match rt.block_on(pipeline.run(mode)) {
        Ok(out) => {
            println!("mode: {}", mode.as_str());
            println!("code: {}", out.code);
            println!("--- stdout tail ---\n{}", out.tail);
            std::process::exit(if out.code == 0 { 0 } else { 1 });
        }
        Err(e) => {
            eprintln!("pipeline error: {e}");
            std::process::exit(1);
        }
    }
}

// ------------------------- GUI -------------------------

#[cfg(feature = "gui")]
fn run_gui(port: u16) {
    log(&format!("run_gui: begin port={port}"));
    use tauri::WebviewWindowBuilder;
    let url: tauri::Url = format!("http://127.0.0.1:{port}/")
        .parse()
        .expect("valid url");
    tauri::Builder::default()
        .setup(move |app| {
            log("run_gui: setup entered");
            match WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::External(url))
                .title("ShowMeTheStock")
                .inner_size(1500.0, 980.0)
                .build()
            {
                Ok(_) => log("run_gui: window built"),
                Err(e) => log(&format!("run_gui: window build failed: {e}")),
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running ShowMeTheStock");
}

#[cfg(not(feature = "gui"))]
fn run_gui(port: u16) {
    let url = format!("http://127.0.0.1:{port}/");
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(&url).spawn();
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
    }
}
