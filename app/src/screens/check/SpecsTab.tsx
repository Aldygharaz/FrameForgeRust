import { memo } from 'react';
import type { FileEntry } from '../../types/FileEntry';
import {
  formatBytes,
  formatDuration,
  formatBitrate,
  formatSampleRate,
  channelsLabel,
  formatFps,
} from '../../lib/format';

interface SpecsTabProps {
  file: FileEntry;
}

export function generateSpecsText(file: FileEntry): string {
  const m = file.media;
  if (!m) return 'No media information available.';

  const lines: string[] = [];
  lines.push(`File: ${file.name}`);
  lines.push(`Container: ${m.container_label ?? m.container ?? 'Unknown'}`);
  lines.push(`Size: ${formatBytes(Number(file.size_bytes))}`);
  lines.push(`Duration: ${formatDuration(m.duration_s, true)}`);
  lines.push(`Fast start: ${m.faststart ? 'Yes' : 'No'}`);
  lines.push('');

  if (m.video) {
    const v = m.video;
    lines.push('--- Video ---');
    lines.push(`Codec: ${v.codec_label} (${v.codec})${v.profile ? ` ${v.profile}` : ''}`);
    lines.push(`Resolution: ${v.width} × ${v.height}`);
    lines.push(`Display size: ${v.display_width} × ${v.display_height}`);
    lines.push(`Rotation: ${v.rotation > 0 ? `${v.rotation}° → ${v.display_width} × ${v.display_height}` : '0°'}`);
    lines.push(`Aspect: ${v.dar_label ?? 'Unknown'} (SAR ${v.sar ? `${v.sar.num}:${v.sar.den}` : '1:1'})`);
    lines.push(`Frame rate: ${formatFps(v.fps_nominal ?? v.fps_avg)} (${v.is_vfr ? 'Variable' : 'Constant'})`);
    lines.push(`Pixel format: ${v.pix_fmt ?? 'Unknown'}`);
    lines.push(`Bit depth: ${v.bit_depth ? `${v.bit_depth}-bit` : 'Unknown'}`);
    lines.push(`Dynamic range: ${v.dynamic_range}`);
    lines.push(`Bitrate: ${formatBitrate(v.bitrate !== null ? Number(v.bitrate) : null, v.bitrate_estimated)}`);
    lines.push(`Scan: ${v.scan}`);
    lines.push('');
  }

  if (m.audio && m.audio.length > 0) {
    lines.push('--- Audio ---');
    m.audio.forEach((a, i) => {
      lines.push(
        `Track ${i + 1}: ${a.codec_label} (${channelsLabel(a.channels, a.channel_layout)}, ${formatSampleRate(
          a.sample_rate
        )}, ${formatBitrate(a.bitrate !== null ? Number(a.bitrate) : null)})`
      );
    });
    lines.push('');
  }

  if (m.other_streams && m.other_streams.length > 0) {
    lines.push('--- Other Streams ---');
    m.other_streams.forEach((o, i) => {
      lines.push(`Stream ${i + 1}: ${o.kind} (${o.codec ?? 'Unknown'})`);
    });
  }

  return lines.join('\n');
}

export const SpecsTab = memo(function SpecsTab({ file }: SpecsTabProps) {
  const m = file.media;
  if (!m) {
    return (
      <div className="py-8 text-center text-[13px] text-text-muted">
        {file.state === 'probing' ? 'Reading video specs…' : 'No specs available.'}
      </div>
    );
  }

  const v = m.video;
  const a = m.audio && m.audio.length > 0 ? m.audio[0] : null;

  const fileRows = [
    { label: 'Container', value: m.container_label ?? m.container ?? 'Unknown' },
    { label: 'Size', value: formatBytes(Number(file.size_bytes)) },
    { label: 'Duration', value: formatDuration(m.duration_s, true) },
    { label: 'Fast start', value: m.faststart ? 'Yes' : 'No' },
  ];

  const videoRows = v
    ? [
        { label: 'Codec', value: `${v.codec_label} (${v.codec})${v.profile ? ` ${v.profile}` : ''}` },
        { label: 'Stored size', value: `${v.width} × ${v.height}` },
        { label: 'Display size', value: `${v.display_width} × ${v.display_height}` },
        {
          label: 'Rotation',
          value: v.rotation > 0 ? `${v.rotation}° → ${v.display_width} × ${v.display_height}` : '0°',
        },
        {
          label: 'Aspect ratio',
          value: `${v.dar_label ?? '—'} (SAR ${v.sar ? `${v.sar.num}:${v.sar.den}` : '1:1'})`,
        },
        {
          label: 'Frame rate',
          value: `${formatFps(v.fps_nominal ?? v.fps_avg)} (${v.is_vfr ? 'Variable' : 'Constant'})`,
        },
        { label: 'Pixel format', value: v.pix_fmt ?? '—' },
        {
          label: 'Bit depth',
          value: v.bit_depth
            ? `${v.bit_depth}-bit${v.bit_depth_inferred ? ' (inferred)' : ''}`
            : '—',
        },
        { label: 'Color primaries', value: v.color_primaries ?? '—' },
        { label: 'Color transfer', value: v.color_transfer ?? '—' },
        { label: 'Color matrix', value: v.color_space ?? '—' },
        {
          label: 'Bitrate',
          value: formatBitrate(v.bitrate !== null ? Number(v.bitrate) : null, v.bitrate_estimated),
        },
        { label: 'Scan', value: v.scan === 'progressive' ? 'Progressive' : 'Interlaced' },
      ]
    : [];

  const audioRows = a
    ? [
        { label: 'Codec', value: `${a.codec_label} (${a.codec})${a.profile ? ` ${a.profile}` : ''}` },
        { label: 'Channels', value: channelsLabel(a.channels, a.channel_layout) },
        { label: 'Sample rate', value: formatSampleRate(a.sample_rate) },
        { label: 'Bitrate', value: formatBitrate(a.bitrate !== null ? Number(a.bitrate) : null) },
      ]
    : [{ label: 'Audio', value: 'None' }];

  const otherRows = [
    { label: 'Other streams', value: `${m.other_streams.length}` },
  ];

  return (
    <div className="grid grid-cols-2 gap-x-10 gap-y-6 select-text pt-2 pb-6">
      {/* File Group */}
      <div>
        <h3 className="text-[11px] font-semibold uppercase tracking-[0.08em] text-text-muted pb-1.5">
          File
        </h3>
        <div className="divide-y divide-line">
          {fileRows.map((row) => (
            <div key={row.label} className="flex items-center justify-between py-[7px]">
              <span className="text-[13px] text-text-muted">{row.label}</span>
              <span className="font-mono text-[12px] text-text">{row.value}</span>
            </div>
          ))}
        </div>
      </div>

      {/* Video Group */}
      <div>
        <h3 className="text-[11px] font-semibold uppercase tracking-[0.08em] text-text-muted pb-1.5">
          Video
        </h3>
        <div className="divide-y divide-line">
          {videoRows.map((row) => (
            <div key={row.label} className="flex items-center justify-between py-[7px]">
              <span className="text-[13px] text-text-muted">{row.label}</span>
              <span className="font-mono text-[12px] text-text">{row.value}</span>
            </div>
          ))}
        </div>
      </div>

      {/* Audio Group */}
      <div>
        <h3 className="text-[11px] font-semibold uppercase tracking-[0.08em] text-text-muted pb-1.5">
          Audio
        </h3>
        <div className="divide-y divide-line">
          {audioRows.map((row) => (
            <div key={row.label} className="flex items-center justify-between py-[7px]">
              <span className="text-[13px] text-text-muted">{row.label}</span>
              <span className="font-mono text-[12px] text-text">{row.value}</span>
            </div>
          ))}
        </div>
      </div>

      {/* Other Group */}
      <div>
        <h3 className="text-[11px] font-semibold uppercase tracking-[0.08em] text-text-muted pb-1.5">
          Other
        </h3>
        <div className="divide-y divide-line">
          {otherRows.map((row) => (
            <div key={row.label} className="flex items-center justify-between py-[7px]">
              <span className="text-[13px] text-text-muted">{row.label}</span>
              <span className="font-mono text-[12px] text-text">{row.value}</span>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
});
