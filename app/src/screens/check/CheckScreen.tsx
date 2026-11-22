import { useState, type FC } from 'react';
import { useStore } from '../../store';
import { S } from '../../strings';
import { EmptyState } from './EmptyState';
import { FilesColumn } from './FilesColumn';
import { Viewer } from './Viewer';
import { SpecStrip } from './SpecStrip';
import { SpecsTab, generateSpecsText } from './SpecsTab';

interface CheckScreenProps {
  isDragOver?: boolean;
}

export const CheckScreen: FC<CheckScreenProps> = ({ isDragOver }) => {
  const fileOrder = useStore((s) => s.fileOrder);
  const files = useStore((s) => s.files);
  const selectedFileId = useStore((s) => s.selectedFileId);
  const zoomMode = useStore((s) => s.zoomMode);
  const setZoomMode = useStore((s) => s.setZoomMode);

  const [copied, setCopied] = useState(false);

  if (fileOrder.length === 0) {
    return (
      <div className="flex flex-1 min-w-0 h-full overflow-hidden bg-canvas">
        <EmptyState isDragOver={isDragOver} />
      </div>
    );
  }

  const selectedFile = (selectedFileId && files[selectedFileId]) ? files[selectedFileId] : files[fileOrder[0]];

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
              onToggleZoom={() => setZoomMode(zoomMode === 'fit' ? '100' : 'fit')}
            />

            {/* Spec Strip Section */}
            <SpecStrip media={selectedFile.media} />

            {/* Tab Bar */}
            <div className="flex items-center justify-between border-b border-line -mt-1">
              <div role="tablist" className="flex items-center gap-[22px] h-[38px]">
                {/* In Phase 2, only Full specs tab is rendered */}
                <button
                  type="button"
                  role="tab"
                  aria-selected={true}
                  className="h-full border-b border-ivory -mb-[1px] text-[13px] font-medium text-text cursor-pointer select-none"
                >
                  {S.tabs.specs}
                </button>
              </div>

              {/* Copy all button */}
              <button
                type="button"
                onClick={handleCopySpecs}
                className="text-[12px] text-text-muted hover:text-ivory transition-colors cursor-pointer select-none"
              >
                {copied ? 'Copied' : S.tabs.copyAll}
              </button>
            </div>

            {/* Full Specs Tab Panel */}
            <div role="tabpanel">
              <SpecsTab file={selectedFile} />
            </div>
          </>
        )}
      </main>
    </div>
  );
};
