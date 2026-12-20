import { useState, type FC } from 'react';
import { useStore } from '../../store';
import { S } from '../../strings';
import { LabelCaps } from '../../components/ui/LabelCaps';
import type { Canvas } from '../../types/Canvas';
import type { Fit } from '../../types/Fit';
import type { ResolutionChoice } from '../../types/ResolutionChoice';

interface CanvasOption {
  id: Canvas['type'];
  label: string;
  ariaLabel: string;
}

const CANVAS_OPTIONS: CanvasOption[] = [
  { id: 'keep', label: 'Orig.', ariaLabel: 'Keep original' },
  { id: 'ratio16x9', label: '16:9', ariaLabel: 'Horizontal 16:9' },
  { id: 'ratio9x16', label: '9:16', ariaLabel: 'Vertical 9:16' },
  { id: 'ratio1x1', label: '1:1', ariaLabel: 'Square 1:1' },
  { id: 'ratio4x5', label: '4:5', ariaLabel: 'Portrait 4:5' },
  { id: 'custom', label: S.output.custom, ariaLabel: 'Custom resolution' },
];

const RESOLUTION_OPTIONS: { id: ResolutionChoice; label: string }[] = [
  { id: 'auto', label: S.output.resAuto },
  { id: 'hd1080', label: S.output.resHd },
  { id: 'original', label: S.output.resOriginal },
];

export const CanvasSection: FC = () => {
  const exportSettings = useStore((s) => s.exportSettings);
  const setExportSettings = useStore((s) => s.setExportSettings);
  const planSummary = useStore((s) => s.planSummary);
  const files = useStore((s) => s.files);
  const selectedFileId = useStore((s) => s.selectedFileId);

  // Custom dimensions state (must run before any early return)
  const customW = exportSettings.canvas.type === 'custom' ? exportSettings.canvas.width : 1080;
  const customH = exportSettings.canvas.type === 'custom' ? exportSettings.canvas.height : 1920;
  const [customInputW, setCustomInputW] = useState(String(customW));
  const [customInputH, setCustomInputH] = useState(String(customH));
  const [customError, setCustomError] = useState<string | null>(null);

  if (exportSettings.action === 'check') {
    return null;
  }

  const selectedFile = selectedFileId ? files[selectedFileId] : null;
  const video = selectedFile?.media?.video;

  // Determine source orientation for Orig. glyph
  const isSourceVertical = video ? (video.rotation === 90 || video.rotation === 270 ? video.width > video.height : video.height > video.width) : false;
  const isSourceSquare = video ? video.width === video.height : false;

  const currentCanvasType = exportSettings.canvas.type;
  const currentFit = exportSettings.fit;
  const currentResolution: ResolutionChoice = exportSettings.resolution ?? 'auto';

  const handleResolutionChange = (resolution: ResolutionChoice) => {
    setExportSettings({ resolution });
  };

  const handleCanvasSelect = (type: Canvas['type']) => {
    if (type === 'keep') {
      setExportSettings({ canvas: { type: 'keep' } });
    } else if (type === 'ratio16x9') {
      setExportSettings({ canvas: { type: 'ratio16x9' } });
    } else if (type === 'ratio9x16') {
      setExportSettings({ canvas: { type: 'ratio9x16' } });
    } else if (type === 'ratio1x1') {
      setExportSettings({ canvas: { type: 'ratio1x1' } });
    } else if (type === 'ratio4x5') {
      setExportSettings({ canvas: { type: 'ratio4x5' } });
    } else if (type === 'custom') {
      const w = parseInt(customInputW, 10) || 1080;
      const h = parseInt(customInputH, 10) || 1920;
      setExportSettings({ canvas: { type: 'custom', width: w, height: h } });
    }
  };

  const handleCustomChange = (wStr: string, hStr: string) => {
    setCustomInputW(wStr);
    setCustomInputH(hStr);

    const w = parseInt(wStr, 10);
    const h = parseInt(hStr, 10);

    if (isNaN(w) || isNaN(h)) {
      setCustomError('Enter valid numbers');
      return;
    }
    if (w < 144 || w > 4096 || h < 144 || h > 4096) {
      setCustomError('Dimensions must be between 144 and 4096');
      return;
    }
    if (w % 2 !== 0 || h % 2 !== 0) {
      setCustomError('Dimensions must be even numbers');
      return;
    }

    setCustomError(null);
    setExportSettings({ canvas: { type: 'custom', width: w, height: h } });
  };

  const handleFitChange = (fit: Fit) => {
    setExportSettings({ fit });
  };

  // Target size display in header
  const targetSizeText =
    currentCanvasType === 'custom' && customError
      ? S.output.setInAdvanced
      : planSummary
      ? `${planSummary.target_width} × ${planSummary.target_height}`
      : '—';

  // Check if chosen shape differs from source
  let shapeDiffers = false;
  if (currentCanvasType !== 'keep' && video && planSummary) {
    const srcRatio = (video.rotation === 90 || video.rotation === 270)
      ? video.height / Math.max(1, video.width)
      : video.width / Math.max(1, video.height);
    const targetRatio = planSummary.target_width / Math.max(1, planSummary.target_height);
    if (Math.abs(srcRatio - targetRatio) > 0.03) {
      shapeDiffers = true;
    }
  }

  // Look for crop warning in plan warnings
  const cropWarning = planSummary?.warnings.find((w) => w.toLowerCase().includes('crop') || w.toLowerCase().includes('cuts'));

  return (
    <div className="flex flex-col gap-2.5">
      {/* Header */}
      <LabelCaps>{S.output.canvas}</LabelCaps>

      {/* 6-Column Grid of Tiles */}
      <div className="grid grid-cols-6 gap-1" role="radiogroup" aria-label={S.output.canvas}>
        {CANVAS_OPTIONS.map((opt) => {
          const isSelected = currentCanvasType === opt.id;
          return (
            <button
              key={opt.id}
              type="button"
              role="radio"
              aria-checked={isSelected}
              aria-label={opt.ariaLabel}
              onClick={() => handleCanvasSelect(opt.id)}
              className={`h-[56px] rounded-[10px] flex flex-col items-center justify-center gap-1.5 transition-colors cursor-pointer select-none focus-visible:outline-2 focus-visible:outline-ivory focus-visible:outline-offset-2 ${
                isSelected
                  ? 'bg-[#1C1F24] border border-[#3A3F47] text-text'
                  : 'bg-raised border border-transparent text-text-muted hover:text-text'
              }`}
            >
              {/* Ratio Glyphs */}
              <div className="h-5 flex items-center justify-center">
                {opt.id === 'keep' && (
                  <div
                    className={`border-[1.25px] rounded-[2px] ${
                      isSelected ? 'border-text' : 'border-text-muted'
                    } ${
                      isSourceVertical
                        ? 'w-[9px] h-[16px]'
                        : isSourceSquare
                        ? 'w-[12px] h-[12px]'
                        : 'w-[16px] h-[9px]'
                    }`}
                  />
                )}
                {opt.id === 'ratio16x9' && (
                  <div
                    className={`w-[16px] h-[9px] border-[1.25px] rounded-[2px] ${
                      isSelected ? 'border-text' : 'border-text-muted'
                    }`}
                  />
                )}
                {opt.id === 'ratio9x16' && (
                  <div
                    className={`w-[9px] h-[16px] border-[1.25px] rounded-[2px] ${
                      isSelected ? 'border-text' : 'border-text-muted'
                    }`}
                  />
                )}
                {opt.id === 'ratio1x1' && (
                  <div
                    className={`w-[12px] h-[12px] border-[1.25px] rounded-[2px] ${
                      isSelected ? 'border-text' : 'border-text-muted'
                    }`}
                  />
                )}
                {opt.id === 'ratio4x5' && (
                  <div
                    className={`w-[11px] h-[14px] border-[1.25px] rounded-[2px] ${
                      isSelected ? 'border-text' : 'border-text-muted'
                    }`}
                  />
                )}
                {opt.id === 'custom' && (
                  <div
                    className={`w-[12px] h-[12px] border-[1.25px] border-dashed rounded-[2px] ${
                      isSelected ? 'border-text' : 'border-text-muted'
                    }`}
                  />
                )}
              </div>
              <span className="text-[11px] font-medium leading-none">{opt.label}</span>
            </button>
          );
        })}
      </div>

      {/* Custom Inputs */}
      {currentCanvasType === 'custom' && (
        <div className="flex flex-col gap-1.5 mt-1">
          <div className="flex items-center gap-2">
            <div className="flex-1">
              <label className="text-[10px] uppercase tracking-wider text-text-muted block mb-1">
                Width
              </label>
              <input
                type="number"
                min="144"
                max="4096"
                step="2"
                value={customInputW}
                onChange={(e) => handleCustomChange(e.target.value, customInputH)}
                className={`w-full h-10 px-3 rounded-[10px] bg-raised border font-mono text-[12px] text-text focus:outline-none focus:border-ivory ${
                  customError ? 'border-action' : 'border-line'
                }`}
              />
            </div>
            <span className="text-text-muted text-[13px] self-end pb-2.5">×</span>
            <div className="flex-1">
              <label className="text-[10px] uppercase tracking-wider text-text-muted block mb-1">
                Height
              </label>
              <input
                type="number"
                min="144"
                max="4096"
                step="2"
                value={customInputH}
                onChange={(e) => handleCustomChange(customInputW, e.target.value)}
                className={`w-full h-10 px-3 rounded-[10px] bg-raised border font-mono text-[12px] text-text focus:outline-none focus:border-ivory ${
                  customError ? 'border-action' : 'border-line'
                }`}
              />
            </div>
          </div>
          {customError && (
            <span className="text-[11px] text-action">{customError}</span>
          )}
        </div>
      )}

      {/* Resolution Segmented Control */}
      <div className="flex flex-col gap-1.5 mt-1">
        <div className="flex items-center justify-between">
          <LabelCaps>{S.output.resolution}</LabelCaps>
          <span className="font-mono text-[12px] text-text-muted">{targetSizeText}</span>
        </div>
        <div
          role="group"
          aria-label={S.output.resolution}
          className="grid grid-cols-3 p-[3px] rounded-[10px] bg-raised gap-1"
        >
          {RESOLUTION_OPTIONS.map((opt) => {
            const isSelected = currentResolution === opt.id;
            return (
              <button
                key={opt.id}
                type="button"
                aria-pressed={isSelected}
                onClick={() => handleResolutionChange(opt.id)}
                className={`h-[30px] rounded-[8px] text-[12px] font-medium transition-colors cursor-pointer select-none focus-visible:outline-2 focus-visible:outline-ivory focus-visible:outline-offset-2 ${
                  isSelected
                    ? 'bg-seg-on text-text'
                    : 'bg-transparent text-text-muted hover:text-text'
                }`}
              >
                {opt.label}
              </button>
            );
          })}
        </div>
        {planSummary?.upscale && (
          <div className="flex flex-col gap-1 mt-0.5">
            <p className="text-[12px] text-text-muted m-0 leading-normal">
              {S.output.resUpscaleNote(planSummary.upscale.from_short)}
            </p>
            {(!exportSettings.enhance || exportSettings.action !== 'enhance') && (
              <button
                type="button"
                onClick={() =>
                  setExportSettings({
                    action: 'enhance',
                    enhance: exportSettings.enhance ?? {
                      preset: 'clean_up',
                      strength: 'low',
                      deblock: false,
                      denoise: null,
                      sharpen: false,
                    },
                  })
                }
                className="self-start text-[12px] text-ivory hover:underline transition-colors cursor-pointer p-0 bg-transparent border-0"
              >
                {S.output.addCleanup}
              </button>
            )}
          </div>
        )}
      </div>

      {/* When shape differs: Fit / Crop / Blur */}
      {shapeDiffers && (
        <div className="flex flex-col gap-2 mt-1">
          <p className="text-[12px] text-text-muted m-0 leading-normal">
            {S.output.shapeDiffers}
          </p>
          <div
            role="group"
            className="grid grid-cols-3 p-[3px] rounded-[10px] bg-raised gap-1"
          >
            {(['fit', 'crop', 'blur'] as Fit[]).map((f) => {
              const isSelected = currentFit === f;
              const label =
                f === 'fit'
                  ? S.output.fit
                  : f === 'crop'
                  ? S.output.crop
                  : S.output.blur;
              return (
                <button
                  key={f}
                  type="button"
                  aria-pressed={isSelected}
                  onClick={() => handleFitChange(f)}
                  className={`h-[30px] rounded-[8px] text-[12px] font-medium transition-colors cursor-pointer select-none focus-visible:outline-2 focus-visible:outline-ivory focus-visible:outline-offset-2 ${
                    isSelected
                      ? 'bg-seg-on text-text'
                      : 'bg-transparent text-text-muted hover:text-text'
                  }`}
                >
                  {label}
                </button>
              );
            })}
          </div>
          {currentFit === 'crop' && cropWarning && (
            <p className="text-[12px] text-warn m-0">{cropWarning}</p>
          )}
        </div>
      )}
    </div>
  );
};
