import React from 'react';
import { CheckCircle2, RefreshCw } from 'lucide-react';
import { useLauncherStore } from '../store/useLauncherStore';
import { AppCard } from '../components/AppCard';
import { EmptyState, ViewHeader } from '../components/ui';
import { CheckButton } from './LibraryView';
import { formatAgo } from '../lib/tauri';

export const UpdatesView: React.FC = () => {
  const apps = useLauncherStore((s) => s.apps);
  const checkedAt = useLauncherStore((s) => s.checkedAt);
  const updatingAll = useLauncherStore((s) => s.updatingAll);
  const updateAll = useLauncherStore((s) => s.updateAll);

  const pending = apps.filter((a) => a.updateAvailable);
  const closed = pending.filter((a) => !a.running && !a.task);
  const open = pending.filter((a) => a.running);

  return (
    <div className="view-content">
      <ViewHeader
        title="Updates"
        subtitle={checkedAt ? `Checked ${formatAgo(checkedAt)}` : undefined}
        actions={
          <>
            <CheckButton />
            <button
              type="button"
              className="button button-primary"
              disabled={closed.length === 0 || updatingAll}
              onClick={() => void updateAll()}
            >
              <RefreshCw size={14} className={updatingAll ? 'spin' : undefined} />
              {updatingAll ? 'Updating…' : closed.length > 1 ? `Update all ${closed.length}` : 'Update all'}
            </button>
          </>
        }
      />
      {open.length > 0 && (
        <div className="warn-banner">
          {open.map((a) => a.name).join(', ')} {open.length === 1 ? 'is' : 'are'} open. Update all leaves open
          apps alone; use Quit and update, or let {open.length === 1 ? 'it' : 'them'} update when closed.
        </div>
      )}
      {pending.length === 0 ? (
        <EmptyState
          icon={<CheckCircle2 size={28} strokeWidth={1.5} />}
          title="Everything is up to date"
          description="New versions show up here. The launcher checks when it opens and every 6 hours."
        />
      ) : (
        <div className="app-list">
          {pending.map((app) => (
            <AppCard key={app.id} app={app} />
          ))}
        </div>
      )}
    </div>
  );
};
