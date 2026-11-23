import type { FC } from 'react';
import { Dot } from '../../components/ui/Dot';
import { S } from '../../strings';
import { resolveMediaSrc } from '../../lib/tauri';
import type { Job } from '../../types/Job';

interface JobRowProps {
  job: Job;
  isSelected: boolean;
  onSelect: () => void;
  onCancel: () => void;
  onRetry: () => void;
  onRemove: () => void;
}

function formatRelativeTime(dateStr: string | null): string {
  if (!dateStr) return '';
  const now = Date.now();
  const then = new Date(dateStr).getTime();
  const diffSec = Math.max(0, Math.floor((now - then) / 1000));
  if (diffSec < 60) return 'just now';
  const diffMin = Math.floor(diffSec / 60);
  if (diffMin < 60) return `${diffMin} min ago`;
  const diffHr = Math.floor(diffMin / 60);
  if (diffHr < 24) return `${diffHr} hr ago`;
  const diffDays = Math.floor(diffHr / 24);
  return `${diffDays} d ago`;
}

function formatEta(seconds: number): string {
  const m = Math.floor(seconds / 60);
  const s = Math.floor(seconds % 60);
  return `${m}:${s.toString().padStart(2, '0')}`;
}

export const JobRow: FC<JobRowProps> = ({
  job,
  isSelected,
  onSelect,
  onCancel,
  onRetry,
  onRemove,
}) => {
  const isFinished =
    job.state === 'done' ||
    job.state === 'done_with_warnings' ||
    job.state === 'failed';

  const isSelectable = isFinished;

  const thumbSrc = resolveMediaSrc(job.thumb_path);

  // Status rendering
  let stateNode: React.ReactNode = null;
  let row2Left = job.stage_line || 'Remux · copied as is';
  let row2Right: React.ReactNode = null;
  let extraNode: React.ReactNode = null;

  switch (job.state) {
    case 'queued':
      stateNode = <span className="text-[12px] text-text-muted">{S.queue.sWaiting}</span>;
      extraNode = (
        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation();
            onRemove();
          }}
          className="text-[12px] text-text-muted hover:text-action cursor-pointer select-none transition-colors"
        >
          {S.queue.remove}
        </button>
      );
      break;

    case 'preparing':
      stateNode = <span className="text-[12px] text-text-muted">{S.queue.sPreparing}</span>;
      extraNode = (
        <div className="w-full h-[2px] bg-line overflow-hidden rounded-full mt-2">
          <div className="w-1/2 h-full bg-ivory animate-pulse rounded-full" />
        </div>
      );
      break;

    case 'encoding': {
      const pct = Math.round((job.progress ?? 0) * 100);
      stateNode = (
        <span className="font-display text-[20px] font-light text-text leading-none">
          {pct}%
        </span>
      );
      const speedStr = job.speed ? `${job.speed.toFixed(1)}×` : '';
      const etaStr = job.eta_s ? S.queue.left(formatEta(job.eta_s)) : '';
      row2Right = (
        <span className="font-mono text-[12px] text-text-muted">
          {[speedStr, etaStr].filter(Boolean).join(' · ')}
        </span>
      );
      extraNode = (
        <div className="flex items-center gap-3 w-full mt-2">
          <div className="flex-1 h-[2px] bg-line rounded-full overflow-hidden">
            <div
              className="h-full bg-ivory rounded-full transition-all duration-200"
              style={{ width: `${pct}%` }}
            />
          </div>
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              onCancel();
            }}
            className="h-[30px] px-3 rounded-[8px] border border-line text-[12px] text-text hover:bg-raised transition-colors cursor-pointer select-none"
          >
            {S.queue.cancel}
          </button>
        </div>
      );
      break;
    }

    case 'validating':
      stateNode = <span className="text-[12px] text-text-muted">{S.queue.sChecking}</span>;
      extraNode = (
        <div className="w-full h-[2px] bg-ivory rounded-full mt-2" />
      );
      break;

    case 'done':
      stateNode = (
        <span className="flex items-center gap-1.5 text-[12px] text-text">
          <Dot status="pass" size="sm" />
          <span>{S.queue.sVerified}</span>
        </span>
      );
      row2Right = (
        <span className="text-[12px] text-text-muted font-mono">
          {formatRelativeTime(job.finished_at)}
        </span>
      );
      break;

    case 'done_with_warnings':
      stateNode = (
        <span className="flex items-center gap-1.5 text-[12px] text-text">
          <Dot status="warn" size="sm" />
          <span>{S.queue.sVerifiedNotes}</span>
        </span>
      );
      row2Right = (
        <span className="text-[12px] text-text-muted font-mono">
          {formatRelativeTime(job.finished_at)}
        </span>
      );
      break;

    case 'failed': {
      stateNode = (
        <span className="flex items-center gap-1.5 text-[12px] text-action">
          <Dot status="action" size="sm" />
          <span className="font-medium">{S.queue.sFailed}</span>
        </span>
      );
      row2Left = job.error?.message || 'Export failed';
      row2Right = (
        <span className="text-[12px] text-text-muted font-mono">
          {formatRelativeTime(job.finished_at)}
        </span>
      );
      break;
    }

    case 'cancelled':
      stateNode = <span className="text-[12px] text-text-muted">{S.queue.sCancelled}</span>;
      row2Left = S.queue.partialRemoved;
      row2Right = (
        <span className="text-[12px] text-text-muted font-mono">
          {formatRelativeTime(job.finished_at)}
        </span>
      );
      extraNode = (
        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation();
            onRetry();
          }}
          className="text-[12px] text-ivory hover:underline cursor-pointer select-none transition-colors"
        >
          {S.queue.retry}
        </button>
      );
      break;
  }

  return (
    <div
      onClick={isSelectable ? onSelect : undefined}
      className={`border-t border-line py-[18px] px-0 transition-colors ${
        isSelectable ? 'cursor-pointer' : ''
      } ${
        isSelected
          ? 'bg-raised rounded-[12px] p-[18px_16px] -mx-[16px] border-t-transparent'
          : ''
      }`}
    >
      <div className="grid grid-cols-[48px_1fr_auto] gap-x-4 gap-y-1 items-center">
        {/* Col 1: Thumbnail */}
        <div className="w-12 h-12 rounded-[6px] bg-bg flex items-center justify-center overflow-hidden border border-line shrink-0">
          {thumbSrc ? (
            <img
              src={thumbSrc}
              alt=""
              className="w-full h-full object-cover"
            />
          ) : (
            <span className="font-mono text-[10px] text-text-faint">VID</span>
          )}
        </div>

        {/* Col 2: Info (Row 1 & Row 2) */}
        <div className="flex flex-col gap-1 min-w-0">
          {/* Row 1 Left: name -> profile */}
          <div className="flex items-center gap-1.5 truncate">
            <span className="text-[13px] font-medium text-text truncate">
              {job.source_stem}
            </span>
            <span className="text-[13px] text-text-faint shrink-0">→</span>
            <span className="text-[13px] text-text-faint truncate">
              {job.profile_name}
            </span>
          </div>

          {/* Row 2 Left: stage line */}
          <span className="text-[12px] text-text-muted truncate">
            {row2Left}
          </span>
        </div>

        {/* Col 3: Status / Secondary Info */}
        <div className="flex flex-col items-end gap-1 shrink-0">
          {stateNode}
          {row2Right}
        </div>
      </div>

      {/* Extra node (Progress / Cancel / Retry / Indeterminate) */}
      {extraNode && <div className="mt-2 pl-[64px]">{extraNode}</div>}
    </div>
  );
};
