import React, { useState, useEffect, useCallback, useRef } from 'react';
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

const BUILD_FLAGS = [
  'libx264',
  'libx265',
  'libsvtav1',
  'libzimg',
  'nvenc',
  'amf',
  'qsv',
  'gpl',
] as const;

const QUALITY_FILTERS = [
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
] as const;

const SECONDARY_BTN =
  'h-[34px] px-3.5 rounded-[8px] border border-line bg-transparent text-text-soft hover:text-text hover:bg-raised text-small cursor-pointer transition-colors disabled:text-text-faint disabled:cursor-not-allowed';

interface SegmentOption<T extends string | number> {
  value: T;
  label: string;
}

interface SettingsSegmentProps<T extends string | number> {
  label: string;
  value: T;
  options: SegmentOption<T>[];
  onChange: (value: T) => void;
  colsClass: string;
  widthClass: string;
  mono?: boolean;
}

function SettingsSegment<T extends string | number>({
  label,
  value,
  options,
  onChange,
  colsClass,
  widthClass,
  mono = false,
}: SettingsSegmentProps<T>) {
  return (
    <div
      role="radiogroup"
      aria-label={label}
      className={`grid ${colsClass} p-1 rounded-[10px] bg-bg border border-line ${widthClass}`}
    >
      {options.map((opt) => {
        const sel = value === opt.value;
        return (
          <button
            key={String(opt.value)}
            type="button"
            role="radio"
            aria-checked={sel}
            onClick={() => onChange(opt.value)}
            className={`h-8 rounded-[8px] text-small transition-colors cursor-pointer border-0 ${
              mono ? 'font-mono' : ''
            } ${
              sel
                ? 'bg-seg-on text-text font-medium'
                : 'bg-transparent text-text-muted hover:text-text'
            }`}
          >
            {opt.label}
          </button>
        );
      })}
    </div>
  );
}

interface ConfirmModalProps {
  title: string;
  body: string;
  cancelLabel: string;
  confirmLabel: string;
  busy?: boolean;
  onCancel: () => void;
  onConfirm: () => void;
}

const ConfirmModal: React.FC<ConfirmModalProps> = ({
  title,
  body,
  cancelLabel,
  confirmLabel,
  busy = false,
  onCancel,
  onConfirm,
}) => (
  <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-sm">
    <div className="bg-raised border border-line rounded-card p-6 max-w-sm w-full mx-4 shadow-2xl">
      <h3 className="text-body font-semibold text-text mb-2">{title}</h3>
      <p className="text-small text-text-muted mb-6 leading-relaxed">{body}</p>
      <div className="flex justify-end gap-3">
        <button
          type="button"
          onClick={onCancel}
          disabled={busy}
          className="h-[34px] px-3.5 text-small rounded-[8px] border border-line bg-transparent text-text-soft hover:text-text hover:bg-seg-on transition-colors cursor-pointer"
        >
          {cancelLabel}
        </button>
        <button
          type="button"
          onClick={onConfirm}
          disabled={busy}
          className="h-[34px] px-3.5 text-small rounded-[8px] border-0 bg-action text-ivory-ink font-medium hover:bg-action/90 transition-colors cursor-pointer"
        >
          {confirmLabel}
        </button>
      </div>
    </div>
  </div>
);

export const SettingsScreen: React.FC = () => {
  const [activeSection, setActiveSection] = useState<SectionId>('general');
  const [settingsState, setSettingsState] = useState<SettingsState | null>(null);
  const [loading, setLoading] = useState<boolean>(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [savedStatus, setSavedStatus] = useState<string>(S.settings.saved);
  const [isSaving, setIsSaving] = useState<boolean>(false);
  const [saveError, setSaveError] = useState<boolean>(false);
  const savedTimerRef = useRef<number | null>(null);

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
      setLoadError(null);
    } catch (err) {
      console.error('Failed to get settings:', err);
      const errMsg = String(err);
      setLoadError(errMsg);
      showToast(S.settings.savedError(errMsg));
    } finally {
      setLoading(false);
    }
  }, [setAppSettings, showToast]);

  useEffect(() => {
    fetchState();
  }, [fetchState]);

  useEffect(() => {
    return () => {
      if (savedTimerRef.current !== null) {
        window.clearTimeout(savedTimerRef.current);
      }
    };
  }, []);

  const handleRetryLoad = () => {
    setLoading(true);
    setLoadError(null);
    fetchState();
  };

  const commitPatch = async (patch: SettingsPatch) => {
    setIsSaving(true);
    setSaveError(false);
    setSavedStatus(S.settings.saving);
    if (savedTimerRef.current !== null) {
      window.clearTimeout(savedTimerRef.current);
      savedTimerRef.current = null;
    }
    try {
      const updatedState = await api.updateSettings(patch);
      setSettingsState(updatedState);
      setAppSettings(updatedState.settings);
      setSavedStatus(S.settings.savedJustNow);
      savedTimerRef.current = window.setTimeout(() => {
        setSavedStatus(S.settings.saved);
        savedTimerRef.current = null;
      }, 2000);
    } catch (err) {
      console.error('Failed to update settings:', err);
      const errMsg = String(err);
      setSaveError(true);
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
        // Store inside a dedicated subfolder so Clear cache can never wipe user directories (E8)
        const sep = selected.includes('\\') ? '\\' : '/';
        const clean = selected.replace(/[\\/]+$/, '');
        const leaf = clean.split(/[\\/]/).pop()?.toLowerCase();
        const target =
          leaf === 'frameforge cache' ? clean : `${clean}${sep}FrameForge Cache`;
        await commitPatch({ cache_dir: target });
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

  if (loading) {
    return (
      <div className="flex-1 flex items-center justify-center bg-canvas text-small text-text-muted">
        {S.settings.loading}
      </div>
    );
  }

  if (!currentSettings || loadError) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center gap-3 bg-canvas p-6 text-center">
        <span className="text-body font-medium text-text">
          {S.settings.loadFailed}
        </span>
        {loadError && (
          <span className="font-mono text-small text-text-muted max-w-md break-words">
            {loadError}
          </span>
        )}
        <button
          type="button"
          onClick={handleRetryLoad}
          className={SECONDARY_BTN}
        >
          {S.settings.tryAgain}
        </button>
      </div>
    );
  }

  // Format helpers
  const freeGb = settingsState?.output_free_bytes
    ? `${(Number(settingsState.output_free_bytes) / (1024 * 1024 * 1024)).toFixed(0)} GB`
    : 'Unknown';

  const usedCacheBytes = Number(settingsState?.cache_bytes || 0);
  const usedCacheGb = (usedCacheBytes / (1024 * 1024 * 1024)).toFixed(1);
  const cacheLimitGb = currentSettings.cache_limit_gb ?? 2;
  const cachePct = Math.min(
    100,
    Math.round((usedCacheBytes / (cacheLimitGb * 1024 * 1024 * 1024)) * 100)
  );

  const cpuCount = settingsState?.cpu_threads || 8;

  // Encoder helpers
  const isEncoderSelected = (choice: EncoderChoice, mode: 'cpu' | 'named', name?: string) => {
    if (mode === 'cpu') {
      return choice.mode === 'cpu' || choice.mode === 'auto';
    }
    if (choice.mode === 'named' && name) {
      return choice.name.toLowerCase() === name.toLowerCase();
    }
    return false;
  };

  const getSmokeStatus = (smoke: SmokeTest | undefined) => {
    if (!smoke || smoke === 'not_run') {
      return { label: 'Untested', color: 'text-text-muted', canSelect: false };
    }
    if (smoke === 'passed') {
      return { label: 'Passed test', color: 'text-pass', canSelect: true };
    }
    return { label: 'Failed test', color: 'text-action', canSelect: false };
  };

  return (
    <div className="flex flex-1 min-w-0 h-full overflow-hidden bg-canvas font-sans text-body text-text">
      {/* Subnav */}
      <aside
        aria-label="Settings sections"
        className="w-[232px] shrink-0 pt-7 px-4 pb-5 flex flex-col gap-1 border-r border-hairline box-border"
      >
        <span className="text-label font-medium tracking-[0.08em] uppercase text-text-muted px-3 pb-1.5">
          Settings
        </span>

        {SUBNAV_ITEMS.map((item) => {
          const isActive = activeSection === item.id;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => setActiveSection(item.id)}
              aria-current={isActive ? 'page' : undefined}
              className={`relative flex flex-col gap-px text-left px-3 py-2.5 rounded-[10px] border-0 transition-colors cursor-pointer ${
                isActive
                  ? 'bg-raised text-text'
                  : 'bg-transparent text-text-soft hover:bg-raised hover:text-text'
              }`}
            >
              {isActive && (
                <span className="absolute left-0 top-3 bottom-3 w-px bg-ivory" />
              )}
              <span className="font-medium text-body leading-tight">{item.label}</span>
              <span className="text-small text-text-muted leading-tight">{item.sub}</span>
            </button>
          );
        })}

        <div className="flex-1" />

        <button
          type="button"
          onClick={() => api.openLogFolder().catch(console.error)}
          className="text-left h-9 px-3 border-0 rounded-[10px] bg-transparent text-text-muted hover:text-text hover:bg-raised text-small cursor-pointer transition-colors"
        >
          {S.settings.openLogFolder}
        </button>
        <button
          type="button"
          onClick={() => setShowResetModal(true)}
          className="text-left h-9 px-3 border-0 rounded-[10px] bg-transparent text-text-muted hover:text-action hover:bg-raised text-small cursor-pointer transition-colors"
        >
          {S.settings.resetAll}
        </button>
      </aside>

      {/* Main Settings Body */}
      <main className="flex-1 min-w-0 overflow-y-auto px-10 py-7 box-border">
        <div className="max-w-[720px] flex flex-col">
          {/* Section Header */}
          <div className="flex items-end justify-between gap-4 pb-[18px] border-b border-hairline">
            <div className="flex flex-col gap-1">
              <span className="text-label font-medium tracking-[0.08em] uppercase text-text-muted">
                Settings
              </span>
              <h1 className="m-0 text-verdict font-normal tracking-[-0.02em] text-text font-display">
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
              className="inline-flex items-center gap-2 text-small text-text-muted"
            >
              <span
                className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                  isSaving
                    ? 'bg-gold animate-pulse'
                    : saveError
                    ? 'bg-action'
                    : 'bg-pass'
                }`}
              />
              {savedStatus}
            </span>
          </div>

          {/* GENERAL SECTION */}
          {activeSection === 'general' && (
            <div className="flex flex-col">
              {/* Theme */}
              <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-[18px] border-b border-hairline">
                <div className="flex flex-col gap-0.5">
                  <span className="text-body font-medium text-text">
                    {S.settings.general.theme}
                  </span>
                  <span className="text-small text-text-muted">
                    {S.settings.general.themeSub}
                  </span>
                </div>
                <SettingsSegment<Theme>
                  label={S.settings.general.theme}
                  value={currentSettings.theme}
                  colsClass="grid-cols-3"
                  widthClass="w-[264px]"
                  options={[
                    { value: 'dark', label: S.settings.general.themeDark },
                    { value: 'light', label: S.settings.general.themeLight },
                    { value: 'system', label: S.settings.general.themeSystem },
                  ]}
                  onChange={(t) => commitPatch({ theme: t })}
                />
              </div>

              {/* Output Folder */}
              <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-[18px] border-b border-hairline">
                <div className="flex flex-col gap-1 min-w-0">
                  <span className="text-body font-medium text-text">
                    {S.settings.general.outputFolder}
                  </span>
                  <span className="font-mono text-small text-text-soft truncate selectable">
                    {currentSettings.output_dir || 'Default Video Folder'}
                  </span>
                  <span className="text-small text-text-muted">
                    {S.settings.general.outputFolderSub(freeGb)}
                  </span>
                </div>
                <div className="flex gap-1.5">
                  {currentSettings.output_dir && (
                    <button
                      type="button"
                      onClick={() => api.revealInFolder(currentSettings.output_dir)}
                      className={SECONDARY_BTN}
                    >
                      {S.settings.general.open}
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={handlePickOutputDir}
                    className={SECONDARY_BTN}
                  >
                    {S.settings.general.change}
                  </button>
                </div>
              </div>

              {/* Replace Existing Exports */}
              <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-[18px] border-b border-hairline">
                <div className="flex flex-col gap-0.5">
                  <span className="text-body font-medium text-text">
                    {S.settings.general.replaceExisting}
                  </span>
                  <span className="text-small text-text-muted">
                    {currentSettings.replace_existing
                      ? S.settings.general.replaceOn
                      : S.settings.general.replaceOff}
                  </span>
                </div>
                <button
                  type="button"
                  role="switch"
                  aria-checked={currentSettings.replace_existing}
                  aria-label={S.settings.general.replaceExisting}
                  onClick={() =>
                    commitPatch({ replace_existing: !currentSettings.replace_existing })
                  }
                  className={`relative w-9 h-5 rounded-[10px] border-0 transition-colors cursor-pointer shrink-0 ${
                    currentSettings.replace_existing
                      ? 'bg-line-strong'
                      : 'bg-seg-on ring-1 ring-line'
                  }`}
                >
                  <span
                    className={`w-3.5 h-3.5 rounded-full absolute top-[3px] transition-[left] duration-[140ms] ${
                      currentSettings.replace_existing
                        ? 'left-[19px] bg-ivory'
                        : 'left-[3px] bg-text-faint'
                    }`}
                  />
                </button>
              </div>

              {/* Cache Folder */}
              <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-[18px] border-b border-hairline">
                <div className="flex flex-col gap-1 min-w-0">
                  <span className="text-body font-medium text-text">
                    {S.settings.general.cacheFolder}
                  </span>
                  <span className="font-mono text-small text-text-soft truncate selectable">
                    {currentSettings.cache_dir || S.settings.general.cacheDefault}
                  </span>
                  <span className="text-small text-text-muted">
                    {S.settings.general.cacheSub}
                  </span>
                </div>
                <button
                  type="button"
                  onClick={handlePickCacheDir}
                  className={SECONDARY_BTN}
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
              <div className="flex flex-col gap-2.5 py-[18px] border-b border-hairline">
                <div className="flex flex-col gap-0.5">
                  <span className="text-body font-medium text-text">
                    {S.settings.performance.encoder}
                  </span>
                  <span className="text-small text-text-muted">
                    {S.settings.performance.encoderSub}
                  </span>
                </div>

                <div
                  role="radiogroup"
                  aria-label={S.settings.performance.encoder}
                  className="flex flex-col gap-0.5 mt-1"
                >
                  {/* Option 1: CPU */}
                  {(() => {
                    const sel = isEncoderSelected(currentSettings.encoder, 'cpu');
                    return (
                      <button
                        type="button"
                        role="radio"
                        aria-checked={sel}
                        onClick={() => commitPatch({ encoder: { mode: 'cpu' } })}
                        className={`flex items-center gap-3 px-3 py-2.5 rounded-[10px] border text-left cursor-pointer transition-colors ${
                          sel
                            ? 'border-line-strong bg-selected'
                            : 'border-transparent bg-transparent hover:bg-raised'
                        }`}
                      >
                        <span
                          className={`w-3.5 h-3.5 rounded-full border-[1.5px] flex items-center justify-center shrink-0 ${
                            sel ? 'border-ivory' : 'border-glyph-off'
                          }`}
                        >
                          {sel && <span className="w-1.5 h-1.5 rounded-full bg-ivory" />}
                        </span>
                        <div className="flex flex-col gap-0.5 flex-1">
                          <span className="text-body font-medium text-text">
                            {S.settings.performance.cpuName}
                          </span>
                          <span className="text-small text-text-muted">
                            {S.settings.performance.cpuSub}
                          </span>
                        </div>
                        <span className="text-small text-text-muted whitespace-nowrap">
                          {S.settings.performance.cpuStatus}
                        </span>
                      </button>
                    );
                  })()}

                  {/* Hardware Encoders */}
                  {(() => {
                    const hwEncoders =
                      tools?.encoders?.filter((enc) => enc.kind !== 'cpu') ?? [];
                    if (hwEncoders.length === 0) {
                      return (
                        <p className="text-small text-text-muted px-3 py-2 m-0">
                          No hardware encoder found on this PC.
                        </p>
                      );
                    }
                    return hwEncoders.map((enc) => {
                      const status = getSmokeStatus(enc.smoke_test);
                      const sel = isEncoderSelected(currentSettings.encoder, 'named', enc.name);
                      return (
                        <button
                          key={enc.name}
                          type="button"
                          role="radio"
                          aria-checked={sel}
                          aria-disabled={!status.canSelect}
                          disabled={!status.canSelect}
                          onClick={() => {
                            if (status.canSelect) {
                              commitPatch({ encoder: { mode: 'named', name: enc.name } });
                            }
                          }}
                          className={`flex items-center gap-3 px-3 py-2.5 rounded-[10px] border text-left transition-colors ${
                            sel
                              ? 'border-line-strong bg-selected cursor-pointer'
                              : !status.canSelect
                              ? 'border-transparent bg-transparent text-text-faint cursor-not-allowed'
                              : 'border-transparent bg-transparent hover:bg-raised cursor-pointer'
                          }`}
                        >
                          <span
                            className={`w-3.5 h-3.5 rounded-full border-[1.5px] flex items-center justify-center shrink-0 ${
                              sel ? 'border-ivory' : 'border-glyph-off'
                            }`}
                          >
                            {sel && <span className="w-1.5 h-1.5 rounded-full bg-ivory" />}
                          </span>
                          <div className="flex flex-col gap-0.5 flex-1">
                            <span
                              className={`text-body font-medium font-mono ${
                                status.canSelect ? 'text-text' : 'text-text-faint'
                              }`}
                            >
                              {enc.name} ({enc.codec})
                            </span>
                            <span
                              className={`text-small ${
                                status.canSelect ? 'text-text-muted' : 'text-text-faint'
                              }`}
                            >
                              Hardware accelerated ({enc.kind})
                            </span>
                          </div>
                          <span className={`text-small whitespace-nowrap ${status.color}`}>
                            {status.label}
                          </span>
                        </button>
                      );
                    });
                  })()}
                </div>
              </div>

              {/* Exports at the same time */}
              <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-[18px] border-b border-hairline">
                <div className="flex flex-col gap-0.5">
                  <span className="text-body font-medium text-text">
                    {S.settings.performance.concurrent}
                  </span>
                  <span className="text-small text-text-muted">
                    {S.settings.performance.concurrentSub}
                  </span>
                </div>
                <SettingsSegment<number>
                  label={S.settings.performance.concurrent}
                  value={currentSettings.max_concurrent_jobs}
                  colsClass="grid-cols-3"
                  widthClass="w-[168px]"
                  mono
                  options={[
                    { value: 1, label: '1' },
                    { value: 2, label: '2' },
                    { value: 3, label: '3' },
                  ]}
                  onChange={(n) => commitPatch({ max_concurrent_jobs: n })}
                />
              </div>

              {/* CPU Threads */}
              <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-[18px] border-b border-hairline">
                <div className="flex flex-col gap-0.5">
                  <span className="text-body font-medium text-text">
                    {S.settings.performance.threads}
                  </span>
                  <span className="text-small text-text-muted">
                    {S.settings.performance.threadsSub(cpuCount)}
                  </span>
                </div>
                <div className="flex items-center gap-0.5 p-[3px] rounded-[10px] bg-bg border border-line">
                  <button
                    type="button"
                    aria-label="Fewer threads"
                    onClick={() => {
                      const next = Math.max(0, currentSettings.thread_limit - 1);
                      commitPatch({ thread_limit: next });
                    }}
                    disabled={currentSettings.thread_limit <= 0}
                    className="w-[34px] h-[34px] rounded-[8px] border-0 bg-transparent text-text text-[16px] cursor-pointer hover:bg-raised disabled:text-text-faint disabled:cursor-not-allowed transition-colors"
                  >
                    −
                  </button>
                  <span
                    className={`min-w-[64px] px-2 text-center text-small text-text ${
                      currentSettings.thread_limit === 0 ? '' : 'font-mono'
                    }`}
                  >
                    {currentSettings.thread_limit === 0
                      ? S.settings.performance.threadsAuto
                      : S.settings.performance.threadsVal(
                          currentSettings.thread_limit,
                          cpuCount
                        )}
                  </span>
                  <button
                    type="button"
                    aria-label="More threads"
                    onClick={() => {
                      const next = Math.min(cpuCount, currentSettings.thread_limit + 1);
                      commitPatch({ thread_limit: next });
                    }}
                    disabled={currentSettings.thread_limit >= cpuCount}
                    className="w-[34px] h-[34px] rounded-[8px] border-0 bg-transparent text-text text-[16px] cursor-pointer hover:bg-raised disabled:text-text-faint disabled:cursor-not-allowed transition-colors"
                  >
                    +
                  </button>
                </div>
              </div>

              {/* Cache Limit */}
              <div className="flex flex-col gap-3 py-[18px] border-b border-hairline">
                <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center">
                  <div className="flex flex-col gap-0.5">
                    <span className="text-body font-medium text-text">
                      {S.settings.performance.cacheLimit}
                    </span>
                    <span className="text-small text-text-muted">
                      {S.settings.performance.cacheLimitSub}
                    </span>
                  </div>
                  <SettingsSegment<number>
                    label={S.settings.performance.cacheLimit}
                    value={cacheLimitGb}
                    colsClass="grid-cols-4"
                    widthClass="w-[224px]"
                    mono
                    options={[1, 2, 5, 10].map((gb) => ({ value: gb, label: `${gb} GB` }))}
                    onChange={(gb) => commitPatch({ cache_limit_gb: gb })}
                  />
                </div>

                {/* Cache Progress Bar */}
                <div className="flex items-center gap-3.5 mt-1">
                  <div className="flex-1 h-[3px] rounded-full bg-line overflow-hidden">
                    <div
                      className="h-full bg-ivory transition-all duration-300"
                      style={{ width: `${cachePct}%` }}
                    />
                  </div>
                  <span className="font-mono text-small text-text-muted whitespace-nowrap">
                    {S.settings.performance.cacheUsage(usedCacheGb, cacheLimitGb)}
                  </span>
                  <button
                    type="button"
                    onClick={() => setShowClearCacheModal(true)}
                    className="h-[30px] px-3 rounded-[8px] border border-line bg-transparent text-text-soft hover:text-text hover:bg-raised text-small cursor-pointer transition-colors"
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
              <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-[18px] border-b border-hairline">
                <div className="flex flex-col gap-0.5">
                  <span className="text-body font-medium text-text">
                    {S.settings.enhancement.defaultAction}
                  </span>
                  <span className="text-small text-text-muted">
                    {S.settings.enhancement.defaultActionSub}
                  </span>
                </div>
                <SettingsSegment<Action>
                  label={S.settings.enhancement.defaultAction}
                  value={currentSettings.default_action}
                  colsClass="grid-cols-3"
                  widthClass="w-[264px]"
                  options={[
                    { value: 'check', label: 'Check' },
                    { value: 'optimize', label: 'Optimize' },
                    { value: 'enhance', label: 'Enhance' },
                  ]}
                  onChange={(act) => commitPatch({ default_action: act })}
                />
              </div>

              {/* Preview Frames */}
              <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-[18px] border-b border-hairline">
                <div className="flex flex-col gap-0.5">
                  <span className="text-body font-medium text-text">
                    {S.settings.enhancement.previewFrames}
                  </span>
                  <span className="text-small text-text-muted">
                    {S.settings.enhancement.previewFramesSub}
                  </span>
                </div>
                <SettingsSegment<number>
                  label={S.settings.enhancement.previewFrames}
                  value={currentSettings.preview_frames}
                  colsClass="grid-cols-3"
                  widthClass="w-[168px]"
                  mono
                  options={[
                    { value: 2, label: '2' },
                    { value: 4, label: '4' },
                    { value: 6, label: '6' },
                  ]}
                  onChange={(count) => commitPatch({ preview_frames: count })}
                />
              </div>

              {/* AI Upscaling (Future) */}
              <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-[18px] border-b border-hairline">
                <div className="flex flex-col gap-0.5">
                  <span className="text-body font-medium text-text">
                    {S.settings.enhancement.aiUpscaling}
                  </span>
                  <span className="text-small text-text-muted">
                    {S.settings.enhancement.aiUpscalingSub}
                  </span>
                </div>
                <span className="text-small text-text-faint">
                  {S.settings.enhancement.aiNotAvailable}
                </span>
              </div>
            </div>
          )}

          {/* TOOLS SECTION */}
          {activeSection === 'tools' && (
            <div className="flex flex-col">
              {/* FFmpeg Bundled Status */}
              <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-[18px] border-b border-hairline">
                <div className="flex flex-col gap-1 min-w-0">
                  <span className="flex items-center gap-2 text-body font-medium text-text">
                    <span
                      className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                        tools?.ok ? 'bg-pass' : 'bg-action'
                      }`}
                    />
                    FFmpeg {tools?.ffmpeg?.version || 'Missing'} ·{' '}
                    {settingsState?.tools_source || 'bundled'}
                  </span>
                  <span className="font-mono text-small text-text-soft truncate selectable">
                    {tools?.ffmpeg?.path || 'Not detected'}
                  </span>
                  <span className="font-mono text-small text-text-muted truncate selectable">
                    ffprobe {tools?.ffprobe?.version || ''} · same folder
                  </span>
                </div>
                <div className="flex gap-1.5">
                  <button
                    type="button"
                    onClick={handleRescanTools}
                    className={SECONDARY_BTN}
                  >
                    {S.settings.tools.rescan}
                  </button>
                  {currentSettings.ffmpeg_dir_override && (
                    <button
                      type="button"
                      onClick={handleResetFfmpegDir}
                      className={SECONDARY_BTN}
                    >
                      {S.settings.tools.useBundled}
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={handlePickFfmpegDir}
                    className={SECONDARY_BTN}
                  >
                    {S.settings.tools.useAnother}
                  </button>
                </div>
              </div>

              {/* Build Features */}
              <div className="flex flex-col gap-2.5 py-[18px] border-b border-hairline">
                <span className="text-body font-medium text-text">
                  {S.settings.tools.buildFeatures}
                </span>
                <div className="flex flex-wrap gap-1.5">
                  {BUILD_FLAGS.map((flag) => {
                    const cfg = tools?.ffmpeg?.configuration?.toLowerCase() || '';
                    const hasFlag = cfg.includes(flag);
                    return (
                      <span
                        key={flag}
                        className={`px-2.5 py-1 rounded-[8px] font-mono text-label ${
                          hasFlag
                            ? 'bg-raised text-text-soft'
                            : 'bg-transparent border border-hairline text-text-muted'
                        }`}
                      >
                        {flag}
                      </span>
                    );
                  })}
                </div>
              </div>

              {/* Quality Checks Available */}
              <div className="flex flex-col gap-2.5 py-[18px] border-b border-hairline">
                <div className="flex justify-between items-baseline">
                  <span className="text-body font-medium text-text">
                    Quality checks available
                  </span>
                  <span className="text-small text-text-muted font-mono">
                    {tools
                      ? S.settings.tools.checksAvailable(
                          QUALITY_FILTERS.filter((f) => tools.filters?.includes(f)).length
                        )
                      : '—'}
                  </span>
                </div>
                {tools === null ? (
                  <p className="text-small text-text-muted m-0">Checking tools…</p>
                ) : (
                  <div className="grid grid-cols-3 gap-x-4 gap-y-2">
                    {QUALITY_FILTERS.map((filt) => {
                      const isAvail = tools.filters?.includes(filt) ?? false;
                      return (
                        <span
                          key={filt}
                          className="flex items-center gap-2 font-mono text-small text-text-soft"
                        >
                          <span
                            className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                              isAvail ? 'bg-pass' : 'bg-action'
                            }`}
                          />
                          {filt}
                        </span>
                      );
                    })}
                  </div>
                )}
              </div>

              {/* Hardware Encoders */}
              <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 items-center py-[18px] border-b border-hairline">
                <div className="flex flex-col gap-0.5">
                  <span className="text-body font-medium text-text">
                    {S.settings.tools.hardwareEncoders}
                  </span>
                  <span className="text-small text-text-muted">
                    {tools?.encoders?.some(
                      (enc) => enc.kind !== 'cpu' && enc.smoke_test !== 'not_run'
                    )
                      ? S.settings.tools.hwLastTested
                      : 'Not tested yet.'}
                  </span>
                </div>
                <button
                  type="button"
                  onClick={handleRetestEncoders}
                  disabled={retestingEncoders}
                  className={SECONDARY_BTN}
                >
                  {retestingEncoders ? 'Testing…' : S.settings.tools.testAgain}
                </button>
              </div>
            </div>
          )}
        </div>
      </main>

      {showClearCacheModal && (
        <ConfirmModal
          title={S.settings.performance.clearConfirmTitle}
          body={S.settings.performance.clearConfirmBody}
          cancelLabel={S.settings.resetModalCancel}
          confirmLabel={cacheClearing ? 'Clearing…' : S.settings.performance.clearCache}
          busy={cacheClearing}
          onCancel={() => setShowClearCacheModal(false)}
          onConfirm={handleClearCache}
        />
      )}

      {showResetModal && (
        <ConfirmModal
          title={S.settings.resetModalTitle}
          body={S.settings.resetModalBody}
          cancelLabel={S.settings.resetModalCancel}
          confirmLabel={S.settings.resetModalConfirm}
          onCancel={() => setShowResetModal(false)}
          onConfirm={handleResetAll}
        />
      )}
    </div>
  );
};
