import { useEffect } from 'react';
import { Shell } from './app/Shell';
import { useTauriEvents } from './app/useTauriEvents';
import { useStore } from './store';
import { api } from './lib/tauri';

export default function App() {
  const { setTools } = useStore();
  useTauriEvents();

  useEffect(() => {
    let mounted = true;

    async function initTools() {
      try {
        const status = await api.getToolsStatus(false);
        if (mounted) {
          setTools(status);
        }
      } catch (err) {
        console.error('Failed to get initial tools status:', err);
      }
    }

    initTools();

    return () => {
      mounted = false;
    };
  }, [setTools]);

  return <Shell />;
}
