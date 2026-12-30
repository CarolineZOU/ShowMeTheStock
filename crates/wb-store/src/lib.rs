//! 本地 JSON 存储：原子写、时间戳备份、备份数量限制、跨线程/进程文件锁。

use fs2::FileExt;
use serde_json::Value;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, StoreError>;

#[derive(Debug, Clone)]
pub struct WriteOutcome {
    pub path: PathBuf,
    pub backup: Option<PathBuf>,
}

/// 存储句柄：`root` 用于放锁文件与默认目录。
#[derive(Debug, Clone)]
pub struct Store {
    root: PathBuf,
    lock_path: PathBuf,
}

impl Store {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let lock_path = root.join(".store.lock");
        Self { root, lock_path }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn acquire_lock(&self) -> Result<File> {
        fs::create_dir_all(&self.root)?;
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(&self.lock_path)?;
        file.lock_exclusive()?;
        Ok(file)
    }

    /// 原子写 JSON：备份（若文件已存在）→ tmp → 替换；可选保留最近 N 份备份。
    pub fn write_json(
        &self,
        path: &Path,
        value: &Value,
        keep_backups: Option<usize>,
    ) -> Result<WriteOutcome> {
        let _lock = self.acquire_lock()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        let backup = if path.exists() {
            Some(self.make_backup(path)?)
        } else {
            None
        };

        let bytes = serde_json::to_vec_pretty(value)?;
        let tmp = path.with_extension(format!("json.tmp{}", std::process::id()));
        {
            let mut f = File::create(&tmp)?;
            f.write_all(&bytes)?;
            f.sync_all()?;
        }
        fs::rename(&tmp, path)?;

        if let Some(keep) = keep_backups {
            prune_backups(path, keep)?;
        }

        Ok(WriteOutcome {
            path: path.to_path_buf(),
            backup,
        })
    }

    /// 原子写原始字节（例如 ledger 原样落盘）。
    pub fn write_bytes(&self, path: &Path, bytes: &[u8]) -> Result<WriteOutcome> {
        let _lock = self.acquire_lock()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let backup = if path.exists() {
            Some(self.make_backup(path)?)
        } else {
            None
        };
        let tmp = path.with_extension(format!("bin.tmp{}", std::process::id()));
        {
            let mut f = File::create(&tmp)?;
            f.write_all(bytes)?;
            f.sync_all()?;
        }
        fs::rename(&tmp, path)?;
        Ok(WriteOutcome {
            path: path.to_path_buf(),
            backup,
        })
    }

    fn make_backup(&self, path: &Path) -> Result<PathBuf> {
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M").to_string();
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("json");
        let backup = path.with_file_name(format!("{stem}_backup_{stamp}.{ext}"));
        fs::copy(path, &backup)?;
        Ok(backup)
    }
}

fn prune_backups(path: &Path, keep: usize) -> Result<()> {
    let Some(parent) = path.parent() else {
        return Ok(());
    };
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("json");
    let prefix = format!("{stem}_backup_");
    let suffix = format!(".{ext}");

    let mut backups: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(parent)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with(&prefix) && name.ends_with(&suffix) {
            backups.push(entry.path());
        }
    }
    backups.sort();
    while backups.len() > keep {
        let oldest = backups.remove(0);
        let _ = fs::remove_file(oldest);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn writes_atomically_and_backs_up() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        let path = dir.path().join("alpha_combo.json");
        store.write_json(&path, &json!({"a": 1}), Some(5)).unwrap();
        let out = store.write_json(&path, &json!({"a": 2}), Some(5)).unwrap();
        assert!(out.backup.is_some());
        let v: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(v, json!({"a": 2}));
        assert!(out.backup.unwrap().exists());
    }

    #[test]
    fn prunes_old_backups() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        let path = dir.path().join("alpha_combo.json");
        for i in 0..8 {
            store.write_json(&path, &json!({"i": i}), Some(5)).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let count = fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| {
                let n = e.file_name().to_string_lossy().to_string();
                n.starts_with("alpha_combo_backup_") && n.ends_with(".json")
            })
            .count();
        assert!(count <= 5, "backups={count}");
    }
}
