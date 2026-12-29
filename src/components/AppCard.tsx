import React, { useEffect, useId, useRef, useState } from 'react';
import { Download, ExternalLink, Globe, Play, RefreshCw, Trash2, X } from 'lucide-react';
import { formatBytes } from '../lib/format';
import { isTopEscapeLayer, popEscapeLayer, pushEscapeLayer } from '../lib/escapeStack';
import { useLauncherStore } from '../store/useLauncherStore';
import type { AppView, TaskView } from '../types/api';
import { Badge } from './ui';

const ACTION_TEXT: Record<TaskView['action'], string> = {
  installing: 'Installing',
  updating: 'Updating',
  uninstalling: 'Uninstalling',
  downloading: 'Downloading',
  quitting: 'Quitting',
};

/** What the app is doing now, in a few words. */
export function taskLabel(task: TaskView): string {
  if (task.action === 'uninstalling' || task.action === 'quitting')
    return `${ACTION_TEXT[task.action]}…`;
  if (task.total && task.downloaded >= task.total) {
    return task.action === 'downloading'
      ? 'Checking the download…'
      : `${ACTION_TEXT[task.action]}…`;
  }
  if (task.downloaded > 0) {
    return task.total
      ? `${ACTION_TEXT[task.action]}: ${formatBytes(task.downloaded)} of ${formatBytes(task.total)}`
      : `${ACTION_TEXT[task.action]}: ${formatBytes(task.downloaded)}`;
  }
  return `${ACTION_TEXT[task.action]}…`;
}

/** The version line under the name. */
export function versionLine(app: AppView): string {
  if (app.kind === 'web') return 'Opens in your browser';
  if (app.kind === 'iphone') {
    const newest = app.latestVersion ? `Newest ${app.latestVersion}` : 'Newest build unknown';
    return app.lastDownloaded ? `${newest} · You last saved ${app.lastDownloaded}` : newest;
  }
  if (!app.installable) return app.unavailable ?? 'Not available on this computer';
  const newest = app.latestVersion ? `Newest ${app.latestVersion}` : null;
  if (!app.installedVersion) return newest ? `Not installed · ${newest}` : 'Not installed';
  if (app.updateAvailable && newest) return `Version ${app.installedVersion} · ${newest}`;
  return `Version ${app.installedVersion}${app.latestVersion ? ' · Up to date' : ''}`;
}

const UninstallDialog: React.FC<{ app: AppView; onClose: () => void }> = ({ app, onClose }) => {
  const uninstall = useLauncherStore((s) => s.uninstall);
  const [deleteData, setDeleteData] = useState(false);
  const titleId = useId();
  const cancelRef = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    const layer = pushEscapeLayer();
    cancelRef.current?.focus();
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && isTopEscapeLayer(layer)) {
        event.preventDefault();
        event.stopPropagation();
        onClose();
      }
    };
    document.addEventListener('keydown', onKey, true);
    return () => {
      document.removeEventListener('keydown', onKey, true);
      popEscapeLayer(layer);
    };
  }, [onClose]);
  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="panel confirm-dialog"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby={titleId}
        onClick={(e) => e.stopPropagation()}
      >
        <h3 id={titleId}>Uninstall {app.name}?</h3>
        <p>
          {navigator.platform.startsWith('Win')
            ? `${app.name}'s uninstaller removes it`
            : `${app.name} moves to the Trash`}
          , with anything it runs in the background or at login, its logs and its caches. Its
          settings and library stay unless you tick the box. Your own photos, clips and exports are
          never deleted.
        </p>
        <label className="check-row">
          <input
            type="checkbox"
            checked={deleteData}
            onChange={(e) => setDeleteData(e.target.checked)}
          />
          <span>
            {app.id === 'truongcode'
              ? 'Also delete its window settings (sessions and sign-ins stay for the terminal app)'
              : 'Also delete its settings and data'}
          </span>
        </label>
        <div className="confirm-actions">
          <button type="button" ref={cancelRef} className="button" onClick={onClose}>
            Cancel
          </button>
          <button
            type="button"
            className="button button-danger"
            onClick={() => {
              onClose();
              void uninstall(app, deleteData);
            }}
          >
            Uninstall
          </button>
        </div>
      </div>
    </div>
  );
};

const Actions: React.FC<{ app: AppView; onUninstall: () => void }> = ({ app, onUninstall }) => {
  const install = useLauncherStore((s) => s.install);
  const quitAndUpdate = useLauncherStore((s) => s.quitAndUpdate);
  const open = useLauncherStore((s) => s.open);
  const downloadIpa = useLauncherStore((s) => s.downloadIpa);
  const cancel = useLauncherStore((s) => s.cancel);
  const updatingAll = useLauncherStore((s) => s.updatingAll);

  if (app.task) {
    const canCancel = app.task.action !== 'uninstalling' && app.task.action !== 'quitting';
    return canCancel ? (
      <button type="button" className="button" onClick={() => void cancel(app)}>
        Cancel
      </button>
    ) : null;
  }
  if (app.kind === 'web') {
    return (
      <button type="button" className="button button-primary" onClick={() => void open(app)}>
        <Globe size={14} /> Open
      </button>
    );
  }
  if (app.kind === 'iphone') {
    return (
      <button
        type="button"
        className="button button-primary"
        disabled={!app.latestVersion}
        onClick={() => void downloadIpa(app)}
      >
        <Download size={14} /> Download
      </button>
    );
  }
  if (!app.installable) return null;
  if (!app.installedVersion) {
    return (
      <button
        type="button"
        className="button button-primary"
        disabled={!app.latestVersion}
        onClick={() => void install(app)}
      >
        <Download size={14} /> Install
      </button>
    );
  }
  return (
    <>
      {app.updateAvailable &&
        (app.running ? (
          <button
            type="button"
            className="button"
            disabled={updatingAll}
            onClick={() => void quitAndUpdate(app)}
          >
            <RefreshCw size={14} /> Quit and update
          </button>
        ) : (
          <button
            type="button"
            className="button"
            disabled={updatingAll}
            onClick={() => void install(app)}
          >
            <RefreshCw size={14} /> Update
          </button>
        ))}
      <button type="button" className="button button-primary" onClick={() => void open(app)}>
        <Play size={14} /> Open
      </button>
      <button
        type="button"
        className="icon-button"
        title={app.running ? `Quit ${app.name} to uninstall it` : `Uninstall ${app.name}`}
        aria-label={`Uninstall ${app.name}`}
        disabled={app.running || updatingAll}
        onClick={onUninstall}
      >
        <Trash2 size={15} />
      </button>
    </>
  );
};

export interface CardSelect {
  checked: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
}

export const AppCard: React.FC<{ app: AppView; select?: CardSelect }> = ({ app, select }) => {
  const openPage = useLauncherStore((s) => s.openPage);
  const clearError = useLauncherStore((s) => s.clearError);
  const [confirmUninstall, setConfirmUninstall] = useState(false);
  const task = app.task;
  const percent = task?.total
    ? Math.min(100, Math.round((task.downloaded / task.total) * 100))
    : null;

  return (
    <div className="card app-card" data-testid={`app-${app.id}`}>
      <div className="app-card-main">
        {select && (
          <input
            type="checkbox"
            className="app-select"
            aria-label={`Update ${app.name}`}
            checked={select.checked}
            disabled={select.disabled}
            onChange={(e) => select.onChange(e.target.checked)}
          />
        )}
        <img className="app-icon" src={`/apps/${app.id}.png`} width={48} height={48} alt="" />
        <div className="app-card-text">
          <div className="app-card-title">
            <span className="app-name">{app.name}</span>
            {app.running && <Badge tone="ok">Open</Badge>}
            {app.updateAvailable && !task && <Badge tone="info">Update</Badge>}
          </div>
          <div className="app-blurb">{app.blurb}</div>
          <div className="app-version tabular">{task ? taskLabel(task) : versionLine(app)}</div>
        </div>
        <div className="app-card-actions">
          <Actions app={app} onUninstall={() => setConfirmUninstall(true)} />
          {app.kind !== 'web' && (
            <button
              type="button"
              className="icon-button"
              title="See it on GitHub"
              aria-label={`See ${app.name} on GitHub`}
              onClick={() => void openPage(app)}
            >
              <ExternalLink size={15} />
            </button>
          )}
        </div>
      </div>
      {task && (
        <div className="progress-bar app-progress" aria-hidden="true">
          <div
            className={percent === null ? 'is-indeterminate' : ''}
            style={{ width: `${percent ?? 35}%` }}
          />
        </div>
      )}
      {app.error && !task && (
        <div className="error-banner app-error" role="alert">
          <span>{app.error}</span>
          <button
            type="button"
            className="icon-button"
            aria-label="Dismiss"
            onClick={() => void clearError(app)}
          >
            <X size={13} />
          </button>
        </div>
      )}
      {confirmUninstall && <UninstallDialog app={app} onClose={() => setConfirmUninstall(false)} />}
    </div>
  );
};
