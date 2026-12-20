import { useState, useEffect, useRef, type FC } from 'react';
import { useStore } from '../../store';
import { S } from '../../strings';
import { api } from '../../lib/tauri';
import { EmptyState } from './EmptyState';
import { FilesColumn } from './FilesColumn';
import { Viewer } from './Viewer';
import { SpecStrip } from './SpecStrip';
import { Verdict } from './Verdict';
import { SummaryTab } from './SummaryTab';
import { SpecsTab, generateSpecsText } from './SpecsTab';
import { DestinationList } from './DestinationList';
import { ActionSegment } from './ActionSegment';
import { CleanUpSection } from './CleanUpSection';
import { CanvasSection } from './CanvasSection';
import { AdvancedDisclosure } from './AdvancedDisclosure';
import { PlanBox } from './PlanBox';
import { ExportActions } from './ExportActions';
import { Toast } from '../../components/ui/Toast';

interface CheckScreenProps {
  isDragOver?: boolean;
}

export const CheckScreen: FC<CheckScreenProps> = ({ isDragOver }) => {
  const fileOrder = useStore((s) => s.fileOrder);
  const files = useStore((s) => s.files);
  const selectedFileId = useStore((s) => s.selectedFileId);
  const selectedFileIds = useStore((s) => s.selectedFileIds);
  const selectedProfileIds = useStore((s) => s.selectedProfileIds);
  const zoomMode = useStore((s) => s.zoomMode);
  const setZoomMode = useStore((s) => s.setZoomMode);
  const activeTab = useStore((s) => s.activeTab);
  const setActiveTab = useStore((s) => s.setActiveTab);

  const profiles = useStore((s) => s.profiles);
  const selectedProfileId = useStore((s) => s.selectedProfileId);
  const compat = useStore((s) => s.compat);

  const exportSettings = useStore((s) => s.exportSettings);
  const setPlanSummary = useStore((s) => s.setPlanSummary);
  const setBatchPlanResult = useStore((s) => s.setBatchPlanResult);
  const toast = useStore((s) => s.toast);
  const hideToast = useStore((s) => s.hideToast);

  const [copied, setCopied] = useState(false);
  const planSeqRef = useRef(0);

  const selectedFile =
    selectedFileId && files[selectedFileId]
      ? files[selectedFileId]
      : fileOrder.length > 0
      ? files[fileOrder[0]]
      : null;

  const selectedProfile =
    profiles.find((p) => p.id === selectedProfileId) ??
    profiles.find((p) => p.enabled && p.pinned) ??
    profiles[0];

  const activeFileId = selectedFile?.id ?? null;
  const activeProfileId = selectedProfile?.id ?? null;

  const cacheKey =
    selectedFile && selectedProfile
      ? `${selectedFile.id}:${selectedProfile.id}`
      : null;
  const currentReport = cacheKey ? compat[cacheKey] : undefined;

  // Debounced build_plan (single or batch)
  useEffect(() => {
    if (!activeFileId || !activeProfileId) return;

    const seq = ++planSeqRef.current;
    const effectiveSettings = {
      ...exportSettings,
      profile_id: activeProfileId,
    };

    const timer = setTimeout(() => {
      const activeFileIds = selectedFileIds.length > 0 ? selectedFileIds : [activeFileId];
      const activeProfileIds = selectedProfileIds.length > 0 ? selectedProfileIds : [activeProfileId];

      if (activeFileIds.length > 1 || activeProfileIds.length > 1) {
        api
          .buildBatchPlan(activeFileIds, activeProfileIds, effectiveSettings)
          .then((res) => {
            if (planSeqRef.current === seq) {
              setBatchPlanResult(res);
            }
          })
          .catch((err) => {
            if (planSeqRef.current === seq) {
              console.warn('Failed to build batch plan:', err);
            }
          });
      } else {
        api
          .buildPlan(activeFileId, effectiveSettings)
          .then((plan) => {
            if (planSeqRef.current === seq) {
              setPlanSummary(plan);
            }
          })
          .catch((err) => {
            if (planSeqRef.current === seq) {
              console.warn('Failed to build plan:', err);
            }
          });
      }
    }, 120);

    return () => {
      clearTimeout(timer);
      planSeqRef.current += 1;
    };
  }, [
    activeFileId,
    activeProfileId,
    selectedFileIds,
    selectedProfileIds,
    exportSettings,
    setPlanSummary,
    setBatchPlanResult,
  ]);

  // Auto-dismiss toast after 4s
  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(() => {
      hideToast();
    }, 4000);
    return () => clearTimeout(timer);
  }, [toast, hideToast]);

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

  if (fileOrder.length === 0 || !selectedFile) {
    return (
      <div className="flex flex-1 min-w-0 h-full overflow-hidden bg-canvas">
        <EmptyState isDragOver={isDragOver} />
      </div>
    );
  }

  return (
    <div className="flex flex-1 min-w-0 h-full overflow-hidden bg-canvas">
      {/* Left: Files Column */}
      <FilesColumn />

      {/* Center: Inspect & Specs */}
      <main className="flex-1 min-w-0 h-full overflow-y-auto p-[24px_32px_28px] flex flex-col gap-[22px]">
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
              key={`${selectedFile.id}:${selectedProfile?.id ?? 'none'}`}
              profile={selectedProfile}
              report={currentReport}
            />
          ) : (
            <SpecsTab file={selectedFile} />
          )}
        </div>
      </main>

      {/* Right: Output Column */}
      <aside className="w-[320px] shrink-0 border-l border-line p-[24px_24px_20px] flex flex-col gap-[22px] overflow-y-auto">
        {selectedFileIds.length > 1 && (
          <h2 className="text-[18px] font-semibold tracking-[-0.01em] text-text font-display">
            {selectedFileIds.length} videos selected
          </h2>
        )}
        <DestinationList fileId={selectedFile.id} />
        <ActionSegment />
        {exportSettings.action !== 'check' && (
          <>
            {exportSettings.action === 'enhance' && <CleanUpSection />}
            <CanvasSection />
            <AdvancedDisclosure />
            <PlanBox />
          </>
        )}
        <ExportActions />
      </aside>

      {/* Toast Notification */}
      {toast && (
        <Toast
          text={toast.text}
          action={toast.action}
          onDismiss={hideToast}
        />
      )}
    </div>
  );
};
