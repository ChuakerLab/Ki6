# 应用卸载能力实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 给墨羽守望 (InkBird) 增加第四个标签页「应用」，列出用户安装的第三方应用，并支持预览待删路径后执行卸载（macOS 移入废纸篓 + 清理残留，Windows 调用官方卸载器）。

**Architecture:** 严格沿用项目分层铁律 —— `core/apps.rs` 承载全部业务逻辑且**不依赖 `tauri` crate**（枚举、匹配、卸载计划都是纯函数或平台 backend），`commands/apps.rs` 只做 DTO 转换与转发，前端新增 `Apps.tsx` 标签页。删除路径的计算只有一份实现（`core::apps::plan_uninstall()`），`preview_uninstall` 与 `uninstall_app` 两条命令都调它，因此弹窗显示的与实际删除的必然一致。

**Tech Stack:** Tauri v2.12 / Rust 1.90 / React 19.3 / TypeScript 5.9 / Vite 7.1 / vitest 3.2。**不引入任何新 crate 或 npm 包** —— 用已有的 `trash`、`serde_json` 加系统自带命令（macOS 的 `plutil`、Windows 的 PowerShell）。

## Global Constraints

以下约束适用于**每一个**任务，任何任务都不得违反：

- **不引入新依赖**：`src-tauri/Cargo.toml` 与 `package.json` 的依赖列表**保持不变**。macOS 侧用 `plutil -convert json` 读 Info.plist（不引 `plist` crate）；Windows 侧用 PowerShell `Get-ItemProperty`（不引 `winreg` crate）。
- **不得使用 `rm` 删除文件**：一律用 `"/Users/lishiguang/.minimax/bin/mavis-trash" -- "<path>"`（已被权限网关拦截）。应用内的「删文件」逻辑用 `trash` crate 或 `std::fs::remove_dir_all`，与本约束无关。
- **`core/` 不得依赖 `tauri` crate**：`src-tauri/src/core/apps.rs` 里的所有业务逻辑必须能脱离窗口与事件循环单测。
- **Rust 工具链**：使用本机现有 rustc 1.90.0，**不得升级全局工具链**。
- **Node 工具链**：本机默认 node v22.11.0 **不满足** Vite 7 要求，必须用 nvm 切到 v24.17.0。命令前缀：`export PATH="$HOME/.nvm/versions/node/v24.17.0/bin:$PATH"`。
- **Windows 交叉编译检查**需要 `llvm-rc`（`tauri-winres` 构建脚本依赖），命令前缀：`export PATH="/opt/homebrew/opt/llvm/bin:$PATH"`。
- **文案唯一来源**：`locales/zh-Hans.lproj/Localizable.strings` 与 `locales/en.lproj/Localizable.strings`。**不新增、不删除既有 key**，只新增应用页的 key。中英文都要加，缺一个就会在切换语言时露出 key 本身。
- **占位符**：沿用 `%@` 顺序填充（Rust 侧 `i18n.tf(key, &[&str])`，前端 `t(key, [args])`）。
- **提交规范**：提交信息用中文，正文末尾附
  ```
  AI-Coding: true
  AI-Tool: TophantAI
  ```
  两者缺一不可，且不得重复追加。
- **既有交互模型**：单击 = 选中变色 · 双击 = 主操作 · 右键 = 全部功能。应用页必须沿用，右键菜单是原生菜单（`popup_context_menu`），不在 React 里画。
- **目录名匹配必须精确相等、大小写敏感**：唯一例外是「展示名是否属于通用运行时名清单」这一个判断（该清单用大小写不敏感比较）。
- **不新增全局事件常量**：右键菜单 → 前端的路由复用既有 `EV_MENU_ACTION` 事件，用 `app:uninstall` 字符串前缀区分。`src-tauri/src/events.rs` **不改动**。
- **不改动 `src-tauri/src/state.rs`**：应用列表不进 `AppState`，页面挂载时调 `list_apps` 拉一次。
- **写完 Rust 代码先跑 `cargo fmt`**：计划里的代码片段按可读性排版，与 rustfmt 的最终结果
  可能差在行宽、导入排序上。以 `cargo fmt` 的输出为准 ——
  收尾检查才要求 `cargo fmt --check` 无 diff。
- **`core/apps.rs` 的顶层项一律放在 `#[cfg(test)] mod tests` 之前**：测试模块是 Task 1 就建好的，
  后续任务（Task 2 / 3 / 4 / 5）往文件尾部追加顶层项会触发 clippy 的 `items_after_test_module`。
- **不改动 `src-tauri/src/system/autolaunch.rs`**。

---

## 文件结构

| 文件 | 职责 |
| --- | --- |
| `src-tauri/src/core/apps.rs` | 全部业务逻辑：应用枚举、残留匹配、卸载计划。平台差异收在 `macos` / `windows` 子模块里 |
| `src-tauri/src/commands/apps.rs` | 命令门面：参数接收、DTO 转换、转发 core |
| `src-tauri/src/commands/dto.rs` | 新增 `AppRow` / `UninstallPreview` / `UninstallResult` / `FailedItem`，`ContextTarget` 加 `App` 变体 |
| `src-tauri/src/core/mod.rs` | 加 `pub mod apps;` |
| `src-tauri/src/commands/mod.rs` | 加 `pub mod apps;` + 3 个 command 注册 |
| `src-tauri/src/system/menu.rs` | 右键菜单加 `ctx.app.*` 项与事件处理 |
| `src-tauri/src/commands/system.rs` | `build_context_menu` 加 `ContextTarget::App` 分支 |
| `frontend/src/pages/Apps.tsx` | 应用列表页 + 卸载确认弹窗 |
| `frontend/src/pages/Apps.test.tsx` | 前端单测 |
| `frontend/src/app/navigation.ts` | 加 `apps` 标签 |
| `frontend/src/app/AppShell.tsx` | 挂载 `Apps` 页面、`?page=apps` 支持 |
| `frontend/src/lib/types.ts` | 加 TS 类型 |
| `frontend/src/lib/bridge.ts` | 加 3 个 api 薄封装 |
| `frontend/src/styles/base.css` | 应用页样式 |

---

### Task 1: 核心数据模型与残留匹配规则

**Files:**
- Create: `src-tauri/src/core/apps.rs`
- Modify: `src-tauri/src/core/mod.rs`

**Interfaces:**
- Consumes: 无（首个任务）
- Produces:
  - `pub struct AppInfo { bundle_id: String, display_name: String, version: String, app_path: String, size_bytes: i64 }`
  - `pub struct ResidueHit { pub path: PathBuf, pub kind: ResidueKind }`
  - `pub enum ResidueKind { Directory, PreferenceFile }`
  - `pub struct UninstallPlan { pub trash_paths: Vec<PathBuf>, pub delete_paths: Vec<PathBuf>, pub launch_agents: Vec<PathBuf> }`
  - `pub struct FailedEntry { pub path: String, pub reason: String }`
  - `pub struct UninstallOutcome { pub success: bool, pub trashed: Vec<String>, pub deleted: Vec<String>, pub failed: Vec<FailedEntry> }`
  - `pub const GENERIC_RUNTIME_NAMES: &[&str]`
  - `pub fn plan_residue(app: &AppInfo, all_apps: &[AppInfo]) -> Vec<ResidueHit>` —— 纯函数，探查残留
  - `pub fn display_name_key_allowed(app: &AppInfo, all_apps: &[AppInfo]) -> bool` —— 展示名钥匙是否可用
  - `pub fn launch_agent_matches(label: &str, program_args: &[String], app: &AppInfo) -> bool`

**背景与要点：**

本任务只做**纯逻辑**，不碰文件系统（探查留给 Task 2）。这样规则可以脱离真实环境单测。

残留目录命名实测是**混用**的：Alfred 的 `Caches` 用 bundle id 命名、`Application Support` 用展示名命名。所以必须两把钥匙都试。

**安全关键约束（务必逐条实现）：**

1. 目录名匹配**精确相等且大小写敏感**
2. 同名自匹配不算冲突（bundle id == 自己的展示名），两把钥匙探到同一目录要**去重**
3. 若应用 X 的展示名等于应用 Y（Y≠X）的 bundle id，则 X 的展示名钥匙**整个禁用** —— 宁可漏清不可误删
4. 通用运行时名（`Electron` 等，清单写死为常量）**禁用展示名钥匙**

实测依据：85 个应用里 `SwitchHosts` 既是某应用的 bundle id 又是某应用的展示名。

`- [ ] **Step 1: 写失败的测试**`

在 `src-tauri/src/core/apps.rs` 里先写模型与纯函数，测试放在同文件的 `#[cfg(test)] mod tests` 里（本项目 `core/settings.rs`、`core/process.rs` 都是这个模式）：

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn app(bundle_id: &str, display_name: &str) -> AppInfo {
        AppInfo {
            bundle_id: bundle_id.to_string(),
            display_name: display_name.to_string(),
            version: "1.0".to_string(),
            app_path: format!("/Applications/{display_name}.app"),
            size_bytes: 0,
        }
    }

    #[test]
    fn display_name_key_is_blocked_when_it_equals_another_apps_bundle_id() {
        let x = app("com.example.x", "SwitchHosts");
        let y = app("SwitchHosts", "Something Else");

        // X 的展示名撞上了 Y 的 bundle id → 展示名钥匙禁用
        assert!(!display_name_key_allowed(&x, &[x.clone(), y.clone()]));
        // Y 的展示名没撞上任何 bundle id → 允许
        assert!(display_name_key_allowed(&y, &[x.clone(), y.clone()]));
    }

    #[test]
    fn display_name_key_is_allowed_when_collision_is_with_itself() {
        let only = app("SwitchHosts", "SwitchHosts");
        // 撞的是自己 → 不算冲突
        assert!(display_name_key_allowed(&only, std::slice::from_ref(&only)));
    }

    #[test]
    fn generic_runtime_names_disable_the_display_name_key() {
        let electron = app("com.example.electron", "Electron");
        assert!(!display_name_key_allowed(&electron, std::slice::from_ref(&electron)));

        let chrome = app("com.example.chrome", "Chrome");
        assert!(!display_name_key_allowed(&chrome, std::slice::from_ref(&chrome)));
    }

    #[test]
    fn ordinary_display_names_are_allowed() {
        let alfred = app("com.runningwithcrayons.Alfred", "Alfred");
        assert!(display_name_key_allowed(&alfred, std::slice::from_ref(&alfred)));
    }

    #[test]
    fn launch_agent_label_matches_bundle_id_with_or_without_suffix() {
        let alfred = app("com.runningwithcrayons.Alfred", "Alfred");

        assert!(launch_agent_matches(
            "com.runningwithcrayons.Alfred",
            &[],
            &alfred
        ));
        // 带后缀也算
        assert!(launch_agent_matches(
            "com.runningwithcrayons.Alfred.helper",
            &[],
            &alfred
        ));
        // 别人的 Label 不算
        assert!(!launch_agent_matches("com.google.GoogleUpdater.wake", &[], &alfred));
    }
}
```

`- [ ] **Step 2: 运行测试确认失败**`

Run: `cargo test -p inkbird core::apps::tests 2>&1 | tail -20`
Expected: FAIL —— `AppInfo` / `display_name_key_allowed` 等未定义（编译错误）。

`- [ ] **Step 3: 写最小实现**`

在 `src-tauri/src/core/apps.rs` 里实现上面这些类型与函数：

```rust
//! 应用卸载。
//!
//! 本层**不得**依赖 `tauri` crate：只负责枚举应用、匹配残留、算出卸载计划。
//! 平台差异（macOS 扫目录 / Windows 读注册表）收在 `macos` / `windows` 子模块里。

use std::path::PathBuf;

/// 通用运行时名。
///
/// 这些展示名被大量应用共用（Electron 应用都往 `~/Library/Application Support/Electron`
/// 写数据），用展示名去匹配会误伤别的应用，因此这类应用**禁用展示名钥匙**，
/// 只用 bundle id。
pub const GENERIC_RUNTIME_NAMES: &[&str] = &[
    "Electron",
    "Chrome",
    "Chromium",
    "Helper",
    "Helper (Renderer)",
    "Updater",
    "Launcher",
];

/// 一个已安装的应用。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppInfo {
    /// bundle id。Windows 上退化为展示名（Windows 无 bundle id 概念）。
    pub bundle_id: String,
    /// 展示名称。
    pub display_name: String,
    /// 版本号。
    pub version: String,
    /// 应用路径。Windows 上可能是空串。
    pub app_path: String,
    /// 应用体积（字节）。
    pub size_bytes: i64,
}

/// 残留文件的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResidueKind {
    /// 目录。
    Directory,
    /// 偏好设置文件。
    PreferenceFile,
}

/// 一处残留。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResidueHit {
    /// 完整路径。
    pub path: PathBuf,
    /// 种类。
    pub kind: ResidueKind,
}

/// 卸载计划：将要删除的东西。
///
/// `trash_paths` 进废纸篓（可还原），`delete_paths` 永久删除，
/// `launch_agents` 是要一并卸掉的后台项。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UninstallPlan {
    /// 移入废纸篓的路径。
    pub trash_paths: Vec<PathBuf>,
    /// 永久删除的路径。
    pub delete_paths: Vec<PathBuf>,
    /// 要卸载的后台项 plist。
    pub launch_agents: Vec<PathBuf>,
}

/// 一处失败。
///
/// 卸载是**逐项成败**的 —— `.app` 进了废纸篓但某个残留目录删不掉，
/// 不能算整体失败，也不能算整体成功。
#[derive(Clone, Debug)]
pub struct FailedEntry {
    /// 出问题的路径。
    pub path: String,
    /// 失败原因。
    pub reason: String,
}

/// 卸载执行结果。
#[derive(Clone, Debug)]
pub struct UninstallOutcome {
    /// 是否所有步骤都成功。
    pub success: bool,
    /// 成功移入废纸篓的路径。
    pub trashed: Vec<String>,
    /// 成功永久删除的路径。
    pub deleted: Vec<String>,
    /// 失败项。
    pub failed: Vec<FailedEntry>,
}

/// 判断展示名钥匙是否可用。
///
/// 三条规则：
/// 1. 展示名撞上**别的**应用的 bundle id → 禁用（宁可漏清不可误删）；
/// 2. 展示名撞上**自己**的 bundle id → 不算冲突（同名自匹配）；
/// 3. 展示名属于通用运行时名 → 禁用（这些名字被大量应用共用）。
pub fn display_name_key_allowed(app: &AppInfo, all_apps: &[AppInfo]) -> bool {
    if GENERIC_RUNTIME_NAMES
        .iter()
        .any(|name| name.eq_ignore_ascii_case(&app.display_name))
    {
        return false;
    }

    for other in all_apps {
        if other.bundle_id == app.bundle_id {
            continue; // 自己，不算冲突
        }
        if other.bundle_id == app.display_name {
            return false;
        }
    }

    true
}

/// 判断某个后台项是否属于该应用。
///
/// Label 往往以 bundle id 为前缀但带额外后缀
/// （`com.google.GoogleUpdater.wake` 对应 `com.google.GoogleUpdater`），
/// 所以相等或以 `bundle_id + "."` 开头都算命中。
///
/// `program_args` 是 plist 里的 `ProgramArguments`，用于双重确认 ——
/// 只靠字符串前缀可能误判，参数里引用了应用路径才算真的属于它。
pub fn launch_agent_matches(label: &str, program_args: &[String], app: &AppInfo) -> bool {
    let name_hit = label == app.bundle_id
        || (label.starts_with(&app.bundle_id) && label[app.bundle_id.len()..].starts_with('.'));
    if !name_hit {
        return false;
    }

    // 程序参数里引用了应用路径 → 确认属于该应用。
    // 没有参数信息时（调用方拿不到）只按名字判定。
    if program_args.is_empty() {
        return true;
    }
    program_args
        .iter()
        .any(|arg| arg.contains(&app.app_path))
}
```

`- [ ] **Step 4: 运行测试确认通过**`

Run: `cargo test -p inkbird core::apps::tests 2>&1 | tail -20`
Expected: PASS —— 5 个测试全过。

`- [ ] **Step 5: 注册模块并提交**`

在 `src-tauri/src/core/mod.rs` 的模块列表里加一行（保持字母序，在 `clipboard` 之后）：

```rust
pub mod apps;
```

```bash
cargo fmt && cargo test -p inkbird 2>&1 | tail -5
git add src-tauri/src/core/apps.rs src-tauri/src/core/mod.rs
git commit -m "feat(core): 应用与残留的数据模型与匹配规则

核心约束：目录名匹配精确相等且大小写敏感；展示名撞上别的应用的
bundle id 时禁用该钥匙；通用运行时名只用 bundle id。

AI-Coding: true
AI-Tool: TophantAI"
```

---

### Task 2: macOS 应用枚举与残留探查

**Files:**
- Modify: `src-tauri/src/core/apps.rs`
- Test: `src-tauri/src/core/apps.rs`（同文件 `#[cfg(test)] mod tests`）

**Interfaces:**
- Consumes: Task 1 的 `AppInfo`、`ResidueHit`、`ResidueKind`、`display_name_key_allowed`
- Produces:
  - `pub fn enumerate_apps() -> Vec<AppInfo>` —— 扫 `/Applications` 与 `~/Applications`（Windows 分支在 Task 4 接上）
  - `pub fn plan_residue(app: &AppInfo, all_apps: &[AppInfo]) -> Vec<ResidueHit>` —— 探查残留
  - `pub fn plan_launch_agents(app: &AppInfo, all_apps: &[AppInfo]) -> Vec<PathBuf>`
  - `pub fn is_app_running(app: &AppInfo, process_paths: &[String]) -> bool`

**背景与要点：**

枚举只扫 `/Applications` 与 `~/Applications` 的**顶层 `.app`**，不递归。`/System/Applications` 一律不扫。

**排除 Apple 自带件**：实测 `/Applications` 里有 3 个 Apple 应用（Xcode、Safari、Pages）装在这里而不是 `/System/Applications`，光靠目录位置筛不掉。判断用 bundle id 前缀 `com.apple.` 而不是展示名（展示名可被用户改）。

**探查路径共 8 处**，其中 `Containers` **只探不删**（沙盒容器里有用户数据且常被多应用共享）。

**大小计算**：递归遍历 `.app` 目录累加文件大小。

`- [ ] **Step 1: 写失败的测试（纯函数部分）**`

先把探查路径的**规则**抽成纯函数来测 —— 真正的 `stat` 在 Task 2 后半部分接上。测试追加到 `apps.rs` 的 `tests` 模块：

```rust
    #[test]
    fn residue_probe_paths_are_exactly_eight_locations() {
        // 探查位置写死成常量，避免实现时漏项或多加。
        assert_eq!(RESIDUE_DIRS.len(), 7);
        assert!(RESIDUE_DIRS.contains(&"Caches"));
        assert!(RESIDUE_DIRS.contains(&"Application Support"));
        assert!(RESIDUE_DIRS.contains(&"Preferences"));
        assert!(RESIDUE_DIRS.contains(&"HTTPStorages"));
        assert!(RESIDUE_DIRS.contains(&"WebKit"));
        assert!(RESIDUE_DIRS.contains(&"Saved Application State"));
        assert!(RESIDUE_DIRS.contains(&"Logs"));
    }

    #[test]
    fn containers_are_probed_but_never_deleted() {
        // Containers 只探不删：沙盒容器里有用户数据且常被多应用共享。
        assert!(PROBED_ONLY_DIRS.contains(&"Containers"));
        assert!(!RESIDUE_DIRS.contains(&"Containers"));
    }

    #[test]
    fn apple_bundled_apps_are_excluded() {
        assert!(is_apple_bundled("com.apple.Safari"));
        assert!(is_apple_bundled("com.apple.dt.Xcode"));
        assert!(!is_apple_bundled("com.google.Chrome"));
        assert!(!is_apple_bundled("com.runningwithcrayons.Alfred"));
    }

    #[test]
    fn running_app_is_detected_by_path_prefix() {
        let chrome = app("com.google.Chrome", "Google Chrome");
        let paths = vec![
            "/System/Library/CoreServices/loginwindow.app/Contents/MacOS/loginwindow".to_string(),
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome".to_string(),
        ];
        assert!(is_app_running(&chrome, &paths));

        let other = app("com.apple.Safari", "Safari");
        assert!(!is_app_running(&other, &paths));
    }

    #[test]
    fn plist_display_name_falls_back_to_name_then_directory() {
        // Alfred 实测：DisplayName 缺失，Name = "Alfred"
        assert_eq!(
            pick_display_name(Some("Google Chrome"), Some("Chrome"), "Chrome.app"),
            "Google Chrome"
        );
        assert_eq!(pick_display_name(None, Some("Alfred"), "Alfred 5.app"), "Alfred");
        assert_eq!(pick_display_name(None, None, "Alfred 5.app"), "Alfred 5");
    }
```

`- [ ] **Step 2: 运行测试确认失败**`

Run: `cargo test -p inkbird core::apps::tests 2>&1 | tail -20`
Expected: FAIL —— `RESIDUE_DIRS` 等未定义。

`- [ ] **Step 3: 写常量与纯函数实现**`

在 `apps.rs` 顶部（`GENERIC_RUNTIME_NAMES` 之后）加：

```rust
/// 要探查并删除的残留目录（`~/Library/` 下的子目录名）。
///
/// 共 7 处。`Containers` 不在其中 —— 它只探不删。
pub const RESIDUE_DIRS: &[&str] = &[
    "Application Support",
    "Caches",
    "Preferences",
    "HTTPStorages",
    "WebKit",
    "Saved Application State",
    "Logs",
];

/// 只探查、不删除的目录。
///
/// 沙盒应用的容器里可能有用户数据（Docker 的镜像层、虚拟磁盘都在里面），
/// 这些目录往往极大且被其他应用共享。
pub const PROBED_ONLY_DIRS: &[&str] = &["Containers"];

/// 偏好设置文件名的额外后缀变体。
///
/// 实测 Alfred 有 `com.runningwithcrayons.Alfred.plist` 与
/// `com.runningwithcrayons.Alfred-Preferences.plist` 两个文件，
/// 后者是应用自己写的独立偏好文件，也属于该应用。
/// 只接受这一种后缀，不接受任意拼接。
pub const PREFERENCE_SUFFIX_VARIANTS: &[&str] = &["-Preferences"];

/// 判断是否为 Apple 自带应用（应从列表里排除）。
///
/// 用 bundle id 前缀判断而不是展示名 —— 展示名可被用户改，bundle id 不会。
pub fn is_apple_bundled(bundle_id: &str) -> bool {
    bundle_id.starts_with("com.apple.")
}

/// 从 Info.plist 的三个候选值里挑展示名。
///
/// `CFBundleDisplayName` 优先 → `CFBundleName` → 目录名（去掉 `.app`）。
/// Alfred 实测 `DisplayName` 为 `None`、`Name` 为 `Alfred`，回退链是必需的。
pub fn pick_display_name(
    display_name: Option<&str>,
    name: Option<&str>,
    dir_name: &str,
) -> String {
    display_name
        .filter(|value| !value.is_empty())
        .or_else(|| name.filter(|value| !value.is_empty()))
        .map(|value| value.to_string())
        .unwrap_or_else(|| {
            dir_name
                .strip_suffix(".app")
                .unwrap_or(dir_name)
                .to_string()
        })
}

/// 判断应用是否有进程在运行。
///
/// `process_paths` 是进程的可执行文件完整路径列表。
/// macOS 上 `ps -eo pid=,comm=` 的 `comm` 列**已经是完整路径**，所以直接前缀匹配即可。
pub fn is_app_running(app: &AppInfo, process_paths: &[String]) -> bool {
    if app.app_path.is_empty() {
        return false;
    }
    process_paths
        .iter()
        .any(|path| path.starts_with(&app.app_path))
}
```

`- [ ] **Step 4: 运行测试确认通过**`

Run: `cargo test -p inkbird core::apps::tests 2>&1 | tail -20`
Expected: PASS。

`- [ ] **Step 5: 实现 macOS 枚举与探查（macos 子模块）**`

在 `apps.rs` 里加 macOS 专用的 `macos` 子模块。**注意：这部分在 macOS 上跑，`#[cfg(target_os = "macos")]` 门控**。

> 子模块名必须带平台前缀（`macos` / `windows`）—— 两个都叫 `backend` 会在同一文件里编译冲突。

```rust
/// macOS 实现：扫目录 + `plutil` 读 Info.plist。
#[cfg(target_os = "macos")]
mod macos {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use super::{
        display_name_key_allowed, is_apple_bundled, pick_display_name, AppInfo, ResidueHit,
        ResidueKind, PREFERENCE_SUFFIX_VARIANTS, PROBED_ONLY_DIRS, RESIDUE_DIRS,
    };

    /// 要扫描的目录。
    fn app_dirs() -> Vec<PathBuf> {
        let mut dirs = vec![PathBuf::from("/Applications")];
        if let Some(home) = dirs::home_dir() {
            dirs.push(home.join("Applications"));
        }
        dirs
    }

    /// 枚举已安装的第三方应用。
    ///
    /// 只取顶层 `.app`，不递归；排除 `com.apple.*` 的 Apple 自带件。
    pub fn enumerate() -> Vec<AppInfo> {
        let mut apps = Vec::new();
        for dir in app_dirs() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|ext| ext.to_str()) != Some("app") {
                    continue;
                }
                if let Some(app) = read_app_info(&path) {
                    apps.push(app);
                }
            }
        }

        // 体积批量算：一次 mdls 拿全部（见 app_sizes 的说明）。
        let paths: Vec<PathBuf> = apps
            .iter()
            .map(|app| PathBuf::from(&app.app_path))
            .collect();
        let sizes = app_sizes(&paths);
        for (app, size) in apps.iter_mut().zip(sizes) {
            app.size_bytes = size;
        }

        apps.sort_by(|a, b| a.display_name.cmp(&b.display_name));
        apps
    }

    /// 读单个 `.app` 的元数据。
    ///
    /// 用 `plutil -convert json` 而不是 plist crate —— 系统自带、零新依赖。
    fn read_app_info(app_path: &Path) -> Option<AppInfo> {
        let plist = app_path.join("Contents/Info.plist");
        let output = Command::new("/usr/bin/plutil")
            .args(["-convert", "json", "-o", "-"])
            .arg(&plist)
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;

        let get = |key: &str| -> Option<&str> {
            json.get(key).and_then(|value| value.as_str())
        };
        let bundle_id = get("CFBundleIdentifier")?.to_string();
        if bundle_id.is_empty() {
            return None;
        }
        // Apple 自带件不进列表。
        if is_apple_bundled(&bundle_id) {
            return None;
        }
        let dir_name = app_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let display_name = pick_display_name(
            get("CFBundleDisplayName"),
            get("CFBundleName"),
            dir_name,
        );
        let version = get("CFBundleShortVersionString")
            .or_else(|| get("CFBundleVersion"))
            .unwrap_or_default()
            .to_string();

        Some(AppInfo {
            bundle_id,
            display_name,
            version,
            app_path: app_path.to_string_lossy().to_string(),
            // 体积统一由 `app_sizes` 批量填，这里先留 0。
            size_bytes: 0,
        })
    }

    /// 批量取应用体积（字节），顺序与 `paths` 一致。
    ///
    /// **不用递归遍历**：实测 85 个应用递归遍历要 **8.9 秒**（`du` 逐个走一遍），
    /// 页面会白屏近十秒。Spotlight 的 `kMDItemFSSize` 是现成的元数据，
    /// 一次 `mdls` 传全部路径即可 —— 实测同样 85 个应用只要 **0.12 秒**。
    ///
    /// 两种情况按「未知」处理（返回 0，前端显示 `-`）：
    /// - Spotlight 没索引到（输出 `(null)`）；
    /// - 元数据离谱（个别应用会报 1 字节这种明显不对的值）——
    ///   真实 `.app` 体积不可能小于 1 MB。
    fn app_sizes(paths: &[PathBuf]) -> Vec<i64> {
        if paths.is_empty() {
            return Vec::new();
        }
        let unknown = || vec![0i64; paths.len()];

        let Ok(output) = Command::new("/usr/bin/mdls")
            .arg("-raw")
            .arg("-name")
            .arg("kMDItemFSSize")
            .args(paths)
            .output()
        else {
            return unknown();
        };
        if !output.status.success() {
            return unknown();
        }

        // `-raw` 的输出是用 NUL 分隔的一串数字，顺序与入参一致。
        let text = String::from_utf8_lossy(&output.stdout);
        let values: Vec<i64> = text
            .split('\0')
            .filter(|part| !part.trim().is_empty())
            .map(|part| part.trim().parse::<i64>().unwrap_or(0))
            .collect();

        // 数量对不上就整体放弃 —— 宁可显示 `-`，也不能把大小安到别的应用头上。
        if values.len() != paths.len() {
            return unknown();
        }

        values
            .into_iter()
            .map(|value| if value < 1024 * 1024 { 0 } else { value })
            .collect()
    }

    /// 探查某个应用在 `~/Library` 下的残留。
    ///
    /// 用 bundle id 与展示名两把钥匙分别探；展示名钥匙受
    /// `display_name_key_allowed` 约束。
    pub fn probe_residue(app: &AppInfo, all_apps: &[AppInfo]) -> Vec<ResidueHit> {
        let Some(home) = dirs::home_dir() else {
            return Vec::new();
        };
        let library = home.join("Library");
        let allow_display = display_name_key_allowed(app, all_apps);

        let mut keys = vec![app.bundle_id.clone()];
        if allow_display && app.display_name != app.bundle_id {
            keys.push(app.display_name.clone());
        }

        let mut hits = Vec::new();
        let mut seen = std::collections::HashSet::new();

        for dir_name in RESIDUE_DIRS.iter().chain(PROBED_ONLY_DIRS.iter()) {
            let dir = library.join(dir_name);
            for key in &keys {
                // dir_name 是 &&str（iter().chain() 的元素类型），比较前要解引用。
                if *dir_name == "Preferences" {
                    // 偏好设置是文件，且有一个固定后缀变体。
                    for suffix in std::iter::once(String::new())
                        .chain(PREFERENCE_SUFFIX_VARIANTS.iter().map(|s| s.to_string()))
                    {
                        let file = dir.join(format!("{key}{suffix}.plist"));
                        if file.exists() && seen.insert(file.clone()) {
                            hits.push(ResidueHit {
                                path: file,
                                kind: ResidueKind::PreferenceFile,
                            });
                        }
                    }
                    continue;
                }

                // Saved Application State 多了 `.savedState` 后缀。
                let candidate = if *dir_name == "Saved Application State" {
                    dir.join(format!("{key}.savedState"))
                } else {
                    dir.join(key)
                };
                if candidate.exists() && seen.insert(candidate.clone()) {
                    hits.push(ResidueHit {
                        path: candidate,
                        kind: ResidueKind::Directory,
                    });
                }
            }
        }

        hits
    }
}
```

再在 `apps.rs` 顶层加**跨平台都能编译**的入口（Windows 分支在 Task 4 接上）：

```rust
/// 枚举已安装的第三方应用。
///
/// 每个中间状态都要能在 macOS 与 Windows 上编译过，
/// 所以非 macOS 平台先返回空列表，Task 4 再把 Windows 分支接进来。
pub fn enumerate_apps() -> Vec<AppInfo> {
    #[cfg(target_os = "macos")]
    {
        macos::enumerate()
    }
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
}
```

`- [ ] **Step 6: 接上探查结果的「删 / 不删」分流**`

`Containers` 只探不删，所以 `plan_residue` 必须过滤掉它。在 `apps.rs` 的顶层加：

```rust
/// 算出某个应用的残留清单（只含要删除的，不含只探不删的 Containers）。
pub fn plan_residue(app: &AppInfo, all_apps: &[AppInfo]) -> Vec<ResidueHit> {
    #[cfg(target_os = "macos")]
    {
        macos::probe_residue(app, all_apps)
            .into_iter()
            .filter(|hit| {
                // Containers 只探不删。
                !hit.path
                    .components()
                    .any(|part| part.as_os_str() == "Containers")
            })
            .collect()
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, all_apps);
        Vec::new()
    }
}
```

`- [ ] **Step 7: 运行测试与编译检查**`

Run: `cargo fmt && cargo test -p inkbird 2>&1 | tail -5` && `cargo clippy -p inkbird --all-targets 2>&1 | grep -E "^(warning|error)" | head -10`
Expected: 测试全过，clippy 无告警。

`- [ ] **Step 8: 手工验证枚举结果**`

写一个临时的一次性检查（**用完即删，不进仓库**）：

```bash
cd /Users/lishiguang/aiworkspace/Ki6
mkdir -p src-tauri/examples
cat > src-tauri/examples/probe_apps.rs <<'EOF'
fn main() {
    let apps = inkbird_lib::core::apps::enumerate_apps();
    println!("total: {}", apps.len());
    for app in apps.iter().take(8) {
        println!("  {} | {} | {}", app.bundle_id, app.display_name, app.version);
    }
}
EOF
cargo run -p inkbird --example probe_apps 2>&1 | tail -12
rm -f src-tauri/examples/probe_apps.rs
```

Expected: 打印出约 85 个应用，含 `com.google.Chrome | Google Chrome | 149.0.7827.155`，
且**不含** `com.apple.Safari` 等 Apple 自带件。

`- [ ] **Step 9: 提交**`

```bash
git add src-tauri/src/core/apps.rs
git commit -m "feat(core): macOS 应用枚举与残留探查

扫 /Applications 与 ~/Applications 的顶层 .app，用 plutil 读 Info.plist，
排除 com.apple.* 的 Apple 自带件。残留探查覆盖 7 处要删的目录，
Containers 只探不删。

AI-Coding: true
AI-Tool: TophantAI"
```

---

### Task 3: LaunchAgent 归属判定与卸载计划

**Files:**
- Modify: `src-tauri/src/core/apps.rs`

**Interfaces:**
- Consumes: Task 1 的 `AppInfo`、`UninstallPlan`、`launch_agent_matches`；Task 2 的 `plan_residue`
- Produces:
  - `pub fn plan_launch_agents(app: &AppInfo, all_apps: &[AppInfo]) -> Vec<PathBuf>`
  - `pub fn plan_uninstall(app: &AppInfo, all_apps: &[AppInfo]) -> UninstallPlan`
  - `pub fn bootout_launch_agent(label: &str) -> bool`

**背景与要点：**

LaunchAgent 的**前缀匹配天然有歧义** —— `com.google.GoogleUpdater.wake` 既可能匹配
`com.google.GoogleUpdater` 也可能匹配 `com.google`。规则是**取最长匹配**；
若两个不同应用的 bundle id 都能匹配同一个 Label（互为前缀），该 Label **不归属任何应用**，
宁可漏清也不能卸掉别人的后台项。

`- [ ] **Step 1: 写失败的测试**`

追加到 `apps.rs` 的 `tests` 模块：

```rust
    #[test]
    fn longest_bundle_id_wins_when_labels_are_ambiguous() {
        let short = app("com.google", "Short");
        let long = app("com.google.GoogleUpdater", "Google Updater");
        let all = vec![short.clone(), long.clone()];

        // Label 同时能被两个 bundle id 前缀命中 → 不归属任何应用
        let hits = resolve_launch_agents(
            &[LaunchAgentInfo {
                label: "com.google.GoogleUpdater.wake".to_string(),
                program_args: vec![],
                path: PathBuf::from("/Users/x/Library/LaunchAgents/com.google.GoogleUpdater.wake.plist"),
            }],
            &all,
        );

        assert!(hits.is_empty());
    }

    #[test]
    fn launch_agent_belonging_to_one_app_is_found() {
        let alfred = app("com.runningwithcrayons.Alfred", "Alfred");
        let all = vec![alfred.clone()];

        let hits = resolve_launch_agents(
            &[LaunchAgentInfo {
                label: "com.runningwithcrayons.Alfred.helper".to_string(),
                program_args: vec![],
                path: PathBuf::from("/Users/x/Library/LaunchAgents/com.runningwithcrayons.Alfred.helper.plist"),
            }],
            &all,
        );

        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].label, "com.runningwithcrayons.Alfred.helper");
    }

    #[test]
    fn launch_agent_program_args_must_reference_the_app_path() {
        // 展示名带版本号 —— `app()` 拼出的路径是 `/Applications/Alfred 5.app`，
        // 下面的参数必须引用同一个路径才算是命中。
        let alfred = app("com.runningwithcrayons.Alfred", "Alfred 5");
        let all = vec![alfred.clone()];

        // 参数里没引用应用路径 → 不算命中
        let hits = resolve_launch_agents(
            &[LaunchAgentInfo {
                label: "com.runningwithcrayons.Alfred.helper".to_string(),
                program_args: vec!["/usr/bin/true".to_string()],
                path: PathBuf::from("/tmp/x.plist"),
            }],
            &all,
        );
        assert!(hits.is_empty());

        // 参数里引用了应用路径 → 命中
        let hits = resolve_launch_agents(
            &[LaunchAgentInfo {
                label: "com.runningwithcrayons.Alfred.helper".to_string(),
                program_args: vec![
                    "/Applications/Alfred 5.app/Contents/MacOS/Alfred".to_string(),
                ],
                path: PathBuf::from("/tmp/x.plist"),
            }],
            &all,
        );
        assert_eq!(hits.len(), 1);
    }

    #[test]
    fn uninstall_plan_separates_trash_from_permanent_delete() {
        let alfred = app("com.runningwithcrayons.Alfred", "Alfred");
        let all = vec![alfred.clone()];

        let plan = plan_uninstall(&alfred, &all);

        // .app 进废纸篓
        assert_eq!(plan.trash_paths.len(), 1);
        assert!(plan.trash_paths[0].to_string_lossy().ends_with(".app"));
    }
```

`- [ ] **Step 2: 运行测试确认失败**`

Run: `cargo test -p inkbird core::apps::tests 2>&1 | tail -20`
Expected: FAIL —— `resolve_launch_agents`、`LaunchAgentInfo` 未定义。

`- [ ] **Step 3: 实现 LaunchAgent 判定**`

在 `apps.rs` 的 `core` 层加：

```rust
/// 一个后台项（LaunchAgent）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchAgentInfo {
    /// plist 的 Label 字段。
    pub label: String,
    /// plist 的 ProgramArguments。
    pub program_args: Vec<String>,
    /// plist 文件路径。
    pub path: PathBuf,
}

/// 判定每个后台项归属哪个应用。
///
/// 前缀匹配天然有歧义：`com.google.GoogleUpdater.wake` 既可能匹配
/// `com.google.GoogleUpdater` 也可能匹配 `com.google`。规则是**取最长匹配**；
/// 若两个不同应用的 bundle id 都能匹配上（互为前缀），该后台项
/// **不归属任何应用** —— 宁可漏清也不能卸掉别人的后台项。
pub fn resolve_launch_agents(
    agents: &[LaunchAgentInfo],
    all_apps: &[AppInfo],
) -> Vec<LaunchAgentInfo> {
    let mut resolved = Vec::new();
    for agent in agents {
        // 找出所有能匹配的应用。
        let mut candidates: Vec<&AppInfo> = all_apps
            .iter()
            .filter(|app| launch_agent_matches(&agent.label, &agent.program_args, app))
            .collect();

        if candidates.len() != 1 {
            // 0 个 = 不属于任何应用；>1 个 = 归属歧义 → 都不动它。
            continue;
        }

        // 取最长匹配：bundle id 越长越具体。
        candidates.sort_by_key(|app| std::cmp::Reverse(app.bundle_id.len()));
        let best = candidates[0];

        // 若另一个应用的 bundle id 也能匹配（互为前缀），视为歧义。
        let ambiguous = candidates.iter().any(|other| {
            other.bundle_id.len() > best.bundle_id.len()
                && launch_agent_matches(&agent.label, &agent.program_args, other)
        });
        if ambiguous {
            continue;
        }

        resolved.push(agent.clone());
    }
    resolved
}
```

`- [ ] **Step 4: 实现卸载计划与 bootout**`

```rust
/// 算出卸载某个应用要做的全部事情。
///
/// `preview_uninstall` 与 `uninstall_app` 都调它 —— 删除路径的计算只有一份实现，
/// 所以弹窗显示的和实际删的必然一致。
pub fn plan_uninstall(app: &AppInfo, all_apps: &[AppInfo]) -> UninstallPlan {
    let mut plan = UninstallPlan::default();

    // .app 本体进废纸篓（可还原）。
    if !app.app_path.is_empty() {
        plan.trash_paths.push(PathBuf::from(&app.app_path));
    }

    // 残留永久删除。
    for hit in plan_residue(app, all_apps) {
        plan.delete_paths.push(hit.path);
    }

    // 后台项要卸。
    #[cfg(target_os = "macos")]
    {
        plan.launch_agents = plan_launch_agents(app, all_apps);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, all_apps);
    }

    plan
}

/// 找出属于某个应用的后台项 plist。
#[cfg(target_os = "macos")]
pub fn plan_launch_agents(app: &AppInfo, all_apps: &[AppInfo]) -> Vec<PathBuf> {
    let agents = macos::read_launch_agents();
    resolve_launch_agents(&agents, all_apps)
        .into_iter()
        .filter(|agent| launch_agent_matches(&agent.label, &agent.program_args, app))
        .map(|agent| agent.path)
        .collect()
}

/// 卸载后台项：先 `launchctl bootout` 停掉已加载的作业，再删 plist。
///
/// 只删 plist 不会停止已加载的作业，重启后 launchd 仍会拉起它，留下幽灵进程。
#[cfg(target_os = "macos")]
pub fn bootout_launch_agent(label: &str) -> bool {
    std::process::Command::new("/bin/launchctl")
        .args(["bootout", &format!("gui/{}/{}", current_uid(), label)])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

/// 当前用户的 uid（launchctl 的 `gui/<uid>/` 域要用）。
#[cfg(target_os = "macos")]
fn current_uid() -> u32 {
    // SAFETY: getuid() 不会失败，也没有内存安全风险。
    unsafe { libc_getuid() }
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    #[link_name = "getuid"]
    fn libc_getuid() -> u32;
}
```

`- [ ] **Step 5: 实现 macOS 卸载执行**`

在 `apps.rs` 里加（**只在 macOS 上编译** —— Windows 走 `execute_uninstall` 的另一分支）：

```rust
/// 执行 macOS 侧的卸载：停后台项 → `.app` 进废纸篓 → 清残留。
///
/// 三条铁律：
/// 1. **`.app` 没进废纸篓 → 残留一律不删** —— 否则会出现「应用还在，但配置没了」，
///    用户没法再启动它却丢了配置；
/// 2. **每一步独立捕获错误**，最后汇总，不是一刀切；
/// 3. **后台项先 bootout 再删 plist** —— 只删 plist 不会停掉已加载的作业，
///    重启后 launchd 仍会拉起它。
#[cfg(target_os = "macos")]
pub fn execute_macos_uninstall(plan: &UninstallPlan) -> UninstallOutcome {
    let mut outcome = UninstallOutcome {
        success: true,
        trashed: Vec::new(),
        deleted: Vec::new(),
        failed: Vec::new(),
    };

    // 后台项：先 bootout 再删 plist。
    for plist in &plan.launch_agents {
        let label = plist
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default();
        if !bootout_launch_agent(label) {
            outcome.success = false;
            outcome.failed.push(FailedEntry {
                path: plist.to_string_lossy().to_string(),
                reason: "停止后台项失败，该后台项可能仍在运行".to_string(),
            });
        }
    }

    // .app 移入废纸篓（可还原）。
    let mut app_trashed = true;
    for path in &plan.trash_paths {
        match trash::delete(path) {
            Ok(()) => outcome.trashed.push(path.to_string_lossy().to_string()),
            Err(err) => {
                app_trashed = false;
                outcome.success = false;
                outcome.failed.push(FailedEntry {
                    path: path.to_string_lossy().to_string(),
                    reason: format!("移入废纸篓失败: {err}"),
                });
            }
        }
    }

    // 铁律 1：.app 没进废纸篓 → 残留一律不删。
    // 此时 success 已在上面的失败分支置为 false。
    if app_trashed {
        for path in &plan.delete_paths {
            let removed = if path.is_dir() {
                std::fs::remove_dir_all(path)
            } else {
                std::fs::remove_file(path)
            };
            match removed {
                Ok(()) => outcome.deleted.push(path.to_string_lossy().to_string()),
                Err(err) => {
                    outcome.success = false;
                    outcome.failed.push(FailedEntry {
                        path: path.to_string_lossy().to_string(),
                        reason: format!("删除失败: {err}"),
                    });
                }
            }
        }
    } else {
        for path in &plan.delete_paths {
            outcome.failed.push(FailedEntry {
                path: path.to_string_lossy().to_string(),
                reason: "应用未能移入废纸篓，残留未删除".to_string(),
            });
        }
    }

    outcome
}
```

> `trash` crate 是既有依赖（`src-tauri/Cargo.toml` 里已有 `trash = "5.4"`），
> `trash::delete()` 支持目录 —— `.app` 就是目录。

`- [ ] **Step 6: 在 macos 子模块里实现 LaunchAgent 读取**`

在 `macos` 子模块里加：

```rust
    /// 读取 `~/Library/LaunchAgents` 下的所有后台项。
    pub fn read_launch_agents() -> Vec<super::LaunchAgentInfo> {
        let Some(home) = dirs::home_dir() else {
            return Vec::new();
        };
        let dir = home.join("Library/LaunchAgents");
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return Vec::new();
        };

        let mut agents = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("plist") {
                continue;
            }
            let Some(agent) = read_launch_agent(&path) else {
                continue;
            };
            agents.push(agent);
        }
        agents
    }

    /// 读单个 LaunchAgent plist 的 Label 与 ProgramArguments。
    fn read_launch_agent(path: &Path) -> Option<super::LaunchAgentInfo> {
        let output = Command::new("/usr/bin/plutil")
            .args(["-convert", "json", "-o", "-"])
            .arg(path)
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;

        let label = json.get("Label").and_then(|v| v.as_str())?.to_string();
        let program_args = json
            .get("ProgramArguments")
            .and_then(|v| v.as_array())
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();

        Some(super::LaunchAgentInfo {
            label,
            program_args,
            path: path.to_path_buf(),
        })
    }
```

`- [ ] **Step 7: 运行测试确认通过**`

Run: `cargo fmt && cargo test -p inkbird 2>&1 | tail -5` && `cargo clippy -p inkbird --all-targets 2>&1 | grep -E "^(warning|error)" | head`
Expected: 全过、无告警。

`- [ ] **Step 8: 提交**`

```bash
git add src-tauri/src/core/apps.rs
git commit -m "feat(core): LaunchAgent 归属判定与卸载计划

前缀匹配有歧义时取最长匹配；两个应用的 bundle id 都能匹配同一 Label
（互为前缀）时该后台项不归属任何应用，不动它。

AI-Coding: true
AI-Tool: TophantAI"
```

---

### Task 4: Windows backend

**Files:**
- Modify: `src-tauri/src/core/apps.rs`

**Interfaces:**
- Consumes: Task 1 的 `AppInfo`、`UninstallOutcome`、`FailedEntry`；Task 3 的 `plan_uninstall`、`execute_macos_uninstall`
- Produces:
  - `pub fn parse_windows_uninstall_json(json: &str) -> Result<Vec<AppInfo>, String>` —— 纯函数，任何平台可测
  - `pub fn extract_msi_product_code(uninstall_string: &str) -> Option<String>` —— 纯函数
  - `pub fn split_uninstall_command(uninstall_string: &str) -> Option<(String, Vec<String>)>` —— 纯函数
  - `pub fn quote_powershell_literal(value: &str) -> String` —— 纯函数
  - `#[cfg(target_os = "windows")] pub fn execute_windows_uninstall(app: &AppInfo) -> Result<(), String>`
  - `pub fn execute_uninstall(app: &AppInfo, all_apps: &[AppInfo]) -> UninstallOutcome` —— 平台分派入口

**背景与要点：**

Windows 的已安装应用在注册表 `Uninstall` 键里，**没有 `.app` 目录这回事**，
所以残留探查不适用 —— Windows 由官方卸载器负责清理。

**枚举用 PowerShell 而不是 `reg.exe`**：`reg.exe /s /v` 的输出是扁平文本、
靠空行分段，解析脆弱（值含制表符或路径含空格时尤其糟）。PowerShell 的
`Get-ItemProperty` 直接给结构化对象，`ConvertTo-Json` 后用已有的 `serde_json` 解析。

**排除 `SystemComponent = 1`** 与**空 `DisplayName`** —— 前者是系统组件（运行库、更新器），
后者是残缺的注册表项。

**Windows 上不自研删除逻辑**：自己算「该删哪些文件」必然漏删或误删，
官方卸载器知道该删什么、该留什么（注册表项、共享运行库、驱动都要挑着处理）。
所以 Windows 侧的卸载 = **找到 `UninstallString` 并执行它**。

**不主动提权**：卸载器自己会弹 UAC，我们不替用户点「是」。

`- [ ] **Step 1: 写纯解析函数的测试**`

**关键设计取舍**：把「解析」与「执行」彻底分开。枚举结果是 PowerShell 的 JSON，
解析成 `Vec<AppInfo>` 是**纯函数**，可以在 macOS 上用真实抓取的 JSON 样本单测 ——
逻辑正确性不依赖 Windows 机器。卸载命令的拆分同样是纯函数，照样可以在 macOS 上测。

追加到 `apps.rs` 的 `tests` 模块：

```rust
    #[test]
    fn windows_uninstall_json_is_parsed() {
        let json = r#"[
          {
            "DisplayName": "Google Chrome",
            "DisplayVersion": "149.0.7827.155",
            "Publisher": "Google LLC",
            "UninstallString": "\"C:\\Program Files\\Google\\Chrome\\Application\\installer.exe\" --uninstall",
            "InstallLocation": "C:\\Program Files\\Google\\Chrome\\Application"
          },
          {
            "DisplayName": "7-Zip 23.01 (x64)",
            "DisplayVersion": "23.01",
            "UninstallString": "MsiExec.exe /X{23170F69-40C1-278A-1000-000100000000}"
          }
        ]"#;

        let apps = parse_windows_uninstall_json(json).expect("应能解析");

        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].bundle_id, "Google Chrome");
        assert_eq!(apps[0].display_name, "Google Chrome");
        assert_eq!(apps[0].version, "149.0.7827.155");
        assert_eq!(apps[1].version, "23.01");
    }

    #[test]
    fn windows_entries_without_display_name_are_dropped() {
        let json = r#"[ { "UninstallString": "MsiExec.exe /X{abc}" } ]"#;
        assert!(parse_windows_uninstall_json(json).unwrap().is_empty());
    }

    #[test]
    fn msi_product_code_is_extracted_from_uninstall_string() {
        assert_eq!(
            extract_msi_product_code("MsiExec.exe /X{23170F69-40C1-278A-1000-000100000000}"),
            Some("23170F69-40C1-278A-1000-000100000000".to_string())
        );
        // 大小写不同也能认出来
        assert_eq!(
            extract_msi_product_code("msiexec.exe /x{ABC}"),
            Some("ABC".to_string())
        );
        // 不是 MSI 安装 → None
        assert_eq!(
            extract_msi_product_code("\"C:\\Program Files\\App\\uninstall.exe\" /S"),
            None
        );
    }

    #[test]
    fn uninstall_command_is_split_into_program_and_args() {
        // 带引号的路径：引号里的空格不能被切开
        let (program, args) =
            split_uninstall_command("\"C:\\Program Files\\App\\uninstall.exe\" /S /D=0")
                .expect("应能拆分");
        assert_eq!(program, "C:\\Program Files\\App\\uninstall.exe");
        assert_eq!(args, vec!["/S".to_string(), "/D=0".to_string()]);

        // 不带引号
        let (program, args) =
            split_uninstall_command("C:\\Temp\\uninstall.exe").expect("应能拆分");
        assert_eq!(program, "C:\\Temp\\uninstall.exe");
        assert!(args.is_empty());

        // 空串 → None
        assert!(split_uninstall_command("   ").is_none());
    }

    #[test]
    fn powershell_literal_is_quoted_and_escaped() {
        assert_eq!(quote_powershell_literal("Bob's App"), "'Bob''s App'");
        assert_eq!(quote_powershell_literal("普通应用"), "'普通应用'");
    }
```

`- [ ] **Step 2: 运行测试确认失败**`

Run: `cargo test -p inkbird core::apps::tests 2>&1 | tail -20`
Expected: FAIL —— `parse_windows_uninstall_json`、`extract_msi_product_code`、
`split_uninstall_command`、`quote_powershell_literal` 均未定义。

`- [ ] **Step 3: 实现纯解析函数**`

在 `apps.rs` 的顶层加（**不加 cfg 门控** —— 纯函数在任何平台都能测）：

```rust
/// 解析 PowerShell `Get-ItemProperty` 导出的 JSON。
///
/// 这是**纯函数**：输入 JSON 文本、输出 `Vec<AppInfo>`。
/// 把解析与执行分开，才能在没有 Windows 机器的情况下用真实样本单测。
///
/// 缺 `DisplayName` 的条目会被丢弃 —— 那是残缺的注册表项。
pub fn parse_windows_uninstall_json(json: &str) -> Result<Vec<AppInfo>, String> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|err| format!("解析注册表输出失败: {err}"))?;

    // PowerShell 单个对象时输出的是对象而非数组。
    let items = match value {
        serde_json::Value::Array(items) => items,
        serde_json::Value::Object(_) => vec![value],
        _ => return Ok(Vec::new()),
    };

    let mut apps = Vec::new();
    for item in items {
        let get = |key: &str| -> Option<&str> {
            item.get(key).and_then(|value| value.as_str())
        };

        let Some(display_name) = get("DisplayName").filter(|name| !name.is_empty()) else {
            continue;
        };
        // SystemComponent = 1 是系统组件（运行库、更新器），不进列表。
        if item.get("SystemComponent").and_then(|v| v.as_i64()) == Some(1) {
            continue;
        }

        apps.push(AppInfo {
            // Windows 没有 bundle id 概念，用展示名代替。
            bundle_id: display_name.to_string(),
            display_name: display_name.to_string(),
            version: get("DisplayVersion").unwrap_or_default().to_string(),
            app_path: get("InstallLocation").unwrap_or_default().to_string(),
            size_bytes: 0,
        });
    }
    Ok(apps)
}

/// 从卸载命令里抽出 MSI 产品码。
///
/// Windows Installer 应用的 `UninstallString` 形如
/// `MsiExec.exe /X{23170F69-40C1-278A-1000-000100000000}`。
/// 抽出来是为了改用 `msiexec /x{GUID}` 走标准卸载流程。
pub fn extract_msi_product_code(uninstall_string: &str) -> Option<String> {
    let lower = uninstall_string.to_ascii_lowercase();
    if !lower.contains("msiexec") {
        return None;
    }
    // to_ascii_lowercase 不改变字节长度，所以下标在原串里同样有效。
    let start = lower.find("/x{")? + 3;
    let rest = &uninstall_string[start..];
    let end = rest.find('}')?;
    let code = rest[..end].trim().to_string();
    if code.is_empty() {
        return None;
    }
    Some(code)
}

/// 把卸载命令拆成「程序 + 参数」。
///
/// 注册表里的 `UninstallString` 有两种形态：
/// - `"C:\Program Files\App\uninstall.exe" /S`（路径带引号）
/// - `C:\Temp\uninstall.exe`（路径不带引号）
///
/// 引号里的空格不能被切开 —— 必须先找引号的闭合位置。
pub fn split_uninstall_command(uninstall_string: &str) -> Option<(String, Vec<String>)> {
    let trimmed = uninstall_string.trim();
    if trimmed.is_empty() {
        return None;
    }

    let (program, rest) = match trimmed.strip_prefix('"') {
        Some(stripped) => {
            let end = stripped.find('"')?;
            (&stripped[..end], &stripped[end + 1..])
        }
        None => {
            let end = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
            (&trimmed[..end], &trimmed[end..])
        }
    };

    let program = program.trim().to_string();
    if program.is_empty() {
        return None;
    }

    let args = rest
        .split_whitespace()
        .map(|arg| arg.trim_matches('"').to_string())
        .filter(|arg| !arg.is_empty())
        .collect();

    Some((program, args))
}

/// 把字符串安全地嵌进 PowerShell 脚本的单引号字面量。
///
/// 应用名来自注册表，是**外部数据** —— 直接拼进脚本等于留了个命令注入的口子。
/// PowerShell 单引号字面量里唯一的转义是把 `'` 写成 `''`。
pub fn quote_powershell_literal(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}
```

`- [ ] **Step 4: 运行测试确认通过**`

Run: `cargo test -p inkbird core::apps::tests 2>&1 | tail -5`
Expected: PASS。

`- [ ] **Step 5: 实现 Windows backend**`

在 `apps.rs` 里加 Windows 专用的 `windows` 子模块：

```rust
/// Windows 实现：读注册表 Uninstall 键 + 调官方卸载器。
#[cfg(target_os = "windows")]
mod windows {
    use std::process::Command;

    use super::{
        extract_msi_product_code, parse_windows_uninstall_json, quote_powershell_literal,
        split_uninstall_command, AppInfo,
    };

    /// 要扫描的注册表根。
    ///
    /// 三个根覆盖 64 位系统上的 32 位应用（WOW6432Node）与两个安装范围
    /// （机器级 HKLM / 用户级 HKCU）。
    const UNINSTALL_ROOTS: &[&str] = &[
        r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*",
        r"HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*",
        r"HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*",
    ];

    /// 拼出 PowerShell 的 `$paths` 数组字面量。
    ///
    /// 枚举与查卸载命令两处都要用同一组根，所以从常量拼，
    /// 免得改了一处漏了另一处。
    fn roots_literal() -> String {
        UNINSTALL_ROOTS
            .iter()
            .map(|root| format!("  '{root}'"))
            .collect::<Vec<_>>()
            .join(",\n")
    }

    /// 枚举已安装应用的脚本。
    ///
    /// `SystemComponent = 1` 的条目是系统组件，排除。
    fn enum_script() -> String {
        format!(
            r#"
$paths = @(
{roots}
)
Get-ItemProperty $paths -ErrorAction SilentlyContinue |
  Where-Object {{ $_.DisplayName -and $_.SystemComponent -ne 1 }} |
  Select-Object DisplayName, DisplayVersion, Publisher, UninstallString, InstallLocation |
  ConvertTo-Json -Compress
"#,
            roots = roots_literal()
        )
    }

    /// 枚举已安装的第三方应用。
    pub fn enumerate() -> Vec<AppInfo> {
        let script = enum_script();
        let output = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script.as_str()])
            .output();
        let Ok(output) = output else {
            return Vec::new();
        };
        if !output.status.success() {
            return Vec::new();
        }
        let json = String::from_utf8_lossy(&output.stdout);
        let mut apps = parse_windows_uninstall_json(&json).unwrap_or_default();
        apps.sort_by(|a, b| a.display_name.cmp(&b.display_name));
        apps
    }

    /// 查某个应用的卸载命令。
    ///
    /// 应用名来自注册表，是外部数据 —— 必须用单引号字面量安全嵌进脚本。
    fn lookup_uninstall_string(display_name: &str) -> Option<String> {
        let script = format!(
            r#"
$paths = @(
{roots}
)
$name = {name}
Get-ItemProperty $paths -ErrorAction SilentlyContinue |
  Where-Object {{ $_.DisplayName -eq $name }} |
  Select-Object -First 1 -ExpandProperty UninstallString
"#,
            roots = roots_literal(),
            name = quote_powershell_literal(display_name)
        );

        let output = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    }

    /// 启动官方卸载器。
    ///
    /// **不主动提权**：卸载器自己会弹 UAC，替用户点「是」不如让用户自己决定。
    /// 用 `spawn` 而不是 `wait` —— 卸载器有自己的窗口，界面不该被它卡住。
    fn run_uninstaller(uninstall_string: &str) -> Result<(), String> {
        if let Some(code) = extract_msi_product_code(uninstall_string) {
            return Command::new("msiexec.exe")
                .args(["/x", &code])
                .spawn()
                .map(|_| ())
                .map_err(|err| format!("启动 msiexec 失败: {err}"));
        }

        let (program, args) = split_uninstall_command(uninstall_string)
            .ok_or_else(|| "卸载命令无法解析".to_string())?;
        Command::new(&program)
            .args(&args)
            .spawn()
            .map(|_| ())
            .map_err(|err| format!("启动卸载程序失败: {err}"))
    }

    /// 执行卸载：找到该应用的卸载器并启动它。
    pub fn uninstall(app: &AppInfo) -> Result<(), String> {
        let uninstall_string = lookup_uninstall_string(&app.display_name)
            .ok_or_else(|| format!("未找到 {} 的卸载程序", app.display_name))?;
        run_uninstaller(&uninstall_string)
    }
}
```

`- [ ] **Step 6: 让顶层函数按平台分派**`

把 Task 2 写的 `enumerate_apps` 换成**完整的两端分派版**（补上 Windows 分支），
`plan_residue` 同样改成平台分派：

```rust
/// 枚举已安装的第三方应用（按平台分派）。
pub fn enumerate_apps() -> Vec<AppInfo> {
    #[cfg(target_os = "macos")]
    {
        macos::enumerate()
    }
    #[cfg(target_os = "windows")]
    {
        windows::enumerate()
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Vec::new()
    }
}
```

`plan_residue` 在 Windows 上恒返回空（Windows 无残留探查，由官方卸载器负责）：

```rust
/// 算出某个应用的残留清单。
///
/// Windows 上恒为空 —— 残留由官方卸载器负责清理。
pub fn plan_residue(app: &AppInfo, all_apps: &[AppInfo]) -> Vec<ResidueHit> {
    #[cfg(target_os = "macos")]
    {
        macos::probe_residue(app, all_apps)
            .into_iter()
            .filter(|hit| {
                !hit.path
                    .components()
                    .any(|part| part.as_os_str() == "Containers")
            })
            .collect()
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, all_apps);
        Vec::new()
    }
}
```

再在 `apps.rs` 顶层加**卸载执行入口** —— 这是命令层唯一调用的东西，
命令层因此完全不需要写平台判断：

```rust
/// 在 Windows 上执行卸载：启动该应用自带的官方卸载器。
///
/// **不自己删文件** —— 官方卸载器知道该删什么、该留什么
/// （注册表项、共享运行库、驱动都要挑着处理），自研删除逻辑只会漏删或误删。
///
/// **不主动提权** —— 卸载器自己会弹 UAC，我们不替用户点「是」。
#[cfg(target_os = "windows")]
pub fn execute_windows_uninstall(app: &AppInfo) -> Result<(), String> {
    windows::uninstall(app)
}

/// 执行卸载（平台分派）。
///
/// macOS 自己移入废纸篓并清残留；Windows 交给官方卸载器。
/// 两条路径共用 `plan_uninstall()` 算出的同一份计划，所以
/// 预览弹窗里列的路径与实际动的路径必然一致。
pub fn execute_uninstall(app: &AppInfo, all_apps: &[AppInfo]) -> UninstallOutcome {
    let plan = plan_uninstall(app, all_apps);

    // macOS：按计划自己删。
    #[cfg(target_os = "macos")]
    let outcome = execute_macos_uninstall(&plan);

    // Windows：计划里没有待删路径（残留由官方卸载器负责），
    // 但计划照样算出来，保证与预览弹窗看到的是同一份。
    #[cfg(target_os = "windows")]
    let outcome = {
        debug_assert!(plan.trash_paths.is_empty() && plan.delete_paths.is_empty());
        match execute_windows_uninstall(app) {
            Ok(()) => UninstallOutcome {
                success: true,
                trashed: Vec::new(),
                deleted: Vec::new(),
                failed: Vec::new(),
            },
            Err(reason) => UninstallOutcome {
                success: false,
                trashed: Vec::new(),
                deleted: Vec::new(),
                failed: vec![FailedEntry {
                    path: app.app_path.clone(),
                    reason,
                }],
            },
        }
    };

    // 其他平台：不支持。
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let outcome = UninstallOutcome {
        success: false,
        trashed: Vec::new(),
        deleted: Vec::new(),
        failed: vec![FailedEntry {
            path: app.app_path.clone(),
            reason: "当前平台不支持卸载".to_string(),
        }],
    };

    outcome
}
```

> `#[cfg]` 加在 `let` 语句上（不是表达式上）—— 属性只允许出现在语句位置，
> 写成尾表达式会报 `attributes on expressions are experimental`。

`- [ ] **Step 7: Windows 交叉编译检查**`

Run: `cargo fmt && export PATH="/opt/homebrew/opt/llvm/bin:$PATH" && cargo check --target x86_64-pc-windows-msvc --all-targets 2>&1 | tail -5`
Expected: `Finished` 且 **0 error**。

`- [ ] **Step 8: 提交**`

```bash
git add src-tauri/src/core/apps.rs
git commit -m "feat(core): Windows 应用枚举与官方卸载器调用

用 PowerShell Get-ItemProperty 导出 JSON，再由纯函数解析 ——
解析与执行分离，没有 Windows 机器也能用真实样本单测解析逻辑。

卸载不自己删文件，改为执行注册表里的 UninstallString；
应用名进脚本前做单引号转义，不给命令注入留口子。

AI-Coding: true
AI-Tool: TophantAI"
```

---

### Task 5: 命令门面与 DTO

**Files:**
- Modify: `src-tauri/src/commands/dto.rs`
- Modify: `src-tauri/src/commands/mod.rs`
- Create: `src-tauri/src/commands/apps.rs`

**Interfaces:**
- Consumes: Task 2/4 的 `enumerate_apps`；Task 3 的 `plan_uninstall`；Task 4 的 `execute_uninstall`
- Produces:
  - `dto::AppRow { bundle_id, display_name, version, app_path, size_text, size_bytes, is_running }`
  - `dto::UninstallPreview { display_name, version, trash_paths, delete_paths, launch_agents, is_running, delegated }`
  - `dto::UninstallResult { success, trashed, deleted, failed }`
  - `dto::FailedItem { path, reason }`
  - `ContextTarget::App { bundle_id, display_name, app_path }`
  - `commands::apps::list_apps() -> Result<Vec<AppRow>, String>`
  - `commands::apps::preview_uninstall(bundle_id, display_name, app_path) -> Result<UninstallPreview, String>`
  - `commands::apps::uninstall_app(bundle_id, display_name, app_path) -> Result<UninstallResult, String>`

**背景与要点：**

三条命令里 `list_apps` 与 `preview_uninstall` 会做大量 I/O（枚举 85 个应用要读 85 个 plist，
探查残留约 1400 次 `stat`），**必须异步**（`async fn` + `tauri::async_runtime::spawn_blocking`），
否则点「卸载」会卡住界面。

`ContextTarget` 加 `App` 变体时**必须带 `rename_all_fields`**（serde 1.0.217+），
否则反序列化失败、右键菜单永远弹不出来 —— 现有 `dto.rs` 里已有这条警告注释。

`- [ ] **Step 1: 写 DTO**`

在 `src-tauri/src/commands/dto.rs` 里加：

```rust
/// 应用列表的一行。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppRow {
    /// bundle id（Windows 上退化为展示名）。
    pub bundle_id: String,
    /// 展示名称。
    pub display_name: String,
    /// 版本号。
    pub version: String,
    /// 应用路径。
    pub app_path: String,
    /// 人类可读大小。
    pub size_text: String,
    /// 字节数。Windows 上恒为 0（注册表不提供体积）。
    pub size_bytes: i64,
    /// 是否正在运行。
    pub is_running: bool,
}

/// 卸载预览：只描述「将要发生什么」，不含任何副作用。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallPreview {
    /// 应用名。
    pub display_name: String,
    /// 版本号。
    pub version: String,
    /// 将移入废纸篓的路径。
    pub trash_paths: Vec<String>,
    /// 将永久删除的路径。
    pub delete_paths: Vec<String>,
    /// 将卸载的后台项 plist 路径。
    pub launch_agents: Vec<String>,
    /// 应用是否正在运行。
    pub is_running: bool,
    /// 是否由系统卸载器执行（Windows 为 true）。
    ///
    /// 前端据此显示「将启动该应用自带的卸载程序」而不是路径清单 ——
    /// 两端差异的唯一开关，前端不需要写平台判断。
    pub delegated: bool,
}

/// 卸载失败项。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FailedItem {
    /// 出问题的路径。
    pub path: String,
    /// 失败原因。
    pub reason: String,
}

/// 卸载结果：逐项成败，不是一刀切。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallResult {
    /// 是否所有步骤都成功。
    pub success: bool,
    /// 成功移入废纸篓的路径。
    pub trashed: Vec<String>,
    /// 成功永久删除的路径。
    pub deleted: Vec<String>,
    /// 失败项。
    pub failed: Vec<FailedItem>,
}
```

并在 `ContextTarget` 枚举里加第四个变体（放在 `Clipboard` 之后）：

```rust
    /// 应用行。
    App {
        /// bundle id。
        bundle_id: String,
        /// 展示名称。
        display_name: String,
        /// 应用路径。
        app_path: String,
    },
```

`- [ ] **Step 2: 写命令门面**`

创建 `src-tauri/src/commands/apps.rs`：

```rust
//! 应用管理命令。
//!
//! 枚举与探查都要做大量 I/O（85 个应用要读 85 个 plist、探查残留约 1400 次 stat），
//! **必须异步** —— 在 Tauri 主线程上同步跑会卡住界面。

use crate::commands::dto::{AppRow, FailedItem, UninstallPreview, UninstallResult};

/// 列出已安装的第三方应用。
///
/// 不取 `State` —— 应用列表不进 `AppState`（`state.rs` 不改动），
/// 每次调用都重新枚举。
#[tauri::command]
pub async fn list_apps() -> Result<Vec<AppRow>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let apps = crate::core::apps::enumerate_apps();
        let process_paths = crate::core::apps::running_process_paths();
        Ok(apps
            .iter()
            .map(|app| {
                let is_running = crate::core::apps::is_app_running(app, &process_paths);
                AppRow {
                    bundle_id: app.bundle_id.clone(),
                    display_name: app.display_name.clone(),
                    version: app.version.clone(),
                    app_path: app.app_path.clone(),
                    size_text: format_size(app.size_bytes),
                    size_bytes: app.size_bytes,
                    is_running,
                }
            })
            .collect())
    })
    .await
    .map_err(|err| err.to_string())?
}
```

> **不引入 `use std::sync::Arc;` / `use tauri::State;`**：命令不需要 `AppState`，
> 写了就是未用导入（clippy 会报）。

`- [ ] **Step 3: 补齐 core 层的两个辅助函数**`

`commands/apps.rs` 用到两个 core 层的辅助函数，先在 `src-tauri/src/core/apps.rs` 里实现
（**插在 `#[cfg(test)] mod tests` 之前** —— 测试模块是 Task 1 建好的，
追加到它后面会触发 clippy 的 `items_after_test_module`）：

```rust
/// 取当前所有进程的可执行文件完整路径。
///
/// macOS 上 `ps -eo pid=,comm=` 的 `comm` 列**已经是完整路径**
/// （实测输出 `/Applications/Ghostty.app/Contents/MacOS/ghostty`），
/// 所以直接拿来前缀匹配就能判断应用是否在运行。
pub fn running_process_paths() -> Vec<String> {
    #[cfg(target_os = "macos")]
    {
        let output = std::process::Command::new("/bin/ps")
            .args(["-eo", "pid=,comm="])
            .output();
        let Ok(output) = output else {
            return Vec::new();
        };
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| {
                // 每行是「  <pid> <comm>」，comm 可能含空格。
                let trimmed = line.trim_start();
                let mut parts = trimmed.splitn(2, char::is_whitespace);
                let _pid = parts.next()?;
                parts.next().map(|path| path.trim().to_string())
            })
            .collect()
    }
    #[cfg(target_os = "windows")]
    {
        // Windows 用 sysinfo 取进程的可执行路径。
        // 用法与 `core/process.rs` 的 Windows 实现一致：
        // `exe` 的默认刷新策略是 `UpdateKind::Never`，不显式打开就永远拿不到完整路径。
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

        let mut system = System::new();
        let kind = ProcessRefreshKind::default().with_exe(UpdateKind::OnlyIfNotSet);
        system.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);

        system
            .processes()
            .values()
            .filter_map(|process| process.exe().map(|path| path.to_string_lossy().to_string()))
            .collect()
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Vec::new()
    }
}
```

`- [ ] **Step 4: 补齐命令实现**`

继续在 `commands/apps.rs` 里加 `preview_uninstall`、`uninstall_app`、以及 `format_size`
（把字节数转成人类可读文本）：

```rust
/// 把字节数转成人类可读文本。
///
/// 未知大小（Windows）显示 `-`，与文件页的约定一致。
fn format_size(bytes: i64) -> String {
    if bytes <= 0 {
        return "-".to_string();
    }
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}
```

`preview_uninstall`：

```rust
/// 预览卸载：只算「将要删什么」，不做任何删除。
///
/// 与 `uninstall_app` 共用 `core::apps::plan_uninstall()` —— 删除路径的计算
/// 只有一份实现，所以弹窗显示的和实际删的必然一致。
#[tauri::command]
pub async fn preview_uninstall(
    bundle_id: String,
    display_name: String,
    app_path: String,
) -> Result<UninstallPreview, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let app = crate::core::apps::AppInfo {
            bundle_id,
            display_name: display_name.clone(),
            version: String::new(),
            app_path,
            size_bytes: 0,
        };
        let all = crate::core::apps::enumerate_apps();
        let plan = crate::core::apps::plan_uninstall(&app, &all);
        let process_paths = crate::core::apps::running_process_paths();

        Ok(UninstallPreview {
            display_name,
            version: String::new(),
            trash_paths: plan
                .trash_paths
                .iter()
                .map(|path| path.to_string_lossy().to_string())
                .collect(),
            delete_paths: plan
                .delete_paths
                .iter()
                .map(|path| path.to_string_lossy().to_string())
                .collect(),
            launch_agents: plan
                .launch_agents
                .iter()
                .map(|path| path.to_string_lossy().to_string())
                .collect(),
            is_running: crate::core::apps::is_app_running(&app, &process_paths),
            delegated: cfg!(target_os = "windows"),
        })
    })
    .await
    .map_err(|err| err.to_string())?
}
```

`uninstall_app`：真正执行卸载。

```rust
/// 卸载应用。
///
/// **铁律：应用在运行则直接失败、什么都不删** —— 删掉正在运行的应用会留下僵尸进程，
/// 而且用户可能在里面还有未保存的工作。
///
/// 真正怎么删由 `core::apps::execute_uninstall()` 决定（macOS 自己移入废纸篓并清残留，
/// Windows 交给官方卸载器），命令层不写平台判断。
#[tauri::command]
pub async fn uninstall_app(
    bundle_id: String,
    display_name: String,
    app_path: String,
) -> Result<UninstallResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let app = crate::core::apps::AppInfo {
            bundle_id,
            display_name: display_name.clone(),
            version: String::new(),
            app_path,
            size_bytes: 0,
        };
        let all = crate::core::apps::enumerate_apps();
        let process_paths = crate::core::apps::running_process_paths();

        // 铁律：正在运行就拦下，不删任何东西。
        if crate::core::apps::is_app_running(&app, &process_paths) {
            return Err(format!("{} 正在运行，请先退出该应用", app.display_name));
        }

        let outcome = crate::core::apps::execute_uninstall(&app, &all);

        Ok(UninstallResult {
            success: outcome.success,
            trashed: outcome.trashed,
            deleted: outcome.deleted,
            failed: outcome
                .failed
                .into_iter()
                .map(|entry| FailedItem {
                    path: entry.path,
                    reason: entry.reason,
                })
                .collect(),
        })
    })
    .await
    .map_err(|err| err.to_string())?
}
```

> **「运行中就拦下」这条铁律在命令层**，因为它两端一样、不需要分平台。
> 「怎么删」在 core 层分平台：macOS 的删除逻辑在 Task 3 的 `execute_macos_uninstall`，
> Windows 的官方卸载器调用在 Task 4 的 `execute_windows_uninstall`。
> 命令层因此一行平台判断都没有 —— 前端靠 `preview.delegated` 区分两端就够了。

`- [ ] **Step 5: 注册命令**`

在 `src-tauri/src/commands/mod.rs` 里加 `pub mod apps;`，
并在 `handler()` 的 `generate_handler!` 里加三项：

```rust
        apps::list_apps,
        apps::preview_uninstall,
        apps::uninstall_app,
```

`- [ ] **Step 6: 运行测试确认通过**`

Run: `cargo fmt && cargo test -p inkbird 2>&1 | tail -5` && `cargo clippy -p inkbird --all-targets 2>&1 | grep -E "^(warning|error)" | head`
Expected: 全过、无告警。

`- [ ] **Step 7: 提交**`

```bash
git add src-tauri/src/commands/apps.rs src-tauri/src/commands/dto.rs src-tauri/src/commands/mod.rs src-tauri/src/core/apps.rs
git commit -m "feat(commands): 应用列表、卸载预览与卸载命令

三条命令都异步执行 —— 枚举与残留探查要做大量 I/O，同步跑会卡住界面。

AI-Coding: true
AI-Tool: TophantAI"
```

---

### Task 6: 右键菜单与事件路由

**Files:**
- Modify: `src-tauri/src/commands/system.rs`
- Modify: `src-tauri/src/system/menu.rs`

**Interfaces:**
- Consumes: Task 5 的 `ContextTarget::App`
- Produces: 右键菜单项 `ctx.app.uninstall`；菜单事件 `app:uninstall`

**背景与要点：**

沿用既有模式：菜单项 id 形如 `ctx.process.copyPath`，点击后由
`system::menu::on_context_menu_event` 处理，目标是弹出菜单时暂存进
`AppState::pending_context` 的。

**右键菜单 → 前端的路由复用既有 `EV_MENU_ACTION`**，用 `app:uninstall` 前缀 ——
不新增事件常量（`events.rs` 不改动）。

`- [ ] **Step 1: 加菜单项**`

在 `src-tauri/src/commands/system.rs` 的 `build_context_menu` 里加分支：

```rust
        ContextTarget::App {
            display_name, ..
        } => {
            let label = i18n.tf("app.context.uninstall", &[display_name]);
            menu.append(&MenuItem::with_id(
                app,
                "ctx.app.uninstall",
                label,
                true,
                None::<&str>,
            )?)?;
        }
```

`- [ ] **Step 2: 加事件处理**`

在 `src-tauri/src/system/menu.rs` 的 `on_context_menu_event` 里加分支：

```rust
        (
            "ctx.app.uninstall",
            ContextTarget::App { .. },
        ) => {
            // 只发一个字符串：前端自己记着 `contextRow`，
            // 拿到事件后调 preview_uninstall 拿待删清单。
            let _ = app.emit(EV_MENU_ACTION, "app:uninstall");
        }
```

> **注意**：`EV_MENU_ACTION` 目前承载的是**字符串**（前端 `onEvent<string>`），
> 这里沿用字符串方案 —— 与 `Files.tsx` 的 `contextRow` 模式一致，改动最小。
> **不改成对象负载**：那要连带改 `AppShell.tsx`、`Files.tsx` 的 `onEvent` 泛型
> 与 `types.ts` 的联合类型，改动面大且与本次需求无关。

`- [ ] **Step 3: 确认编译通过**`

Run: `cargo fmt && cargo test -p inkbird 2>&1 | tail -5`
Expected: PASS。

`- [ ] **Step 4: 提交**`

```bash
git add src-tauri/src/commands/system.rs src-tauri/src/system/menu.rs
git commit -m "feat(menu): 应用行的右键菜单与事件路由

沿用既有的 EV_MENU_ACTION + 字符串前缀路由，不新增事件常量。

AI-Coding: true
AI-Tool: TophantAI"
```

---

### Task 7: 前端类型、桥接与标签页

**Files:**
- Modify: `frontend/src/lib/types.ts`
- Modify: `frontend/src/lib/bridge.ts`
- Modify: `frontend/src/app/navigation.ts`
- Modify: `frontend/src/app/AppShell.tsx`
- Modify: `frontend/src/components/Modal.tsx`（加可选 `className`，向后兼容）
- Create: `frontend/src/pages/Apps.tsx`
- Modify: `frontend/src/styles/base.css`

**Interfaces:**
- Consumes: Task 5 的三条命令
- Produces: `types.ts` 的 `AppRow` / `UninstallPreview` / `UninstallResult` / `FailedItem`；`bridge.ts` 的 `api.listApps` / `api.previewUninstall` / `api.uninstallApp`

**背景与要点：**

标签条顺序：进程 / 文件 / 剪贴板 / **应用**。应用页编号 `04`。

前端**不写平台判断** —— `UninstallPreview.delegated` 字段决定渲染路径清单还是「将启动卸载程序」。

`- [ ] **Step 1: 加 TS 类型**`

在 `frontend/src/lib/types.ts` 里加：

```ts
/** 应用列表的一行。 */
export interface AppRow {
  bundleId: string;
  displayName: string;
  version: string;
  appPath: string;
  sizeText: string;
  /** 字节数；Windows 上恒为 0。 */
  sizeBytes: number;
  isRunning: boolean;
}

/** 卸载预览。 */
export interface UninstallPreview {
  displayName: string;
  version: string;
  /** 将移入废纸篓的路径。 */
  trashPaths: string[];
  /** 将永久删除的路径。 */
  deletePaths: string[];
  /** 将卸载的后台项 plist 路径。 */
  launchAgents: string[];
  isRunning: boolean;
  /** 是否由系统卸载器执行（Windows 为 true）。 */
  delegated: boolean;
}

export interface FailedItem {
  path: string;
  reason: string;
}

/** 卸载结果。 */
export interface UninstallResult {
  success: boolean;
  trashed: string[];
  deleted: string[];
  failed: FailedItem[];
}
```

并把 `TabId` 改成：

```ts
export type TabId = 'processes' | 'files' | 'clipboard' | 'apps';
```

`- [ ] **Step 2: 加桥接层**`

在 `frontend/src/lib/bridge.ts` 的 `api` 对象里加：

```ts
  listApps: () => invoke<AppRow[]>('list_apps'),
  previewUninstall: (bundleId: string, displayName: string, appPath: string) =>
    invoke<UninstallPreview>('preview_uninstall', { bundleId, displayName, appPath }),
  uninstallApp: (bundleId: string, displayName: string, appPath: string) =>
    invoke<UninstallResult>('uninstall_app', { bundleId, displayName, appPath }),
```

并在文件顶部的 `import type` 里加上 `AppRow`、`UninstallPreview`、`UninstallResult`。

`- [ ] **Step 3: 加标签**`

`frontend/src/app/navigation.ts`：

```ts
export const TABS: TabDef[] = [
  { id: 'processes', labelKey: 'nav.process' },
  { id: 'files', labelKey: 'nav.file' },
  { id: 'clipboard', labelKey: 'nav.clipboard' },
  { id: 'apps', labelKey: 'nav.apps' },
];
```

`frontend/src/app/AppShell.tsx`：import `Apps`，在 `PAGES` 里加 `apps: Apps`，
并在 `?page=` 分支里允许 `apps`（现有代码已用 `requested in PAGES` 判断，
加进 `PAGES` 即自动生效）。

`- [ ] **Step 4: 写页面**`

创建 `frontend/src/pages/Apps.tsx`。用 `Card` + `DataTable` + `Kicker`，
沿用 `Files.tsx` 的结构（`useState` / `useEffect` / `useCallback` / `useMemo` / `useDeferredValue`）：

```tsx
import { useCallback, useDeferredValue, useEffect, useMemo, useState } from 'react';

import { Card, DataTable, Icon, Kicker, Modal, type Column } from '../components';
import { PageSearch } from '../app/PageSearch';
import { EVENT, api, onEvent } from '../lib/bridge';
import { useI18n } from '../lib/i18n';
import { nextSort, type SortState } from '../lib/sort';
import { pushToast, useAppStore } from '../lib/store';
import type { AppRow, UninstallPreview, UninstallResult } from '../lib/types';

/** 行 key：bundle id 在 macOS 上唯一，Windows 上退化为展示名，因此再拼上路径。 */
function appKey(row: AppRow): string {
  return `${row.bundleId}::${row.appPath}`;
}

export function Apps() {
  const { t } = useI18n();
  const [state] = useAppStore();
  const [rows, setRows] = useState<AppRow[]>([]);
  const [loading, setLoading] = useState(false);
  /** 卸载预览（弹窗里显示「将要删什么」）。 */
  const [preview, setPreview] = useState<UninstallPreview | null>(null);
  /** 卸载的目标应用（确认时要拿它的三要素去调命令）。 */
  const [target, setTarget] = useState<AppRow | null>(null);
  /** 右键菜单当前对应的行（菜单事件回来时要知道作用在谁身上）。 */
  const [contextRow, setContextRow] = useState<AppRow | null>(null);
  const [sort, setSort] = useState<SortState>({ key: 'name', dir: 'asc' });
  const [selected, setSelected] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  /** 卸载结果（留在弹窗里展示逐项成败）。 */
  const [result, setResult] = useState<UninstallResult | null>(null);

  // 搜索词在外壳级共享（工具栏上的搜索框），打字时先更新输入框、筛选滞后一拍。
  const search = state.search;
  const deferredSearch = useDeferredValue(search);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setRows(await api.listApps());
    } catch {
      setRows([]);
      pushToast('error', t('app.loadFailed'));
    } finally {
      setLoading(false);
    }
  }, [t]);

  useEffect(() => {
    void load();
  }, [load]);

  /** 拉预览并打开确认弹窗。 */
  const openPreview = useCallback(
    async (row: AppRow) => {
      try {
        const next = await api.previewUninstall(row.bundleId, row.displayName, row.appPath);
        setTarget(row);
        setResult(null);
        setPreview(next);
      } catch {
        pushToast('error', t('app.previewFailed'));
      }
    },
    [t],
  );

  // 右键菜单点了「卸载…」→ 后端发 app:uninstall → 拉预览 → 弹确认窗。
  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void onEvent<string>(EVENT.menuAction, (action) => {
      if (action !== 'app:uninstall' || !contextRow) {
        return;
      }
      void openPreview(contextRow);
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlisten = fn;
      }
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [contextRow, openPreview]);

  const filtered = useMemo(() => {
    const keyword = deferredSearch.trim().toLowerCase();
    if (!keyword) {
      return rows;
    }
    return rows.filter(
      (row) =>
        row.displayName.toLowerCase().includes(keyword) ||
        row.version.toLowerCase().includes(keyword),
    );
  }, [rows, deferredSearch]);

  const columns = useMemo<Column<AppRow>[]>(
    () => [
      {
        key: 'name',
        title: t('app.column.name'),
        width: 'remainder',
        sortValue: (row) => row.displayName,
        render: (row) => (
          <span className="app-name">
            <span className="app-name__glyph" aria-hidden="true">
              ◆
            </span>
            {row.displayName}
          </span>
        ),
      },
      {
        key: 'version',
        title: t('app.column.version'),
        width: 130,
        sortValue: (row) => row.version,
        render: (row) => <span className="mono">{row.version || '—'}</span>,
      },
      {
        key: 'size',
        title: t('app.column.size'),
        width: 100,
        align: 'right',
        // 按字节数排，不按 "512 MB" 这种字符串排。
        sortValue: (row) => row.sizeBytes,
        render: (row) => <span className="mono">{row.sizeText}</span>,
      },
      {
        key: 'status',
        title: t('app.column.status'),
        width: 90,
        sortValue: (row) => (row.isRunning ? 1 : 0),
        render: (row) =>
          row.isRunning ? (
            <span className="app-status app-status--running">{t('app.status.running')}</span>
          ) : (
            <span className="mono">{t('app.status.idle')}</span>
          ),
      },
    ],
    [t],
  );

  // 选中态与右键菜单的目标行必须一致，否则会出现「高亮 A、菜单操作 B」。
  const handleRowClick = useCallback((row: AppRow) => {
    setSelected(appKey(row));
  }, []);

  /** 双击：主操作 —— 打开卸载预览（不直接删，删除要在弹窗里二次确认）。 */
  const handleRowDoubleClick = useCallback(
    (row: AppRow) => {
      void openPreview(row);
    },
    [openPreview],
  );

  const handleRowContextMenu = useCallback((row: AppRow) => {
    setSelected(appKey(row));
    setContextRow(row);
    void api.popupContextMenu('app', {
      bundleId: row.bundleId,
      displayName: row.displayName,
      appPath: row.appPath,
    });
  }, []);

  /** 关闭弹窗：预览、目标、结果一起清掉。 */
  const closePreview = useCallback(() => {
    setPreview(null);
    setTarget(null);
    setResult(null);
  }, []);

  /** 确认卸载。 */
  const confirmUninstall = useCallback(async () => {
    if (!target || busy) {
      return;
    }
    setBusy(true);
    try {
      const outcome = await api.uninstallApp(target.bundleId, target.displayName, target.appPath);
      setResult(outcome);
      if (outcome.success) {
        pushToast('info', t('app.uninstall.done', [target.displayName]));
        closePreview();
        await load();
        return;
      }
      if (outcome.failed.length > 0) {
        pushToast(
          'error',
          t('app.uninstall.partial', [target.displayName, String(outcome.failed.length)]),
        );
        return;
      }
      pushToast('error', t('app.uninstall.failed', [target.displayName]));
    } catch (error) {
      pushToast('error', String(error));
    } finally {
      setBusy(false);
    }
  }, [busy, closePreview, load, t, target]);

  return (
    <div className="page">
      <div className="page__head">
        <Kicker index="04">{t('app.title')}</Kicker>
        <div className="page__head-actions">
          <PageSearch />
          <div className="page__tools">
            <button
              type="button"
              className="native-button native-button--icon"
              title={t('app.refresh')}
              aria-label={t('app.refresh')}
              disabled={loading}
              onClick={() => void load()}
            >
              <Icon name="refresh" />
            </button>
          </div>
        </div>
      </div>

      <Card className="page__card">
        <DataTable
          columns={columns}
          items={filtered}
          getKey={appKey}
          selectedKey={selected}
          onRowClick={handleRowClick}
          onRowDoubleClick={handleRowDoubleClick}
          onRowContextMenu={handleRowContextMenu}
          empty={loading ? t('common.loading') : t('app.empty')}
          sortKey={sort.key}
          sortDir={sort.dir}
          onSort={(key) => setSort((prev) => nextSort(prev, key))}
        />
      </Card>

      <Modal
        open={preview !== null}
        title={t('app.uninstall.title', [preview?.displayName ?? ''])}
        className="modal--wide"
        onClose={closePreview}
        footer={
          <>
            <button type="button" className="native-button" onClick={closePreview}>
              {t('app.uninstall.cancel')}
            </button>
            <button
              type="button"
              className="native-button native-button--accent"
              disabled={busy || preview?.isRunning === true}
              onClick={() => void confirmUninstall()}
            >
              {t('app.uninstall.confirm')}
            </button>
          </>
        }
      >
        {preview?.isRunning ? (
          <p className="app-preview__warning">
            {t('app.uninstall.runningWarning', [preview.displayName])}
          </p>
        ) : null}

        {preview?.delegated ? (
          // Windows：官方卸载器负责，这里只说明将要发生什么。
          <p className="app-preview__delegated">{t('app.uninstall.delegatedHint')}</p>
        ) : (
          <>
            <section className="app-preview__group">
              <h4>{t('app.uninstall.trashTitle')}</h4>
              <p className="app-preview__note">{t('app.uninstall.trashNote')}</p>
              <ul className="app-preview__paths">
                {preview?.trashPaths.map((path) => (
                  <li key={path} className="mono">
                    {path}
                  </li>
                ))}
              </ul>
            </section>
            <section className="app-preview__group">
              <h4>{t('app.uninstall.deleteTitle')}</h4>
              <p className="app-preview__note app-preview__note--danger">
                {t('app.uninstall.deleteNote')}
              </p>
              <ul className="app-preview__paths">
                {preview?.deletePaths.map((path) => (
                  <li key={path} className="mono">
                    {path}
                  </li>
                ))}
              </ul>
            </section>
            {preview?.launchAgents.length ? (
              <section className="app-preview__group">
                <h4>{t('app.uninstall.agentsTitle')}</h4>
                <p className="app-preview__note">{t('app.uninstall.agentsNote')}</p>
                <ul className="app-preview__paths">
                  {preview.launchAgents.map((path) => (
                    <li key={path} className="mono">
                      {path}
                    </li>
                  ))}
                </ul>
              </section>
            ) : null}
          </>
        )}

        {result && result.failed.length > 0 ? (
          <section className="app-preview__group app-preview__group--failed">
            <h4>{t('app.uninstall.failedTitle')}</h4>
            <ul className="app-preview__paths">
              {result.failed.map((item) => (
                <li key={`${item.path}::${item.reason}`} className="mono">
                  {item.path} — {item.reason}
                </li>
              ))}
            </ul>
          </section>
        ) : null}
      </Modal>
    </div>
  );
}
```

要点：

- **双击 = 主操作 = 打开卸载预览**（不直接删）。删除必须在弹窗里二次确认，
  免得误触双击就把应用卸了。
- **右键 = 原生菜单**：`api.popupContextMenu('app', { bundleId, displayName, appPath })`，
  payload 的字段名必须是 camelCase（`ContextTarget` 的 `rename_all_fields` 决定了这一点），
  右键前先把选中态挪到该行。
- **前端不写平台判断**：`preview.delegated` 为真时只显示「将启动卸载程序」，
  否则列出待删路径。
- **「运行中」时禁用卸载按钮**：后端也会拦一次（那是最后一道防线），
  前端拦是为了让用户当场看懂为什么不能卸。

`- [ ] **Step 5: 加样式**`

在 `frontend/src/styles/base.css` 末尾加：

```css
/* 应用页：卸载预览弹窗 */
.app-preview__group {
  margin-bottom: 14px;
}

.app-preview__group h4 {
  margin: 0 0 2px;
  font-family: var(--font-mono);
  font-size: 10px;
  letter-spacing: 0.14em;
  text-transform: uppercase;
  color: var(--text-muted);
}

.app-preview__note {
  margin: 0 0 6px;
  font-size: 11px;
  color: var(--text-muted);
}

.app-preview__note--danger {
  color: var(--danger);
}

.app-preview__paths {
  margin: 0;
  padding: 8px 10px;
  list-style: none;
  max-height: 180px;
  overflow-y: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--surface-alt);
}

.app-preview__paths li {
  font-family: var(--font-mono);
  font-size: 11px;
  line-height: 1.7;
  color: var(--text);
  word-break: break-all;
}

.app-preview__delegated {
  margin: 0;
  font-size: 13px;
  color: var(--text-muted);
}

/* 运行中：禁用卸载按钮前先说清楚原因 */
.app-preview__warning {
  margin: 0 0 12px;
  font-size: 12px;
  color: var(--danger);
}

/* 失败项单独一组 */
.app-preview__group--failed h4 {
  color: var(--danger);
}

/* 列表页：应用名 */
.app-name {
  display: inline-flex;
  align-items: center;
  gap: 8px;
}

.app-name__glyph {
  font-size: 9px;
  color: var(--text-muted);
}

/* 列表页：运行中标记。用强调色（跟随用户选的主题色），不用 danger —— 红色在列表里会被当成出错。 */
.app-status--running {
  font-family: var(--font-mono);
  font-size: 11px;
  color: var(--accent);
}
```

> **CSS 变量名已核对 `tokens.css`**：用的是 `--text` / `--text-muted` / `--surface-alt` /
> `--border` / `--danger` / `--radius-sm` / `--font-mono`。
> **没有** `--text-dim`、`--panel-2`、`--accent` 这三个，别用。

**同时把弹窗加宽**：既有 `.modal` 宽度写死 360px（`base.css:236`），装不下路径清单。
在 `base.css` 的 `.modal` 规则后面加一条修饰类：

```css
.modal--wide {
  width: 560px;
}
```

但 `Modal` 组件当前没有 `className` 属性，所以还要给
`frontend/src/components/Modal.tsx` 补一个可选的 `className`，并拼到根节点的 className 上：

```tsx
export interface ModalProps {
  open: boolean;
  title: string;
  children: ReactNode;
  /** 底部按钮。 */
  footer?: ReactNode;
  onClose: () => void;
  /** 附加到弹窗根节点的类名。 */
  className?: string;
}
```

```tsx
      <div
        className={`modal ${className ?? ''}`}
        role="dialog"
        aria-modal="true"
        aria-label={title}
        onClick={(event) => event.stopPropagation()}
      >
```

并在 `Apps.tsx` 里给卸载弹窗传 `className="modal--wide"`。
改 `Modal.tsx` 是**既有组件的向后兼容扩展**（可选属性，不传就不变），
所以要在本任务的文件清单里加上 `frontend/src/components/Modal.tsx`。

`- [ ] **Step 6: 类型检查**`

Run: `export PATH="$HOME/.nvm/versions/node/v24.17.0/bin:$PATH" && npm run typecheck 2>&1 | tail -10`
Expected: 无错误。

`- [ ] **Step 7: 提交**`

```bash
git add frontend/src/lib/types.ts frontend/src/lib/bridge.ts frontend/src/app/navigation.ts frontend/src/app/AppShell.tsx frontend/src/pages/Apps.tsx frontend/src/styles/base.css
git commit -m "feat(ui): 应用标签页与卸载确认弹窗

新增第四个标签页。预览弹窗按 delegated 字段区分两端：macOS 列出待删路径
（废纸篓与永久删除分开标注），Windows 显示「将启动卸载程序」。

AI-Coding: true
AI-Tool: TophantAI"
```

---

### Task 8: 文案与前端测试

**Files:**
- Modify: `locales/zh-Hans.lproj/Localizable.strings`
- Modify: `locales/en.lproj/Localizable.strings`
- Create: `frontend/src/pages/Apps.test.tsx`

**Interfaces:**
- Consumes: Task 7 的 `Apps.tsx` 与 `api`
- Produces: 应用页全部 locale key

**背景与要点：**

**中英文必须同时加** —— 缺一个就会在切换语言时露出 key 本身。

`- [ ] **Step 1: 写失败的测试**`

创建 `frontend/src/pages/Apps.test.tsx`。参考 `frontend/src/pages/Files.test.tsx` 的
mock 方式（它 mock 了 `@/lib/bridge` 的 `EVENT` 与 `api`）：

```tsx
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';

import { Apps } from './Apps';

const listApps = vi.fn();
const previewUninstall = vi.fn();
const uninstallApp = vi.fn();
const popupContextMenu = vi.fn();
const menuActionHandlers: Array<(payload: string) => void> = [];

vi.mock('../lib/bridge', () => ({
  EVENT: { menuAction: 'menu-action' },
  api: {
    listApps: () => listApps(),
    previewUninstall: (...args: unknown[]) => previewUninstall(...args),
    uninstallApp: (...args: unknown[]) => uninstallApp(...args),
    popupContextMenu: (...args: unknown[]) => popupContextMenu(...args),
  },
  onEvent: (name: string, handler: (payload: string) => void) => {
    if (name === 'menu-action') {
      menuActionHandlers.push(handler);
    }
    return Promise.resolve(() => undefined);
  },
}));

vi.mock('../lib/i18n', () => ({
  useI18n: () => ({
    t: (key: string) => key,
    strings: {},
  }),
}));

const ROW = {
  bundleId: 'com.google.Chrome',
  displayName: 'Google Chrome',
  version: '149.0',
  appPath: '/Applications/Google Chrome.app',
  sizeText: '512 MB',
  sizeBytes: 536870912,
  isRunning: false,
};

describe('Apps', () => {
  beforeEach(() => {
    listApps.mockReset();
    previewUninstall.mockReset();
    uninstallApp.mockReset();
    popupContextMenu.mockReset();
    menuActionHandlers.length = 0;
    listApps.mockResolvedValue([ROW]);
  });

  it('lists installed applications', async () => {
    render(<Apps />);
    expect(await screen.findByText('Google Chrome')).toBeInTheDocument();
  });

  it('opens the uninstall preview from the context menu action', async () => {
    previewUninstall.mockResolvedValue({
      displayName: 'Google Chrome',
      version: '149.0',
      trashPaths: ['/Applications/Google Chrome.app'],
      deletePaths: ['/Users/x/Library/Caches/com.google.Chrome'],
      launchAgents: [],
      isRunning: false,
      delegated: false,
    });

    render(<Apps />);
    await screen.findByText('Google Chrome');

    // 右键该行：这一步会记住「菜单作用在哪一行」。
    fireEvent.contextMenu(screen.getByText('Google Chrome'));
    // 再模拟后端把菜单动作发过来。
    menuActionHandlers.forEach((handler) => handler('app:uninstall'));

    await waitFor(() => {
      expect(previewUninstall).toHaveBeenCalledWith(
        'com.google.Chrome',
        'Google Chrome',
        '/Applications/Google Chrome.app',
      );
    });
  });

  it('opens the uninstall preview on double click', async () => {
    previewUninstall.mockResolvedValue({
      displayName: 'Google Chrome',
      version: '149.0',
      trashPaths: ['/Applications/Google Chrome.app'],
      deletePaths: [],
      launchAgents: [],
      isRunning: false,
      delegated: false,
    });

    render(<Apps />);
    await screen.findByText('Google Chrome');

    fireEvent.doubleClick(screen.getByText('Google Chrome'));

    await waitFor(() => {
      expect(previewUninstall).toHaveBeenCalled();
    });
  });
});
```

`- [ ] **Step 2: 运行测试确认失败**`

Run: `export PATH="$HOME/.nvm/versions/node/v24.17.0/bin:$PATH" && npm test 2>&1 | tail -20`
Expected: FAIL —— `Apps` 组件不存在（Task 7 尚未创建），或断言不成立。

> **依赖提醒**：`@testing-library/user-event` **不在** `package.json` 里，
> 而 Global Constraints 禁止新增依赖。上面的测试代码已经用
> `fireEvent`（`@testing-library/react` 自带）代替 `userEvent`，
> **不要**改成 `userEvent.click` —— 那会让 `npm test` 因缺包而整体失败。

`- [ ] **Step 3: 补文案**`

`locales/zh-Hans.lproj/Localizable.strings` 加：

```
// MARK: - 应用管理
"nav.apps" = "应用";
"app.title" = "应用管理";
"app.column.name" = "名称";
"app.column.version" = "版本";
"app.column.size" = "大小";
"app.column.status" = "状态";
"app.status.running" = "运行中";
"app.status.idle" = "—";
"app.empty" = "没有找到第三方应用";
"app.loadFailed" = "读取应用列表失败";
"app.previewFailed" = "无法获取卸载预览";
"app.context.uninstall" = "卸载 %@…";
"app.uninstall.title" = "卸载 %@";
"app.uninstall.trashTitle" = "将移入废纸篓";
"app.uninstall.trashNote" = "可从废纸篓还原";
"app.uninstall.deleteTitle" = "将永久删除";
"app.uninstall.deleteNote" = "此操作不可撤销";
"app.uninstall.confirm" = "卸载";
"app.uninstall.cancel" = "取消";
"app.uninstall.runningWarning" = "%@ 正在运行，请先退出该应用再卸载";
"app.uninstall.delegatedHint" = "将启动该应用自带的卸载程序，由它完成清理。";
"app.uninstall.done" = "已卸载 %@";
"app.uninstall.partial" = "已卸载 %@，但有 %@ 项残留未删除";
"app.uninstall.failed" = "卸载失败：%@";
"app.uninstall.agentsTitle" = "将停用后台项";
"app.uninstall.agentsNote" = "这些后台项会先停止运行，再删除";
"app.uninstall.failedTitle" = "未完成的项目";
"app.refresh" = "刷新";
```

`locales/en.lproj/Localizable.strings` 加：

```
// MARK: - Apps
"nav.apps" = "Apps";
"app.title" = "Applications";
"app.column.name" = "Name";
"app.column.version" = "Version";
"app.column.size" = "Size";
"app.column.status" = "Status";
"app.status.running" = "Running";
"app.status.idle" = "—";
"app.empty" = "No third-party applications found";
"app.loadFailed" = "Failed to load the application list";
"app.previewFailed" = "Failed to prepare the uninstall preview";
"app.context.uninstall" = "Uninstall %@…";
"app.uninstall.title" = "Uninstall %@";
"app.uninstall.trashTitle" = "Move to Trash";
"app.uninstall.trashNote" = "Restorable from Trash";
"app.uninstall.deleteTitle" = "Delete permanently";
"app.uninstall.deleteNote" = "This cannot be undone";
"app.uninstall.confirm" = "Uninstall";
"app.uninstall.cancel" = "Cancel";
"app.uninstall.runningWarning" = "%@ is running. Quit it before uninstalling.";
"app.uninstall.delegatedHint" = "This will launch the application's own uninstaller.";
"app.uninstall.done" = "Uninstalled %@";
"app.uninstall.partial" = "Uninstalled %@, but %@ items could not be deleted";
"app.uninstall.failed" = "Failed to uninstall: %@";
"app.uninstall.agentsTitle" = "Background items to disable";
"app.uninstall.agentsNote" = "These background items are stopped before being removed";
"app.uninstall.failedTitle" = "Items that did not finish";
"app.refresh" = "Refresh";
```

`- [ ] **Step 4: 运行测试确认通过**`

Run: `export PATH="$HOME/.nvm/versions/node/v24.17.0/bin:$PATH" && npm test 2>&1 | tail -10`
Expected: 全部通过。

`- [ ] **Step 5: 提交**`

```bash
git add locales/zh-Hans.lproj/Localizable.strings locales/en.lproj/Localizable.strings frontend/src/pages/Apps.test.tsx
git commit -m "feat(i18n): 应用页文案与前端测试

中英文文案同步新增，缺一个就会在切换语言时露出 key 本身。

AI-Coding: true
AI-Tool: TophantAI"
```

---

### Task 9: 真机验证与文档更新

**Files:**
- Modify: `README.md`
- Create: `docs/screenshots/inkbird-apps.png`（真机截图）

**Interfaces:**
- Consumes: 全部前置任务
- Produces: README 的功能表与目录结构更新；应用页截图

**背景与要点：**

截图用**真机抓取**（`screencapture -l <窗口ID>`），不要用 mock IPC 的替代方案 ——
应用页的截图必须展示真实枚举到的应用。

`- [ ] **Step 1: 全量验证**`

```bash
cd /Users/lishiguang/aiworkspace/Ki6
export PATH="$HOME/.nvm/versions/node/v24.17.0/bin:$PATH"
npm run typecheck && npm test && cargo fmt && cargo fmt --check && cargo clippy -p inkbird --all-targets && cargo test -p inkbird
export PATH="/opt/homebrew/opt/llvm/bin:$PATH"
cargo check --target x86_64-pc-windows-msvc --all-targets
```

Expected: 全部通过，0 warning、0 error。

`- [ ] **Step 2: 构建并运行真机**`

```bash
export PATH="$HOME/.nvm/versions/node/v24.17.0/bin:$PATH"
npm run build && cargo build --release -p inkbird
./target/release/inkbird
```

`- [ ] **Step 3: 抓应用页截图**`

用 `screencapture -l` 按窗口 ID 抓取（窗口 ID 可用一段 Swift 或 `osascript` 拿到）：

```bash
WID=$(osascript -e 'tell application "System Events" to tell process "inkbird" to id of window 1' 2>/dev/null)
screencapture -o -x -l "$WID" docs/screenshots/inkbird-apps.png
```

Expected: 生成 1920×1240 的截图，顶部标签条含「应用」。

`- [ ] **Step 4: 更新 README**`

在功能表里加一行：

```markdown
| **应用管理** | 列出已安装的第三方应用，预览待删路径后卸载（.app 移入废纸篓 + 清理残留），Windows 走官方卸载器 |
```

在「界面预览」表格里加一行：

```markdown
| 应用管理 |
| --- |
| ![应用管理](docs/screenshots/inkbird-apps.png) |
```

在目录结构里补上 `pages/Apps.tsx`（若目录结构里列了页面文件）。

`- [ ] **Step 5: 提交**`

```bash
git add README.md docs/screenshots/inkbird-apps.png
git commit -m "docs: 补充应用管理页的功能说明与真机截图

AI-Coding: true
AI-Tool: TophantAI"
```

---

## 收尾检查

全部任务完成后必须确认：

- [ ] `npm run typecheck` 无错误
- [ ] `npm test` 全过
- [ ] `cargo fmt --check` 无 diff
- [ ] `cargo clippy -p inkbird --all-targets` 无告警
- [ ] `cargo test -p inkbird` 全过
- [ ] `cargo check --target x86_64-pc-windows-msvc --all-targets` 无 error
- [ ] `src-tauri/Cargo.toml` 与 `package.json` 的依赖列表**未被改动**
- [ ] `src-tauri/src/events.rs` 与 `src-tauri/src/state.rs` **未被改动**
- [ ] 全仓库 grep `Ki6` 无残留（本次改动不应引入）
- [ ] 真机上：应用页能列出第三方应用、右键能弹原生菜单、卸载预览能正确列出待删路径
