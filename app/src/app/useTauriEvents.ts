import { useEffect } from 'react';
import { listen } from '@tauri-apps/api/event';
import { useStore } from '../store';
import { errorMessage } from '../lib/errors';
import { api, isFixturesMode } from '../lib/tauri';
import type { FileEntry } from '../types/FileEntry';
import type { ToolsStatus } from '../types/ToolsStatus';
import type { CompatSummary } from '../types/CompatSummary';
import type { Job } from '../types/Job';
import type { PreviewResult } from '../types/PreviewResult';
import type { ProfileSummary } from '../types/ProfileSummary';
import type { SettingsState } from '../types/SettingsState';

export function useTauriEvents() {
  const setTools = useStore((s) => s.setTools);
  const setFiles = useStore((s) => s.setFiles);
  const upsertFile = useStore((s) => s.upsertFile);
  const removeFile = useStore((s) => s.removeFile);
  const setProfiles = useStore((s) => s.setProfiles);
  const setCompatAll = useStore((s) => s.setCompatAll);
  const setAppSettings = useStore((s) => s.setAppSettings);
  const setJobs = useStore((s) => s.setJobs);
  const upsertJob = useStore((s) => s.upsertJob);
  const setPreviewResult = useStore((s) => s.setPreviewResult);
  const setPreviewProgress = useStore((s) => s.setPreviewProgress);
  const selectedFileId = useStore((s) => s.selectedFileId);
  const selectedProfileId = useStore((s) => s.selectedProfileId);
  const compat = useStore((s) => s.compat);
  const setCompatReport = useStore((s) => s.setCompatReport);

  useEffect(() => {
    let unlistenTools: (() => void) | undefined;
    let unlistenFilesAdded: (() => void) | undefined;
    let unlistenFilesState: (() => void) | undefined;
    let unlistenFileUpdated: (() => void) | undefined;
    let unlistenFilesRemoved: (() => void) | undefined;
    let unlistenCompatAll: (() => void) | undefined;
    let unlistenJobUpdated: (() => void) | undefined;
    let unlistenPreviewProg: (() => void) | undefined;
    let unlistenPreviewReady: (() => void) | undefined;
    let unlistenPreviewFailed: (() => void) | undefined;
    let unlistenSettingsChanged: (() => void) | undefined;
    let unlistenProfilesChanged: (() => void) | undefined;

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
        // Sync initial files, profiles, and jobs (tools & settings are fetched once in App.tsx)
        const [initialFiles, initialProfiles, initialJobs] = await Promise.all([
          api.listFiles().catch(() => [] as FileEntry[]),
          api.listProfiles().catch(() => [] as ProfileSummary[]),
          api.listJobs().catch(() => [] as Job[]),
        ]);

        if (initialFiles && initialFiles.length > 0) {
          setFiles(initialFiles);
        }
        if (initialProfiles && initialProfiles.length > 0) {
          setProfiles(initialProfiles);
        }
        if (initialJobs && initialJobs.length > 0) {
          setJobs(initialJobs);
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

        unlistenFileUpdated = await listen<FileEntry>('file://updated', (event) => {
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

        unlistenJobUpdated = await listen<Job>('job://updated', (event) => {
          upsertJob(event.payload);
        });

        unlistenPreviewProg = await listen<{ file_id: string; done: number; total: number }>(
          'preview://progress',
          (event) => {
            setPreviewProgress(event.payload.file_id, {
              done: event.payload.done,
              total: event.payload.total,
            });
          }
        );

        unlistenPreviewReady = await listen<PreviewResult>('preview://ready', (event) => {
          setPreviewResult(event.payload.file_id, event.payload);
        });

        unlistenPreviewFailed = await listen<{ file_id: string; error: unknown }>('preview://failed', (event) => {
          setPreviewProgress(event.payload.file_id, null);
          useStore.getState().showToast(errorMessage(event.payload.error));
        });

        unlistenSettingsChanged = await listen<SettingsState>('settings://changed', (event) => {
          setAppSettings(event.payload.settings);
        });

        unlistenProfilesChanged = await listen<ProfileSummary[]>('profiles://changed', (event) => {
          setProfiles(event.payload);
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
      unlistenFileUpdated?.();
      unlistenFilesRemoved?.();
      unlistenCompatAll?.();
      unlistenJobUpdated?.();
      unlistenPreviewProg?.();
      unlistenPreviewReady?.();
      unlistenPreviewFailed?.();
      unlistenSettingsChanged?.();
      unlistenProfilesChanged?.();
    };
  }, [
    setTools,
    setFiles,
    upsertFile,
    removeFile,
    setProfiles,
    setCompatAll,
    setAppSettings,
    setJobs,
    upsertJob,
    setPreviewResult,
    setPreviewProgress,
  ]);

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
