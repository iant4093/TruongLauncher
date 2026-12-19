// TruongLauncher's pages and status card on the shared sidebar (Sidebar.tsx).
import React from 'react';
import { Download, LayoutGrid } from 'lucide-react';
import { useLauncherStore } from '../store/useLauncherStore';
import type { NavTab } from '../types/api';
import { Sidebar } from './Sidebar';

export const LauncherSidebar: React.FC = () => {
  const activeNav = useLauncherStore((s) => s.activeNav);
  const setActiveNav = useLauncherStore((s) => s.setActiveNav);
  const apps = useLauncherStore((s) => s.apps);
  const loaded = useLauncherStore((s) => s.loaded);
  const checking = useLauncherStore((s) => s.checking);

  const installed = apps.filter((a) => a.installedVersion).length;
  const running = apps.filter((a) => a.running).length;
  const updates = apps.filter((a) => a.updateAvailable).length;
  const busy = apps.some((a) => a.task);

  return (
    <Sidebar<NavTab>
      appName="TruongLauncher"
      active={activeNav}
      onSelect={setActiveNav}
      pages={[
        { key: 'library', label: 'Apps', icon: LayoutGrid },
        { key: 'updates', label: 'Updates', icon: Download, count: updates },
      ]}
      status={{
        page: 'updates',
        rows: [
          { label: 'Installed', value: loaded ? installed : '…' },
          { label: 'Open', value: loaded ? running : '…' },
          {
            label: 'Updates',
            dot: updates > 0 ? 'warn' : loaded ? 'ok' : 'off',
            value: busy
              ? 'Working…'
              : checking && !loaded
                ? 'Checking…'
                : updates > 0
                  ? `${updates} ready`
                  : 'Up to date',
          },
        ],
      }}
    />
  );
};
