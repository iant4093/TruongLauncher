import { create } from 'zustand';
import { api, isTauri, listen } from '../lib/tauri';
import type { AppView, LauncherInfo, NavTab } from '../types/api';
import { confirmAction, notifyError, notifyInfo, notifySuccess } from './feedback';

interface LauncherState {
  activeNav: NavTab;
  apps: AppView[];
  info: LauncherInfo | null;
  loaded: boolean;
  /** When the newest versions were last read, in milliseconds. */
  checkedAt: number | null;
  checking: boolean;
  updatingAll: boolean;
  setActiveNav: (tab: NavTab) => void;
  init: () => Promise<void>;
  refresh: () => Promise<void>;
  check: (force: boolean) => Promise<void>;
  install: (app: AppView) => Promise<void>;
  quitAndUpdate: (app: AppView) => Promise<void>;
  /** Updates the chosen apps together. Open ones are quit, updated and opened again. */
  updateSelected: (apps: AppView[]) => Promise<void>;
  uninstall: (app: AppView, deleteData: boolean) => Promise<void>;
  open: (app: AppView) => Promise<void>;
  openPage: (app: AppView) => Promise<void>;
  cancel: (app: AppView) => Promise<void>;
  clearError: (app: AppView) => Promise<void>;
  downloadIpa: (app: AppView) => Promise<void>;
  setAppsAutoUpdate: (enabled: boolean) => Promise<void>;
}

let started = false;

/** Shows an error as a toast unless the app's card already shows the same message. */
function reportFailure(id: string, err: unknown) {
  const message = typeof err === 'string' ? err : err instanceof Error ? err.message : String(err);
  if (message === 'Cancelled') return;
  const app = useLauncherStore.getState().apps.find((a) => a.id === id);
  if (app?.error === message) return;
  notifyError(message);
}

export const useLauncherStore = create<LauncherState>((set, get) => ({
  activeNav: 'library',
  apps: [],
  info: null,
  loaded: false,
  checkedAt: null,
  checking: false,
  updatingAll: false,

  setActiveNav: (tab) => set({ activeNav: tab }),

  init: async () => {
    if (started || !isTauri()) return;
    started = true;
    await listen<AppView[]>('apps-changed', (apps) => set({ apps, loaded: true }));
    await listen<string>('navigate-tab', (tab) => {
      if (tab === 'library' || tab === 'updates' || tab === 'settings') set({ activeNav: tab });
    });
    try {
      const [info, apps] = await Promise.all([api.info(), api.listApps()]);
      set({ info, apps, loaded: true });
    } catch (err) {
      notifyError(err, 'Could not load your apps');
    }
    void get().check(false);
  },

  refresh: async () => {
    if (!isTauri()) return;
    try {
      set({ apps: await api.listApps(), loaded: true });
    } catch {
      // The next refresh tries again.
    }
  },

  check: async (force) => {
    if (!isTauri() || get().checking) return;
    set({ checking: true });
    try {
      const apps = await api.checkApps(force);
      set({ apps, loaded: true, checkedAt: Date.now() });
      if (force) {
        const failed = apps.filter((a) => a.checkError);
        if (failed.length > 0) {
          notifyError(
            `Couldn't check ${failed.map((a) => a.name).join(', ')}. Check the connection.`,
          );
        }
      }
    } catch (err) {
      notifyError(err, "Couldn't check for new versions");
    } finally {
      set({ checking: false });
    }
  },

  install: async (app) => {
    try {
      notifySuccess(await api.install(app.id));
    } catch (err) {
      reportFailure(app.id, err);
    }
  },

  quitAndUpdate: async (app) => {
    const ok = await confirmAction(
      `Quit ${app.name} and update it?`,
      'Quit and update',
      `${app.name} closes once ${app.latestVersion ?? 'the new version'} has downloaded, then updates and opens again. Anything unsaved in it may be lost.`,
      'primary',
    );
    if (!ok) return;
    try {
      notifySuccess(await api.quitAndUpdate(app.id));
    } catch (err) {
      reportFailure(app.id, err);
    }
  },

  updateSelected: async (apps) => {
    if (get().updatingAll || apps.length === 0) return;
    const open = apps.filter((a) => a.running);
    if (open.length > 0) {
      const names = open.map((a) => a.name).join(', ');
      const ok = await confirmAction(
        open.length === 1 ? `Quit ${names} and update it?` : `Quit ${names} and update them?`,
        'Quit and update',
        `${open.length === 1 ? 'It closes' : 'They close'} once the new version has downloaded, then update${open.length === 1 ? 's' : ''} and open${open.length === 1 ? 's' : ''} again. Anything unsaved may be lost.`,
        'primary',
      );
      if (!ok) return;
    }
    set({ updatingAll: true });
    try {
      const result = await api.updateApps(apps.map((a) => a.id));
      const parts: string[] = [];
      if (result.updated.length > 0) parts.push(`Updated ${result.updated.join(', ')}.`);
      if (result.failed.length > 0) parts.push(`${result.failed.join(', ')} didn't update.`);
      if (parts.length === 0) parts.push('Everything is up to date.');
      const message = parts.join(' ');
      if (result.failed.length > 0) notifyError(message);
      else if (result.updated.length > 0) notifySuccess(message);
      else notifyInfo(message);
    } catch (err) {
      notifyError(err, "Couldn't update apps");
    } finally {
      set({ updatingAll: false });
    }
  },

  uninstall: async (app, deleteData) => {
    try {
      notifySuccess(await api.uninstall(app.id, deleteData));
    } catch (err) {
      reportFailure(app.id, err);
    }
  },

  open: async (app) => {
    try {
      await api.open(app.id);
      // The running dot appears once the app has started.
      window.setTimeout(() => void get().refresh(), 1500);
    } catch (err) {
      notifyError(err, `Couldn't open ${app.name}`);
    }
  },

  openPage: async (app) => {
    try {
      await api.openPage(app.id);
    } catch (err) {
      notifyError(err, `Couldn't open the ${app.name} page`);
    }
  },

  cancel: async (app) => {
    try {
      await api.cancel(app.id);
    } catch (err) {
      notifyError(err);
    }
  },

  clearError: async (app) => {
    try {
      await api.clearError(app.id);
    } catch {
      // Nothing to do: the message stays until the next action.
    }
  },

  downloadIpa: async (app) => {
    try {
      const saved = await api.downloadIpa(app.id);
      if (saved) notifySuccess(saved);
    } catch (err) {
      reportFailure(app.id, err);
    }
  },

  setAppsAutoUpdate: async (enabled) => {
    try {
      set({ info: await api.setAppsAutoUpdate(enabled) });
    } catch (err) {
      notifyError(err, "Couldn't change automatic updates");
    }
  },
}));
