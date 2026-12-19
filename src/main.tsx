import './theme/themes';
import React from 'react';
import ReactDOM from 'react-dom/client';
import { App } from './App';
import { ErrorBoundary } from './components/ErrorBoundary';
import './styles/theme.css';
import './styles/motion.css';
import { installMotion } from './lib/motion';
import { installAppShell } from './lib/appShell';
import './styles/launcher.css';
import './blockPrint';
import { loadAppSettings } from './lib/appSettings';
import { initialPage, rememberPage } from './lib/lastPage';
import { useLauncherStore } from './store/useLauncherStore';

installMotion();
installAppShell({ appName: 'TruongLauncher', main: true });

// Keep the web view's own right-click menu (Reload, Back, Print) out of the app.
// Text boxes keep theirs for copy and paste.
document.addEventListener('contextmenu', (event) => {
  const target = event.target instanceof Element ? event.target : null;
  if (target?.closest('input, textarea, [contenteditable="true"]')) return;
  event.preventDefault();
});

// settings.json is read before the first paint, so the app opens on the page it was left on.
void loadAppSettings().then(() => {
  useLauncherStore.setState({
    activeNav: initialPage(['library', 'updates', 'settings'] as const, 'library'),
  });
  useLauncherStore.subscribe((state, prev) => {
    if (state.activeNav !== prev.activeNav) rememberPage(state.activeNav);
  });
  ReactDOM.createRoot(document.getElementById('root')!).render(
    <React.StrictMode>
      <ErrorBoundary>
        <App />
      </ErrorBoundary>
    </React.StrictMode>,
  );
});
