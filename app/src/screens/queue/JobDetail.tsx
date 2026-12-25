import { useState, type FC } from 'react';
import { save as saveDialog } from '@tauri-apps/plugin-dialog';
import { Dot } from '../../components/ui/Dot';
import { LabelCaps } from '../../components/ui/LabelCaps';
import { Button } from '../../components/ui/Button';
import { S } from '../../strings';
import { api } from '../../lib/tauri';
import { useStore } from '../../store';
import type { Job } from '../../types/Job';

interface JobDetailProps {
  job: Job | null;
}

function getErrorHeadline(code: string | undefined): { headline: string; sub: string } {
  switch (code) {
    case 'disk_full':
    case 'DiskFull':
      return {
        headline: 'The output drive ran out of space.',
        sub: 'Stopped during export. The partial file was deleted. Your original is safe.',
      };
    case 'permission_denied':
    case 'PermissionDenied':
      return {
        headline: "FrameForge can't write to this folder.",
        sub: 'Choose another output folder and retry.',
      };
    case 'encoder_failed':
    case 'EncoderFailed':
      return {
        headline: 'The encoder failed to start.',
        sub: 'Retried on CPU or encoder initialization failed.',
      };
    case 'not_a_video':
    case 'NotAVideo':
      return {
        headline: "This file isn't a video.",
        sub: 'It may be renamed or damaged.',
      };
    case 'unreadable':
    case 'Unreadable':
      return {
        headline: "This file can't be read.",
        sub: 'Inspection failed to parse video stream.',
      };
    case 'tools_missing':
    case 'ToolsMissing':
      return {
        headline: 'FFmpeg is needed first.',
        sub: 'Required binary was not found.',
      };
    case 'tools_too_old':
    case 'ToolsTooOld':
      return {
        headline: 'FFmpeg is too old.',
        sub: 'Version 6.1 or newer is required.',
      };
    default:
      return {
        headline: 'Something went wrong.',
        sub: 'Export stopped. The partial file was deleted. Your original is safe.',
      };
  }
}

export const JobDetail: FC<JobDetailProps> = ({ job }) => {
  const [isRetrying, setIsRetrying] = useState(false);
  const upsertJob = useStore((s) => s.upsertJob);
  const showToast = useStore((s) => s.showToast);

  if (!job) {
    return (
      <div className="flex-1 flex items-center justify-center p-8 text-center">
        <p className="text-[13px] text-text-muted">{S.queue.pick}</p>
      </div>
    );
  }

  const isFailed = job.state === 'failed';
  const report = job.report;

  const handleShowInFolder = async () => {
    try {
      await api.revealInFolder(job.plan.output_path);
    } catch (err) {
      console.warn('Failed to reveal file:', err);
    }
  };

  const handleSaveReport = async () => {
    try {
      const path = await saveDialog({
        defaultPath: `${job.source_stem}_export_report.txt`,
        filters: [{ name: 'Text file', extensions: ['txt'] }],
      });
      if (path) {
        await api.saveReport({ type: 'job', job_id: job.id }, path);
        showToast('Report saved', {
          label: 'View',
          onClick: () => api.revealInFolder(path),
        });
      }
    } catch (err) {
      console.error('Failed to save report:', err);
    }
  };

  const handleRetry = async () => {
    try {
      setIsRetrying(true);
      const newJob = await api.retryJob(job.id);
      upsertJob(newJob);
      showToast(S.toast.added);
    } catch (err) {
      console.error('Failed to retry job:', err);
    } finally {
      setIsRetrying(false);
    }
  };

  // Failed state view
  if (isFailed) {
    const errorInfo = getErrorHeadline(job.error?.code);
    return (
      <div className="flex flex-col gap-6 h-full overflow-y-auto">
        {/* Header */}
        <div className="flex flex-col gap-1">
          <LabelCaps>{S.queue.failedLabel(job.source_stem)}</LabelCaps>
          <h2 className="font-display text-[24px] font-normal text-text m-0">
            {errorInfo.headline}
          </h2>
          <p className="text-[12px] text-text-muted m-0">{errorInfo.sub}</p>
        </div>

        {/* Facts Table */}
        <div className="flex flex-col border-t border-line">
          <div className="flex items-center justify-between py-2 border-b border-line text-[12px]">
            <span className="text-text-muted">Folder</span>
            <span className="font-mono text-text truncate max-w-[240px]">
              {job.plan.output_path}
            </span>
          </div>
          {job.error?.code && (
            <div className="flex items-center justify-between py-2 border-b border-line text-[12px]">
              <span className="text-text-muted">Code</span>
              <span className="font-mono text-action">{job.error.code}</span>
            </div>
          )}
        </div>

        {/* Details Stderr Tail */}
        {job.error?.detail && (
          <details className="flex flex-col gap-2">
            <summary className="text-[12px] text-text-muted cursor-pointer hover:text-text select-none">
              {S.queue.ffmpegOutput}
            </summary>
            <pre className="mt-2 p-3 rounded-[8px] bg-bg font-mono text-[11px] text-text-muted overflow-x-auto max-h-[160px] whitespace-pre-wrap">
              {job.error.detail}
            </pre>
          </details>
        )}

        {/* Bottom Actions */}
        <div className="mt-auto grid grid-cols-2 gap-2 pt-4">
          <Button
            variant="outline"
            onClick={handleShowInFolder}
            className="h-11 rounded-[12px]"
          >
            {S.queue.showInFolder}
          </Button>
          <Button
            variant="primary"
            onClick={handleRetry}
            disabled={isRetrying}
            className="h-11 rounded-[12px]"
          >
            {S.queue.retry}
          </Button>
        </div>
      </div>
    );
  }

  // Done / DoneWithNotes state view
  if (!report) {
    return (
      <div className="flex-1 flex items-center justify-center p-8 text-center">
        <p className="text-[13px] text-text-muted">{job.stage_line}</p>
      </div>
    );
  }

  const passedCount = report.validation.filter((v) => v.result === 'pass').length;
  const totalCount = report.validation.length;
  const headline =
    passedCount === totalCount
      ? S.queue.passedAll(totalCount)
      : S.queue.passedSome(passedCount, totalCount);

  return (
    <div className="flex flex-col gap-6 h-full overflow-y-auto">
      {/* Header */}
      <div className="flex flex-col gap-1">
        <LabelCaps>{S.queue.report(job.source_stem)}</LabelCaps>
        <h2 className="font-display text-[24px] font-normal text-text m-0">
          {headline}
        </h2>
        <p className="text-[12px] text-text-muted m-0">{S.queue.reinspected}</p>
      </div>

      {/* In -> Out Compare Table */}
      <div className="flex flex-col border-t border-line">
        {report.compare.map((row, idx) => (
          <div
            key={idx}
            className="grid grid-cols-[92px_1fr_16px_1fr] items-center py-[9px] border-b border-line text-[12px]"
          >
            <span className="text-text-muted">{row.label}</span>
            <span className="font-mono text-text-muted truncate">{row.before}</span>
            <span className="text-text-muted text-center">→</span>
            <span className="font-mono text-text truncate">{row.after}</span>
          </div>
        ))}
      </div>

      {/* Validation Checks (2-Column Grid) */}
      <div className="flex flex-col gap-2">
        <span className="text-[11px] uppercase tracking-wider text-text-muted">
          Checks
        </span>
        <div className="grid grid-cols-2 gap-x-4 gap-y-2.5">
          {report.validation.map((chk, idx) => (
            <div key={idx} className="flex items-center gap-2">
              <Dot
                status={
                  chk.result === 'pass'
                    ? 'pass'
                    : chk.result === 'warn'
                    ? 'warn'
                    : 'action'
                }
                size="sm"
              />
              <span className="text-[12px] text-text-muted truncate">
                {chk.label}
              </span>
            </div>
          ))}
        </div>
      </div>

      {/* Note Card */}
      {report.notes.length > 0 && (
        <div className="p-[14px_16px] rounded-[12px] bg-raised border border-line flex flex-col gap-1">
          {report.notes.map((note, idx) => (
            <p key={idx} className="text-[12px] text-text-muted m-0 leading-normal">
              {note}
            </p>
          ))}
        </div>
      )}

      {/* Bottom Actions */}
      <div className="mt-auto grid grid-cols-2 gap-2 pt-4">
        <Button
          variant="outline"
          onClick={handleSaveReport}
          className="h-11 rounded-[12px]"
        >
          {S.output.saveReport}
        </Button>
        <Button
          variant="primary"
          onClick={handleShowInFolder}
          className="h-11 rounded-[12px]"
        >
          {S.queue.showInFolder}
        </Button>
      </div>
    </div>
  );
};
