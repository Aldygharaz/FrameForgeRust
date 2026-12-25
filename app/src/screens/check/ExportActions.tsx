import { useState, useEffect, useCallback, type FC } from 'react';
import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog';
import { useStore } from '../../store';
import { S } from '../../strings';
import { api } from '../../lib/tauri';
import { errorMessage } from '../../lib/errors';
import { Button } from '../../components/ui/Button';

export const ExportActions: FC = () => {
  const [isExporting, setIsExporting] = useState(false);
  const selectedFileId = useStore((s) => s.selectedFileId);
  const selectedFileIds = useStore((s) => s.selectedFileIds);
  const selectedProfileId = useStore((s) => s.selectedProfileId);
  const selectedProfileIds = useStore((s) => s.selectedProfileIds);
  const files = useStore((s) => s.files);
  const exportSettings = useStore((s) => s.exportSettings);
  const planSummary = useStore((s) => s.planSummary);
  const appSettings = useStore((s) => s.appSettings);
  const setAppSettings = useStore((s) => s.setAppSettings);
  const upsertJob = useStore((s) => s.upsertJob);
  const setScreen = useStore((s) => s.setScreen);
  const showToast = useStore((s) => s.showToast);
  const previews = useStore((s) => s.previews);
  const previewProgress = useStore((s) => s.previewProgress);

  const selectedFile = selectedFileId ? files[selectedFileId] : null;
  const isCheckAction = exportSettings.action === 'check';
  const isEnhanceAction = exportSettings.action === 'enhance';

  const currentPreview = selectedFile ? previews[selectedFile.id] : null;
  const currentProgress = selectedFile ? previewProgress[selectedFile.id] : null;
  const isRenderingPreview = !!currentProgress;

  const hasMatchingPreview =
    currentPreview && planSummary && currentPreview.settings_hash === planSummary.settings_hash;

  const needsPreviewFirst = isEnhanceAction && !hasMatchingPreview;

  const handlePreview = async () => {
    if (!selectedFile || isRenderingPreview) return;
    try {
      await api.renderPreview(selectedFile.id, exportSettings, true);
    } catch (err) {
      console.error('Failed to trigger preview:', err);
      showToast(errorMessage(err));
    }
  };

  // Folder display resolved from plan output_path per Phase 6B Step 4
  const resolvedOutputPath = planSummary?.output_path;
  const resolvedDir = resolvedOutputPath
    ? resolvedOutputPath.replace(/[\\/][^\\/]+$/, '')
    : (exportSettings.output_dir || appSettings?.output_dir || 'Default folder');
  const shortFolder = resolvedDir.split(/[\\/]/).filter(Boolean).pop() || resolvedDir;

  const handleChangeFolder = async () => {
    try {
      const selected = await openDialog({
        directory: true,
        multiple: false,
        title: 'Choose output folder',
      });
      if (selected && typeof selected === 'string') {
        const res = await api.updateSettings({ output_dir: selected });
        setAppSettings(res.settings);
      }
    } catch (err) {
      console.warn('Failed to choose folder:', err);
    }
  };

  const handleSaveReport = async () => {
    if (!selectedFile || !selectedProfileId) return;
    try {
      const path = await saveDialog({
        defaultPath: `${selectedFile.name.replace(/\.[^/.]+$/, '')}_report.txt`,
        filters: [{ name: 'Text file', extensions: ['txt'] }],
      });
      if (path) {
        await api.saveReport(
          {
            type: 'file',
            file_id: selectedFile.id,
            profile_id: selectedProfileId,
          },
          path
        );
        showToast('Report saved', {
          label: 'View',
          onClick: () => api.revealInFolder(path),
        });
      }
    } catch (err) {
      console.error('Failed to save report:', err);
    }
  };

  const isBatch = selectedFileIds.length > 1 || selectedProfileIds.length > 1;
  const batchCount =
    (selectedFileIds.length > 0 ? selectedFileIds.length : 1) *
    (selectedProfileIds.length > 0 ? selectedProfileIds.length : 1);

  const handleExport = useCallback(async () => {
    if (!selectedFile || isExporting) return;
    try {
      setIsExporting(true);
      if (isBatch) {
        const activeFileIds = selectedFileIds.length > 0 ? selectedFileIds : [selectedFile.id];
        const activeProfileIds = selectedProfileIds.length > 0 ? selectedProfileIds : (selectedProfileId ? [selectedProfileId] : []);
        const queuedJobs = await api.enqueueBatchExport(activeFileIds, activeProfileIds, exportSettings);
        for (const j of queuedJobs) {
          upsertJob(j);
        }
        const skipped = activeFileIds.length * activeProfileIds.length - queuedJobs.length;
        const skippedText = skipped > 0 ? `, skipped ${skipped}` : '';
        showToast(`Queued ${queuedJobs.length} export jobs${skippedText}`, {
          label: S.toast.view,
          onClick: () => setScreen('queue'),
        });
      } else {
        const job = await api.enqueueExport(selectedFile.id, exportSettings);
        upsertJob(job);
        showToast(S.toast.added, {
          label: S.toast.view,
          onClick: () => setScreen('queue'),
        });
      }
    } catch (err) {
      console.error('Failed to enqueue export:', err);
      showToast(errorMessage(err));
    } finally {
      setIsExporting(false);
    }
  }, [
    selectedFile,
    isExporting,
    isBatch,
    selectedFileIds,
    selectedProfileIds,
    selectedProfileId,
    exportSettings,
    upsertJob,
    showToast,
    setScreen,
  ]);

  // Keyboard shortcut Ctrl + Enter
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
        if (!isCheckAction && selectedFile && !isExporting && !needsPreviewFirst) {
          e.preventDefault();
          handleExport();
        }
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [handleExport, isCheckAction, selectedFile, isExporting, needsPreviewFirst]);

  if (isCheckAction) {
    return (
      <div className="mt-auto flex flex-col gap-3 pt-3">
        <Button
          variant="primary"
          onClick={handleSaveReport}
          className="w-full h-12 rounded-[12px] text-[14px] font-medium"
        >
          {S.output.saveReport}
        </Button>
      </div>
    );
  }

  const isNothingToChange = planSummary?.nothing_to_change ?? false;

  const previewButtonLabel = isRenderingPreview
    ? S.output.rendering(currentProgress?.done ?? 0, currentProgress?.total ?? 4)
    : hasMatchingPreview
    ? S.output.previewAgain
    : S.output.preview;

  return (
    <div className="mt-auto flex flex-col gap-3 pt-3">
      {/* Preview Button for Enhance Action */}
      {isEnhanceAction && (
        <Button
          variant="secondary"
          onClick={handlePreview}
          disabled={!selectedFile || isRenderingPreview}
          className="w-full h-10 rounded-[10px] text-[13px] font-medium"
        >
          {previewButtonLabel}
        </Button>
      )}

      {/* Warning message if preview is required before export */}
      {needsPreviewFirst && (
        <p className="text-[11px] text-warn text-center m-0 leading-tight">
          {S.output.previewFirst}
        </p>
      )}

      {isNothingToChange ? (
        <Button
          variant="secondary"
          onClick={handleExport}
          disabled={!selectedFile || isExporting || needsPreviewFirst}
          className="w-full h-12 rounded-[12px] text-[14px] font-medium"
        >
          {S.output.copyAnyway}
        </Button>
      ) : (
        <button
          type="button"
          onClick={handleExport}
          disabled={!selectedFile || isExporting || needsPreviewFirst}
          className="w-full h-12 rounded-[12px] bg-ivory text-ivory-ink text-[14px] font-medium flex items-center justify-center gap-3 transition-colors duration-140 hover:brightness-[1.04] active:brightness-[0.96] disabled:bg-disabled-bg disabled:text-text-faint disabled:cursor-not-allowed select-none cursor-pointer focus-visible:outline-2 focus-visible:outline-ivory focus-visible:outline-offset-2"
        >
          <span>{isBatch ? `Export ${batchCount} videos` : S.output.export}</span>
          <span className="font-mono text-[11px] px-1.5 py-0.5 rounded-[5px] bg-[#E2DCD0] text-[#5B574F] font-normal">
            Ctrl ⏎
          </span>
        </button>
      )}

      {/* Footer */}
      <p className="text-[12px] text-text-muted text-center m-0 leading-normal">
        Saved to{' '}
        <button
          type="button"
          onClick={handleChangeFolder}
          className="underline underline-offset-2 hover:text-text cursor-pointer transition-colors"
          title={resolvedDir}
        >
          {shortFolder}
        </button>{' '}
        · your original is never touched
      </p>
    </div>
  );
};
