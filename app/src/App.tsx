import { useEffect } from 'react';
import { Shell } from './app/Shell';
import { useTauriEvents } from './app/useTauriEvents';
import { useStore } from './store';
import { api } from './lib/tauri';

export default function App() {
  const { setTools, appSettings, setAppSettings } = useStore();
  useTauriEvents();

  // Load initial settings and tools
  useEffect(() => {
    let mounted = true;

    async function init() {
      try {
        const [toolsStatus, loadedSettings] = await Promise.all([
          api.getToolsStatus(false),
          api.getSettings(),
        ]);
        if (mounted) {
          setTools(toolsStatus);
          setAppSettings(loadedSettings);
        }
      } catch (err) {
        console.error('Failed to initialize app:', err);
      }
    }

    init();

    return () => {
      mounted = false;
    };
  }, [setTools, setAppSettings]);

  // Apply theme to documentElement
  useEffect(() => {
    const theme = appSettings?.theme ?? 'dark';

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
  }, [appSettings?.theme]);

  return <Shell />;
}
