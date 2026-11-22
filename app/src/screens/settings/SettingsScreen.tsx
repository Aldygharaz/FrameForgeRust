import { useState } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import { useStore } from '../../store';
import { S } from '../../strings';
import { Button } from '../../components/ui/Button';
import { Dot } from '../../components/ui/Dot';
import { LabelCaps } from '../../components/ui/LabelCaps';
import { api } from '../../lib/tauri';

type SettingsTab = 'general' | 'performance' | 'enhancement' | 'tools';

export const SettingsScreen: React.FC = () => {
  const [activeTab, setActiveTab] = useState<SettingsTab>('tools');
  const { tools, setTools } = useStore();
  const [isScanning, setIsScanning] = useState(false);

  const handleChooseFolder = async () => {
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: S.settings.tools.chooseFolder,
      });
      if (selected && typeof selected === 'string') {
        const res = await api.setFfmpegDir(selected);
        setTools(res);
      }
    } catch (err) {
      console.error('Failed to set folder:', err);
    }
  };

  const handleRescan = async () => {
    setIsScanning(true);
    try {
      const res = await api.getToolsStatus(true);
      setTools(res);
    } catch (err) {
      console.error('Failed to rescan tools:', err);
    } finally {
      setIsScanning(false);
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
      <div className="w-52 shrink-0 border-r border-hairline py-6 px-4 flex flex-col gap-1 select-none">
        <LabelCaps className="px-3 pb-3">
          {S.nav.settings}
        </LabelCaps>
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
        {activeTab === 'tools' ? (
          <div className="flex flex-col gap-7">
            {/* Header */}
            <div className="flex items-center justify-between pb-4 border-b border-hairline">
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
                <Button variant="primary" onClick={handleChooseFolder}>
                  {S.settings.tools.chooseFolder}
                </Button>
              </div>
            </div>

            {/* Status summary */}
            <div className="flex items-center gap-3 p-4 rounded-card bg-raised border border-hairline">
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
                      className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-[8px] bg-raised border border-hairline font-mono text-[11px] text-text-soft"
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
              <LabelCaps>{S.settings.tools.encoders}</LabelCaps>
              <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 gap-2">
                {tools?.encoders && tools.encoders.length > 0 ? (
                  tools.encoders.map((e) => (
                    <div
                      key={e.name}
                      className="p-2.5 rounded-[8px] bg-raised border border-hairline flex items-center justify-between"
                    >
                      <span className="font-mono text-[12px] text-text-soft">{e.name}</span>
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
                <div className="p-3 rounded-card bg-viewer border border-hairline font-mono text-[11px] text-text-faint max-h-32 overflow-y-auto leading-relaxed select-all">
                  {tools.ffmpeg.configuration}
                </div>
              </div>
            )}
          </div>
        ) : (
          <div className="py-12 text-center text-text-muted text-[14px]">
            {activeTab.charAt(0).toUpperCase() + activeTab.slice(1)} settings will be available in later phases.
          </div>
        )}
      </div>
    </div>
  );
};
