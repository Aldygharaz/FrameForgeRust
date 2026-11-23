import { useState, useEffect, type FC } from 'react';
import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { useStore } from '../../store';
import { S } from '../../strings';
import { Button } from '../../components/ui/Button';
import { Dot } from '../../components/ui/Dot';
import { LabelCaps } from '../../components/ui/LabelCaps';
import { Segmented } from '../../components/ui/Segmented';
import { api } from '../../lib/tauri';
import { formatBytes } from '../../lib/format';
import type { Theme } from '../../types/Theme';
import type { Action } from '../../types/Action';

type SettingsTab = 'general' | 'performance' | 'enhancement' | 'tools';

export const SettingsScreen: FC = () => {
  const [activeTab, setActiveTab] = useState<SettingsTab>('general');
  const { tools, setTools, appSettings, setAppSettings, showToast } = useStore();
  const [isScanning, setIsScanning] = useState(false);
  const [isRetesting, setIsRetesting] = useState(false);
  const [cacheBytes, setCacheBytes] = useState<number>(0);
  const [showClearConfirm, setShowClearConfirm] = useState(false);
  const [isClearing, setIsClearing] = useState(false);

  // Load cache size
  const refreshCacheSize = async () => {
    try {
      const bytes = await api.cacheSize();
      setCacheBytes(bytes);
    } catch (err) {
      console.warn('Failed to get cache size:', err);
    }
  };

  useEffect(() => {
    refreshCacheSize();
  }, []);

  const handleUpdate = async (patch: Partial<NonNullable<typeof appSettings>>) => {
    if (!appSettings) return;
    const updated = { ...appSettings, ...patch };
    setAppSettings(updated);
    try {
      await api.saveSettings(updated);
    } catch (err) {
      console.error('Failed to save settings:', err);
      showToast('Failed to save settings');
    }
  };

  const handleChooseOutputDir = async () => {
    try {
      const selected = await openDialog({
        directory: true,
        multiple: false,
        title: S.settings.general.outputFolder,
      });
      if (selected && typeof selected === 'string') {
        handleUpdate({ output_dir: selected });
      }
    } catch (err) {
      console.error('Failed to choose output folder:', err);
    }
  };

  const handleChooseCacheDir = async () => {
    try {
      const selected = await openDialog({
        directory: true,
        multiple: false,
        title: S.settings.general.cacheFolder,
      });
      if (selected && typeof selected === 'string') {
        handleUpdate({ cache_dir: selected });
      }
    } catch (err) {
      console.error('Failed to choose cache folder:', err);
    }
  };

  const handleClearCache = async () => {
    setIsClearing(true);
    try {
      await api.clearCache();
      await refreshCacheSize();
      setShowClearConfirm(false);
      showToast('Cache cleared successfully');
    } catch (err) {
      console.error('Failed to clear cache:', err);
      showToast('Failed to clear cache');
    } finally {
      setIsClearing(false);
    }
  };

  const handleChooseFfmpegFolder = async () => {
    try {
      const selected = await openDialog({
        directory: true,
        multiple: false,
        title: S.settings.tools.chooseFolder,
      });
      if (selected && typeof selected === 'string') {
        const res = await api.setFfmpegDir(selected);
        setTools(res);
      }
    } catch (err) {
      console.error('Failed to set FFmpeg folder:', err);
    }
  };

  const handleRescan = async () => {
    setIsScanning(true);
    try {
      const res = await api.getToolsStatus(true);
      setTools(res);
      showToast('Tools re-scanned');
    } catch (err) {
      console.error('Failed to rescan tools:', err);
    } finally {
      setIsScanning(false);
    }
  };

  const handleRetestEncoders = async () => {
    setIsRetesting(true);
    try {
      const tested = await api.retestEncoders();
      if (tools) {
        setTools({ ...tools, encoders: tested });
      }
      showToast('Encoders re-tested');
    } catch (err) {
      console.error('Failed to retest encoders:', err);
    } finally {
      setIsRetesting(false);
    }
  };

  const tabs: { id: SettingsTab; label: string }[] = [
    { id: 'general', label: S.settings.nav.general },
    { id: 'performance', label: S.settings.nav.performance },
    { id: 'enhancement', label: S.settings.nav.enhancement },
    { id: 'tools', label: S.settings.nav.tools },
  ];

  return (
    <div className="flex flex-1 min-w-0 h-full overflow-hidden bg-canvas">
      {/* Settings Sub-nav */}
      <div className="w-52 shrink-0 border-r border-line py-6 px-4 flex flex-col gap-1 select-none">
        <LabelCaps className="px-3 pb-3">{S.nav.settings}</LabelCaps>
        {tabs.map((tab) => {
          const isActive = activeTab === tab.id;
          return (
            <button
              key={tab.id}
              type="button"
              onClick={() => setActiveTab(tab.id)}
              className={`relative px-3 py-2 text-left text-[13px] rounded-seg transition-colors duration-140 cursor-pointer ${
                isActive
                  ? 'text-text font-medium bg-raised'
                  : 'text-text-muted hover:text-text hover:bg-raised'
              }`}
            >
              {isActive && (
                <span className="absolute left-0 top-1.5 bottom-1.5 w-[2px] rounded-full bg-ivory" />
              )}
              {tab.label}
            </button>
          );
        })}
      </div>

      {/* Settings Content Area */}
      <div className="flex-1 overflow-y-auto p-8 max-w-3xl">
        {/* ================= GENERAL TAB ================= */}
        {activeTab === 'general' && (
          <div className="flex flex-col gap-7">
            <div className="pb-4 border-b border-line">
              <LabelCaps>{S.settings.nav.general}</LabelCaps>
              <h1 className="m-0 mt-1 font-display text-[26px] font-normal text-text">
                General Preferences
              </h1>
            </div>

            {/* Theme */}
            <div className="flex flex-col gap-2 p-4 rounded-card bg-raised border border-line">
              <div className="flex items-center justify-between">
                <div>
                  <span className="text-[14px] font-medium text-text">
                    {S.settings.general.theme}
                  </span>
                  <p className="text-[12px] text-text-muted m-0 mt-0.5">
                    Choose interface appearance or match system settings.
                  </p>
                </div>
                <Segmented<Theme>
                  value={appSettings?.theme ?? 'dark'}
                  onChange={(theme) => handleUpdate({ theme })}
                  options={[
                    { value: 'dark', label: S.settings.general.themeDark },
                    { value: 'light', label: S.settings.general.themeLight },
                    { value: 'system', label: S.settings.general.themeSystem },
                  ]}
                />
              </div>
            </div>

            {/* Output Folder */}
            <div className="flex flex-col gap-2 p-4 rounded-card bg-raised border border-line">
              <div className="flex items-center justify-between">
                <div>
                  <span className="text-[14px] font-medium text-text">
                    {S.settings.general.outputFolder}
                  </span>
                  <p className="text-[12px] text-text-muted m-0 mt-0.5 font-mono truncate max-w-md" title={appSettings?.output_dir}>
                    {appSettings?.output_dir || 'Default: Videos/FrameForge'}
                  </p>
                </div>
                <Button variant="secondary" onClick={handleChooseOutputDir}>
                  {S.settings.general.change}
                </Button>
              </div>
            </div>

            {/* Replace Existing Outputs */}
            <div className="flex flex-col gap-2 p-4 rounded-card bg-raised border border-line">
              <div className="flex items-center justify-between">
                <div>
                  <span className="text-[14px] font-medium text-text">
                    {S.settings.general.replaceExisting}
                  </span>
                  <p className="text-[12px] text-text-muted m-0 mt-0.5">
                    {S.settings.general.replaceExistingSub}
                  </p>
                </div>
                <button
                  type="button"
                  role="switch"
                  aria-checked={appSettings?.replace_existing ?? false}
                  onClick={() =>
                    handleUpdate({
                      replace_existing: !(appSettings?.replace_existing ?? false),
                    })
                  }
                  className={`w-11 h-6 rounded-full transition-colors relative cursor-pointer focus-visible:outline-2 focus-visible:outline-ivory ${
                    appSettings?.replace_existing ? 'bg-ivory' : 'bg-line'
                  }`}
                >
                  <span
                    className={`block w-4 h-4 rounded-full transition-transform absolute top-1 ${
                      appSettings?.replace_existing
                        ? 'bg-ivory-ink translate-x-6'
                        : 'bg-text-muted translate-x-1'
                    }`}
                  />
                </button>
              </div>
            </div>

            {/* Cache Folder */}
            <div className="flex flex-col gap-2 p-4 rounded-card bg-raised border border-line">
              <div className="flex items-center justify-between">
                <div>
                  <span className="text-[14px] font-medium text-text">
                    {S.settings.general.cacheFolder}
                  </span>
                  <p className="text-[12px] text-text-muted m-0 mt-0.5 font-mono truncate max-w-md">
                    {appSettings?.cache_dir || 'Default system app cache'}
                  </p>
                </div>
                <Button variant="secondary" onClick={handleChooseCacheDir}>
                  {S.settings.general.change}
                </Button>
              </div>
            </div>
          </div>
        )}

        {/* ================= PERFORMANCE TAB ================= */}
        {activeTab === 'performance' && (
          <div className="flex flex-col gap-7">
            <div className="pb-4 border-b border-line">
              <LabelCaps>{S.settings.nav.performance}</LabelCaps>
              <h1 className="m-0 mt-1 font-display text-[26px] font-normal text-text">
                Performance & Encoding
              </h1>
            </div>

            {/* Encoder Selection */}
            <div className="flex flex-col gap-3 p-4 rounded-card bg-raised border border-line">
              <div>
                <span className="text-[14px] font-medium text-text">
                  {S.settings.performance.encoder}
                </span>
                <p className="text-[12px] text-text-muted m-0 mt-0.5">
                  Select hardware accelerated encoder or CPU fallback.
                </p>
              </div>
              <div className="flex flex-wrap gap-2 pt-1">
                <button
                  type="button"
                  onClick={() => handleUpdate({ encoder: { mode: 'auto' } })}
                  className={`px-3 py-1.5 rounded-seg text-[13px] font-medium border transition-colors cursor-pointer ${
                    appSettings?.encoder.mode === 'auto'
                      ? 'bg-ivory text-ivory-ink border-ivory'
                      : 'bg-canvas text-text-muted border-line hover:text-text'
                  }`}
                >
                  {S.settings.performance.encoderAuto}
                </button>
                {tools?.encoders
                  .filter((e) => e.smoke_test === 'passed')
                  .map((e) => {
                    const isSelected =
                      appSettings?.encoder.mode === 'named' &&
                      appSettings.encoder.name === e.name;
                    return (
                      <button
                        key={e.name}
                        type="button"
                        onClick={() =>
                          handleUpdate({
                            encoder: { mode: 'named', name: e.name },
                          })
                        }
                        className={`px-3 py-1.5 rounded-seg text-[13px] font-medium border font-mono transition-colors cursor-pointer ${
                          isSelected
                            ? 'bg-ivory text-ivory-ink border-ivory'
                            : 'bg-canvas text-text-muted border-line hover:text-text'
                        }`}
                      >
                        {e.name}
                      </button>
                    );
                  })}
              </div>
            </div>

            {/* Max Concurrent Exports */}
            <div className="flex flex-col gap-2 p-4 rounded-card bg-raised border border-line">
              <div className="flex items-center justify-between">
                <div>
                  <span className="text-[14px] font-medium text-text">
                    {S.settings.performance.maxConcurrent}
                  </span>
                  <p className="text-[12px] text-text-muted m-0 mt-0.5">
                    Number of video encodes allowed to run simultaneously.
                  </p>
                </div>
                <Segmented<string>
                  value={String(appSettings?.max_concurrent_jobs ?? 1)}
                  onChange={(val) =>
                    handleUpdate({ max_concurrent_jobs: Number(val) })
                  }
                  options={[
                    { value: '1', label: '1' },
                    { value: '2', label: '2' },
                    { value: '3', label: '3' },
                  ]}
                />
              </div>
            </div>

            {/* Thread Limit */}
            <div className="flex flex-col gap-2 p-4 rounded-card bg-raised border border-line">
              <div className="flex items-center justify-between">
                <div>
                  <span className="text-[14px] font-medium text-text">
                    {S.settings.performance.threadLimit}
                  </span>
                  <p className="text-[12px] text-text-muted m-0 mt-0.5">
                    {S.settings.performance.threadLimitSub}
                  </p>
                </div>
                <div className="flex items-center gap-2">
                  <input
                    type="number"
                    min={0}
                    max={64}
                    value={appSettings?.thread_limit ?? 0}
                    onChange={(e) =>
                      handleUpdate({ thread_limit: Math.max(0, parseInt(e.target.value) || 0) })
                    }
                    className="w-20 px-2.5 py-1 text-center rounded-[8px] bg-canvas border border-line text-text font-mono text-[13px] focus-visible:outline-2 focus-visible:outline-ivory"
                  />
                  <span className="text-[12px] text-text-muted">
                    {appSettings?.thread_limit === 0 ? '(auto)' : 'threads'}
                  </span>
                </div>
              </div>
            </div>

            {/* Cache Limit & Clear Cache */}
            <div className="flex flex-col gap-4 p-4 rounded-card bg-raised border border-line">
              <div className="flex items-center justify-between">
                <div>
                  <span className="text-[14px] font-medium text-text">
                    {S.settings.performance.cacheLimit}
                  </span>
                  <p className="text-[12px] text-text-muted m-0 mt-0.5">
                    Maximum disk space reserved for previews and inspection data.
                  </p>
                </div>
                <div className="flex items-center gap-2">
                  <input
                    type="number"
                    min={1}
                    max={50}
                    value={appSettings?.cache_limit_gb ?? 2}
                    onChange={(e) =>
                      handleUpdate({ cache_limit_gb: Math.max(1, parseInt(e.target.value) || 2) })
                    }
                    className="w-20 px-2.5 py-1 text-center rounded-[8px] bg-canvas border border-line text-text font-mono text-[13px] focus-visible:outline-2 focus-visible:outline-ivory"
                  />
                  <span className="text-[12px] text-text-muted">GB</span>
                </div>
              </div>

              <div className="pt-3 border-t border-line flex items-center justify-between">
                <div>
                  <span className="text-[13px] font-medium text-text">
                    Current Cache Usage
                  </span>
                  <p className="text-[12px] text-text-muted m-0 font-mono">
                    {formatBytes(cacheBytes)}
                  </p>
                </div>
                <Button
                  variant="secondary"
                  onClick={() => setShowClearConfirm(true)}
                  disabled={cacheBytes === 0}
                >
                  {S.settings.performance.clearCache(formatBytes(cacheBytes))}
                </Button>
              </div>
            </div>
          </div>
        )}

        {/* ================= ENHANCEMENT TAB ================= */}
        {activeTab === 'enhancement' && (
          <div className="flex flex-col gap-7">
            <div className="pb-4 border-b border-line">
              <LabelCaps>{S.settings.nav.enhancement}</LabelCaps>
              <h1 className="m-0 mt-1 font-display text-[26px] font-normal text-text">
                Enhancement & Quality
              </h1>
            </div>

            {/* Default Action */}
            <div className="flex flex-col gap-2 p-4 rounded-card bg-raised border border-line">
              <div className="flex items-center justify-between">
                <div>
                  <span className="text-[14px] font-medium text-text">
                    {S.settings.enhancement.defaultAction}
                  </span>
                  <p className="text-[12px] text-text-muted m-0 mt-0.5">
                    Pre-selected export action when importing new videos.
                  </p>
                </div>
                <Segmented<Action>
                  value={appSettings?.default_action ?? 'optimize'}
                  onChange={(default_action) => handleUpdate({ default_action })}
                  options={[
                    { value: 'check', label: 'Check' },
                    { value: 'optimize', label: 'Optimize' },
                    { value: 'enhance', label: 'Enhance' },
                  ]}
                />
              </div>
            </div>

            {/* Preview Frames */}
            <div className="flex flex-col gap-2 p-4 rounded-card bg-raised border border-line">
              <div className="flex items-center justify-between">
                <div>
                  <span className="text-[14px] font-medium text-text">
                    {S.settings.enhancement.previewFrames}
                  </span>
                  <p className="text-[12px] text-text-muted m-0 mt-0.5">
                    {S.settings.enhancement.previewFramesSub}
                  </p>
                </div>
                <span className="font-mono text-[13px] px-3 py-1 rounded-[8px] bg-canvas border border-line text-text">
                  4 frames
                </span>
              </div>
            </div>
          </div>
        )}

        {/* ================= TOOLS TAB ================= */}
        {activeTab === 'tools' && (
          <div className="flex flex-col gap-7">
            {/* Header */}
            <div className="flex items-center justify-between pb-4 border-b border-line">
              <div>
                <LabelCaps>{S.settings.nav.tools}</LabelCaps>
                <h1 className="m-0 mt-1 font-display text-[26px] font-normal text-text">
                  FFmpeg & FFprobe
                </h1>
              </div>
              <div className="flex items-center gap-3">
                <Button variant="secondary" onClick={handleRescan} disabled={isScanning}>
                  {S.settings.tools.rescan}
                </Button>
                <Button variant="primary" onClick={handleChooseFfmpegFolder}>
                  {S.settings.tools.chooseFolder}
                </Button>
              </div>
            </div>

            {/* Status summary */}
            <div className="flex items-center gap-3 p-4 rounded-card bg-raised border border-line">
              <Dot status={tools?.ok ? 'pass' : 'action'} size="md" />
              <div className="flex-1">
                <div className="text-[14px] font-medium text-text">
                  {tools?.ok
                    ? S.files.toolsReady(tools.ffmpeg?.version || '')
                    : S.files.toolsMissing}
                </div>
                <div className="text-[12px] text-text-muted">
                  {tools?.ok
                    ? S.files.localOnly
                    : tools?.problem?.detail || tools?.problem?.message}
                </div>
              </div>
            </div>

            {/* Binary Details */}
            <div className="flex flex-col gap-4">
              <LabelCaps>{S.settings.tools.version}</LabelCaps>
              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                {/* FFmpeg */}
                <div className="p-4 rounded-card bg-raised flex flex-col gap-2">
                  <div className="flex items-center justify-between">
                    <span className="text-[13px] font-medium text-text">FFmpeg</span>
                    {tools?.ffmpeg?.is_master_build && (
                      <span className="font-mono text-[10px] px-1.5 py-0.5 rounded bg-seg-on text-gold">
                        master
                      </span>
                    )}
                  </div>
                  <div className="font-mono text-[12px] text-text-soft">
                    {tools?.ffmpeg?.version || S.strip.unknown}
                  </div>
                  <div className="font-mono text-[11px] text-text-faint truncate select-all" title={tools?.ffmpeg?.path}>
                    {tools?.ffmpeg?.path || S.strip.unknown}
                  </div>
                </div>

                {/* FFprobe */}
                <div className="p-4 rounded-card bg-raised flex flex-col gap-2">
                  <div className="flex items-center justify-between">
                    <span className="text-[13px] font-medium text-text">FFprobe</span>
                    {tools?.ffprobe?.is_master_build && (
                      <span className="font-mono text-[10px] px-1.5 py-0.5 rounded bg-seg-on text-gold">
                        master
                      </span>
                    )}
                  </div>
                  <div className="font-mono text-[12px] text-text-soft">
                    {tools?.ffprobe?.version || S.strip.unknown}
                  </div>
                  <div className="font-mono text-[11px] text-text-faint truncate select-all" title={tools?.ffprobe?.path}>
                    {tools?.ffprobe?.path || S.strip.unknown}
                  </div>
                </div>
              </div>
            </div>

            {/* Detected Filters */}
            <div className="flex flex-col gap-3">
              <LabelCaps>{S.settings.tools.filters}</LabelCaps>
              <div className="flex flex-wrap gap-2">
                {tools?.filters && tools.filters.length > 0 ? (
                  tools.filters.map((f) => (
                    <span
                      key={f}
                      className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-[8px] bg-raised border border-line font-mono text-[11px] text-text-soft"
                    >
                      <Dot status="pass" size="sm" />
                      {f}
                    </span>
                  ))
                ) : (
                  <span className="text-[12px] text-text-muted">{S.strip.none}</span>
                )}
              </div>
            </div>

            {/* Detected Encoders */}
            <div className="flex flex-col gap-3">
              <div className="flex items-center justify-between">
                <LabelCaps>{S.settings.tools.encoders}</LabelCaps>
                <button
                  type="button"
                  onClick={handleRetestEncoders}
                  disabled={isRetesting}
                  className="text-[12px] text-text-muted hover:text-text cursor-pointer transition-colors"
                >
                  {isRetesting ? 'Testing...' : S.settings.tools.retest}
                </button>
              </div>
              <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 gap-2">
                {tools?.encoders && tools.encoders.length > 0 ? (
                  tools.encoders.map((e) => (
                    <div
                      key={e.name}
                      className="p-2.5 rounded-[8px] bg-raised border border-line flex items-center justify-between"
                    >
                      <div className="flex items-center gap-2">
                        <Dot status={e.smoke_test === 'passed' ? 'pass' : 'action'} size="sm" />
                        <span className="font-mono text-[12px] text-text-soft">{e.name}</span>
                      </div>
                      <span className="text-[11px] text-text-faint uppercase font-medium">
                        {e.kind}
                      </span>
                    </div>
                  ))
                ) : (
                  <span className="text-[12px] text-text-muted">{S.strip.none}</span>
                )}
              </div>
            </div>

            {/* Configuration */}
            {tools?.ffmpeg?.configuration && (
              <div className="flex flex-col gap-2">
                <LabelCaps>{S.settings.tools.configuration}</LabelCaps>
                <div className="p-3 rounded-card bg-viewer border border-line font-mono text-[11px] text-text-faint max-h-32 overflow-y-auto leading-relaxed select-all">
                  {tools.ffmpeg.configuration}
                </div>
              </div>
            )}
          </div>
        )}
      </div>

      {/* Clear Cache Confirm Dialog Modal */}
      {showClearConfirm && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4">
          <div className="w-full max-w-sm rounded-[16px] bg-raised p-6 border border-line flex flex-col gap-4 shadow-xl">
            <h3 className="text-[17px] font-semibold text-text m-0">
              {S.settings.performance.clearConfirmTitle}
            </h3>
            <p className="text-[13px] text-text-muted m-0 leading-relaxed">
              {S.settings.performance.clearConfirmBody}
            </p>
            <div className="flex items-center justify-end gap-3 pt-2">
              <Button
                variant="secondary"
                onClick={() => setShowClearConfirm(false)}
                disabled={isClearing}
              >
                Cancel
              </Button>
              <Button
                variant="primary"
                onClick={handleClearCache}
                disabled={isClearing}
              >
                {isClearing ? 'Clearing...' : 'Clear cache'}
              </Button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
