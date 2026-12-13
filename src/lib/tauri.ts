import type { AppView, LauncherInfo, UpdateAllResult } from '../types/api';

/** True inside the desktop app; false in a browser or a test, where these calls do nothing. */
export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) throw new Error('Only available in the desktop app.');
  const core = await import('@tauri-apps/api/core');
  return core.invoke<T>(cmd, args);
}

export async function listen<T>(event: string, handler: (payload: T) => void): Promise<() => void> {
  if (!isTauri()) return () => {};
  const api = await import('@tauri-apps/api/event');
  return api.listen<T>(event, (ev) => handler(ev.payload));
}

export const api = {
  info: () => invoke<LauncherInfo>('get_launcher_info'),
  listApps: () => invoke<AppView[]>('list_apps'),
  checkApps: (force: boolean) => invoke<AppView[]>('check_apps', { force }),
  install: (id: string) => invoke<string>('install_app', { id }),
  quitAndUpdate: (id: string) => invoke<string>('quit_and_update_app', { id }),
  updateApps: (ids: string[]) => invoke<UpdateAllResult>('update_apps', { ids }),
  uninstall: (id: string, deleteData: boolean) => invoke<string>('uninstall_app', { id, deleteData }),
  open: (id: string) => invoke<void>('open_app', { id }),
  openPage: (id: string) => invoke<void>('open_app_page', { id }),
  cancel: (id: string) => invoke<void>('cancel_app_task', { id }),
  clearError: (id: string) => invoke<void>('clear_app_error', { id }),
  downloadIpa: (id: string) => invoke<string | null>('download_ipa', { id }),
  setAppsAutoUpdate: (enabled: boolean) => invoke<LauncherInfo>('set_apps_auto_update', { enabled }),
};

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 ** 2) return `${(bytes / 1024).toFixed(0)} KB`;
  if (bytes < 1024 ** 3) return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
  return `${(bytes / 1024 ** 3).toFixed(2)} GB`;
}

/** "a few seconds ago", "5 min ago", "2 h ago" for a time in milliseconds. */
export function formatAgo(at: number, now = Date.now()): string {
  const s = Math.max(0, Math.round((now - at) / 1000));
  if (s < 45) return 'just now';
  const m = Math.round(s / 60);
  if (m < 60) return `${m} min ago`;
  const h = Math.round(m / 60);
  if (h < 24) return `${h} h ago`;
  const d = Math.round(h / 24);
  return d === 1 ? 'yesterday' : `${d} days ago`;
}
