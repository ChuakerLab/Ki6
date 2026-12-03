//! 文件管理，对应 Swift 版的 `FileManagerView.swift`。
//!
//! Swift 版用 `FileManager.contentsOfDirectory` + `DispatchSource` 监听目录变更；
//! Rust 版用 `std::fs` 读取目录、用 `notify` 监听变更，语义一致。
//! 目录监听线程由 `system::tasks` 负责，本模块只负责读取与变更。

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// 目录中的一个条目。
#[derive(Clone, Debug)]
pub struct FileItem {
    /// 完整路径。
    pub path: PathBuf,
    /// 文件名。
    pub name: String,
    /// 是否是目录。
    pub is_dir: bool,
    /// 字节大小。
    pub size: i64,
    /// 修改时间。
    pub modified: SystemTime,
}

impl FileItem {
    /// 人类可读的大小文本，目录显示 `-`。
    pub fn size_string(&self) -> String {
        if self.is_dir {
            return "-".to_string();
        }
        format_bytes(self.size)
    }
}

/// 把字节数格式化成 `1.2 KB` 风格。
pub fn format_bytes(bytes: i64) -> String {
    const UNITS: [&str; 6] = ["bytes", "KB", "MB", "GB", "TB", "PB"];
    if bytes < 1024 {
        return format!("{} bytes", bytes);
    }
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{:.1} {}", value, UNITS[unit])
}

/// 文件管理器。
pub struct FileManager {
    /// 当前所在目录。
    pub current_path: PathBuf,
    /// 当前目录下的条目。
    pub files: Vec<FileItem>,
    /// 选中的条目路径。
    pub selected: Option<PathBuf>,
    /// 是否正在加载。
    pub is_loading: bool,
}

impl Default for FileManager {
    fn default() -> Self {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        Self {
            current_path: home,
            files: Vec::new(),
            selected: None,
            is_loading: false,
        }
    }
}

impl FileManager {
    /// 读取当前目录内容。
    ///
    /// 读不动目录时返回错误而不是空列表 —— 空列表会让界面显示
    /// 「这里什么都没有」，用户根本不知道是权限问题还是目录确实是空的。
    pub fn load_files(&mut self) -> Result<Vec<FileItem>, String> {
        self.is_loading = true;
        let result = fetch_files(&self.current_path);
        match &result {
            Ok(items) => self.files = items.clone(),
            Err(_) => self.files.clear(),
        }
        self.is_loading = false;
        result
    }

    /// 进入指定目录。
    pub fn navigate_to(&mut self, path: PathBuf) -> Result<(), String> {
        self.current_path = path;
        self.selected = None;
        self.load_files().map(|_| ())
    }

    /// 返回上级目录。
    pub fn go_up(&mut self) -> bool {
        let Some(parent) = self.current_path.parent() else {
            return false;
        };
        if parent == self.current_path {
            return false;
        }
        // 上级目录读不动时仍返回 true —— 「往上走」这个动作本身是成功的，
        // 只是刷新失败，错误由调用方另行处理。
        let _ = self.navigate_to(parent.to_path_buf());
        true
    }

    /// 新建文件夹。
    pub fn create_folder(&mut self, name: &str) -> bool {
        if name.is_empty() {
            return false;
        }
        let target = self.current_path.join(name);
        if std::fs::create_dir(&target).is_err() {
            return false;
        }
        // 刷新失败不影响这次操作本身的结果（前端还会再拉一次列表）。
        let _ = self.load_files();
        true
    }

    /// 新建空文件。
    pub fn create_file(&mut self, name: &str) -> bool {
        if name.is_empty() {
            return false;
        }
        let target = self.current_path.join(name);
        if std::fs::write(&target, "").is_err() {
            return false;
        }
        // 刷新失败不影响这次操作本身的结果（前端还会再拉一次列表）。
        let _ = self.load_files();
        true
    }

    /// 删除文件（移到废纸篓）。
    pub fn delete_file(&mut self, path: &Path) -> bool {
        if trash::delete(path).is_err() {
            return false;
        }
        // 刷新失败不影响这次操作本身的结果（前端还会再拉一次列表）。
        let _ = self.load_files();
        true
    }

    /// 重命名。
    pub fn rename_file(&mut self, path: &Path, new_name: &str) -> bool {
        if new_name.is_empty() {
            return false;
        }
        let Some(parent) = path.parent() else {
            return false;
        };
        let target = parent.join(new_name);
        if std::fs::rename(path, &target).is_err() {
            return false;
        }
        // 刷新失败不影响这次操作本身的结果（前端还会再拉一次列表）。
        let _ = self.load_files();
        true
    }
}

/// 读取目录内容，跳过隐藏文件，文件夹优先并按名称排序。
///
/// 目录读不动时返回错误 —— 空列表与「空目录」在界面上长得一模一样，
/// 用户无从分辨。
fn fetch_files(dir: &Path) -> Result<Vec<FileItem>, String> {
    let entries = std::fs::read_dir(dir)
        .map_err(|err| format!("无法读取目录「{}」：{err}", dir.to_string_lossy()))?;

    let mut items: Vec<FileItem> = Vec::new();

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        // 与 Swift 的 .skipsHiddenFiles 保持一致。
        if name.starts_with('.') {
            continue;
        }

        let Ok(metadata) = entry.metadata() else {
            continue;
        };

        items.push(FileItem {
            path: entry.path(),
            name,
            is_dir: metadata.is_dir(),
            size: metadata.len() as i64,
            modified: metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH),
        });
    }

    items.sort_by(|a, b| match (a.is_dir, b.is_dir) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });

    Ok(items)
}

/// 把用户输入的路径解析成绝对路径。
///
/// - `~` / `~/子目录` → 主目录 / 主目录下的子目录；
/// - 相对路径 → 相对 `base`（当前正在浏览的目录），而不是进程的 cwd ——
///   打包成 .app 后进程 cwd 是 `/`，按它解析相对路径毫无意义；
/// - 绝对路径 → 原样返回。
pub fn resolve_path(input: &str, base: &Path) -> PathBuf {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return base.to_path_buf();
    }

    let raw = Path::new(trimmed);
    let expanded = match raw.strip_prefix("~") {
        Ok(rest) => {
            let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
            if rest.as_os_str().is_empty() {
                home
            } else {
                home.join(rest)
            }
        }
        Err(_) => raw.to_path_buf(),
    };

    if expanded.is_absolute() {
        expanded
    } else {
        base.join(expanded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_byte_sizes() {
        assert_eq!(format_bytes(512), "512 bytes");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
    }

    #[test]
    fn expands_tilde_to_home() {
        let home = dirs::home_dir().expect("应当能取到主目录");
        assert_eq!(resolve_path("~", Path::new("/tmp")), home);
        assert_eq!(
            resolve_path("~/Documents", Path::new("/tmp")),
            home.join("Documents")
        );
    }

    #[test]
    fn resolves_relative_paths_against_the_browsed_directory() {
        // 相对路径必须按「当前浏览的目录」解析，而不是进程的 cwd ——
        // 打包成 .app 后进程 cwd 是 `/`，按它解析毫无意义。
        assert_eq!(
            resolve_path("sub", Path::new("/tmp/base")),
            PathBuf::from("/tmp/base/sub")
        );
    }

    #[test]
    fn keeps_absolute_paths_untouched() {
        assert_eq!(
            resolve_path("/tmp/a.txt", Path::new("/base")),
            PathBuf::from("/tmp/a.txt")
        );
    }

    #[test]
    fn empty_input_falls_back_to_the_browsed_directory() {
        assert_eq!(
            resolve_path("   ", Path::new("/tmp/base")),
            PathBuf::from("/tmp/base")
        );
    }

    /// 读不动的目录必须报错，而不是返回一个空列表。
    ///
    /// 空列表在界面上和「空目录」长得一模一样，用户无从分辨，
    /// 只会以为这个目录真的什么都没有。
    #[test]
    fn unreadable_directory_reports_an_error() {
        let missing = Path::new("/inkbird-does-not-exist-dir-9c2f");
        let err = fetch_files(missing).expect_err("不存在的目录应当报错");
        assert!(
            err.contains("无法读取目录"),
            "错误信息要说明是读目录失败：{err}"
        );
    }
}
