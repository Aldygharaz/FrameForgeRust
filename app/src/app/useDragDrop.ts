import { useEffect, useState } from 'react';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { api } from '../lib/tauri';
import { useStore } from '../store';
import { errorMessage } from '../lib/errors';

export function useDragDrop() {
  const [isDragging, setIsDragging] = useState(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;

    const setup = async () => {
      try {
        const appWindow = getCurrentWebviewWindow();
        unlisten = await appWindow.onDragDropEvent((event) => {
          if (event.payload.type === 'over') {
            setIsDragging(true);
          } else if (event.payload.type === 'drop') {
            setIsDragging(false);
            const paths = event.payload.paths;
            if (paths && paths.length > 0) {
              api.addFiles(paths).catch((err) => {
                console.error('Failed to add dropped files:', err);
                useStore.getState().showToast(errorMessage(err));
              });
            }
          } else {
            setIsDragging(false);
          }
        });
      } catch (err) {
        // In browser/dev fixtures mode, onDragDropEvent is not available
        console.warn('Drag drop listener not initialized:', err);
      }
    };

    setup();

    return () => {
      unlisten?.();
    };
  }, []);

  return { isDragging };
}
