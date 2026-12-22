import { afterEach, expect, it } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { SettingsView } from '../src/views/SettingsView';
import { useLauncherStore } from '../src/store/useLauncherStore';
import { mockCommands, resetTauriMock } from './tauriMock';

afterEach(resetTauriMock);

it('opts managed apps in and out without changing the launcher’s own updater', async () => {
  const info = { version: '1.0.0', os: 'macos' as const, appsAutoUpdate: false };
  const calls = mockCommands({
    set_apps_auto_update: ({ enabled }) => ({ ...info, appsAutoUpdate: enabled }),
    'plugin:autostart|is_enabled': () => false,
  });
  useLauncherStore.setState({ info });
  render(<SettingsView />);
  const toggle = screen.getByRole('checkbox', {
    name: /Update apps automatically/,
  }) as HTMLInputElement;
  expect(toggle.checked).toBe(false);
  for (const enabled of [true, false]) {
    fireEvent.click(toggle);
    await waitFor(() => {
      expect(useLauncherStore.getState().info?.appsAutoUpdate).toBe(enabled);
      expect(toggle.checked).toBe(enabled);
      expect(toggle.disabled).toBe(false);
    });
  }
  expect(
    calls.filter(([command]) => command.startsWith('set_') && command.endsWith('auto_update')),
  ).toEqual([
    ['set_apps_auto_update', { enabled: true }],
    ['set_apps_auto_update', { enabled: false }],
  ]);
});
