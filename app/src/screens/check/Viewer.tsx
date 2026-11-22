import { useState, useRef, type MouseEvent } from 'react';
import type { FileEntry } from '../../types/FileEntry';
import { resolveMediaSrc } from '../../lib/tauri';
import { Corners } from '../../components/ui/Corners';
import { S } from '../../strings';

interface ViewerProps {
  file: FileEntry;
  zoomMode: 'fit' | '100';
  onToggleZoom: () => void;
}

export function Viewer({ file, zoomMode, onToggleZoom }: ViewerProps) {
  const posterSrc = resolveMediaSrc(file.poster_path);

  // Pan state for 100% zoom mode
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const [isPanning, setIsPanning] = useState(false);
  const dragStartRef = useRef({ x: 0, y: 0, panX: 0, panY: 0 });

  const handleMouseDown = (e: MouseEvent) => {
    if (zoomMode !== '100') return;
    setIsPanning(true);
    dragStartRef.current = {
      x: e.clientX,
      y: e.clientY,
      panX: pan.x,
      panY: pan.y,
    };
  };

  const handleMouseMove = (e: MouseEvent) => {
    if (!isPanning || zoomMode !== '100') return;
    const dx = e.clientX - dragStartRef.current.x;
    const dy = e.clientY - dragStartRef.current.y;
    setPan({
      x: dragStartRef.current.panX + dx,
      y: dragStartRef.current.panY + dy,
    });
  };

  const handleMouseUp = () => {
    setIsPanning(false);
  };

  return (
    <div className="flex flex-col gap-3">
      {/* Title Row */}
      <div className="flex items-center justify-between">
        <h2 className="text-[15px] font-medium text-text truncate max-w-[600px]" title={file.name}>
          {file.name}
        </h2>

        {/* Zoom Toggle */}
        <div className="flex items-center rounded-[9px] bg-raised p-[3px] text-[12px]">
          <button
            type="button"
            onClick={() => onToggleZoom()}
            className={`h-[26px] rounded-[7px] px-2.5 font-medium transition-colors cursor-pointer ${
              zoomMode === 'fit' ? 'bg-seg-on text-text' : 'text-text-muted hover:text-text'
            }`}
          >
            {S.viewer.fit}
          </button>
          <button
            type="button"
            onClick={() => onToggleZoom()}
            className={`h-[26px] rounded-[7px] px-2.5 font-medium transition-colors cursor-pointer ${
              zoomMode === '100' ? 'bg-seg-on text-text' : 'text-text-muted hover:text-text'
            }`}
          >
            {S.viewer.full}
          </button>
        </div>
      </div>

      {/* Frame Viewer Box */}
      <div
        onMouseDown={handleMouseDown}
        onMouseMove={handleMouseMove}
        onMouseUp={handleMouseUp}
        onMouseLeave={handleMouseUp}
        className={`relative flex h-[330px] min-h-[260px] w-full items-center justify-center overflow-hidden rounded-[14px] bg-[#060708] select-none ${
          zoomMode === '100' ? (isPanning ? 'cursor-grabbing' : 'cursor-grab') : ''
        }`}
      >
        {/* Corners */}
        <Corners size="sm" inset={16} />

        {/* Top-left label */}
        <div className="absolute top-[18px] left-[40px] z-10 text-[11px] font-semibold uppercase tracking-[0.08em] text-text-muted pointer-events-none">
          {S.viewer.source}
        </div>

        {/* Frame Image */}
        {posterSrc ? (
          <img
            src={posterSrc}
            alt=""
            draggable={false}
            className={`pointer-events-none transition-transform duration-75 ${
              zoomMode === 'fit'
                ? 'max-h-full max-w-full object-contain'
                : 'max-w-none'
            }`}
            style={
              zoomMode === '100'
                ? {
                    transform: `translate(${pan.x}px, ${pan.y}px)`,
                  }
                : undefined
            }
          />
        ) : (
          <div className="text-[13px] text-text-faint">
            {file.state === 'probing' ? S.files.reading : 'No preview available'}
          </div>
        )}
      </div>
    </div>
  );
}
