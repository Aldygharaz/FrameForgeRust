import { describe, expect, it, beforeEach } from 'vitest';
import { useStore, defaultExportSettings } from './index';
import type { AppSettings, FileEntry } from '../types';

describe('settings store integration', () => {
  beforeEach(() => {
    // Reset store state
    useStore.setState({
      screen: 'check',
      tools: null,
      files: {},
      fileOrder: [],
      selectedFileId: null,
      selectedFileIds: [],
      exportSettings: { ...defaultExportSettings },
      appSettings: null,
    });
  });

  it('defaultExportSettings has output_dir set to null', () => {
    expect(defaultExportSettings.output_dir).toBeNull();
  });

  it('setAppSettings does not mutate exportSettings', () => {
    const customExport = { ...defaultExportSettings, output_dir: 'D:/CustomOutput' };
    useStore.setState({ exportSettings: customExport });

    const newSettings: AppSettings = {
      theme: 'dark',
      output_dir: 'C:/GlobalOutputDir',
      cache_dir: null,
      replace_existing: true,
      encoder: { mode: 'named', name: 'h264_nvenc' },
      max_concurrent_jobs: 1,
      thread_limit: 4,
      preview_frames: 4,
      default_action: 'check',
      ffmpeg_dir_override: null,
      pinned_profiles: [],
      disabled_profiles: [],
      last_profile_id: null,
      cache_limit_gb: 4,
      settings_version: 1,
    };

    useStore.getState().setAppSettings(newSettings);

    const state = useStore.getState();
    expect(state.appSettings).toEqual(newSettings);
    // exportSettings must remain untouched
    expect(state.exportSettings.output_dir).toBe('D:/CustomOutput');
    expect(state.exportSettings.action).toBe('optimize');
  });

  it('upsertFile initializes action from appSettings.default_action for new file', () => {
    const newSettings: AppSettings = {
      theme: 'dark',
      output_dir: 'C:/GlobalOutputDir',
      cache_dir: null,
      replace_existing: false,
      encoder: { mode: 'auto' },
      max_concurrent_jobs: 1,
      thread_limit: 0,
      preview_frames: 4,
      default_action: 'check',
      ffmpeg_dir_override: null,
      pinned_profiles: [],
      disabled_profiles: [],
      last_profile_id: null,
      cache_limit_gb: 2,
      settings_version: 1,
    };
    useStore.getState().setAppSettings(newSettings);

    const mockFile: FileEntry = {
      id: 'file-1',
      path: 'C:/Videos/sample.mp4',
      name: 'sample.mp4',
      stem: 'sample',
      size_bytes: 1024n,
      state: 'ready',
      thumb_path: null,
      poster_path: null,
      media: null,
      quality: null,
      error: null,
    };

    useStore.getState().upsertFile(mockFile);

    const state = useStore.getState();
    expect(state.files['file-1']).toBeDefined();
    expect(state.exportSettings.action).toBe('check');
  });

  it('upsertFile preserves existing action when file already exists', () => {
    const newSettings: AppSettings = {
      theme: 'dark',
      output_dir: 'C:/GlobalOutputDir',
      cache_dir: null,
      replace_existing: false,
      encoder: { mode: 'auto' },
      max_concurrent_jobs: 1,
      thread_limit: 0,
      preview_frames: 4,
      default_action: 'check',
      ffmpeg_dir_override: null,
      pinned_profiles: [],
      disabled_profiles: [],
      last_profile_id: null,
      cache_limit_gb: 2,
      settings_version: 1,
    };
    useStore.getState().setAppSettings(newSettings);

    const mockFile: FileEntry = {
      id: 'file-1',
      path: 'C:/Videos/sample.mp4',
      name: 'sample.mp4',
      stem: 'sample',
      size_bytes: 1024n,
      state: 'probing',
      thumb_path: null,
      poster_path: null,
      media: null,
      quality: null,
      error: null,
    };

    useStore.getState().upsertFile(mockFile);
    expect(useStore.getState().exportSettings.action).toBe('check');

    // Change action manually
    useStore.getState().setExportSettings({ action: 'enhance' });
    expect(useStore.getState().exportSettings.action).toBe('enhance');

    // Upsert the same file again (e.g. analysis completed)
    useStore.getState().upsertFile({ ...mockFile, state: 'ready' });
    expect(useStore.getState().exportSettings.action).toBe('enhance');
  });
});
