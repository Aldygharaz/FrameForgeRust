import { useState, useRef, useEffect, type FC, type MouseEvent } from 'react';
import type { FileEntry } from '../../types/FileEntry';
import { api, resolveMediaSrc } from '../../lib/tauri';
import { Corners } from '../../components/ui/Corners';
import { S } from '../../strings';
import { useStore } from '../../store';
import { Play, X } from 'lucide-react';

interface ViewerProps {
  file: FileEntry;
  zoomMode: 'fit' | '100';
  onToggleZoom: () => void;
}

function formatTime(s: number): string {
  const m = Math.floor(s / 60);
  const sec = Math.floor(s % 60);
  return `${m}:${sec.toString().padStart(2, '0')}`;
}

export const Viewer: FC<ViewerProps> = ({ file, zoomMode, onToggleZoom }) => {
  const previews = useStore((s) => s.previews);
  const planSummary = useStore((s) => s.planSummary);
  const sampleIndex = useStore((s) => s.viewerSampleIndex);
  const setSampleIndex = useStore((s) => s.setViewerSampleIndex);
  const split = useStore((s) => s.viewerSplit);
  const setSplit = useStore((s) => s.setViewerSplit);
  const activeFullResFrame = useStore((s) => s.activeFullResFrame);
  const setActiveFullResFrame = useStore((s) => s.setActiveFullResFrame);

  const [isPlayingClip, setIsPlayingClip] = useState(false);

  // Pan state for 100% zoom
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const [isPanning, setIsPanning] = useState(false);
  const dragStartRef = useRef({ x: 0, y: 0, panX: 0, panY: 0 });

  // Compare split drag
  const [isDraggingSplit, setIsDraggingSplit] = useState(false);
  const containerRef = useRef<HTMLDivElement>(null);

  const samples = file.quality?.samples ?? [];
  const activeSample = samples[sampleIndex] ?? samples[0];
  const activeSampleIndex = activeSample?.index ?? null;

  const currentPreview = previews[file.id];
  const hasMatchingPreview =
    currentPreview && planSummary && currentPreview.settings_hash === planSummary.settings_hash;

  const currentPreviewFrame = hasMatchingPreview
    ? currentPreview.frames.find((f) => f.sample_index === sampleIndex) ?? currentPreview.frames[0]
    : null;

  // On-demand full resolution frame loading for 100% zoom
  useEffect(() => {
    if (zoomMode === '100' && activeSampleIndex !== null) {
      api
        .getFullResSample(file.id, activeSampleIndex)
        .then((path) => {
          setActiveFullResFrame(path);
        })
        .catch((err) => {
          console.warn('Failed to load full res sample:', err);
        });
    } else {
      setActiveFullResFrame(null);
    }
  }, [file.id, zoomMode, activeSampleIndex, setActiveFullResFrame]);

  // Reset pan when zoom mode changes or sample changes
  useEffect(() => {
    setPan({ x: 0, y: 0 });
  }, [zoomMode, sampleIndex]);

  // Keyboard navigation: [ (prev), ] (next), F (toggle zoom)
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;

      if (e.key === '[') {
        e.preventDefault();
        setSampleIndex(Math.max(0, sampleIndex - 1));
      } else if (e.key === ']') {
        e.preventDefault();
        if (samples.length > 0) {
          setSampleIndex(Math.min(samples.length - 1, sampleIndex + 1));
        }
      } else if (e.key === 'f' || e.key === 'F') {
        if (!e.ctrlKey && !e.metaKey) {
          e.preventDefault();
          onToggleZoom();
        }
      } else if (e.key === 'ArrowLeft' && hasMatchingPreview) {
        e.preventDefault();
        setSplit(Math.max(0, split - 0.02));
      } else if (e.key === 'ArrowRight' && hasMatchingPreview) {
        e.preventDefault();
        setSplit(Math.min(1, split + 0.02));
      } else if (e.key === 'Escape' && isPlayingClip) {
        setIsPlayingClip(false);
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [sampleIndex, samples.length, setSampleIndex, onToggleZoom, hasMatchingPreview, split, setSplit, isPlayingClip]);

  // Determine displayed image source
  const sourceImageSrc = resolveMediaSrc(
    activeFullResFrame || activeSample?.frame_path || file.poster_path
  );

  const previewOriginalSrc = currentPreviewFrame
    ? resolveMediaSrc(currentPreviewFrame.original_path)
    : sourceImageSrc;

  const previewProcessedSrc = currentPreviewFrame
    ? resolveMediaSrc(currentPreviewFrame.processed_path)
    : null;

  // Handle pan drag
  const handleMouseDown = (e: MouseEvent) => {
    if (zoomMode === '100' && !isDraggingSplit) {
      setIsPanning(true);
      dragStartRef.current = {
        x: e.clientX,
        y: e.clientY,
        panX: pan.x,
        panY: pan.y,
      };
    }
  };

  const handleMouseMove = (e: MouseEvent) => {
    if (isDraggingSplit && containerRef.current) {
      const rect = containerRef.current.getBoundingClientRect();
      const newSplit = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
      setSplit(newSplit);
      return;
    }

    if (isPanning && zoomMode === '100') {
      const dx = e.clientX - dragStartRef.current.x;
      const dy = e.clientY - dragStartRef.current.y;
      setPan({
        x: dragStartRef.current.panX + dx,
        y: dragStartRef.current.panY + dy,
      });
    }
  };

  const handleMouseUp = () => {
    setIsPanning(false);
    setIsDraggingSplit(false);
  };

  return (
    <div className="flex flex-col gap-3">
      {/* Title Row */}
      <div className="flex items-center justify-between">
        <h2 className="text-[15px] font-medium text-text truncate max-w-[500px]" title={file.name}>
          {file.name}
        </h2>

        {/* Zoom Toggle */}
        <div className="flex items-center rounded-[9px] bg-raised p-[3px] text-[12px]">
          <button
            type="button"
            onClick={onToggleZoom}
            className={`h-[26px] rounded-[7px] px-2.5 font-medium transition-colors cursor-pointer select-none ${
              zoomMode === 'fit' ? 'bg-seg-on text-text' : 'text-text-muted hover:text-text'
            }`}
          >
            {S.viewer.fit}
          </button>
          <button
            type="button"
            onClick={onToggleZoom}
            className={`h-[26px] rounded-[7px] px-2.5 font-medium transition-colors cursor-pointer select-none ${
              zoomMode === '100' ? 'bg-seg-on text-text' : 'text-text-muted hover:text-text'
            }`}
          >
            {S.viewer.full}
          </button>
        </div>
      </div>

      {/* Frame Viewer Container */}
      <div
        ref={containerRef}
        onMouseDown={handleMouseDown}
        onMouseMove={handleMouseMove}
        onMouseUp={handleMouseUp}
        onMouseLeave={handleMouseUp}
        className={`relative flex h-[340px] min-h-[260px] w-full items-center justify-center overflow-hidden rounded-[14px] bg-[#060708] select-none ${
          zoomMode === '100' ? (isPanning ? 'cursor-grabbing' : 'cursor-grab') : ''
        }`}
      >
        <Corners size="sm" inset={16} />

        {/* Labels */}
        {!hasMatchingPreview && (
          <div className="absolute top-[18px] left-[40px] z-10 text-[11px] font-semibold uppercase tracking-[0.08em] text-text-muted pointer-events-none">
            {S.viewer.source}
          </div>
        )}

        {hasMatchingPreview && (
          <>
            <div className="absolute top-[18px] left-[40px] z-10 text-[11px] font-semibold uppercase tracking-[0.08em] text-text-muted pointer-events-none">
              {S.viewer.original}
            </div>
            <div className="absolute top-[18px] right-[40px] z-10 text-[11px] font-semibold uppercase tracking-[0.08em] text-ivory pointer-events-none">
              {S.viewer.result}
            </div>
          </>
        )}

        {/* Video Clip Overlay */}
        {isPlayingClip && currentPreview?.clip_path && (
          <div className="absolute inset-0 z-30 flex flex-col bg-[#060708] items-center justify-center">
            <button
              type="button"
              onClick={() => setIsPlayingClip(false)}
              className="absolute top-4 right-4 z-40 p-1.5 rounded-full bg-raised text-text hover:text-ivory cursor-pointer"
              title="Close video"
            >
              <X size={18} />
            </button>
            <video
              src={resolveMediaSrc(currentPreview.clip_path)}
              autoPlay
              loop
              controls
              className="max-h-full max-w-full"
            />
          </div>
        )}

        {/* Split Comparison View */}
        {hasMatchingPreview && previewProcessedSrc ? (
          <div className="relative w-full h-full flex items-center justify-center overflow-hidden">
            {/* Right Side: Processed Result */}
            <img
              src={previewProcessedSrc}
              alt="Processed"
              draggable={false}
              className={`absolute transition-transform duration-75 pointer-events-none ${
                zoomMode === 'fit' ? 'max-h-full max-w-full object-contain' : 'max-w-none'
              }`}
              style={
                zoomMode === '100'
                  ? { transform: `translate(${pan.x}px, ${pan.y}px)` }
                  : undefined
              }
            />

            {/* Left Side: Original (clipped to split %) */}
            <div
              className="absolute inset-0 flex items-center justify-center overflow-hidden pointer-events-none"
              style={{
                clipPath: `polygon(0% 0%, ${split * 100}% 0%, ${split * 100}% 100%, 0% 100%)`,
              }}
            >
              <img
                src={previewOriginalSrc}
                alt="Original"
                draggable={false}
                className={`transition-transform duration-75 ${
                  zoomMode === 'fit' ? 'max-h-full max-w-full object-contain' : 'max-w-none'
                }`}
                style={
                  zoomMode === '100'
                    ? { transform: `translate(${pan.x}px, ${pan.y}px)` }
                    : undefined
                }
              />
            </div>

            {/* Split Handle Line */}
            <div
              onMouseDown={(e) => {
                e.stopPropagation();
                setIsDraggingSplit(true);
              }}
              style={{ left: `${split * 100}%` }}
              className="absolute top-0 bottom-0 w-[2px] bg-ivory cursor-ew-resize z-20 flex items-center justify-center -translate-x-[1px]"
            >
              <div className="w-5 h-8 rounded-full bg-raised border border-ivory/50 flex items-center justify-center shadow-md">
                <span className="text-[10px] text-text font-bold">⋮</span>
              </div>
            </div>
          </div>
        ) : (
          /* Normal Single Frame View */
          sourceImageSrc ? (
            <img
              src={sourceImageSrc}
              alt=""
              draggable={false}
              className={`pointer-events-none transition-transform duration-75 ${
                zoomMode === 'fit' ? 'max-h-full max-w-full object-contain' : 'max-w-none'
              }`}
              style={
                zoomMode === '100'
                  ? { transform: `translate(${pan.x}px, ${pan.y}px)` }
                  : undefined
              }
            />
          ) : (
            <div className="text-[13px] text-text-faint">
              {file.state === 'probing' ? S.files.reading : 'No preview available'}
            </div>
          )
        )}
      </div>

      {/* Compare Split Slider & 3-second Clip Button */}
      {hasMatchingPreview && (
        <div className="flex flex-col gap-2 px-1">
          <div className="flex items-center gap-3">
            <span className="text-[12px] text-text-muted">{S.viewer.original}</span>
            <input
              type="range"
              min="0"
              max="1"
              step="0.01"
              value={split}
              onChange={(e) => setSplit(parseFloat(e.target.value))}
              className="flex-1 h-1.5 rounded-lg bg-raised appearance-none cursor-pointer accent-ivory"
            />
            <span className="text-[12px] text-ivory font-medium">{S.viewer.result}</span>
          </div>

          {currentPreview.clip_path && (
            <button
              type="button"
              onClick={() => setIsPlayingClip(true)}
              className="flex items-center gap-1.5 self-center text-[12px] text-ivory hover:underline cursor-pointer select-none"
            >
              <Play size={13} className="fill-ivory" />
              <span>Play 3-second comparison</span>
            </button>
          )}
        </div>
      )}

      {/* Sample Strip (6 Thumbnails) */}
      {samples.length > 0 && (
        <div className="flex flex-col gap-1.5">
          <div className="flex items-center justify-between text-[11px] text-text-muted px-0.5">
            <span>
              {S.viewer.sample(
                sampleIndex + 1,
                samples.length,
                formatTime(activeSample?.time_s ?? 0)
              )}
            </span>
            <span className="font-mono text-[10px] text-text-faint">[ and ] to step</span>
          </div>

          <div className="grid grid-cols-6 gap-2">
            {samples.map((sample, idx) => {
              const thumbSrc = resolveMediaSrc(sample.frame_path);
              const isActive = idx === sampleIndex;

              return (
                <button
                  key={sample.index}
                  type="button"
                  onClick={() => setSampleIndex(idx)}
                  className={`relative flex flex-col items-center rounded-[8px] overflow-hidden border transition-all cursor-pointer p-0.5 ${
                    isActive
                      ? 'border-ivory ring-1 ring-ivory/50 bg-raised'
                      : 'border-line/60 hover:border-line bg-bg'
                  }`}
                >
                  <div className="w-full h-[48px] overflow-hidden rounded-[6px] bg-[#060708] flex items-center justify-center">
                    {thumbSrc ? (
                      <img
                        src={thumbSrc}
                        alt={`Sample ${idx + 1}`}
                        className="w-full h-full object-cover"
                        draggable={false}
                      />
                    ) : (
                      <span className="text-[10px] text-text-faint">{idx + 1}</span>
                    )}
                  </div>
                  <span className="text-[10px] font-mono text-text-muted mt-1 mb-0.5">
                    {formatTime(sample.time_s)}
                  </span>
                </button>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
};
