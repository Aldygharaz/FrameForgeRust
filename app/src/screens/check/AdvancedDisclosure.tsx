import { useState, type FC } from 'react';
import { ChevronDown, ChevronUp } from 'lucide-react';
import { useStore } from '../../store';
import type { VideoCodecChoice } from '../../types/VideoCodecChoice';
import type { QualityMode } from '../../types/QualityMode';

export const AdvancedDisclosure: FC = () => {
  const [open, setOpen] = useState(false);
  const exportSettings = useStore((s) => s.exportSettings);
  const setExportSettings = useStore((s) => s.setExportSettings);

  const videoCodec = exportSettings.video_codec;
  const quality = exportSettings.quality;
  const forceCfr = exportSettings.force_cfr;
  const deinterlace = exportSettings.deinterlace;
  const audio = exportSettings.audio;

  const currentQualityMode = quality.mode;
  const currentAudioMode = audio.mode;

  return (
    <div className="flex flex-col gap-2">
      <button
        type="button"
        onClick={() => setOpen(!open)}
        className="flex items-center gap-1.5 text-[12px] text-text-muted hover:text-text transition-colors cursor-pointer select-none self-start"
      >
        <span>Advanced</span>
        {open ? <ChevronUp size={14} /> : <ChevronDown size={14} />}
      </button>

      {open && (
        <div className="flex flex-col gap-3.5 p-3 rounded-[10px] bg-raised border border-line">
          {/* Video Codec */}
          <div className="flex flex-col gap-1.5">
            <span className="text-[11px] font-medium text-text-muted">Codec</span>
            <div className="grid grid-cols-3 p-[2px] rounded-[8px] bg-bg gap-1">
              {(['h264', 'hevc', 'av1'] as VideoCodecChoice[]).map((c) => (
                <button
                  key={c}
                  type="button"
                  onClick={() => setExportSettings({ video_codec: c })}
                  className={`h-[28px] rounded-[6px] text-[11px] font-medium transition-colors cursor-pointer select-none ${
                    videoCodec === c
                      ? 'bg-seg-on text-text'
                      : 'bg-transparent text-text-muted hover:text-text'
                  }`}
                >
                  {c.toUpperCase()}
                </button>
              ))}
            </div>
          </div>

          {/* Quality Mode */}
          <div className="flex flex-col gap-1.5">
            <span className="text-[11px] font-medium text-text-muted">Quality</span>
            <div className="grid grid-cols-3 p-[2px] rounded-[8px] bg-bg gap-1">
              {(['balanced', 'high', 'small'] as const).map((q) => (
                <button
                  key={q}
                  type="button"
                  onClick={() => setExportSettings({ quality: { mode: q } as QualityMode })}
                  className={`h-[28px] rounded-[6px] text-[11px] font-medium transition-colors cursor-pointer select-none ${
                    currentQualityMode === q
                      ? 'bg-seg-on text-text'
                      : 'bg-transparent text-text-muted hover:text-text'
                  }`}
                >
                  {q.charAt(0).toUpperCase() + q.slice(1)}
                </button>
              ))}
            </div>
          </div>

          {/* Force CFR */}
          <label className="flex items-center justify-between cursor-pointer select-none pt-0.5">
            <span className="text-[11px] font-medium text-text-muted">Constant frame rate (CFR)</span>
            <input
              type="checkbox"
              checked={forceCfr}
              onChange={(e) => setExportSettings({ force_cfr: e.target.checked })}
              className="w-4 h-4 rounded border-line bg-bg accent-ivory cursor-pointer"
            />
          </label>

          {/* Deinterlace */}
          <div className="flex flex-col gap-1.5">
            <span className="text-[11px] font-medium text-text-muted">Deinterlace</span>
            <div className="grid grid-cols-3 p-[2px] rounded-[8px] bg-bg gap-1">
              <button
                type="button"
                onClick={() => setExportSettings({ deinterlace: null })}
                className={`h-[28px] rounded-[6px] text-[11px] font-medium transition-colors cursor-pointer select-none ${
                  deinterlace === null
                    ? 'bg-seg-on text-text'
                    : 'bg-transparent text-text-muted hover:text-text'
                }`}
              >
                Auto
              </button>
              <button
                type="button"
                onClick={() => setExportSettings({ deinterlace: true })}
                className={`h-[28px] rounded-[6px] text-[11px] font-medium transition-colors cursor-pointer select-none ${
                  deinterlace === true
                    ? 'bg-seg-on text-text'
                    : 'bg-transparent text-text-muted hover:text-text'
                }`}
              >
                On
              </button>
              <button
                type="button"
                onClick={() => setExportSettings({ deinterlace: false })}
                className={`h-[28px] rounded-[6px] text-[11px] font-medium transition-colors cursor-pointer select-none ${
                  deinterlace === false
                    ? 'bg-seg-on text-text'
                    : 'bg-transparent text-text-muted hover:text-text'
                }`}
              >
                Off
              </button>
            </div>
          </div>

          {/* Audio Mode */}
          <div className="flex flex-col gap-1.5">
            <span className="text-[11px] font-medium text-text-muted">Audio</span>
            <div className="grid grid-cols-3 p-[2px] rounded-[8px] bg-bg gap-1">
              <button
                type="button"
                onClick={() => setExportSettings({ audio: { mode: 'auto' } })}
                className={`h-[28px] rounded-[6px] text-[11px] font-medium transition-colors cursor-pointer select-none ${
                  currentAudioMode === 'auto'
                    ? 'bg-seg-on text-text'
                    : 'bg-transparent text-text-muted hover:text-text'
                }`}
              >
                Auto
              </button>
              <button
                type="button"
                onClick={() => setExportSettings({ audio: { mode: 'copy' } })}
                className={`h-[28px] rounded-[6px] text-[11px] font-medium transition-colors cursor-pointer select-none ${
                  currentAudioMode === 'copy'
                    ? 'bg-seg-on text-text'
                    : 'bg-transparent text-text-muted hover:text-text'
                }`}
              >
                Copy
              </button>
              <button
                type="button"
                onClick={() => setExportSettings({ audio: { mode: 'aac', kbps: 192, sample_rate: null } })}
                className={`h-[28px] rounded-[6px] text-[11px] font-medium transition-colors cursor-pointer select-none ${
                  currentAudioMode === 'aac'
                    ? 'bg-seg-on text-text'
                    : 'bg-transparent text-text-muted hover:text-text'
                }`}
              >
                AAC
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
