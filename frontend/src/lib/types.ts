// 与 src-tauri/src/commands/dto.rs 一一对应。

export interface PortRow {
  address: string;
  port: number;
}

export interface ProcessRow {
  pid: number;
  displayName: string;
  fullPath: string;
  ports: PortRow[];
}

export interface FileRow {
  path: string;
  name: string;
  isDir: boolean;
  size: number;
  sizeText: string;
  modified: number;
}

/** Rust 侧对用户输入路径的检查结果。 */
export interface PathInfo {
  /** 路径是否存在。 */
  exists: boolean;
  /** 是否是目录。 */
  isDir: boolean;
  /** 规范化后的路径（展开 `~`、转绝对路径）。 */
  resolved: string;
  /** 父目录；路径指向文件时用它跳转。 */
  parent: string | null;
}

export interface HistoryRow {
  id: number;
  content: string;
  timestamp: number;
  kind: string;
}

export interface SystemInfoDto {
  cpuUsage: number;
  memoryUsage: number;
  diskUsage: number;
  networkUpload: number;
  networkDownload: number;
  cpuHistory: number[];
  /** 当前进程总数（取自进程缓存）。 */
  processCount: number;
}

export type ThemeMode = 'system' | 'light' | 'dark';
export type Accent = 'signal' | 'haze' | 'moss' | 'amber';
export type Locale = 'zh-hans' | 'en';

export interface Settings {
  showMenuBar: boolean;
  autoRefreshInterval: number;
  processListLimit: number;
  enableNetworkMonitor: boolean;
  themeMode: ThemeMode;
  accent: Accent;
  launchAtLogin: boolean;
  globalShortcutEnabled: boolean;
  locale: Locale;
}

export type SettingsPatch = Partial<Settings>;

export interface Notice {
  kind: 'info' | 'error';
  message: string;
}

export type TabId = 'processes' | 'files' | 'clipboard';
