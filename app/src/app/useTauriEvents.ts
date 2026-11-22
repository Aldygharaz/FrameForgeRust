import { useEffect } from 'react';
import { listen } from '@tauri-apps/api/event';
import { useStore } from '../store';
import { api, isFixturesMode } from '../lib/tauri';
import type { FileEntry } from '../types/FileEntry';
import type { ToolsStatus } from '../types/ToolsStatus';

export function useTauriEvents() {
  const { setTools, setFiles, upsertFile, removeFile } = useStore();

  useEffect(() => {
    let unlistenTools: (() => void) | undefined;
    let unlistenFilesAdded: (() => void) | undefined;
    let unlistenFilesState: (() => void) | undefined;
    let unlistenFilesRemoved: (() => void) | undefined;

    const setup = async () => {
      if (isFixturesMode) {
        try {
          const res = await fetch('/files.json');
          if (res.ok) {
            const data = (await res.json()) as FileEntry[];
            setFiles(data);
          }
        } catch (e) {
          console.warn('Failed to load fixtures /files.json', e);
        }
        return;
      }

      try {
        // Initial sync of files and tools
        const initialTools = await api.getToolsStatus();
        setTools(initialTools);

        const initialFiles = await api.listFiles();
        if (initialFiles && initialFiles.length > 0) {
          setFiles(initialFiles);
        }

        unlistenTools = await listen<ToolsStatus>('tools://changed', (event) => {
          setTools(event.payload);
        });

        unlistenFilesAdded = await listen<FileEntry[]>('files://added', (event) => {
          for (const f of event.payload) {
            upsertFile(f);
          }
        });

        unlistenFilesState = await listen<FileEntry>('files://state_changed', (event) => {
          upsertFile(event.payload);
        });

        unlistenFilesRemoved = await listen<string>('files://removed', (event) => {
          removeFile(event.payload);
        });
      } catch (err) {
        console.error('Failed to register tauri event listeners:', err);
      }
    };

    setup();

    return () => {
      unlistenTools?.();
      unlistenFilesAdded?.();
      unlistenFilesState?.();
      unlistenFilesRemoved?.();
    };
  }, [setTools, setFiles, upsertFile, removeFile]);
}
