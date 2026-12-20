import type { MediaInfo } from '../../types/MediaInfo';
import { formatBitrate, formatSampleRate, channelsLabel, formatFps } from '../../lib/format';
import { S } from '../../strings';

interface SpecStripProps {
  media: MediaInfo | null;
}

export function SpecStrip({ media }: SpecStripProps) {
  const v = media?.video;
  const a = media?.audio && media.audio.length > 0 ? media.audio[0] : null;

  // 1. Resolution
  const resValue = v ? `${v.display_width} × ${v.display_height}` : null;
  let resSub: string | null = null;
  if (v?.orientation === 'vertical') resSub = S.strip.vertical;
  else if (v?.orientation === 'horizontal') resSub = S.strip.horizontal;
  else if (v?.orientation === 'square') resSub = S.strip.square;

  // 2. Aspect
  const aspectValue = v?.dar_label ?? null;
  const isSquarePixels = !v?.sar || (v.sar.num === v.sar.den && Number(v.sar.num) === 1);
  const aspectSub = v?.sar && !isSquarePixels ? `SAR ${v.sar.num}:${v.sar.den}` : S.strip.squarePixels;

  // 3. Frame rate
  const fpsValue = v ? formatFps(v.fps_nominal ?? v.fps_avg) : null;
  const fpsSub = v?.is_vfr !== undefined && v.is_vfr !== null
    ? v.is_vfr
      ? S.strip.variable
      : S.strip.constant
    : null;

  // 4. Video
  const videoValue = v?.codec_label ?? null;
  let videoSub: string | null = null;
  if (v) {
    const prof = v.profile ? `${v.profile} · ` : '';
    const bitr = formatBitrate(v.bitrate !== null ? Number(v.bitrate) : null, v.bitrate_estimated);
    videoSub = `${prof}${bitr}`;
  }

  // 5. Audio
  const audioValue = a ? a.codec_label : media ? S.strip.none : null;
  let audioSub: string | null = null;
  if (a) {
    const sr = formatSampleRate(a.sample_rate);
    const ch = channelsLabel(a.channels, a.channel_layout);
    audioSub = `${sr} · ${ch}`;
  }

  // 6. Color
  let colorValue: string | null = null;
  if (v) {
    if (v.dynamic_range === 'sdr') colorValue = 'SDR';
    else if (v.dynamic_range === 'hdr10') colorValue = 'HDR10';
    else if (v.dynamic_range === 'hlg') colorValue = 'HLG';
    else colorValue = 'HDR';
  }
  let colorSub: string | null = null;
  if (v) {
    const cs = v.color_space ?? 'BT.709';
    const bd = v.bit_depth ? `${v.bit_depth}-bit` : '8-bit';
    colorSub = `${cs} · ${bd}`;
  }

  const cells = [
    { label: S.strip.resolution, value: resValue, sub: resSub },
    { label: S.strip.aspect, value: aspectValue, sub: aspectSub },
    { label: S.strip.fps, value: fpsValue, sub: fpsSub },
    { label: S.strip.video, value: videoValue, sub: videoSub },
    { label: S.strip.audio, value: audioValue, sub: audioSub },
    { label: S.strip.color, value: colorValue, sub: colorSub },
  ];

  return (
    <div className="grid grid-cols-3 xl:grid-cols-[1.35fr_0.9fr_1.05fr_0.9fr_0.9fr_0.9fr] border-y border-line py-3.5 select-none">
      {cells.map((cell, idx) => {
        const displayValue = cell.value ?? S.strip.unknown;
        const displaySub = cell.sub ?? '—';
        const rowPad = idx < 3 ? 'pb-3 xl:pb-0' : 'border-t border-line pt-3 xl:border-t-0 xl:pt-0';
        const colLeft =
          idx % 3 === 0
            ? 'pl-0 border-l-0 xl:pl-2.5 xl:border-l xl:border-line'
            : 'border-l border-line';
        const firstColReset = idx === 0 ? 'xl:pl-0 xl:border-l-0' : '';
        const lastColPad = idx === cells.length - 1 ? 'xl:pr-0' : '';
        return (
          <div
            key={cell.label}
            title={`${cell.label}: ${displayValue} (${displaySub})`}
            className={`min-w-0 flex flex-col gap-1 px-3 xl:px-2.5 ${rowPad} ${colLeft} ${firstColReset} ${lastColPad}`}
          >
            <span className="truncate text-[11px] font-semibold uppercase tracking-[0.08em] text-text-muted">
              {cell.label}
            </span>
            <span
              title={displayValue}
              className={`truncate font-['Inter_Tight',sans-serif] text-[16px] font-normal tracking-[-0.01em] ${
                cell.value ? 'text-text' : 'text-text-faint'
              }`}
            >
              {displayValue}
            </span>
            <span title={displaySub} className="truncate text-[12px] text-text-muted">
              {displaySub}
            </span>
          </div>
        );
      })}
    </div>
  );
}
