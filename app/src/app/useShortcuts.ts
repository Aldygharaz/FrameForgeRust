import { useEffect, useCallback } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import { useStore } from '../store';
import { api } from '../lib/tauri';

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
  }
}

export function useShortcuts() {
  const selectedFileId = useStore((s) => s.selectedFileId);
  const zoomMode = useStore((s) => s.zoomMode);
  const setZoomMode = useStore((s) => s.setZoomMode);

  const handleKeyDown = useCallback(
    (e: KeyboardEvent) => {
      // Don't trigger shortcuts inside text inputs
      if (
        e.target instanceof HTMLInputElement ||
        e.target instanceof HTMLTextAreaElement
      ) {
        return;
      }

      // Ctrl + O
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'o') {
        e.preventDefault();
        openVideoPicker();
        return;
      }

      // Delete key
      if (e.key === 'Delete') {
        if (selectedFileId) {
          e.preventDefault();
          api.removeFile(selectedFileId).catch((err) => {
            console.error('Failed to remove file:', err);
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
    },
    [selectedFileId, zoomMode, setZoomMode]
  );

  useEffect(() => {
    window.addEventListener('keydown', handleKeyDown);
    return () => {
      window.removeEventListener('keydown', handleKeyDown);
    };
  }, [handleKeyDown]);
}
