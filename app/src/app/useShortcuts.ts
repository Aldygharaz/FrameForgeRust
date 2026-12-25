import { useEffect, useCallback } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import { useStore, type Screen } from '../store';
import { api } from '../lib/tauri';
import { errorMessage } from '../lib/errors';

export async function openVideoPicker() {
  try {
    const selected = await open({
      multiple: true,
      filters: [
        {
          name: 'Video',
          extensions: ['mp4', 'mov', 'webm', 'mkv', 'm4v', 'avi', 'wmv', 'flv'],
        },
      ],
    });

    if (selected) {
      const paths = Array.isArray(selected) ? selected : [selected];
      if (paths.length > 0) {
        await api.addFiles(paths);
      }
    }
  } catch (err) {
    console.error('Failed to open file picker:', err);
    useStore.getState().showToast(errorMessage(err));
  }
}

export function useShortcuts() {
  const selectedFileId = useStore((s) => s.selectedFileId);
  const selectedFileIds = useStore((s) => s.selectedFileIds);
  const zoomMode = useStore((s) => s.zoomMode);
  const setZoomMode = useStore((s) => s.setZoomMode);
  const setScreen = useStore((s) => s.setScreen);
  const viewerSampleIndex = useStore((s) => s.viewerSampleIndex);
  const setViewerSampleIndex = useStore((s) => s.setViewerSampleIndex);
  const files = useStore((s) => s.files);

  const selectedFile = selectedFileId ? files[selectedFileId] : null;
  const sampleCount = selectedFile?.quality?.samples?.length ?? 4;

  const handleKeyDown = useCallback(
    (e: KeyboardEvent) => {
      // Don't trigger shortcuts inside text inputs
      if (
        e.target instanceof HTMLInputElement ||
        e.target instanceof HTMLTextAreaElement
      ) {
        return;
      }

      // Ctrl + 1..5 screen navigation
      if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey) {
        const screenMap: Record<string, Screen> = {
          '1': 'check',
          '2': 'queue',
          '3': 'profiles',
          '4': 'settings',
          '5': 'about',
        };
        if (e.key in screenMap) {
          e.preventDefault();
          setScreen(screenMap[e.key]);
          return;
        }
      }

      // Ctrl + O -> open picker
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'o') {
        e.preventDefault();
        openVideoPicker();
        return;
      }

      // Delete key -> remove selected file(s)
      if (e.key === 'Delete') {
        const toRemove = selectedFileIds.length > 0 ? selectedFileIds : (selectedFileId ? [selectedFileId] : []);
        if (toRemove.length > 0) {
          e.preventDefault();
          Promise.all(toRemove.map((id) => api.removeFile(id))).catch((err) => {
            console.error('Failed to remove files:', err);
          });
        }
        return;
      }

      // F key -> toggle zoom
      if (e.key.toLowerCase() === 'f' && !e.ctrlKey && !e.altKey && !e.metaKey) {
        e.preventDefault();
        setZoomMode(zoomMode === 'fit' ? '100' : 'fit');
        return;
      }

      // [ and ] keys -> sample navigation
      if (!e.ctrlKey && !e.altKey && !e.metaKey) {
        if (e.key === '[') {
          e.preventDefault();
          setViewerSampleIndex((viewerSampleIndex - 1 + sampleCount) % sampleCount);
          return;
        }
        if (e.key === ']') {
          e.preventDefault();
          setViewerSampleIndex((viewerSampleIndex + 1) % sampleCount);
          return;
        }
      }
    },
    [
      selectedFileId,
      selectedFileIds,
      zoomMode,
      setZoomMode,
      setScreen,
      viewerSampleIndex,
      setViewerSampleIndex,
      sampleCount,
    ]
  );

  useEffect(() => {
    window.addEventListener('keydown', handleKeyDown);
    return () => {
      window.removeEventListener('keydown', handleKeyDown);
    };
  }, [handleKeyDown]);
}
