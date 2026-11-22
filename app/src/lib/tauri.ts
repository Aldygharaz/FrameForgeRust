import { invoke, convertFileSrc as tauriConvertFileSrc } from '@tauri-apps/api/core';
import type { FileEntry } from '../types/FileEntry';
import type { ToolsStatus } from '../types/ToolsStatus';
import type { ProfileSummary } from '../types/ProfileSummary';
import type { CompatSummary } from '../types/CompatSummary';
import type { CompatReport } from '../types/CompatReport';
import type { ProfileDetail } from '../types/ProfileDetail';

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

  listProfiles: () => invoke<ProfileSummary[]>('list_profiles'),
  getProfile: (profileId: string) =>
    invoke<ProfileDetail>('get_profile', { profileId }),
  checkCompat: (fileId: string, profileId: string) =>
    invoke<CompatReport>('check_compat', { fileId, profileId }),
  checkAllProfiles: (fileId: string) =>
    invoke<CompatSummary[]>('check_all_profiles', { fileId }),
  importProfile: (path: string) => invoke<ProfileSummary>('import_profile', { path }),
  exportProfile: (profileId: string, path: string) =>
    invoke<void>('export_profile', { profileId, path }),
  setProfileFlags: (profileId: string, enabled: boolean, pinned: boolean) =>
    invoke<ProfileSummary>('set_profile_flags', { profileId, enabled, pinned }),
  resetProfiles: () => invoke<ProfileSummary[]>('reset_profiles'),
};
