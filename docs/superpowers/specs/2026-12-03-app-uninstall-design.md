# 应用卸载能力设计：Tauri v2 + React

**日期**：2026-12-03
**状态**：设计已确认（分四节逐节确认通过）

## 目标

给墨羽守望 (InkBird) 增加「卸载已安装应用」的能力：列出用户安装的第三方应用，
让用户把不用的应用连同残留数据一起清掉。

## 已确认的产品决策

| 决策项 | 结论 |
| --- | --- |
| 卸载语义 | 移入废纸篓 + 清理残留（删除前弹窗逐条列出路径） |
| 界面位置 | 新增「应用」标签页，与进程 / 文件 / 剪贴板并列 |
| 平台范围 | macOS + Windows 一起做 |
| 列表范围 | 只列第三方应用，系统应用与 Apple 自带件排除 |

## 核心约束

- **不引入任何新依赖。** 项目有明确的依赖白名单；用已有依赖（`trash`、`serde_json`）
  加系统自带命令（`plutil`、PowerShell）实现。
- **`core/` 不依赖 `tauri` crate**，业务逻辑必须能脱离窗口单测。
- **不破坏现有数据。** 应用自身的标识符与数据目录不动（本次改动不涉及 InkBird 自身改名）。

---

## 一、架构与数据流

### 分层落位

```
src-tauri/src/core/apps.rs           纯业务逻辑：枚举、匹配、卸载计划
  ├── mod backend (macos)            扫 /Applications + ~/Applications，plutil 读 Info.plist
  └── mod backend (windows)          PowerShell 读注册表 Uninstall 键

src-tauri/src/commands/apps.rs       DTO 门面：只做编解码 + 转发
src-tauri/src/commands/dto.rs        + AppRow / UninstallPreview / UninstallResult
src-tauri/src/commands/mod.rs        + 3 个 command 注册

frontend/src/pages/Apps.tsx          第四个标签页
frontend/src/app/navigation.ts       + { id: 'apps', labelKey: 'nav.apps' }
frontend/src/lib/types.ts            + AppRow / UninstallPreview / UninstallResult
frontend/src/lib/bridge.ts           + 3 个 api 薄封装
locales/{zh-Hans,en}.lproj/…         + 应用页全部文案
```

`AppState` **不新增 `apps` 字段**（`state.rs` 不改动）。应用列表是「按需读取、变化极少」的
静态数据（只有用户自己装/卸应用时才变），放进全局共享状态会让 `AppState` 无谓地变重。
页面挂载时调 `list_apps` 拉一次即可，卸载完成后前端自行重新拉取。

### 三条命令

| command | 入参 | 出参 | 职责 |
| --- | --- | --- | --- |
| `list_apps` | — | `Vec<AppRow>` | 枚举已安装的第三方应用 |
| `preview_uninstall` | `bundleId`, `displayName`, `appPath` | `UninstallPreview` | **不删任何东西**，只算出「将删哪些路径」 |
| `uninstall_app` | 同上 | `UninstallResult` | 真正执行 |

**`preview` 与 `uninstall` 拆成两条命令是安全设计的核心。** 两者都调用
`core::apps::plan_uninstall()` —— 删除路径的计算只有一份实现，所以弹窗显示的和实际删的
必然一致，不可能出现「弹窗说 3 个、实际删了 5 个」。

### AppRow 形状

```rust
pub struct AppRow {
    /// bundle id（Windows 上退化为 DisplayName）。
    pub bundle_id: String,
    /// 展示名称。
    pub display_name: String,
    /// 版本号。
    pub version: String,
    /// 应用路径（Windows 上可能是空串）。
    pub app_path: String,
    /// 人类可读大小（Windows 上为 "-"）。
    pub size_text: String,
    /// 是否有进程在运行。
    pub is_running: bool,
}
```

### UninstallPreview / UninstallResult 形状

```rust
/// 卸载预览：只描述「将要发生什么」，不含任何副作用。
pub struct UninstallPreview {
    /// 应用名（弹窗标题用）。
    pub display_name: String,
    /// 版本号。
    pub version: String,
    /// 将移入废纸篓的路径（macOS 是 .app 本身；Windows 为空）。
    pub trash_paths: Vec<String>,
    /// 将永久删除的路径（macOS 是残留；Windows 为空）。
    pub delete_paths: Vec<String>,
    /// 将卸载的后台项 Label（macOS 的 LaunchAgent；Windows 为空）。
    pub launch_agents: Vec<String>,
    /// 应用是否正在运行。正在运行时前端应阻止卸载并提示先退出。
    pub is_running: bool,
    /// 该平台是否由系统卸载器执行（Windows 为 true）。
    /// 前端据此显示「将启动该应用自带的卸载程序」而不是路径清单。
    pub delegated: bool,
}

/// 卸载结果：逐项成败，不是一刀切。
pub struct UninstallResult {
    /// 是否整体成功（所有步骤都成功）。
    pub success: bool,
    /// 成功移入废纸篓的路径。
    pub trashed: Vec<String>,
    /// 成功永久删除的路径。
    pub deleted: Vec<String>,
    /// 失败项：路径 + 原因。
    pub failed: Vec<FailedItem>,
}

pub struct FailedItem {
    pub path: String,
    pub reason: String,
}
```

`delegated` 字段是两端差异的**唯一开关**：`true` 时前端不渲染路径清单，
改为显示「将启动该应用自带的卸载程序」。这样前端不需要 `if (isWindows)` 这类平台判断。

**`preview` 在 Windows 上返回的 `trash_paths` / `delete_paths` / `launch_agents` 全部为空数组**，
`delegated = true`。

### 数据流（macOS 卸载）

```
用户右键应用行 → 「卸载…」
  ↓
popup_context_menu(kind="app") → 原生右键菜单
  ↓ ctx.app.uninstall
后端 emit EV_MENU_ACTION("app:uninstall")
  ↓
前端 Apps.tsx 收到事件 → 调 api.previewUninstall(...)（只读）
  ↓ 后端返回 UninstallPreview
前端 Modal 展示：应用名 + 将删路径清单（废纸篓 / 永久删除分开标注）
  ↓ 用户点「卸载」
前端调 api.uninstallApp(...)
  ↓
后端执行 → 返回 UninstallResult
前端刷新列表 + pushToast 报结果
```

**右键菜单 → 前端的路由复用既有的 `EV_MENU_ACTION` 事件**，不新增 `EV_APPS_PREVIEW`。
现有机制已经用字符串前缀区分动作来源（`nav:` / `app:settings` / `file:open:`），
应用卸载沿用 `app:uninstall` 前缀即可，不需要新事件常量。

目标对象本身通过 `ContextTarget::App` 传递 —— 与进程、文件、剪贴板三处完全同构，
前端 `Apps.tsx` 用同样的 `contextRow` 模式接住。

`ContextTarget` 新增第四个变体：

```rust
/// 应用行。
App {
    bundle_id: String,
    display_name: String,
    app_path: String,
},
```

`build_context_menu` 与 `on_context_menu_event` 各加一个分支，与现有三个分支同构。

### 异步要求

残留探测对每个应用要探 8 个目录 × 2 把钥匙 ≈ 16 次 `stat`；85 个应用就是约 1400 次
系统调用。**必须异步执行**，不能堵在主线程，否则点「卸载」会卡住界面。

`list_apps` 与 `preview_uninstall` 都用 `std::thread` 派发，不在 Tauri 主线程上跑。

---

## 二、macOS 枚举与残留匹配规则

### 枚举范围

只扫两个目录，**只取顶层 `.app`**（不递归进子目录）：

| 目录 | 说明 |
| --- | --- |
| `/Applications` | 系统级安装的第三方应用 |
| `~/Applications` | 用户自己拖进去的，少量 |

`/System/Applications`、`/System/Library`、`/Library` **一律不扫**。

**额外排除**：`CFBundleIdentifier` 以 `com.apple.` 开头的排除。实测 `/Applications` 里有
3 个 Apple 自带件（Xcode、Safari、Pages）装在 `/Applications` 而非 `/System/Applications`，
光靠目录位置筛不掉。判断用 bundle id 前缀而非展示名 —— 展示名会被用户改，bundle id 不会。

### 元数据读取

```
plutil -convert json -o - "<app>/Contents/Info.plist"
```

用 `plutil` 而不是 `plist` crate：系统自带、零新依赖、输出标准 JSON 直接喂给已有的
`serde_json`。实测 85 个应用全部解析成功。

**展示名取值规则**：`CFBundleDisplayName` 优先 → 缺失退回 `CFBundleName` → 再缺失退回
目录名（去掉 `.app`）。Alfred 实测 `DisplayName` 为 `None`、`Name` 为 `Alfred`，
这个回退链是必需的。

### 残留探查路径（8 处）

对每个应用，用**两把钥匙**（bundle id 与展示名）分别探：

| 路径 | 命中形态 | 是否删除 |
| --- | --- | --- |
| `~/Library/Application Support/<key>` | 目录，展示名多见（`Alfred`） | 删 |
| `~/Library/Caches/<key>` | 目录，bundle id 多见（`com.runningwithcrayons.Alfred`） | 删 |
| `~/Library/Preferences/<key>.plist` | 文件，bundle id | 删 |
| `~/Library/HTTPStorages/<key>` | 目录，bundle id | 删 |
| `~/Library/WebKit/<key>` | 目录，bundle id | 删 |
| `~/Library/Saved Application State/<key>.savedState` | 目录，bundle id | 删 |
| `~/Library/Logs/<key>` | 目录，bundle id | 删 |
| `~/Library/Containers/<key>` | 目录，bundle id（沙盒应用） | **不删**（见下方收紧边界 ①） |

「是否删除」一列是实现依据：8 处都探，7 处删。Containers 只探不删，因此**不会**出现在
预览弹窗的待删清单里 —— 弹窗里列出的路径集合与实际删除的集合必须完全一致。

实测确认：同一套探查路径下，bundle id 和展示名各自都能命中，但**命中的不是同一批** ——
Alfred 的 Caches 用 bundle id 命名、Application Support 用展示名命名。所以两把钥匙都必要。

### 匹配规则（安全关键）

**目录名匹配必须精确相等，禁止前缀、子串匹配；默认大小写敏感。**

实测 85 个应用里，`SwitchHosts` 这个字符串**既是**某应用的 bundle id，**又是**某应用的
展示名。前缀匹配会让装了 SwitchHosts 的应用连带清掉别的应用的数据。

三条硬规则：

1. **精确相等**：`dir_name == bundle_id` 或 `dir_name == display_name`，
   比较**大小写敏感**
2. **同名自匹配不算冲突**：若某应用的 bundle id 与自己的展示名相同（SwitchHosts 就是
   这种），两把钥匙探到同一个目录，**去重只留一条**
3. **撞上别的应用的 bundle id 时，展示名钥匙失效**：若应用 X 的展示名恰好等于应用 Y
   （Y≠X）的 bundle id，则 X 的展示名钥匙**整个禁用** —— 宁可漏清，不可误删

第 3 条是最关键的安全约束。

**大小写敏感的唯一例外**：通用运行时名清单（见下方收紧边界 ②）用大小写不敏感比较。
这条例外只作用于「展示名是否属于通用词」这一个判断，**不作用于目录名的匹配**——
目录名始终精确、大小写敏感。

### Preferences 的例外

`~/Library/Preferences/` 里 Alfred 有两个文件：

```
com.runningwithcrayons.Alfred.plist
com.runningwithcrayons.Alfred-Preferences.plist
```

第二个是应用自己写的独立偏好文件，也属于该应用。规则扩展为：`Preferences` 目录额外
接受 `<bundleId>-Preferences.plist` 这一种固定后缀变体。**只接受这一种后缀**，
不接受任意后缀拼接。

### LaunchAgent：单独一条规则

后台项不能按目录名匹配 —— 文件名是 Label，可能是 bundle id 加后缀：

```
com.google.GoogleUpdater.wake.plist    ← Label = com.google.GoogleUpdater.wake
com.igigi.lucibox.plist               ← Label = com.igigi.lucibox
cn.kingpdf.pdfreader.service.plist    ← Label = cn.kingpdf.pdfreader.service
```

规律：**Label 往往以 bundle id 为前缀，但带额外后缀**。规则：

> 扫描 `~/Library/LaunchAgents/*.plist`，读每个 plist 的 `Label` 字段，当
> `Label == bundle_id` 或 `Label` 以 `bundle_id + "."` 开头时判定属于该应用。

同时必须检查 plist 的 `ProgramArguments` 是否引用了该应用路径 —— 双重确认，
避免只靠字符串前缀误判。

**前缀歧义的处置**：Label 前缀匹配天然有歧义 ——
`com.google.GoogleUpdater.wake` 既匹配 `com.google.GoogleUpdater`（若它是某个应用的
bundle id），也匹配 `com.google`（若它是另一个应用的 bundle id）。规则是
**取最长匹配**：一个 Label 归属于**最长的那个**能匹配上的 bundle id。

若两个不同应用的 bundle id 都能匹配同一个 Label（理论上互为前缀，如 `com.foo` 与
`com.foo.bar`），则该 LaunchAgent **不归属任何应用** —— 不删、不动它。宁可漏清一个
后台项，也不能把别人的后台项卸掉。

**删除后台项前必须 `launchctl bootout`** —— 直接删 plist 不会停止已加载的作业，
重启后 launchd 可能仍会拉起它，留下幽灵进程。

### 两处主动收紧的边界

**① `~/Library/Containers/` 不删。** 沙盒应用的容器目录里可能有用户数据（Docker 的
镜像层、虚拟磁盘都在里面），这些目录往往**极大**且**被其他应用共享**。
只删其余 7 处。

**② 通用运行时名只用 bundle id 钥匙。** `Electron` 这类名字被无数 Electron 应用共用。
当展示名命中**通用运行时名清单**时，**禁用展示名钥匙**，只用 bundle id。

清单是**写死的常量**，不靠启发式判断（看名字像不像运行时名不可靠，误判会漏清残留）：

```rust
/// 通用运行时名：这些展示名被大量应用共用，
/// 用展示名钥匙匹配会误伤别的应用，因此禁用展示名钥匙。
const GENERIC_RUNTIME_NAMES: &[&str] = &[
    "Electron",
    "Chrome",
    "Chromium",
    "Helper",
    "Helper (Renderer)",
    "Updater",
    "Launcher",
];
```

匹配是**大小写不敏感**的（这里允许不敏感，因为这些名字都是通用词，
不区分大小写不会引入指向具体应用的歧义）。清单之外的展示名一律走精确相等。

只删其余 7 处（Containers 除外，见上）。

---

## 三、卸载流程与安全护栏

### 完整流程

```
① 用户在应用页右键某应用 → 菜单出现「卸载…」
② 后端 emit EV_MENU_ACTION("app:uninstall")
③ 前端收到事件 → 调 preview_uninstall（只读，不删任何东西）
      ↓ 后端返回 UninstallPreview
④ 前端弹确认窗：
      · 应用名 + 版本
      · 「将移入废纸篓」区：.app 路径
      · 「将永久删除」区：残留路径
      · 若正在运行：醒目提示「该应用正在运行，请先退出」
      ↓
⑤ 用户点「卸载」→ 调 uninstall_app
⑥ 后端按序执行：
      a. 若应用在运行 → 直接失败并提示，不做任何删除
      b. LaunchAgent：先 launchctl bootout，再删 plist
      c. .app → trash::delete（进废纸篓）
      d. 残留 → remove_dir_all（真删）
      e. 收集每一步成败
      ↓
⑦ 前端：刷新列表 + toast 报结果
```

### 三层安全护栏

**护栏一：preview 与 uninstall 分离。** 删除路径的计算只有一份实现
（`core::apps::plan_uninstall()`），`preview` 调它返回结果，`uninstall` 也调它再执行。

**护栏二：删除前逐条列出路径。** 弹窗不显示「将删除 8 项」，而是列出 8 个具体路径。
用户能看见 `~/Library/Caches/com.runningwithcrayons.Alfred` 这种真实字符串。
看不见的东西没人敢点。

**护栏三：永久删除与可撤销删除视觉分离。** 两类路径分两组呈现，各带图标与说明：

| 分组 | 行为 | 文案 |
| --- | --- | --- |
| 移入废纸篓 | 可从废纸篓还原 | 「可从废纸篓还原」 |
| 永久删除 | 不可撤销 | 「此操作不可撤销」 |

灰色小字标注每组数量。用户的预期被校准 —— 不会以为整个卸载都能反悔。

### 正在运行的应用：拦住，不自动杀

**检测**：现有进程缓存里 `ps -eo pid=,comm=` 输出的 `comm` 在 macOS 上**已经是完整路径**
（实测直接给出 `/Applications/Ghostty.app/Contents/MacOS/ghostty`）。只需判断：是否有
进程的路径以该 `.app` 路径开头。零额外系统调用。

**处理**：**不自动杀进程**。卸载被拒绝，提示「请先退出该应用」。

理由：进程页已有「结束进程」能力，自动杀掉再删文件会让用户在不知情的情况下丢掉未保存
的工作，而卸载本该是安全操作。这与现有「结束进程」需二次确认的交互一致。

Chrome 这类多进程应用同样按路径前缀命中，一并拦住。

### 失败处理：逐项独立

每一步独立捕获错误，最终汇总：

| 情况 | 结果 |
| --- | --- |
| 全部成功 | toast「已卸载 X」 |
| `.app` 成功、个别残留失败（权限不足等） | toast「已卸载 X，但 2 项残留未删除」+ 列出失败路径 |
| `.app` 失败 | toast「卸载失败：X」+ 原因，**残留不删** |
| LaunchAgent bootout 失败 | 继续删 plist，但报告「后台项可能仍在运行」 |

**关键顺序**：`.app` 失败时**残留一律不删**。否则会出现「应用还在，但配置没了」——
用户没法再启动它，却丢了配置。

### 权限：不提权，明确失败

`/Applications` 属 `root:admin`（`drwxrwxr-x`），当前用户在 `admin` 组且目录可写 ——
绝大多数第三方应用删除**不需要 sudo**。

因此**不引入提权流程**（不调 `osascript do shell script with administrator privileges`）。
遇到权限不足的个别文件，**明确报错并跳过**，在 toast 里如实报告路径。

理由：弹提权密码框是强干扰，而绝大多数情况用不到；真遇到少数受保护文件，
明确失败比弹窗索要管理员密码更诚实。

### 幂等与并发

- 同一应用重复卸载：第二次 `.app` 已不存在 → 报「未找到该应用」，不视为错误
- 卸载进行中禁用该行的右键菜单，防止重入
- 删除前再检查一次 `.app` 是否仍存在（防止 preview 之后被用户手动删了）

### 明确不做

**不做批量卸载。** 一次删多个应用，误判的爆炸半径成倍放大，而 macOS 上没有统一的
批量卸载语义。卸载本就是低频操作，逐个来即可。

---

## 四、Windows backend

### 枚举：注册表 `Uninstall` 键

读三个根：

| 根 | 范围 |
| --- | --- |
| `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall` | 全机用户安装的（多数） |
| `HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall` | 当前用户安装的 |
| `HKLM\SOFTWARE\WOW6432Node\...\Uninstall` | 32 位应用（64 位系统上的） |

**用 PowerShell 而非 `reg.exe`。** `reg.exe` 是项目既有 precedent（`autolaunch.rs` 用它
读写 Run 键），但 `/s /v` 输出是扁平文本，一个值一行、靠空行分段 —— 解析脆弱，
尤其值里含制表符或路径含空格时。

PowerShell 的 `Get-ItemProperty` 直接给结构化对象，`ConvertTo-Json` 后用已有的
`serde_json` 解析：输出稳定、字段语义清晰。

`reg.exe` 在本设计中不用（`autolaunch.rs` 现状不动）。代价是依赖 PowerShell 存在 ——
Windows 7+ 都有，CI 的 `windows-latest` 必定可用。

```powershell
Get-ItemProperty HKLM:\...\Uninstall\*, HKCU:\...\Uninstall\*, HKLM:\...\WOW6432Node\...\Uninstall\* |
  Where-Object { $_.DisplayName -and $_.SystemComponent -ne 1 } |
  Select-Object DisplayName, DisplayVersion, Publisher, UninstallString,
                QuietUninstallString, InstallLocation |
  ConvertTo-Json
```

**排除 `SystemComponent = 1`** —— 这些是系统组件（运行库、更新器），界面上不该出现
「卸载」按钮。与 macOS 排除 `com.apple.*` 是同一个意图。

**`DisplayName` 为空的条目也排除** —— 那是残缺的注册表项。

### 字段映射

Windows 没有 `.app` 目录这回事：

| AppRow 字段 | Windows 来源 |
| --- | --- |
| `display_name` | `DisplayName` |
| `version` | `DisplayVersion` |
| `bundle_id` | **用 `DisplayName` 代替**（Windows 无 bundle id 概念） |
| `app_path` | `InstallLocation`（可能为空） |
| `is_running` | 进程名匹配 `DisplayName` |
| `size_text` | **`-`**（Windows 不便计算） |

`bundle_id` 借用 `DisplayName` 是**接口妥协**，不是语义错误 —— 前端的「两把钥匙」逻辑在
Windows 上退化成一把，因为 Windows 不需要我们自己找残留。

### 卸载：调官方卸载器

Windows 有真正的卸载器注册，**不需要我们实现任何删除逻辑**：

```
① 读 UninstallString
② 若含 msiexec → 跑 msiexec /X{GUID}（MSI 应用，卸载器自己处理提权）
③ 否则 → 跑原样的 UninstallString（原生卸载器，Inno/NSIS/厂商 exe）
④ 卸载器的 UI 由它自己弹
```

**不做残留清理。** 官方卸载器负责删文件、删注册表、解绑服务、清理快捷方式 ——
手写清理只会重复且不完整。

**提权处理**：不主动提权。直接跑 `UninstallString`，让它自己决定要不要弹 UAC。
理由与 macOS 侧一致：强行用 `ShellExecute "runas"` 会导致双重提权或绕过卸载器自身逻辑。

### 与 macOS 的差异在 UI 上体现

同一套前端，两套后端。差异只在**预览弹窗内容**：

| | macOS | Windows |
| --- | --- | --- |
| 将移入废纸篓 | `.app` 路径 | — |
| 将永久删除 | 残留路径清单 | — |
| 卸载方式 | 我们自己删 | 「将启动该应用自带的卸载程序」说明 |

Windows 侧弹窗只显示应用名、版本、发布者，加一句说明 + 一个「卸载」按钮。
**不显示空白路径清单** —— 那会让用户困惑。

### 两端共同的边界

- **列表只读第三方应用**：macOS 排 `com.apple.*`，Windows 排 `SystemComponent=1` 与空
  `DisplayName`
- **正在运行则拦截**：macOS 按路径前缀，Windows 按进程名匹配 `DisplayName`。
  两端都**不自动杀进程**
- **不提权**：macOS 不弹管理员密码框，Windows 不主动触发 UAC
- **失败如实报告**：Windows 上卸载器返回非 0 或异常退出 → 报失败，**不谎报成功**

---

## 五、验证策略

Windows 代码只能靠 CI 验证 —— 本机是 macOS。三层保障：

1. **编译期**：`cargo check --target x86_64-pc-windows-msvc --all-targets`。
   实测可行，需 `PATH` 里加 `/opt/homebrew/opt/llvm/bin` 提供 `llvm-rc`
   （`tauri-winres` 的构建脚本需要它）。
2. **逻辑单测**：把「解析」与「执行」彻底分开 —— 枚举结果解析成 `Vec<AppRow>` 的逻辑是
   **纯函数**，输入 PowerShell 的 JSON 字符串、输出结构化数据。这样可以在 macOS 上用
   **真实抓取的 JSON 样本**写单元测试，逻辑正确性不依赖 Windows 机器。
   macOS 侧的 plist 解析与残留匹配同样是纯函数，同样可测。
3. **端到端行为**（真卸载）：靠 CI 编译通过 + 在 Windows 机器上手测。

「解析 / 执行分离」是这里最关键的设计取舍：它让绝大部分逻辑在没有 Windows 机器的情况下
也能被充分测试。

---

## 六、文件改动清单

### 新增

- `src-tauri/src/core/apps.rs`
- `src-tauri/src/commands/apps.rs`
- `frontend/src/pages/Apps.tsx`
- `frontend/src/pages/Apps.test.tsx`
- `docs/superpowers/specs/2026-12-03-app-uninstall-design.md`（本文档）

### 修改

| 文件 | 改动 |
| --- | --- |
| `src-tauri/src/core/mod.rs` | + `pub mod apps;` |
| `src-tauri/src/commands/mod.rs` | + `pub mod apps;` + 3 个 command 注册 |
| `src-tauri/src/commands/dto.rs` | + `AppRow` / `UninstallPreview` / `UninstallResult`，+ `ContextTarget::App` 变体 |
| `src-tauri/src/system/menu.rs` | + `ctx.app.*` 菜单项与事件处理（emit `app:uninstall`） |
| `src-tauri/src/commands/system.rs` | `build_context_menu` + `ContextTarget::App` 分支 |
| `frontend/src/app/navigation.ts` | + `apps` 标签 |
| `frontend/src/app/AppShell.tsx` | + `Apps` 页面挂载、`?page=apps` 支持 |
| `frontend/src/lib/types.ts` | + 对应 TS 类型 |
| `frontend/src/lib/bridge.ts` | + 3 个 api 薄封装 |
| `frontend/src/styles/*` | + 应用页样式 |
| `locales/zh-Hans.lproj/Localizable.strings` | + 应用页文案 |
| `locales/en.lproj/Localizable.strings` | + 应用页文案 |
| `README.md` | + 功能表与目录结构补充 |

### 不改动

- `src-tauri/Cargo.toml` —— **无新依赖**
- `package.json` —— **无新依赖**
- `src-tauri/src/state.rs` —— 不新增 apps 字段
- `src-tauri/src/events.rs` —— 不新增事件常量（复用 `EV_MENU_ACTION`）
- `src-tauri/src/core/settings.rs` —— 标识符与数据目录不动
- `src-tauri/src/system/autolaunch.rs` —— 现状不动
