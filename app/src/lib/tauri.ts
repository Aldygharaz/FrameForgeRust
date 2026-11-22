import { invoke } from '@tauri-apps/api/core';
import type { ToolsStatus } from '../types/ToolsStatus';

export const api = {
  getToolsStatus: (refresh = false) => invoke<ToolsStatus>('get_tools_status', { refresh }),
  setFfmpegDir: (dir: string) => invoke<ToolsStatus>('set_ffmpeg_dir', { dir }),
};
