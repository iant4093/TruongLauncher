import React, { useCallback, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Download, ExternalLink, RefreshCw } from 'lucide-react';
import {
  MiniActions,
  MiniNote,
  MiniView,
  showCutText,
  useMiniViewVisibility,
  type MiniTone,
} from './MiniView';
import { api, isTauri, listen } from '../lib/tauri';
import type { AppView, TaskAction } from '../types/api';

const message = (err: unknown) => (err instanceof Error ? err.message : String(err));

const TASK_LABEL: Record<TaskAction, string> = {
  installing: 'Installing',
  updating: 'Updating',
  uninstalling: 'Removing',
  downloading: 'Downloading',
  quitting: 'Closing to update',
};

function appState(app: AppView): string {
  if (app.task) {
    const { action, downloaded, total } = app.task;
    const pct =
      total && total > 0 ? ` ${Math.min(100, Math.round((downloaded / total) * 100))}%` : '';
    return `${TASK_LABEL[action]}${pct}`;
  }
  if (app.error) return "Didn't finish";
  if (app.updateAvailable)
    return app.running ? 'Quit it to update' : `Update to ${app.latestVersion}`;
  if (app.running) return 'Running';
  return app.installedVersion ? `v${app.installedVersion}` : '';
}

export const TrayApp: React.FC = () => {
  const [apps, setApps] = useState<AppView[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const unlisten = useRef<(() => void) | null>(null);

  const refresh = useCallback(async () => {
    if (!isTauri()) return;
    try {
      setApps(await api.listApps());
      setError(null);
    } catch (err) {
      setError(message(err));
    }
  }, []);

  // Live updates only while the mini view is on screen.
  const visible = useRef(false);
  useMiniViewVisibility(
    () => {
      void refresh();
      if (visible.current) return;
      visible.current = true;
      void listen<AppView[]>('apps-changed', setApps).then((fn) => {
        if (visible.current && !unlisten.current) unlisten.current = fn;
        else fn();
      });
    },
    () => {
      visible.current = false;
      unlisten.current?.();
      unlisten.current = null;
    },
  );

  const installed = apps.filter(
    (a) => a.installedVersion && (a.kind === 'desktop' || a.kind === 'mac'),
  );
  const pending = apps.filter((a) => a.updateAvailable);
  // Apps that are open get updated from the launcher window, where it asks before closing them.
  const ready = pending.filter((a) => !a.task && !a.running);
  const working = apps.some((a) => a.task);

  let status: { label: string; tone: MiniTone } = { label: 'Up to date', tone: 'ok' };
  if (error && apps.length === 0) status = { label: 'Not loaded', tone: 'muted' };
  else if (working) status = { label: 'Working', tone: 'info' };
  else if (pending.length === 1) status = { label: '1 update', tone: 'warn' };
  else if (pending.length > 1) status = { label: `${pending.length} updates`, tone: 'warn' };

  const run = async (action: () => Promise<unknown>) => {
    setBusy(true);
    try {
      await action();
      setError(null);
    } catch (err) {
      setError(message(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <MiniView
      name="TruongLauncher"
      icon="/app-icon.png"
      status={status}
      error={error}
      onOpen={() => invoke('show_main_window_cmd')}
      onQuit={() => invoke('quit_launcher')}
      actions={
        <MiniActions>
          <button
            type="button"
            className="button"
            disabled={busy || ready.length === 0}
            title={
              ready.length > 0
                ? `Update ${ready.map((a) => a.name).join(', ')}`
                : 'Nothing to update'
            }
            onClick={() =>
              void run(async () => {
                const result = await api.updateApps(ready.map((a) => a.id));
                if (result.failed.length > 0)
                  setError(`${result.failed.join(', ')} didn't update.`);
              })
            }
          >
            <Download size={13} />
            <span>Update All</span>
          </button>
          <button
            type="button"
            className="button"
            disabled={busy || working}
            onClick={() => void run(async () => setApps(await api.checkApps(true)))}
          >
            <RefreshCw size={13} />
            <span>Check Now</span>
          </button>
        </MiniActions>
      }
    >
      {installed.length === 0
        ? !error && <MiniNote>No apps installed yet</MiniNote>
        : installed.map((app) => (
            <div key={app.id} className="mini-view-row">
              <span className="mini-view-label">{app.name}</span>
              <span className="row" style={{ minWidth: 0, gap: 4, marginRight: -5 }}>
                <span className="mini-view-value" onMouseEnter={showCutText}>
                  {appState(app)}
                </span>
                <button
                  type="button"
                  className="icon-button"
                  style={{ width: 22, height: 22, flexShrink: 0 }}
                  aria-label={`Open ${app.name}`}
                  title={`Open ${app.name}`}
                  disabled={app.task !== null}
                  onClick={() => void run(() => api.open(app.id))}
                >
                  <ExternalLink size={12} />
                </button>
              </span>
            </div>
          ))}
    </MiniView>
  );
};
