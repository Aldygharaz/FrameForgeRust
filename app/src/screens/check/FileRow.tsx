import { memo } from 'react';
import { X } from 'lucide-react';
import type { FileEntry } from '../../types/FileEntry';
import { resolveMediaSrc, api } from '../../lib/tauri';
import { formatBytes, formatDuration } from '../../lib/format';
import { S } from '../../strings';
import { Dot } from '../../components/ui/Dot';

interface FileRowProps {
  file: FileEntry;
  isSelected: boolean;
  onSelect: (id: string, isCtrl: boolean, isShift: boolean) => void;
}

export const FileRow = memo(function FileRow({ file, isSelected, onSelect }: FileRowProps) {
  const orientation = file.media?.video?.orientation;
  const thumbSrc = resolveMediaSrc(file.thumb_path);

  // Orientation dimensions per UI-SPEC §2
  let thumbClass = 'w-[48px] h-[27px]'; // landscape default
  if (orientation === 'vertical') {
    thumbClass = 'w-[27px] h-[48px]';
  } else if (orientation === 'square') {
    thumbClass = 'w-[36px] h-[36px]';
  }

  const isError = file.state === 'error';
  const isProbing = file.state === 'probing';
  const scanningInfo =
    typeof file.state === 'object' && file.state !== null && 'scanning' in file.state
      ? file.state.scanning
      : null;
  const isScanning = scanningInfo !== null;
  const isReady = file.state === 'ready';

  const handleRemove = (e: React.MouseEvent) => {
    e.stopPropagation();
    api.removeFile(file.id).catch((err) => {
      console.error('Failed to remove file:', err);
    });
  };

  return (
    <div
      role="button"
      tabIndex={0}
      onClick={(e) => onSelect(file.id, e.ctrlKey || e.metaKey, e.shiftKey)}
      onKeyDown={(e) => {
        if (e.key === 'Enter' || e.key === ' ') {
          e.preventDefault();
          onSelect(file.id, e.ctrlKey || e.metaKey, e.shiftKey);
        }
      }}
      className={`group relative flex w-full items-center gap-3 rounded-[12px] p-2.5 text-left transition-colors cursor-pointer select-none ${
        isSelected
          ? 'bg-raised-2'
          : 'hover:bg-raised'
      }`}
    >
      {/* Thumbnail */}
      <div className="flex w-[48px] items-center justify-center shrink-0">
        {thumbSrc ? (
          <img
            src={thumbSrc}
            alt=""
            className={`${thumbClass} rounded-[5px] object-cover bg-black/40`}
          />
        ) : (
          <div
            className={`${thumbClass} rounded-[5px] border border-line bg-raised-2`}
          />
        )}
      </div>

      {/* Info Column */}
      <div className="min-w-0 flex-1 overflow-hidden pr-6">
        {/* Line 1: Stem */}
        <div
          className={`truncate text-[13px] font-medium leading-tight ${
            isError ? 'text-text-muted' : 'text-text'
          }`}
          title={file.name}
        >
          {file.stem}
        </div>

        {/* Line 2: State */}
        <div className="mt-1 flex items-center gap-1.5 text-[12px] leading-none text-text-muted">
          {isProbing && <span>{S.files.reading}</span>}

          {isScanning && scanningInfo && (
            <div className="flex w-full flex-col gap-1">
              <div className="h-[2px] w-full rounded-full bg-line overflow-hidden">
                <div
                  className="h-full bg-text-muted transition-all duration-300"
                  style={{
                    width: `${Math.round(
                      (scanningInfo.done / Math.max(1, scanningInfo.total)) * 100
                    )}%`,
                  }}
                />
              </div>
              <span className="truncate">
                {S.files.scanning(scanningInfo.done, scanningInfo.total)}
              </span>
            </div>
          )}

          {isReady && (
            <span className="truncate">
              {formatDuration(file.media?.duration_s)} · {formatBytes(Number(file.size_bytes))}
            </span>
          )}

          {isError && (
            <div className="flex items-center gap-1.5 text-action">
              <Dot status="action" size="md" />
              <span className="truncate">
                {file.error?.message || S.files.notVideo}
              </span>
            </div>
          )}
        </div>
      </div>

      {/* Remove Button */}
      <button
        type="button"
        onClick={handleRemove}
        aria-label="Remove video"
        className="absolute right-2 top-1/2 -translate-y-1/2 flex h-6 w-6 items-center justify-center rounded-[6px] text-text-muted opacity-0 transition-opacity hover:bg-raised-3 hover:text-text group-hover:opacity-100"
      >
        <X className="h-3.5 w-3.5" />
      </button>
    </div>
  );
});
