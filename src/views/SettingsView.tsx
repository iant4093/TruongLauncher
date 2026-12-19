import React, { useEffect, useState } from 'react';
import { notifyError } from '../store/feedback';
import { useLauncherStore } from '../store/useLauncherStore';
import { isTauri } from '../lib/tauri';
import { UpdateSettingsCard } from '../components/UpdateSettingsCard';
import { SectionTitle, ToggleRow, ViewHeader } from '../components/ui';
import { ThemePicker } from '../theme/ThemePicker';
import { AboutCard } from '../components/AboutCard';

const RELEASES_URL = 'https://github.com/iant4093/TruongLauncher/releases';

const LaunchAtLogin: React.FC = () => {
  const [enabled, setEnabled] = useState<boolean | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (!isTauri()) return;
    void import('@tauri-apps/plugin-autostart')
      .then((m) => m.isEnabled())
      .then(setEnabled)
      .catch(() => setEnabled(false));
  }, []);
  const change = async (next: boolean) => {
    setBusy(true);
    try {
      const m = await import('@tauri-apps/plugin-autostart');
      if (next) await m.enable();
      else await m.disable();
      setEnabled(await m.isEnabled());
    } catch (err) {
      notifyError(err, "Couldn't change Open at login");
    } finally {
      setBusy(false);
    }
  };
  return (
    <ToggleRow
      label="Open at login"
      checked={enabled ?? false}
      disabled={enabled === null || busy}
      onChange={(next) => void change(next)}
    />
  );
};

export const SettingsView: React.FC = () => {
  const info = useLauncherStore((s) => s.info);
  const setAppsAutoUpdate = useLauncherStore((s) => s.setAppsAutoUpdate);
  const [saving, setSaving] = useState(false);

  return (
    <div className="view-content settings-view">
      <ViewHeader title="Settings" />

      <SectionTitle>Your apps</SectionTitle>
      <div className="card">
        <div className="card-body">
          <ToggleRow
            label="Update apps automatically"
            description="Updates closed apps while you're away. Open apps update themselves."
            checked={info?.appsAutoUpdate ?? false}
            disabled={!info || saving}
            onChange={(next) => {
              setSaving(true);
              void setAppsAutoUpdate(next).finally(() => setSaving(false));
            }}
          />
        </div>
      </div>

      <SectionTitle>General</SectionTitle>
      <div className="card">
        <div className="card-body">
          <LaunchAtLogin />
        </div>
      </div>

      <SectionTitle>Theme</SectionTitle>
      <div className="card">
        <div className="card-body">
          <ThemePicker />
        </div>
      </div>

      <SectionTitle>TruongLauncher updates</SectionTitle>
      {isTauri() && (
        <UpdateSettingsCard
          appName="TruongLauncher"
          currentVersion={info?.version ?? '…'}
          releasesUrl={RELEASES_URL}
          onError={(err, context) => notifyError(err, context)}
          autoUpdate
        />
      )}

      <SectionTitle>About</SectionTitle>
      <AboutCard onError={(err, context) => notifyError(err, context)} />
    </div>
  );
};
