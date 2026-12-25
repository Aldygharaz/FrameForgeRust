import { invoke, convertFileSrc as tauriConvertFileSrc } from '@tauri-apps/api/core';
import type { FileEntry } from '../types/FileEntry';
import type { ToolsStatus } from '../types/ToolsStatus';
import type { ProfileSummary } from '../types/ProfileSummary';
import type { CompatSummary } from '../types/CompatSummary';
import type { CompatReport } from '../types/CompatReport';
import type { ProfileDetail } from '../types/ProfileDetail';
import type { ExportSettings } from '../types/ExportSettings';
import type { PlanSummary } from '../types/PlanSummary';
import type { BatchPlanResult } from '../types/BatchPlanResult';
import type { Job } from '../types/Job';
import type { SettingsState } from '../types/SettingsState';
import type { SettingsPatch } from '../types/SettingsPatch';
import type { EncoderInfo } from '../types/EncoderInfo';

export const isFixturesMode =
  import.meta.env.DEV && import.meta.env.VITE_FIXTURES === '1';

export function resolveMediaSrc(filePath: string | null | undefined): string | undefined {
  if (!filePath) return undefined;
  if (isFixturesMode && filePath.startsWith('/media/')) {
    return filePath;
  }
  return tauriConvertFileSrc(filePath);
}

export type ReportTarget =
  | { type: 'file'; file_id: string; profile_id: string }
  | { type: 'job'; job_id: string };

export const api = {
  getToolsStatus: (refresh = false) => invoke<ToolsStatus>('get_tools_status', { refresh }),
  setFfmpegDir: (dir: string) => invoke<ToolsStatus>('set_ffmpeg_dir', { dir }),

  addFiles: (paths: string[]) => invoke<FileEntry[]>('add_files', { paths }),
  removeFile: (id: string) => invoke<void>('remove_file', { fileId: id }),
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

  buildPlan: (fileId: string, settings: ExportSettings) =>
    invoke<PlanSummary>('build_plan', { fileId, settings }),
  buildBatchPlan: (fileIds: string[], profileIds: string[], settings: ExportSettings) =>
    invoke<BatchPlanResult>('build_batch_plan', { fileIds, profileIds, settings }),
  enqueueExport: (fileId: string, settings: ExportSettings) =>
    invoke<Job>('enqueue_export', { fileId, settings }),
  enqueueBatchExport: (fileIds: string[], profileIds: string[], settings: ExportSettings) =>
    invoke<Job[]>('enqueue_batch_export', { fileIds, profileIds, settings }),
  listJobs: () => invoke<Job[]>('list_jobs'),
  cancelJob: (jobId: string) => invoke<void>('cancel_job', { jobId }),
  retryJob: (jobId: string) => invoke<Job>('retry_job', { jobId }),
  removeJob: (jobId: string) => invoke<void>('remove_job', { jobId }),
  clearFinished: () => invoke<void>('clear_finished'),
  saveReport: (target: ReportTarget, path: string) =>
    invoke<void>('save_report', { target, path }),
  revealInFolder: (path: string) => invoke<void>('reveal_in_folder', { path }),
  retestEncoders: () => invoke<EncoderInfo[]>('retest_encoders'),
  getSettings: () => invoke<SettingsState>('get_settings'),
  updateSettings: (patch: SettingsPatch) =>
    invoke<SettingsState>('update_settings', { patch }),
  resetSettings: () => invoke<SettingsState>('reset_settings'),
  resetFfmpegDir: () => invoke<ToolsStatus>('reset_ffmpeg_dir'),
  openLogFolder: () => invoke<void>('open_log_folder'),
  relaunch: () => invoke<void>('relaunch'),
  startQualityScan: (fileId: string) =>
    invoke<void>('start_quality_scan', { fileId }),
  renderPreview: (fileId: string, settings: ExportSettings, withClip: boolean) =>
    invoke<void>('render_preview', { fileId, settings, withClip }),
  getFullResSample: (fileId: string, index: number) =>
    invoke<string>('get_full_res_sample', { fileId, index }),
  cacheSize: () => invoke<number>('cache_size'),
  clearCache: () => invoke<number>('clear_cache'),
  getCliPath: () => invoke<string>('get_cli_path'),
};
