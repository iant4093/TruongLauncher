import React from 'react';
import { RefreshCw } from 'lucide-react';
import { formatAgo } from '../lib/tauri';
import { useLauncherStore } from '../store/useLauncherStore';
import type { AppView } from '../types/api';
import { AppCard } from '../components/AppCard';
import { EmptyState, SectionTitle, ViewHeader } from '../components/ui';

const GROUPS: ReadonlyArray<readonly [AppView['kind'], string]> = [
  ['desktop', 'Mac and Windows'],
  ['mac', 'Mac only'],
  ['iphone', 'iPhone'],
  ['web', 'Website'],
];

export const CheckButton: React.FC = () => {
  const checking = useLauncherStore((s) => s.checking);
  const check = useLauncherStore((s) => s.check);
  return (
    <button type="button" className="button" disabled={checking} onClick={() => void check(true)}>
      <RefreshCw size={14} className={checking ? 'spin' : undefined} />
      {checking ? 'Checking…' : 'Check now'}
    </button>
  );
};

export const LibraryView: React.FC = () => {
  const apps = useLauncherStore((s) => s.apps);
  const loaded = useLauncherStore((s) => s.loaded);
  const checkedAt = useLauncherStore((s) => s.checkedAt);

  return (
    <div className="view-content">
      <ViewHeader
        title="Your apps"
        subtitle={checkedAt ? `Newest versions checked ${formatAgo(checkedAt)}` : 'Install, open and update every app'}
        actions={<CheckButton />}
      />
      {!loaded ? (
        <EmptyState title="Loading your apps…" />
      ) : (
        GROUPS.map(([kind, title]) => {
          const group = apps.filter((a) => a.kind === kind);
          if (group.length === 0) return null;
          return (
            <section key={kind} className="app-group">
              <SectionTitle>{title}</SectionTitle>
              {kind === 'iphone' && (
                <div className="group-note">
                  Download saves the newest build where you choose, ready to install with your own tools.
                </div>
              )}
              <div className="app-list">
                {group.map((app) => (
                  <AppCard key={app.id} app={app} />
                ))}
              </div>
            </section>
          );
        })
      )}
    </div>
  );
};
