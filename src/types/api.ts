// Mirrors the structs in src-tauri/src/apps.rs and commands.rs.

export type NavTab = 'library' | 'updates' | 'settings';

export type AppKind = 'desktop' | 'mac' | 'iphone' | 'web';

export type Platforms = 'macAndWindows' | 'macOnly' | 'iphone' | 'web';

export type TaskAction = 'installing' | 'updating' | 'uninstalling' | 'downloading' | 'quitting';

export interface TaskView {
  action: TaskAction;
  downloaded: number;
  total: number | null;
}

export interface AppView {
  id: string;
  name: string;
  blurb: string;
  kind: AppKind;
  platforms: Platforms;
  installable: boolean;
  unavailable: string | null;
  installedVersion: string | null;
  latestVersion: string | null;
  updateAvailable: boolean;
  running: boolean;
  task: TaskView | null;
  error: string | null;
  checkError: string | null;
  notes: string | null;
  lastDownloaded: string | null;
  selfUpdates: boolean;
}

export interface UpdateAllResult {
  updated: string[];
  skippedRunning: string[];
  failed: string[];
}

export interface LauncherInfo {
  version: string;
  os: 'macos' | 'windows' | 'other';
  appsAutoUpdate: boolean;
}
