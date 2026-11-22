import { useState, type FC } from 'react';
import { useStore } from '../../store';
import { S } from '../../strings';
import { EmptyState } from './EmptyState';
import { FilesColumn } from './FilesColumn';
import { Viewer } from './Viewer';
import { SpecStrip } from './SpecStrip';
import { Verdict } from './Verdict';
import { SummaryTab } from './SummaryTab';
import { SpecsTab, generateSpecsText } from './SpecsTab';
import { DestinationList } from './DestinationList';

interface CheckScreenProps {
  isDragOver?: boolean;
}

export const CheckScreen: FC<CheckScreenProps> = ({ isDragOver }) => {
  const fileOrder = useStore((s) => s.fileOrder);
  const files = useStore((s) => s.files);
  const selectedFileId = useStore((s) => s.selectedFileId);
  const zoomMode = useStore((s) => s.zoomMode);
  const setZoomMode = useStore((s) => s.setZoomMode);
  const activeTab = useStore((s) => s.activeTab);
  const setActiveTab = useStore((s) => s.setActiveTab);

  const profiles = useStore((s) => s.profiles);
  const selectedProfileId = useStore((s) => s.selectedProfileId);
  const compat = useStore((s) => s.compat);

  const [copied, setCopied] = useState(false);

  if (fileOrder.length === 0) {
    return (
      <div className="flex flex-1 min-w-0 h-full overflow-hidden bg-canvas">
        <EmptyState isDragOver={isDragOver} />
      </div>
    );
  }

  const selectedFile =
    selectedFileId && files[selectedFileId]
      ? files[selectedFileId]
      : files[fileOrder[0]];

  const selectedProfile =
    profiles.find((p) => p.id === selectedProfileId) ??
    profiles.find((p) => p.enabled && p.pinned) ??
    profiles[0];

  const cacheKey =
    selectedFile && selectedProfile
      ? `${selectedFile.id}:${selectedProfile.id}`
      : null;
  const currentReport = cacheKey ? compat[cacheKey] : undefined;

  const handleCopySpecs = async () => {
    if (!selectedFile) return;
    const text = generateSpecsText(selectedFile);
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch (err) {
      console.error('Failed to copy specs to clipboard:', err);
    }
  };

  return (
    <div className="flex flex-1 min-w-0 h-full overflow-hidden bg-canvas">
      {/* Left: Files Column */}
      <FilesColumn />

      {/* Center: Inspect & Specs */}
      <main className="flex-1 min-w-0 h-full overflow-y-auto p-[24px_32px_28px] flex flex-col gap-[22px]">
        {selectedFile && (
          <>
            {/* Viewer Section */}
            <Viewer
              file={selectedFile}
              zoomMode={zoomMode}
              onToggleZoom={() =>
                setZoomMode(zoomMode === 'fit' ? '100' : 'fit')
              }
            />

            {/* Spec Strip Section */}
            <SpecStrip media={selectedFile.media} />

            {/* Verdict Section */}
            <Verdict profile={selectedProfile} report={currentReport} />

            {/* Tab Bar */}
            <div className="flex items-center justify-between border-b border-line -mt-1">
              <div
                role="tablist"
                className="flex items-center gap-[22px] h-[38px]"
              >
                {/* Summary Tab button */}
                <button
                  type="button"
                  role="tab"
                  aria-selected={activeTab === 'summary'}
                  onClick={() => setActiveTab('summary')}
                  className={`h-full text-[13px] font-medium transition-colors cursor-pointer select-none ${
                    activeTab === 'summary'
                      ? 'border-b border-ivory -mb-[1px] text-text'
                      : 'text-text-muted hover:text-text'
                  }`}
                >
                  {S.tabs.summary}
                </button>

                {/* Full specs Tab button */}
                <button
                  type="button"
                  role="tab"
                  aria-selected={activeTab === 'specs'}
                  onClick={() => setActiveTab('specs')}
                  className={`h-full text-[13px] font-medium transition-colors cursor-pointer select-none ${
                    activeTab === 'specs'
                      ? 'border-b border-ivory -mb-[1px] text-text'
                      : 'text-text-muted hover:text-text'
                  }`}
                >
                  {S.tabs.specs}
                </button>
              </div>

              {/* Copy all button (only shown when specs tab is active) */}
              {activeTab === 'specs' && (
                <button
                  type="button"
                  onClick={handleCopySpecs}
                  className="text-[12px] text-text-muted hover:text-ivory transition-colors cursor-pointer select-none"
                >
                  {copied ? 'Copied' : S.tabs.copyAll}
                </button>
              )}
            </div>

            {/* Tab Content Panel */}
            <div role="tabpanel">
              {activeTab === 'summary' ? (
                <SummaryTab
                  profile={selectedProfile}
                  report={currentReport}
                />
              ) : (
                <SpecsTab file={selectedFile} />
              )}
            </div>
          </>
        )}
      </main>

      {/* Right: Output Column */}
      <aside className="w-[320px] shrink-0 border-l border-line p-[24px_24px_20px] flex flex-col gap-[22px] overflow-y-auto">
        <DestinationList fileId={selectedFile?.id} />
      </aside>
    </div>
  );
};