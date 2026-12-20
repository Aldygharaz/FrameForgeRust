import { useEffect, useState } from 'react';
import { ErrorBoundary } from './app/ErrorBoundary';
import { Shell } from './app/Shell';
import { useTauriEvents } from './app/useTauriEvents';
import { useStore } from './store';
import { api } from './lib/tauri';

export default function App() {
  const setTools = useStore((s) => s.setTools);
  const theme = useStore((s) => s.appSettings?.theme ?? 'dark');
  const setAppSettings = useStore((s) => s.setAppSettings);
  const showToast = useStore((s) => s.showToast);
  const [ready, setReady] = useState(false);
  useTauriEvents();

  // Load initial settings and tools before rendering
  useEffect(() => {
    let mounted = true;

    async function init() {
      try {
        const [toolsStatus, settingsState] = await Promise.all([
          api.getToolsStatus(false),
          api.getSettings(),
        ]);
        if (mounted) {
          setTools(toolsStatus);
          setAppSettings(settingsState.settings);
          if (settingsState.corrupt_recovered) {
            showToast('Settings were reset because the file was damaged.');
          }
          setReady(true);
        }
      } catch (err) {
        console.error('Failed to initialize app:', err);
        if (mounted) {
          setReady(true);
        }
      }
    }

    init();

    return () => {
      mounted = false;
    };
  }, [setTools, setAppSettings, showToast]);

  // Apply theme to documentElement
  useEffect(() => {
    const applyTheme = (isDark: boolean) => {
      document.documentElement.setAttribute('data-theme', isDark ? 'dark' : 'light');
    };

    if (theme === 'system') {
      const media = window.matchMedia('(prefers-color-scheme: dark)');
      applyTheme(media.matches);
      const listener = (e: MediaQueryListEvent) => applyTheme(e.matches);
      media.addEventListener('change', listener);
      return () => media.removeEventListener('change', listener);
    } else {
      applyTheme(theme === 'dark');
    }
  }, [theme]);

  if (!ready) {
    return <div style={{ minHeight: '100vh', background: '#0A0B0D' }} />;
  }

  return (
    <ErrorBoundary>
      <Shell />
    </ErrorBoundary>
  );
}
