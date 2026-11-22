import { useEffect } from 'react';
import { listen } from '@tauri-apps/api/event';
import { useStore } from '../store';
import type { ToolsStatus } from '../types/ToolsStatus';

export function useTauriEvents() {
  const { setTools } = useStore();

  useEffect(() => {
    let unlistenTools: (() => void) | undefined;

    const setup = async () => {
      try {
        unlistenTools = await listen<ToolsStatus>('tools://changed', (event) => {
          setTools(event.payload);
        });
      } catch (err) {
        console.error('Failed to register tauri event listener:', err);
      }
    };

    setup();

    return () => {
      if (unlistenTools) {
        unlistenTools();
      }
    };
  }, [setTools]);
}
