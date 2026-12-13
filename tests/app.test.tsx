import { describe, expect, it } from 'vitest';
import { act, render, screen } from '@testing-library/react';
import { App } from '../src/App';
import { AppCard, taskLabel, versionLine } from '../src/components/AppCard';
import { useLauncherStore } from '../src/store/useLauncherStore';
import type { AppView } from '../src/types/api';
import { formatAgo } from '../src/lib/tauri';

function app(overrides: Partial<AppView> = {}): AppView {
  return {
    id: 'truongphoto',
    name: 'TruongPhoto',
    blurb: 'Photo library',
    kind: 'desktop',
    platforms: 'macAndWindows',
    installable: true,
    unavailable: null,
    installedVersion: '0.1.140',
    latestVersion: '0.1.150',
    updateAvailable: true,
    running: false,
    task: null,
    error: null,
    checkError: null,
    notes: null,
    lastDownloaded: null,
    selfUpdates: true,
    ...overrides,
  };
}

describe('version line', () => {
  it('shows both versions when an update is ready', () => {
    expect(versionLine(app())).toBe('Version 0.1.140 · Newest 0.1.150');
  });
  it('says up to date', () => {
    expect(versionLine(app({ installedVersion: '0.1.150', updateAvailable: false }))).toBe(
      'Version 0.1.150 · Up to date',
    );
  });
  it('says when an app is not installed', () => {
    expect(versionLine(app({ installedVersion: null, updateAvailable: false }))).toBe(
      'Not installed · Newest 0.1.150',
    );
  });
  it('explains apps that cannot be installed here', () => {
    expect(versionLine(app({ installable: false, unavailable: 'Mac only' }))).toBe('Mac only');
  });
  it('shows the last saved iPhone build', () => {
    expect(
      versionLine(app({ kind: 'iphone', latestVersion: 'Build 30', lastDownloaded: 'Build 29' })),
    ).toBe('Newest Build 30 · You last saved Build 29');
  });
});

describe('task label', () => {
  it('shows download progress', () => {
    expect(taskLabel({ action: 'updating', downloaded: 1024 * 1024, total: 4 * 1024 * 1024 })).toBe(
      'Updating: 1.0 MB of 4.0 MB',
    );
  });
  it('shows the install step once downloaded', () => {
    expect(taskLabel({ action: 'installing', downloaded: 10, total: 10 })).toBe('Installing…');
  });
});

describe('app card', () => {
  it('offers Update for a closed app', () => {
    render(<AppCard app={app()} />);
    expect(screen.getByRole('button', { name: /^Update$/ })).toBeTruthy();
    expect(screen.queryByRole('button', { name: /Quit and update/ })).toBeNull();
  });
  it('offers Quit and update for an open app and blocks uninstall', () => {
    render(<AppCard app={app({ running: true })} />);
    expect(screen.getByRole('button', { name: /Quit and update/ })).toBeTruthy();
    expect((screen.getByRole('button', { name: 'Uninstall TruongPhoto' }) as HTMLButtonElement).disabled).toBe(true);
  });
  it('offers Install when missing', () => {
    render(<AppCard app={app({ installedVersion: null, updateAvailable: false })} />);
    expect(screen.getByRole('button', { name: /Install/ })).toBeTruthy();
  });
  it('offers Download for iPhone apps and Open for the website', () => {
    render(<AppCard app={app({ id: 'truongcam', kind: 'iphone', installedVersion: null })} />);
    expect(screen.getByRole('button', { name: /Download/ })).toBeTruthy();
    render(<AppCard app={app({ id: 'photography', name: 'Website', kind: 'web' })} />);
    expect(screen.getByRole('button', { name: /Open/ })).toBeTruthy();
  });
  it('shows an error under the card', () => {
    render(<AppCard app={app({ error: 'The download did not pass its signature check' })} />);
    expect(screen.getByRole('alert').textContent).toContain('signature check');
  });
});

describe('app window', () => {
  it('lists apps by group and counts updates', () => {
    render(<App />);
    act(() => {
      useLauncherStore.setState({
        loaded: true,
        apps: [app(), app({ id: 'truongcam', name: 'TruongCam', kind: 'iphone', updateAvailable: false })],
      });
    });
    expect(screen.getByText('Mac and Windows')).toBeTruthy();
    expect(screen.getByText('iPhone')).toBeTruthy();
    expect(screen.getAllByText('TruongPhoto').length).toBeGreaterThan(0);
  });
});

describe('formatAgo', () => {
  it('reads naturally', () => {
    const now = 1_000_000_000;
    expect(formatAgo(now - 10_000, now)).toBe('just now');
    expect(formatAgo(now - 5 * 60_000, now)).toBe('5 min ago');
    expect(formatAgo(now - 3 * 3600_000, now)).toBe('3 h ago');
  });
});

describe('updates screen', () => {
  it('ticks every update, open apps too, and updates only what stays ticked', async () => {
    const { fireEvent } = await import('@testing-library/react');
    const { UpdatesView } = await import('../src/views/UpdatesView');
    act(() => {
      useLauncherStore.setState({
        loaded: true,
        apps: [
          app(),
          app({ id: 'truongsync', name: 'TruongSync', running: true }),
          app({ id: 'truongclips', name: 'TruongClips' }),
        ],
      });
    });
    const { container } = render(<UpdatesView />);
    const main = () => container.querySelector('.view-header .button-primary') as HTMLButtonElement;
    expect(screen.getByRole('button', { name: /Update all 3/ })).toBeTruthy();
    expect(screen.getByText('1 open app quits, updates and opens again')).toBeTruthy();
    fireEvent.click(screen.getByLabelText('Update TruongSync'));
    expect(screen.getByRole('button', { name: /^Update 2$/ })).toBeTruthy();
    expect(screen.queryByText(/open app quits/)).toBeNull();
    fireEvent.click(screen.getByLabelText('Select all'));
    expect(screen.getByRole('button', { name: /Update all 3/ })).toBeTruthy();
    fireEvent.click(screen.getByLabelText('Select all'));
    expect(main().textContent).toBe('Update');
    expect(main().disabled).toBe(true);
  });
});
