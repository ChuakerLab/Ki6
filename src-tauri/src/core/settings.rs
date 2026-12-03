//! 应用设置与持久化。
//!
//! Swift 版用 `@AppStorage` 把设置写在 `UserDefaults` 里；Rust 版写到
//! `~/Library/Application Support/inkbird/settings.json`。
//!
//! 字段以 camelCase 落盘（与前端契约一致），同时通过 `alias` 接受 egui 版
//! 写下的 snake_case 旧字段，用户设置不会因为改版而丢失。
//! 数据目录同样从 egui 版的 `killer7` 换成 `inkbird`，由 `Settings::load()`
//! 在首次启动时做一次性目录迁移。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::core::i18n::Locale;
use crate::core::theme::{Accent, ThemeMode};

/// 应用数据目录（macOS 下为 `~/Library/Application Support/inkbird`）。
pub fn data_dir() -> PathBuf {
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("inkbird")
}

/// 旧版数据目录清单，**从新到旧**排列。
///
/// 项目全局改名过几次，每个旧目录里都躺着用户的设置与剪贴板历史：
///
/// - `cuakerlab` —— 上一版（项目更名为 InkBird 之前）；
/// - `chuaker7` —— 更早一版（GitHub 账号叫 `ChuakerLab` 的时候）；
/// - `killer7` —— 最早的 egui 版。
///
/// 排在前面的是「更接近当前版本」的旧目录 —— 多个旧目录同时存在时，
/// 优先认领数据更全的那一个。
///
/// > 这是整个代码库里**唯一**允许出现旧名 `killer7` / `chuaker7` / `cuakerlab`
/// > 的地方，且只用于一次性迁移。
pub const LEGACY_DATA_DIRS: &[&str] = &["cuakerlab", "chuaker7", "killer7"];

/// 旧版数据目录（按 `LEGACY_DATA_DIRS` 的顺序，从新到旧）。
pub fn legacy_data_dirs() -> Vec<PathBuf> {
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    LEGACY_DATA_DIRS
        .iter()
        .map(|name| base.join(name))
        .collect()
}

/// 把旧版数据目录整体改名到新版目录。
///
/// 依次尝试 `LEGACY_DATA_DIRS` 里的每个旧目录：第一个存在的旧目录会被整体
/// 搬过来，新目录已存在时什么都不做（绝不覆盖已有数据）。
/// 失败（例如权限不足）时静默忽略：迁移只是锦上添花，不该挡住应用启动。
fn migrate_legacy_data_dirs() -> bool {
    let to = data_dir();
    for from in legacy_data_dirs() {
        if migrate_data_dir(&from, &to) {
            return true;
        }
    }
    false
}

/// 配置文件路径。
pub fn settings_path() -> PathBuf {
    data_dir().join("settings.json")
}

/// 剪贴板历史文件路径。
pub fn clipboard_history_path() -> PathBuf {
    data_dir().join("clipboard_history.json")
}

/// 把旧版数据目录整体改名到新版目录。
///
/// 仅在旧目录存在、且新版目录尚不存在时执行——绝不覆盖已有数据。
/// 失败（例如权限不足）时静默忽略：迁移只是锦上添花，不该挡住应用启动。
fn migrate_data_dir(from: &Path, to: &Path) -> bool {
    if !from.exists() || to.exists() {
        return false;
    }
    if let Some(parent) = to.parent()
        && std::fs::create_dir_all(parent).is_err()
    {
        return false;
    }
    std::fs::rename(from, to).is_ok()
}

/// 全局设置。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// 是否启用菜单栏模式。
    #[serde(alias = "show_menu_bar")]
    pub show_menu_bar: bool,
    /// 自动刷新间隔（秒）。
    #[serde(alias = "auto_refresh_interval")]
    pub auto_refresh_interval: f64,
    /// 进程列表上限，0 表示不限制。
    #[serde(alias = "process_list_limit")]
    pub process_list_limit: usize,
    /// 是否启用网络监控。
    #[serde(alias = "enable_network_monitor")]
    pub enable_network_monitor: bool,
    /// 主题模式。
    #[serde(alias = "theme_mode")]
    pub theme_mode: ThemeMode,
    /// 强调色。
    pub accent: Accent,
    /// 是否开机自启动。
    #[serde(alias = "launch_at_login")]
    pub launch_at_login: bool,
    /// 是否启用全局快捷键。
    #[serde(alias = "global_shortcut_enabled")]
    pub global_shortcut_enabled: bool,
    /// 界面语言。
    pub locale: Locale,
}

/// 设置补丁：全字段可选，前端只提交实际改动的字段。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    /// 菜单栏模式。
    #[serde(alias = "show_menu_bar")]
    pub show_menu_bar: Option<bool>,
    /// 自动刷新间隔（秒）。
    #[serde(alias = "auto_refresh_interval")]
    pub auto_refresh_interval: Option<f64>,
    /// 进程列表上限。
    #[serde(alias = "process_list_limit")]
    pub process_list_limit: Option<usize>,
    /// 网络监控开关。
    #[serde(alias = "enable_network_monitor")]
    pub enable_network_monitor: Option<bool>,
    /// 主题模式。
    #[serde(alias = "theme_mode")]
    pub theme_mode: Option<ThemeMode>,
    /// 强调色。
    pub accent: Option<Accent>,
    /// 开机自启。
    #[serde(alias = "launch_at_login")]
    pub launch_at_login: Option<bool>,
    /// 全局快捷键。
    #[serde(alias = "global_shortcut_enabled")]
    pub global_shortcut_enabled: Option<bool>,
    /// 界面语言。
    pub locale: Option<Locale>,
}

impl SettingsPatch {
    /// 把补丁合并进设置，返回新设置。
    pub fn apply(self, base: &Settings) -> Settings {
        let mut next = base.clone();
        if let Some(v) = self.show_menu_bar {
            next.show_menu_bar = v;
        }
        if let Some(v) = self.auto_refresh_interval {
            next.auto_refresh_interval = v;
        }
        if let Some(v) = self.process_list_limit {
            next.process_list_limit = v;
        }
        if let Some(v) = self.enable_network_monitor {
            next.enable_network_monitor = v;
        }
        if let Some(v) = self.theme_mode {
            next.theme_mode = v;
        }
        if let Some(v) = self.accent {
            next.accent = v;
        }
        if let Some(v) = self.launch_at_login {
            next.launch_at_login = v;
        }
        if let Some(v) = self.global_shortcut_enabled {
            next.global_shortcut_enabled = v;
        }
        if let Some(v) = self.locale {
            next.locale = v;
        }
        next
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            show_menu_bar: false,
            auto_refresh_interval: 5.0,
            process_list_limit: 500,
            enable_network_monitor: true,
            theme_mode: ThemeMode::default(),
            accent: Accent::default(),
            launch_at_login: false,
            global_shortcut_enabled: true,
            locale: Locale::detect(),
        }
    }
}

impl Settings {
    /// 从磁盘读取设置，文件缺失或损坏时返回默认值。
    ///
    /// 读取前先做一次性旧目录迁移（egui 版 → 本重写版）。
    pub fn load() -> Self {
        migrate_legacy_data_dirs();
        let Ok(text) = std::fs::read_to_string(settings_path()) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    /// 写回磁盘，失败时忽略（设置保存失败不应影响使用）。
    pub fn save(&self) {
        let dir = data_dir();
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(settings_path(), text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_only_touches_given_fields() {
        let base = Settings::default();
        let patch = SettingsPatch {
            process_list_limit: Some(100),
            theme_mode: Some(ThemeMode::Light),
            ..Default::default()
        };
        let next = patch.apply(&base);
        assert_eq!(next.process_list_limit, 100);
        assert_eq!(next.theme_mode, ThemeMode::Light);
        assert_eq!(next.auto_refresh_interval, base.auto_refresh_interval);
        assert_eq!(next.accent, base.accent);
    }

    #[test]
    fn reads_legacy_snake_case_config() {
        let legacy = r#"{
            "show_menu_bar": true,
            "auto_refresh_interval": 8.0,
            "process_list_limit": 42,
            "enable_network_monitor": false,
            "theme_mode": "light",
            "accent": "moss",
            "launch_at_login": true,
            "global_shortcut_enabled": false,
            "locale": "en"
        }"#;
        let parsed: Settings = serde_json::from_str(legacy).expect("旧配置应可解析");
        assert!(parsed.show_menu_bar);
        assert_eq!(parsed.auto_refresh_interval, 8.0);
        assert_eq!(parsed.process_list_limit, 42);
        assert!(!parsed.enable_network_monitor);
        assert_eq!(parsed.theme_mode, ThemeMode::Light);
        assert_eq!(parsed.accent, Accent::Moss);
        assert!(parsed.launch_at_login);
        assert!(!parsed.global_shortcut_enabled);
        assert_eq!(parsed.locale, Locale::En);
    }

    #[test]
    fn writes_camel_case_config() {
        let text = serde_json::to_string(&Settings::default()).unwrap();
        assert!(text.contains("\"showMenuBar\""));
        assert!(text.contains("\"autoRefreshInterval\""));
    }

    /// egui 版写下的配置里 `locale` 是枚举变体名 `ZhHans`。
    ///
    /// 这份文件必须能**整份**解析：任何一个字段解析失败，
    /// `Settings::load()` 都会退回默认值，旧用户的设置全丢。
    #[test]
    fn reads_legacy_egui_config_with_variant_name_locale() {
        let legacy = r#"{
            "show_menu_bar": false,
            "auto_refresh_interval": 5.0,
            "process_list_limit": 500,
            "enable_network_monitor": true,
            "theme_mode": "dark",
            "accent": "signal",
            "launch_at_login": false,
            "global_shortcut_enabled": true,
            "locale": "ZhHans"
        }"#;
        let parsed: Settings = serde_json::from_str(legacy).expect("旧配置应可解析");
        assert_eq!(parsed.locale, Locale::ZhHans);
        assert_eq!(parsed.theme_mode, ThemeMode::Dark);
        assert_eq!(parsed.process_list_limit, 500);
    }

    #[test]
    fn migrates_legacy_data_dir_only_once() {
        let base = std::env::temp_dir().join(format!(
            "inkbird-migrate-test-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let from = base.join("chuaker7");
        let to = base.join("inkbird");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&from).expect("应能创建旧目录");
        std::fs::write(from.join("settings.json"), "{}").expect("应能写入旧配置");

        // 旧目录存在、新目录不存在 → 迁移
        assert!(migrate_data_dir(&from, &to));
        assert!(to.join("settings.json").exists());
        assert!(!from.exists());

        // 新目录已存在 → 不再迁移，绝不覆盖已有数据
        assert!(!migrate_data_dir(&from, &to));
        assert!(to.join("settings.json").exists());

        let _ = std::fs::remove_dir_all(&base);
    }

    /// 迁移清单必须**从新到旧**排列。
    ///
    /// 多个旧目录同时存在时，认领更新的那个 —— 旧目录里的主机 id 和现在的不一样，
    /// 合并会变成同台机器两行，其中一行还没密码，比不合并更糟。
    #[test]
    fn legacy_data_dirs_are_ordered_newest_first() {
        assert_eq!(
            LEGACY_DATA_DIRS,
            &["cuakerlab", "chuaker7", "killer7"],
            "迁移清单要从新到旧：上一版 `cuakerlab` 优先于更早的 `chuaker7`，再到 egui 版 `killer7`"
        );
    }
}
