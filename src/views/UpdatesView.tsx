import React, { useEffect, useState } from 'react';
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
  const updateSelected = useLauncherStore((s) => s.updateSelected);

  const pending = apps.filter((a) => a.updateAvailable);
  const pendingKey = pending.map((a) => a.id).join(',');
  // Every app starts ticked; an unticked one stays unticked while it still has an update.
  const [unticked, setUnticked] = useState<Set<string>>(() => new Set());
  useEffect(() => {
    const ids = new Set(pendingKey.split(','));
    setUnticked((prev) => {
      const next = new Set([...prev].filter((id) => ids.has(id)));
      return next.size === prev.size ? prev : next;
    });
  }, [pendingKey]);

  const selectable = pending.filter((a) => !a.task);
  const selected = selectable.filter((a) => !unticked.has(a.id));
  const allTicked = selectable.length > 0 && selected.length === selectable.length;
  const openCount = selected.filter((a) => a.running).length;

  const toggle = (id: string, on: boolean) =>
    setUnticked((prev) => {
      const next = new Set(prev);
      if (on) next.delete(id);
      else next.add(id);
      return next;
    });
  const toggleAll = (on: boolean) => setUnticked(on ? new Set() : new Set(selectable.map((a) => a.id)));

  const label = updatingAll
    ? 'Updating…'
    : selected.length === 0
      ? 'Update'
      : allTicked
        ? `Update all ${selected.length > 1 ? selected.length : ''}`.trim()
        : `Update ${selected.length}`;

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
              disabled={selected.length === 0 || updatingAll}
              onClick={() => void updateSelected(selected)}
            >
              <RefreshCw size={14} className={updatingAll ? 'spin' : undefined} />
              {label}
            </button>
          </>
        }
      />
      {pending.length === 0 ? (
        <EmptyState
          icon={<CheckCircle2 size={28} strokeWidth={1.5} />}
          title="Everything is up to date"
          description="New versions show up here. The launcher checks when it opens and every 6 hours."
        />
      ) : (
        <>
          <div className="select-bar">
            <label className="check-row">
              <input
                type="checkbox"
                checked={allTicked}
                disabled={selectable.length === 0 || updatingAll}
                onChange={(e) => toggleAll(e.target.checked)}
              />
              <span>Select all</span>
            </label>
            {openCount > 0 && (
              <span className="select-note">
                {openCount === 1 ? '1 open app quits' : `${openCount} open apps quit`}, updates and opens again
              </span>
            )}
          </div>
          <div className="app-list">
            {pending.map((app) => (
              <AppCard
                key={app.id}
                app={app}
                select={
                  app.task
                    ? undefined
                    : {
                        checked: !unticked.has(app.id),
                        disabled: updatingAll,
                        onChange: (on) => toggle(app.id, on),
                      }
                }
              />
            ))}
          </div>
        </>
      )}
    </div>
  );
};
