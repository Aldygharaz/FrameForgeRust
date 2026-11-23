import React, { useState, useEffect, useCallback } from 'react';
import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { useStore } from '../../store';
import { S } from '../../strings';
import { api } from '../../lib/tauri';
import type {
  SettingsPatch,
  SettingsState,
  Theme,
  Action,
  EncoderChoice,
  SmokeTest,
} from '../../types';

type SectionId = 'general' | 'performance' | 'enhancement' | 'tools';

interface SubnavItem {
  id: SectionId;
  label: string;
  sub: string;
}

const SUBNAV_ITEMS: SubnavItem[] = [
  { id: 'general', label: S.settings.nav.general, sub: S.settings.nav.generalSub },
  { id: 'performance', label: S.settings.nav.performance, sub: S.settings.nav.performanceSub },
  { id: 'enhancement', label: S.settings.nav.enhancement, sub: S.settings.nav.enhancementSub },
  { id: 'tools', label: S.settings.nav.tools, sub: S.settings.nav.toolsSub },
];

export const SettingsScreen: React.FC = () => {
  const [activeSection, setActiveSection] = useState<SectionId>('general');
  const [settingsState, setSettingsState] = useState<SettingsState | null>(null);
  const [loading, setLoading] = useState<boolean>(true);
  const [savedStatus, setSavedStatus] = useState<string>(S.settings.saved);
  const [isSaving, setIsSaving] = useState<boolean>(false);

  // Modals
  const [showClearCacheModal, setShowClearCacheModal] = useState<boolean>(false);
  const [showResetModal, setShowResetModal] = useState<boolean>(false);
  const [cacheClearing, setCacheClearing] = useState<boolean>(false);
  const [retestingEncoders, setRetestingEncoders] = useState<boolean>(false);

  const tools = useStore((s) => s.tools);
  const setTools = useStore((s) => s.setTools);
  const appSettings = useStore((s) => s.appSettings);
  const setAppSettings = useStore((s) => s.setAppSettings);
  const showToast = useStore((s) => s.showToast);

  const fetchState = useCallback(async () => {
    try {
      const state = await api.getSettings();
      setSettingsState(state);
      setAppSettings(state.settings);
    } catch (err) {
      console.error('Failed to get settings:', err);
      showToast(S.settings.savedError(String(err)));
    } finally {
      setLoading(false);
    }
  }, [setAppSettings, showToast]);

  useEffect(() => {
    fetchState();
  }, [fetchState]);

  const commitPatch = async (patch: SettingsPatch) => {
    setIsSaving(true);
    setSavedStatus(S.settings.saving);
    try {
      const updatedState = await api.updateSettings(patch);
      setSettingsState(updatedState);
      setAppSettings(updatedState.settings);
      setSavedStatus('Saved just now');
      setTimeout(() => {
        setSavedStatus(S.settings.saved);
      }, 2000);
    } catch (err) {
      console.error('Failed to update settings:', err);
      const errMsg = String(err);
      setSavedStatus(S.settings.savedError(errMsg));
      showToast(S.settings.savedError(errMsg));
      fetchState();
    } finally {
      setIsSaving(false);
    }
  };

  const currentSettings = settingsState?.settings || appSettings;

  // Folder pickers
  const handlePickOutputDir = async () => {
    try {
      const selected = await openDialog({
        directory: true,
        multiple: false,
        title: S.settings.general.outputFolder,
      });
      if (selected && typeof selected === 'string') {
        await commitPatch({ output_dir: selected });
      }
    } catch (err) {
      console.error('Failed to pick directory:', err);
    }
  };

  const handlePickCacheDir = async () => {
    try {
      const selected = await openDialog({
        directory: true,
        multiple: false,
        title: S.settings.general.cacheFolder,
      });
      if (selected && typeof selected === 'string') {
        await commitPatch({ cache_dir: selected });
      }
    } catch (err) {
      console.error('Failed to pick cache dir:', err);
    }
  };

  const handlePickFfmpegDir = async () => {
    try {
      const selected = await openDialog({
        directory: true,
        multiple: false,
        title: S.settings.tools.chooseFolder,
      });
      if (selected && typeof selected === 'string') {
        await commitPatch({ ffmpeg_dir_override: selected });
        await api.relaunch();
      }
    } catch (err) {
      console.error('Failed to pick ffmpeg dir:', err);
    }
  };

  const handleResetFfmpegDir = async () => {
    try {
      const status = await api.resetFfmpegDir();
      setTools(status);
      await fetchState();
      await api.relaunch();
    } catch (err) {
      console.error('Failed to reset ffmpeg dir:', err);
    }
  };

  const handleRescanTools = async () => {
    try {
      const status = await api.getToolsStatus(true);
      setTools(status);
      await fetchState();
      showToast('Tools re-scanned');
    } catch (err) {
      console.error('Failed to rescan tools:', err);
      showToast(`Re-scan failed: ${err}`);
    }
  };

  const handleRetestEncoders = async () => {
    setRetestingEncoders(true);
    try {
      const encs = await api.retestEncoders();
      if (tools) {
        setTools({ ...tools, encoders: encs });
      }
      await fetchState();
      showToast('Encoder tests completed');
    } catch (err) {
      console.error('Failed to retest encoders:', err);
      showToast(`Encoder test failed: ${err}`);
    } finally {
      setRetestingEncoders(false);
    }
  };

  const handleClearCache = async () => {
    setCacheClearing(true);
    try {
      await api.clearCache();
      setShowClearCacheModal(false);
      showToast('Cache cleared successfully');
      await fetchState();
    } catch (err) {
      console.error('Failed to clear cache:', err);
      showToast(`Clear cache failed: ${err}`);
    } finally {
      setCacheClearing(false);
    }
  };

  const handleResetAll = async () => {
    try {
      const res = await api.resetSettings();
      setSettingsState(res);
      setAppSettings(res.settings);
      setShowResetModal(false);
      showToast('Settings restored to defaults');
    } catch (err) {
      console.error('Failed to reset settings:', err);
      showToast(`Reset failed: ${err}`);
    }
  };

  if (loading || !currentSettings) {
    return (
      <div className="flex-1 flex items-center justify-center text-text-muted text-sm bg-bg-base">
        {S.settings.saved}...
      </div>
    );
  }

  // Format helpers
  const freeGb = settingsState?.output_free_bytes
    ? `${(Number(settingsState.output_free_bytes) / (1024 * 1024 * 1024)).toFixed(0)} GB`
    : 'Unknown';

  const usedCacheBytes = Number(settingsState?.cache_bytes || 0);
  const usedCacheGb = (usedCacheBytes / (1024 * 1024 * 1024)).toFixed(1);
  const cacheLimitGb = currentSettings.cache_limit_gb || 2;
  const cachePct = Math.min(
    100,
    Math.round((usedCacheBytes / (cacheLimitGb * 1024 * 1024 * 1024)) * 100)
  );

  const cpuCount = settingsState?.cpu_threads || 8;

  // Encoder helpers
  const isEncoderSelected = (choice: EncoderChoice, mode: 'auto' | 'cpu' | 'named', name?: string) => {
    if (choice.mode === mode) {
      if (mode === 'named' && name) {
        return (choice as { mode: 'named'; name: string }).name.toLowerCase() === name.toLowerCase();
      }
      return true;
    }
    return false;
  };

  const getSmokeStatus = (smoke: SmokeTest | undefined) => {
    if (!smoke || smoke === 'not_run') {
      return { label: 'Untested', color: 'text-text-muted', canSelect: false };
    }
    if (smoke === 'passed') {
      return { label: 'Passed test', color: 'text-status-pass', canSelect: true };
    }
    return { label: 'Failed test', color: 'text-status-fail', canSelect: false };
  };

  return (
    <div className="flex-1 flex overflow-hidden bg-bg-surface rounded-tl-2xl border-l border-border font-sans text-[13px] text-text-primary">
      {/* Subnav */}
      <aside
        aria-label="Settings sections"
        className="w-56 shrink-0 p-7 pr-4 flex flex-col gap-1 border-r border-border box-border"
      >
        <span className="text-[11px] font-medium tracking-wider uppercase text-text-muted px-3 pb-1.5">
          Settings
        </span>

        {SUBNAV_ITEMS.map((item) => {
          const isActive = activeSection === item.id;
          return (
            <button
              key={item.id}
              onClick={() => setActiveSection(item.id)}
              className={`relative text-left px-3 py-2.5 rounded-lg border-0 transition-colors flex flex-col gap-0.5 cursor-pointer ${
                isActive
                  ? 'bg-bg-elevated text-text-primary'
                  : 'bg-transparent text-text-secondary hover:text-text-primary hover:bg-bg-base/40'
              }`}
            >
              {isActive && (
                <span className="absolute left-0 top-3 bottom-3 w-[2px] bg-accent" />
              )}
              <span className="font-medium text-[13px] leading-tight">{item.label}</span>
              <span className="text-[12px] text-text-muted leading-tight">{item.sub}</span>
            </button>
          );
        })}

        <div className="flex-1" />

        <button
          onClick={() => api.openLogFolder().catch(console.error)}
          className="text-left h-9 px-3 border-0 rounded-lg bg-transparent text-text-muted hover:text-text-primary text-[12px] cursor-pointer transition-colors"
        >
          {S.settings.openLogFolder}
        </button>
        <button
          onClick={() => setShowResetModal(true)}
          className="text-left h-9 px-3 border-0 rounded-lg bg-transparent text-text-muted hover:text-status-fail text-[12px] cursor-pointer transition-colors"
        >
          {S.settings.resetAll}
        </button>
      </aside>

      {/* Main Settings Body */}
      <main className="flex-1 overflow-y-auto px-10 py-7 max-w-3xl box-border">
        {/* Section Header */}
        <div className="flex items-end justify-between gap-4 pb-4.5 border-b border-border">
          <div className="flex flex-col gap-1">
            <span className="text-[11px] tracking-wider uppercase text-text-muted">
              Settings
            </span>
            <h1 className="text-2xl font-normal tracking-tight text-text-primary font-display">
              {activeSection === 'general'
                ? S.settings.nav.general
                : activeSection === 'performance'
                ? S.settings.nav.performance
                : activeSection === 'enhancement'
                ? S.settings.nav.enhancement
                : S.settings.nav.tools}
            </h1>
          </div>

          <span
            role="status"
            className="inline-flex items-center gap-2 text-[12px] text-text-muted font-mono"
          >
            <span
              className={`w-1.5 h-1.5 rounded-full ${
                isSaving
                  ? 'bg-accent animate-pulse'
                  : savedStatus.includes('Error')
                  ? 'bg-status-fail'
                  : 'bg-status-pass'
              }`}
            />
            {savedStatus}
          </span>
        </div>

        {/* GENERAL SECTION */}
        {activeSection === 'general' && (
          <div className="flex flex-col">
            {/* Theme */}
            <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-4.5 border-b border-border">
              <div className="flex flex-col gap-0.5">
                <span className="font-medium text-text-primary">
                  {S.settings.general.theme}
                </span>
                <span className="text-[12px] text-text-muted">
                  {S.settings.general.themeSub}
                </span>
              </div>
              <div className="grid grid-cols-3 p-1 rounded-xl bg-bg-base w-64 border border-border">
                {(
                  [
                    ['dark', S.settings.general.themeDark],
                    ['light', S.settings.general.themeLight],
                    ['system', S.settings.general.themeSystem],
                  ] as [Theme, string][]
                ).map(([t, label]) => {
                  const sel = currentSettings.theme === t;
                  return (
                    <button
                      key={t}
                      onClick={() => commitPatch({ theme: t })}
                      className={`h-8 rounded-lg text-[12px] transition-colors cursor-pointer border-0 ${
                        sel
                          ? 'bg-bg-elevated text-text-primary font-medium'
                          : 'bg-transparent text-text-muted hover:text-text-primary'
                      }`}
                    >
                      {label}
                    </button>
                  );
                })}
              </div>
            </div>

            {/* Output Folder */}
            <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-4.5 border-b border-border">
              <div className="flex flex-col gap-1 min-w-0">
                <span className="font-medium text-text-primary">
                  {S.settings.general.outputFolder}
                </span>
                <span className="font-mono text-[12px] text-text-secondary truncate">
                  {currentSettings.output_dir || 'Default Video Folder'}
                </span>
                <span className="text-[12px] text-text-muted">
                  {S.settings.general.outputFolderSub(freeGb)}
                </span>
              </div>
              <div className="flex gap-2">
                {currentSettings.output_dir && (
                  <button
                    onClick={() => api.revealInFolder(currentSettings.output_dir)}
                    className="h-8.5 px-3 rounded-lg border border-border bg-transparent text-text-secondary hover:text-text-primary text-[12px] cursor-pointer transition-colors"
                  >
                    {S.settings.general.open}
                  </button>
                )}
                <button
                  onClick={handlePickOutputDir}
                  className="h-8.5 px-3.5 rounded-lg border border-border bg-bg-surface hover:bg-bg-elevated text-text-primary text-[12px] cursor-pointer transition-colors"
                >
                  {S.settings.general.change}
                </button>
              </div>
            </div>

            {/* Replace Existing Exports */}
            <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-4.5 border-b border-border">
              <div className="flex flex-col gap-0.5">
                <span className="font-medium text-text-primary">
                  {S.settings.general.replaceExisting}
                </span>
                <span className="text-[12px] text-text-muted">
                  {currentSettings.replace_existing
                    ? S.settings.general.replaceOn
                    : S.settings.general.replaceOff}
                </span>
              </div>
              <button
                role="switch"
                aria-checked={currentSettings.replace_existing}
                onClick={() =>
                  commitPatch({ replace_existing: !currentSettings.replace_existing })
                }
                className={`relative w-9 h-5 rounded-full transition-colors cursor-pointer border-0 ${
                  currentSettings.replace_existing ? 'bg-accent' : 'bg-bg-elevated'
                }`}
              >
                <span
                  className={`absolute top-0.5 w-4 h-4 rounded-full bg-white transition-transform ${
                    currentSettings.replace_existing ? 'left-4.5' : 'left-0.5'
                  }`}
                />
              </button>
            </div>

            {/* Cache Folder */}
            <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-4.5 border-b border-border">
              <div className="flex flex-col gap-1 min-w-0">
                <span className="font-medium text-text-primary">
                  {S.settings.general.cacheFolder}
                </span>
                <span className="font-mono text-[12px] text-text-secondary truncate">
                  {currentSettings.cache_dir || S.settings.general.cacheDefault}
                </span>
                <span className="text-[12px] text-text-muted">
                  {S.settings.general.cacheSub}
                </span>
              </div>
              <button
                onClick={handlePickCacheDir}
                className="h-8.5 px-3.5 rounded-lg border border-border bg-bg-surface hover:bg-bg-elevated text-text-primary text-[12px] cursor-pointer transition-colors"
              >
                {S.settings.general.change}
              </button>
            </div>
          </div>
        )}

        {/* PERFORMANCE SECTION */}
        {activeSection === 'performance' && (
          <div className="flex flex-col">
            {/* Video Encoder */}
            <div className="flex flex-col gap-3 py-4.5 border-b border-border">
              <div className="flex flex-col gap-0.5">
                <span className="font-medium text-text-primary">
                  {S.settings.performance.encoder}
                </span>
                <span className="text-[12px] text-text-muted">
                  {S.settings.performance.encoderSub}
                </span>
              </div>

              <div
                role="radiogroup"
                aria-label={S.settings.performance.encoder}
                className="flex flex-col gap-1.5 mt-1"
              >
                {/* Option 1: CPU */}
                {(() => {
                  const sel = isEncoderSelected(currentSettings.encoder, 'cpu');
                  return (
                    <button
                      role="radio"
                      aria-checked={sel}
                      onClick={() => commitPatch({ encoder: { mode: 'cpu' } })}
                      className={`flex items-center gap-3 p-3 rounded-lg border text-left cursor-pointer transition-colors ${
                        sel
                          ? 'border-accent bg-bg-elevated/70'
                          : 'border-border bg-bg-surface hover:bg-bg-elevated/40'
                      }`}
                    >
                      <span
                        className={`w-3.5 h-3.5 rounded-full border flex items-center justify-center shrink-0 ${
                          sel ? 'border-accent' : 'border-border'
                        }`}
                      >
                        {sel && <span className="w-1.5 h-1.5 rounded-full bg-accent" />}
                      </span>
                      <div className="flex flex-col gap-0.5 flex-1">
                        <span className="font-medium text-text-primary">
                          {S.settings.performance.cpuName}
                        </span>
                        <span className="text-[12px] text-text-muted">
                          {S.settings.performance.cpuSub}
                        </span>
                      </div>
                      <span className="text-[12px] font-mono text-status-pass">
                        {S.settings.performance.cpuStatus}
                      </span>
                    </button>
                  );
                })()}

                {/* Hardware Encoders */}
                {tools?.encoders?.map((enc) => {
                  const status = getSmokeStatus(enc.smoke_test);
                  const sel = isEncoderSelected(currentSettings.encoder, 'named', enc.name);
                  return (
                    <button
                      key={enc.name}
                      role="radio"
                      aria-checked={sel}
                      disabled={!status.canSelect}
                      onClick={() => {
                        if (status.canSelect) {
                          commitPatch({ encoder: { mode: 'named', name: enc.name } });
                        }
                      }}
                      className={`flex items-center gap-3 p-3 rounded-lg border text-left transition-colors ${
                        sel
                          ? 'border-accent bg-bg-elevated/70'
                          : !status.canSelect
                          ? 'border-border/40 opacity-50 cursor-not-allowed bg-bg-surface/30'
                          : 'border-border bg-bg-surface hover:bg-bg-elevated/40 cursor-pointer'
                      }`}
                    >
                      <span
                        className={`w-3.5 h-3.5 rounded-full border flex items-center justify-center shrink-0 ${
                          sel ? 'border-accent' : 'border-border'
                        }`}
                      >
                        {sel && <span className="w-1.5 h-1.5 rounded-full bg-accent" />}
                      </span>
                      <div className="flex flex-col gap-0.5 flex-1">
                        <span className="font-medium text-text-primary font-mono">
                          {enc.name} ({enc.codec})
                        </span>
                        <span className="text-[12px] text-text-muted">
                          Hardware accelerated ({enc.kind})
                        </span>
                      </div>
                      <span className={`text-[12px] font-mono ${status.color}`}>
                        {status.label}
                      </span>
                    </button>
                  );
                })}
              </div>
            </div>

            {/* Exports at the same time */}
            <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-4.5 border-b border-border">
              <div className="flex flex-col gap-0.5">
                <span className="font-medium text-text-primary">
                  {S.settings.performance.concurrent}
                </span>
                <span className="text-[12px] text-text-muted">
                  {S.settings.performance.concurrentSub}
                </span>
              </div>
              <div className="grid grid-cols-3 p-1 rounded-xl bg-bg-base w-44 border border-border">
                {[1, 2, 3].map((n) => {
                  const sel = currentSettings.max_concurrent_jobs === n;
                  return (
                    <button
                      key={n}
                      onClick={() => commitPatch({ max_concurrent_jobs: n })}
                      className={`h-8 rounded-lg text-[12px] font-mono transition-colors cursor-pointer border-0 ${
                        sel
                          ? 'bg-bg-elevated text-text-primary font-medium'
                          : 'bg-transparent text-text-muted hover:text-text-primary'
                      }`}
                    >
                      {n}
                    </button>
                  );
                })}
              </div>
            </div>

            {/* CPU Threads */}
            <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-4.5 border-b border-border">
              <div className="flex flex-col gap-0.5">
                <span className="font-medium text-text-primary">
                  {S.settings.performance.threads}
                </span>
                <span className="text-[12px] text-text-muted">
                  {S.settings.performance.threadsSub(cpuCount)}
                </span>
              </div>
              <div className="flex items-center gap-1 p-1 rounded-xl bg-bg-base border border-border">
                <button
                  aria-label="Fewer threads"
                  onClick={() => {
                    const next = Math.max(0, currentSettings.thread_limit - 1);
                    commitPatch({ thread_limit: next });
                  }}
                  disabled={currentSettings.thread_limit <= 0}
                  className="w-8 h-8 rounded-lg border-0 bg-transparent text-text-primary text-[15px] cursor-pointer hover:bg-bg-elevated disabled:opacity-30 disabled:cursor-not-allowed transition-colors"
                >
                  −
                </button>
                <span className="min-w-20 text-center font-mono text-[12px] text-text-primary">
                  {currentSettings.thread_limit === 0
                    ? S.settings.performance.threadsAuto
                    : S.settings.performance.threadsVal(
                        currentSettings.thread_limit,
                        cpuCount
                      )}
                </span>
                <button
                  aria-label="More threads"
                  onClick={() => {
                    const next = Math.min(cpuCount, currentSettings.thread_limit + 1);
                    commitPatch({ thread_limit: next });
                  }}
                  disabled={currentSettings.thread_limit >= cpuCount}
                  className="w-8 h-8 rounded-lg border-0 bg-transparent text-text-primary text-[15px] cursor-pointer hover:bg-bg-elevated disabled:opacity-30 disabled:cursor-not-allowed transition-colors"
                >
                  +
                </button>
              </div>
            </div>

            {/* Cache Limit */}
            <div className="flex flex-col gap-3 py-4.5 border-b border-border">
              <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center">
                <div className="flex flex-col gap-0.5">
                  <span className="font-medium text-text-primary">
                    {S.settings.performance.cacheLimit}
                  </span>
                  <span className="text-[12px] text-text-muted">
                    {S.settings.performance.cacheLimitSub}
                  </span>
                </div>
                <div className="grid grid-cols-4 p-1 rounded-xl bg-bg-base w-60 border border-border">
                  {[1, 2, 5, 10].map((gb) => {
                    const sel = currentSettings.cache_limit_gb === gb;
                    return (
                      <button
                        key={gb}
                        onClick={() => commitPatch({ cache_limit_gb: gb })}
                        className={`h-8 rounded-lg text-[12px] font-mono transition-colors cursor-pointer border-0 ${
                          sel
                            ? 'bg-bg-elevated text-text-primary font-medium'
                            : 'bg-transparent text-text-muted hover:text-text-primary'
                        }`}
                      >
                        {gb} GB
                      </button>
                    );
                  })}
                </div>
              </div>

              {/* Cache Progress Bar */}
              <div className="flex items-center gap-3.5 mt-1">
                <div className="flex-1 h-1.5 rounded-full bg-border overflow-hidden">
                  <div
                    className="h-full bg-accent transition-all duration-300"
                    style={{ width: `${cachePct}%` }}
                  />
                </div>
                <span className="font-mono text-[12px] text-text-muted whitespace-nowrap">
                  {S.settings.performance.cacheUsage(usedCacheGb, cacheLimitGb)}
                </span>
                <button
                  onClick={() => setShowClearCacheModal(true)}
                  className="h-7.5 px-3 rounded-lg border border-border bg-transparent text-text-secondary hover:text-text-primary text-[12px] cursor-pointer transition-colors"
                >
                  {S.settings.performance.clearCache}
                </button>
              </div>
            </div>
          </div>
        )}

        {/* ENHANCEMENT SECTION */}
        {activeSection === 'enhancement' && (
          <div className="flex flex-col">
            {/* Default Action */}
            <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-4.5 border-b border-border">
              <div className="flex flex-col gap-0.5">
                <span className="font-medium text-text-primary">
                  {S.settings.enhancement.defaultAction}
                </span>
                <span className="text-[12px] text-text-muted">
                  {S.settings.enhancement.defaultActionSub}
                </span>
              </div>
              <div className="grid grid-cols-3 p-1 rounded-xl bg-bg-base w-64 border border-border">
                {(
                  [
                    ['check', 'Check'],
                    ['optimize', 'Optimize'],
                    ['enhance', 'Enhance'],
                  ] as [Action, string][]
                ).map(([act, label]) => {
                  const sel = currentSettings.default_action === act;
                  return (
                    <button
                      key={act}
                      onClick={() => commitPatch({ default_action: act })}
                      className={`h-8 rounded-lg text-[12px] transition-colors cursor-pointer border-0 ${
                        sel
                          ? 'bg-bg-elevated text-text-primary font-medium'
                          : 'bg-transparent text-text-muted hover:text-text-primary'
                      }`}
                    >
                      {label}
                    </button>
                  );
                })}
              </div>
            </div>

            {/* Preview Frames */}
            <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-4.5 border-b border-border">
              <div className="flex flex-col gap-0.5">
                <span className="font-medium text-text-primary">
                  {S.settings.enhancement.previewFrames}
                </span>
                <span className="text-[12px] text-text-muted">
                  {S.settings.enhancement.previewFramesSub}
                </span>
              </div>
              <div className="grid grid-cols-3 p-1 rounded-xl bg-bg-base w-44 border border-border">
                {[2, 4, 6].map((count) => {
                  const sel = currentSettings.preview_frames === count;
                  return (
                    <button
                      key={count}
                      onClick={() => commitPatch({ preview_frames: count })}
                      className={`h-8 rounded-lg text-[12px] font-mono transition-colors cursor-pointer border-0 ${
                        sel
                          ? 'bg-bg-elevated text-text-primary font-medium'
                          : 'bg-transparent text-text-muted hover:text-text-primary'
                      }`}
                    >
                      {count}
                    </button>
                  );
                })}
              </div>
            </div>

            {/* AI Upscaling (Future) */}
            <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-4.5 border-b border-border">
              <div className="flex flex-col gap-0.5">
                <span className="font-medium text-text-primary">
                  {S.settings.enhancement.aiUpscaling}
                </span>
                <span className="text-[12px] text-text-muted">
                  {S.settings.enhancement.aiUpscalingSub}
                </span>
              </div>
              <span className="text-[12px] text-text-muted font-mono">
                {S.settings.enhancement.aiNotAvailable}
              </span>
            </div>
          </div>
        )}

        {/* TOOLS SECTION */}
        {activeSection === 'tools' && (
          <div className="flex flex-col">
            {/* FFmpeg Bundled Status */}
            <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-4.5 border-b border-border">
              <div className="flex flex-col gap-1 min-w-0">
                <span className="flex items-center gap-2 font-medium text-text-primary">
                  <span
                    className={`w-1.5 h-1.5 rounded-full ${
                      tools?.ok ? 'bg-status-pass' : 'bg-status-fail'
                    }`}
                  />
                  FFmpeg {tools?.ffmpeg?.version || 'Missing'} ·{' '}
                  {settingsState?.tools_source || 'bundled'}
                </span>
                <span className="font-mono text-[12px] text-text-secondary truncate">
                  {tools?.ffmpeg?.path || 'Not detected'}
                </span>
                <span className="font-mono text-[12px] text-text-muted truncate">
                  ffprobe {tools?.ffprobe?.version || ''} · same folder
                </span>
              </div>
              <div className="flex gap-2">
                <button
                  onClick={handleRescanTools}
                  className="h-8.5 px-3 rounded-lg border border-border bg-transparent text-text-secondary hover:text-text-primary text-[12px] cursor-pointer transition-colors"
                >
                  {S.settings.tools.rescan}
                </button>
                {currentSettings.ffmpeg_dir_override && (
                  <button
                    onClick={handleResetFfmpegDir}
                    className="h-8.5 px-3 rounded-lg border border-border bg-transparent text-text-secondary hover:text-text-primary text-[12px] cursor-pointer transition-colors"
                  >
                    {S.settings.tools.useBundled}
                  </button>
                )}
                <button
                  onClick={handlePickFfmpegDir}
                  className="h-8.5 px-3.5 rounded-lg border border-border bg-bg-surface hover:bg-bg-elevated text-text-primary text-[12px] cursor-pointer transition-colors"
                >
                  {S.settings.tools.useAnother}
                </button>
              </div>
            </div>

            {/* Build Features */}
            <div className="flex flex-col gap-2.5 py-4.5 border-b border-border">
              <span className="font-medium text-text-primary">
                {S.settings.tools.buildFeatures}
              </span>
              <div className="flex flex-wrap gap-1.5">
                {[
                  'libx264',
                  'libx265',
                  'libsvtav1',
                  'libzimg',
                  'nvenc',
                  'amf',
                  'qsv',
                  'gpl',
                ].map((flag) => {
                  const cfg = tools?.ffmpeg?.configuration?.toLowerCase() || '';
                  const hasFlag = cfg.includes(flag);
                  return (
                    <span
                      key={flag}
                      className={`px-2 py-1 rounded-md font-mono text-[11px] ${
                        hasFlag
                          ? 'bg-bg-elevated text-text-primary'
                          : 'bg-bg-base text-text-muted'
                      }`}
                    >
                      {flag}
                    </span>
                  );
                })}
              </div>
            </div>

            {/* Quality Checks Available */}
            <div className="flex flex-col gap-2.5 py-4.5 border-b border-border">
              <div className="flex justify-between items-baseline">
                <span className="font-medium text-text-primary">
                  Quality checks available
                </span>
                <span className="text-[12px] text-text-muted font-mono">
                  {S.settings.tools.checksAvailable(
                    [
                      'blurdetect',
                      'blockdetect',
                      'signalstats',
                      'idet',
                      'cropdetect',
                      'blackdetect',
                      'freezedetect',
                      'bwdif',
                      'hqdn3d',
                      'nlmeans',
                      'deblock',
                      'cas',
                      'zscale',
                      'tonemap',
                      'gblur',
                    ].filter((f) => tools?.filters?.includes(f)).length
                  )}
                </span>
              </div>
              <div className="grid grid-cols-3 gap-2">
                {[
                  'blurdetect',
                  'blockdetect',
                  'signalstats',
                  'idet',
                  'cropdetect',
                  'blackdetect',
                  'freezedetect',
                  'bwdif',
                  'hqdn3d',
                  'nlmeans',
                  'deblock',
                  'cas',
                  'zscale',
                  'tonemap',
                  'gblur',
                ].map((filt) => {
                  const isAvail = tools?.filters?.includes(filt) ?? true;
                  return (
                    <span
                      key={filt}
                      className="flex items-center gap-2 font-mono text-[12px] text-text-secondary"
                    >
                      <span
                        className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                          isAvail ? 'bg-status-pass' : 'bg-status-fail'
                        }`}
                      />
                      {filt}
                    </span>
                  );
                })}
              </div>
            </div>

            {/* Hardware Encoders */}
            <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-4.5 border-b border-border">
              <div className="flex flex-col gap-0.5">
                <span className="font-medium text-text-primary">
                  {S.settings.tools.hardwareEncoders}
                </span>
                <span className="text-[12px] text-text-muted">
                  {S.settings.tools.hwLastTested}
                </span>
              </div>
              <button
                onClick={handleRetestEncoders}
                disabled={retestingEncoders}
                className="h-8.5 px-3.5 rounded-lg border border-border bg-bg-surface hover:bg-bg-elevated text-text-primary text-[12px] cursor-pointer transition-colors disabled:opacity-50"
              >
                {retestingEncoders ? 'Testing…' : S.settings.tools.testAgain}
              </button>
            </div>
          </div>
        )}
      </main>

      {/* Clear Cache Modal */}
      {showClearCacheModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-sm">
          <div className="bg-bg-surface border border-border rounded-xl p-6 max-w-sm w-full mx-4 shadow-2xl">
            <h3 className="text-sm font-semibold text-text-primary mb-2">
              {S.settings.performance.clearConfirmTitle}
            </h3>
            <p className="text-xs text-text-muted mb-6 leading-relaxed">
              {S.settings.performance.clearConfirmBody}
            </p>
            <div className="flex justify-end gap-3">
              <button
                onClick={() => setShowClearCacheModal(false)}
                disabled={cacheClearing}
                className="px-3.5 py-1.5 text-xs rounded-lg border border-border text-text-secondary hover:text-text-primary transition-colors cursor-pointer"
              >
                {S.settings.resetModalCancel}
              </button>
              <button
                onClick={handleClearCache}
                disabled={cacheClearing}
                className="px-3.5 py-1.5 text-xs rounded-lg bg-status-fail text-white font-medium hover:bg-status-fail/90 transition-colors cursor-pointer"
              >
                {cacheClearing ? 'Clearing…' : S.settings.performance.clearCache}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Reset Settings Modal */}
      {showResetModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-sm">
          <div className="bg-bg-surface border border-border rounded-xl p-6 max-w-sm w-full mx-4 shadow-2xl">
            <h3 className="text-sm font-semibold text-text-primary mb-2">
              {S.settings.resetModalTitle}
            </h3>
            <p className="text-xs text-text-muted mb-6 leading-relaxed">
              {S.settings.resetModalBody}
            </p>
            <div className="flex justify-end gap-3">
              <button
                onClick={() => setShowResetModal(false)}
                className="px-3.5 py-1.5 text-xs rounded-lg border border-border text-text-secondary hover:text-text-primary transition-colors cursor-pointer"
              >
                {S.settings.resetModalCancel}
              </button>
              <button
                onClick={handleResetAll}
                className="px-3.5 py-1.5 text-xs rounded-lg bg-status-fail text-white font-medium hover:bg-status-fail/90 transition-colors cursor-pointer"
              >
                {S.settings.resetModalConfirm}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
