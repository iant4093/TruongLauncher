import React, { useEffect, useLayoutEffect, useRef } from 'react';
import { RefreshCw, Settings as SettingsIcon } from 'lucide-react';
import { useLauncherStore } from './store/useLauncherStore';
import { isTauri } from './lib/tauri';
import type { NavTab } from './types/api';
import { FeedbackHost } from './components/Feedback';
import { UpdateNotice } from './components/UpdateNotice';
import { LauncherSidebar } from './components/LauncherSidebar';
import { Badge } from './components/ui';
import {
  WindowsCaptionButtons,
  ensureWindowStateWatcher,
  isWindowsPlatform,
} from './components/WindowControls';
import { LibraryView } from './views/LibraryView';
import { UpdatesView } from './views/UpdatesView';
import { SettingsView } from './views/SettingsView';
import { taskLabel } from './components/AppCard';
import { WhatsNewNotice } from './components/WhatsNewNotice';
import { ContextMenuHost } from './components/ContextMenu';
import { notifyError } from './store/feedback';

const nativeMacTitlebar = typeof navigator !== 'undefined' && /Mac/.test(navigator.platform);
const windowsCaption = !nativeMacTitlebar && isWindowsPlatform();

const NAV_TITLES: Record<NavTab, string> = {
  library: 'Apps',
  updates: 'Updates',
  settings: 'Settings',
};

/** While the window is in front, which apps are open is read every few seconds. */
const FOCUSED_REFRESH_MS = 4000;

const MemoLibraryView = React.memo(LibraryView);
const MemoUpdatesView = React.memo(UpdatesView);
const MemoSettingsView = React.memo(SettingsView);

const HeaderProgressBadge: React.FC = () => {
  const label = useLauncherStore((s) => {
    const busy = s.apps.filter((a) => a.task);
    if (busy.length === 0) return null;
    if (busy.length > 1) return `${busy.length} apps working…`;
    return `${busy[0].name}: ${taskLabel(busy[0].task!)}`;
  });
  if (!label) return null;
  return <Badge tone="info">{label}</Badge>;
};

export const App: React.FC = () => {
  const activeNav = useLauncherStore((s) => s.activeNav);
  const init = useLauncherStore((s) => s.init);
  const viewportRef = useRef<HTMLDivElement>(null);
  const scrollByTabRef = useRef<Partial<Record<NavTab, number>>>({});

  useLayoutEffect(() => {
    const vp = viewportRef.current;
    if (!vp) return;
    vp.scrollTop = scrollByTabRef.current[activeNav] ?? 0;
  }, [activeNav]);

  useEffect(() => {
    void init();
    if (isTauri()) {
      ensureWindowStateWatcher();
      if (windowsCaption) {
        document.documentElement.classList.add('tauri-frameless');
        document.body.classList.add('tauri-transparent');
      }
    }
  }, [init]);

  // Only while the window is focused: notice apps opened or closed elsewhere, and recheck versions
  // when the window comes back (the app reuses a check from the last 10 minutes).
  useEffect(() => {
    if (!isTauri()) return;
    let timer: number | undefined;
    const tick = () => {
      window.clearTimeout(timer);
      if (!document.hasFocus() || document.visibilityState === 'hidden') return;
      void useLauncherStore.getState().refresh();
      timer = window.setTimeout(tick, FOCUSED_REFRESH_MS);
    };
    const onFocus = () => {
      void useLauncherStore.getState().check(false);
      tick();
    };
    const onBlur = () => window.clearTimeout(timer);
    window.addEventListener('focus', onFocus);
    window.addEventListener('blur', onBlur);
    document.addEventListener('visibilitychange', tick);
    tick();
    return () => {
      window.clearTimeout(timer);
      window.removeEventListener('focus', onFocus);
      window.removeEventListener('blur', onBlur);
      document.removeEventListener('visibilitychange', tick);
    };
  }, []);

  // Command+comma on a Mac, Ctrl+comma on Windows: opens Settings, like other desktop apps.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== ',' || e.repeat || e.altKey || e.shiftKey || !(e.metaKey || e.ctrlKey)) return;
      e.preventDefault();
      useLauncherStore.getState().setActiveNav('settings');
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  const frameClass = [
    'app-window-frame studio-shell',
    nativeMacTitlebar ? 'native-titlebar' : '',
    windowsCaption ? 'windows-caption' : '',
  ]
    .filter(Boolean)
    .join(' ');

  return (
    <div className={frameClass}>
      <ContextMenuHost
        appItems={() => [
          {
            label: 'Check for updates',
            icon: <RefreshCw size={14} />,
            run: () => useLauncherStore.getState().check(true),
          },
          {
            label: 'Settings',
            icon: <SettingsIcon size={14} />,
            run: () => useLauncherStore.getState().setActiveNav('settings'),
          },
        ]}
        onError={(err, title) => notifyError(err, title)}
      />
      <LauncherSidebar />
      <main className="workspace">
        <header className="workspace-header" data-tauri-drag-region>
          <span className="workspace-title" data-tauri-drag-region>
            {NAV_TITLES[activeNav]}
          </span>
          <div className="workspace-controls">
            <HeaderProgressBadge />
          </div>
          {isTauri() && windowsCaption && <WindowsCaptionButtons />}
        </header>

        <div className="workspace-body">
          <div
            className="content-viewport"
            ref={viewportRef}
            onScroll={(e) => {
              scrollByTabRef.current[activeNav] = e.currentTarget.scrollTop;
            }}
          >
            <div style={{ display: activeNav === 'library' ? undefined : 'none' }}>
              <MemoLibraryView />
            </div>
            <div style={{ display: activeNav === 'updates' ? undefined : 'none' }}>
              <MemoUpdatesView />
            </div>
            <div style={{ display: activeNav === 'settings' ? undefined : 'none' }}>
              <MemoSettingsView />
            </div>
          </div>
        </div>
      </main>
      <FeedbackHost floatingToasts={false} />
      <WhatsNewNotice appName="TruongLauncher" />
      <UpdateNotice
        appName="TruongLauncher"
        enabled={isTauri()}
        hidden={activeNav === 'settings'}
        check={checkUpdateInBackground}
        onView={() => useLauncherStore.getState().setActiveNav('settings')}
      />
    </div>
  );
};

/** Background check for a newer TruongLauncher; Settings has the Install button. */
async function checkUpdateInBackground(): Promise<string | null> {
  if (!isTauri()) return null;
  const core = await import('@tauri-apps/api/core');
  const status = await core.invoke<{ available: boolean; version: string | null }>(
    'check_update_feed',
  );
  return status.available && status.version ? status.version : null;
}
