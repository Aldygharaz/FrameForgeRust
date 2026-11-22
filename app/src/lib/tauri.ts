import { invoke, convertFileSrc as tauriConvertFileSrc } from '@tauri-apps/api/core';
import type { FileEntry } from '../types/FileEntry';
import type { ToolsStatus } from '../types/ToolsStatus';

export const isFixturesMode =
  import.meta.env.DEV && import.meta.env.VITE_FIXTURES === '1';

export function resolveMediaSrc(filePath: string | null | undefined): string | undefined {
  if (!filePath) return undefined;
  if (isFixturesMode && filePath.startsWith('/media/')) {
    return filePath;
  }
  return tauriConvertFileSrc(filePath);
}

export const api = {
  getToolsStatus: (refresh = false) => invoke<ToolsStatus>('get_tools_status', { refresh }),
  setFfmpegDir: (dir: string) => invoke<ToolsStatus>('set_ffmpeg_dir', { dir }),

  addFiles: (paths: string[]) => invoke<FileEntry[]>('add_files', { paths }),
  removeFile: (id: string) => invoke<void>('remove_file', { id }),
  listFiles: () => invoke<FileEntry[]>('list_files'),
};
