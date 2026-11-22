import { useEffect } from 'react';
import { listen } from '@tauri-apps/api/event';
import { useStore } from '../store';
import { api, isFixturesMode } from '../lib/tauri';
import type { FileEntry } from '../types/FileEntry';
import type { ToolsStatus } from '../types/ToolsStatus';
import type { CompatSummary } from '../types/CompatSummary';

export function useTauriEvents() {
  const {
    setTools,
    setFiles,
    upsertFile,
    removeFile,
    setProfiles,
    setCompatAll,
    selectedFileId,
    selectedProfileId,
    compat,
    setCompatReport,
  } = useStore();

  useEffect(() => {
    let unlistenTools: (() => void) | undefined;
    let unlistenFilesAdded: (() => void) | undefined;
    let unlistenFilesState: (() => void) | undefined;
    let unlistenFilesRemoved: (() => void) | undefined;
    let unlistenCompatAll: (() => void) | undefined;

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

        // Load profiles
        const initialProfiles = await api.listProfiles();
        if (initialProfiles && initialProfiles.length > 0) {
          setProfiles(initialProfiles);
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

        unlistenCompatAll = await listen<{ file_id: string; summaries: CompatSummary[] }>(
          'compat://all',
          (event) => {
            setCompatAll(event.payload.file_id, event.payload.summaries);
          }
        );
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
      unlistenCompatAll?.();
    };
  }, [setTools, setFiles, upsertFile, removeFile, setProfiles, setCompatAll]);

  // Sync compat report for currently selected file and profile
  useEffect(() => {
    if (!selectedFileId || !selectedProfileId) return;
    const cacheKey = `${selectedFileId}:${selectedProfileId}`;
    if (compat[cacheKey]) return;

    let active = true;
    api
      .checkCompat(selectedFileId, selectedProfileId)
      .then((report) => {
        if (active && report) {
          setCompatReport(selectedFileId, selectedProfileId, report);
        }
      })
      .catch((err) => {
        console.warn('Failed to check compat:', err);
      });

    return () => {
      active = false;
    };
  }, [selectedFileId, selectedProfileId, compat, setCompatReport]);
}
