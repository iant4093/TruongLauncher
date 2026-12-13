import React from 'react';
import { Download, LayoutGrid, Settings as SettingsIcon } from 'lucide-react';
import { isTauri } from '../lib/tauri';
import { useLauncherStore } from '../store/useLauncherStore';
import type { NavTab } from '../types/api';
import { StatusBanner } from './Feedback';

const nativeMacTitlebar = typeof navigator !== 'undefined' && /Mac/.test(navigator.platform);

export const Sidebar: React.FC = () => {
  const activeNav = useLauncherStore((s) => s.activeNav);
  const setActiveNav = useLauncherStore((s) => s.setActiveNav);
  const apps = useLauncherStore((s) => s.apps);
  const loaded = useLauncherStore((s) => s.loaded);
  const checking = useLauncherStore((s) => s.checking);

  const installed = apps.filter((a) => a.installedVersion).length;
  const running = apps.filter((a) => a.running).length;
  const updates = apps.filter((a) => a.updateAvailable).length;
  const busy = apps.some((a) => a.task);

  const item = (key: NavTab, label: string, Icon: typeof LayoutGrid, count?: number) => (
    <button
      key={key}
      type="button"
      aria-current={activeNav === key ? 'page' : undefined}
      className={`nav-item ${activeNav === key ? 'is-active' : ''}`}
      onClick={() => setActiveNav(key)}
    >
      <Icon size={16} strokeWidth={1.6} />
      <span>{label}</span>
      {count ? <span className="nav-count">{count}</span> : null}
    </button>
  );

  return (
    <aside className="app-sidebar">
      {isTauri() && nativeMacTitlebar && <div className="sidebar-titlebar" data-tauri-drag-region />}
      <div className="app-brand" data-tauri-drag-region>
        <img src="/app-icon.png" width={23} height={23} alt="" />
        <span>TruongLauncher</span>
      </div>
      <nav aria-label="Primary navigation" className="sidebar-nav">
        {item('library', 'Apps', LayoutGrid)}
        {item('updates', 'Updates', Download, updates)}

        <div className="sidebar-spacer" />
        <StatusBanner />

        <button
          type="button"
          className={`sidebar-resources ${activeNav === 'updates' ? 'is-active' : ''}`}
          onClick={() => setActiveNav('updates')}
        >
          <div className="resource-row">
            <span>Installed</span>
            <span>{loaded ? installed : '…'}</span>
          </div>
          <div className="resource-row">
            <span>Open</span>
            <span>{loaded ? running : '…'}</span>
          </div>
          <div className="resource-row">
            <span>Updates</span>
            <span className="row" style={{ gap: 5 }}>
              <span className={`ws-dot ${updates > 0 ? 'is-warn' : loaded ? 'is-connected' : ''}`} aria-hidden="true" />
              <span>{busy ? 'Working…' : checking && !loaded ? 'Checking…' : updates > 0 ? `${updates} ready` : 'Up to date'}</span>
            </span>
          </div>
        </button>

        {item('settings', 'Settings', SettingsIcon)}
      </nav>
    </aside>
  );
};
