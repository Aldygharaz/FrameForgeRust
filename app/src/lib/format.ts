/**
 * Formatting helpers per UI-SPEC.md
 * Numbers use en-US locale.
 * Sizes: 1 decimal, base-1000 (e.g. 148.6 MB, 2.31 GB).
 * Bitrate: e.g. 20.1 Mbps, 128 kb/s.
 * Durations: 0:58, 4:12, 1:02:15 (specs table uses 0:58.40 with decimals).
 */

import type { Rational } from '../types/Rational';

export function formatFps(fps: Rational | null | undefined): string {
  if (!fps || !fps.den) return 'Unknown';
  const num = Number(fps.num);
  const den = Number(fps.den);
  if (den === 0) return 'Unknown';
  const val = num / den;
  if (Math.abs(val - Math.round(val)) < 0.005) {
    return `${Math.round(val)} fps`;
  }
  return `${val.toFixed(2)} fps`;
}

export function formatBytes(bytes: number | null | undefined): string {
  if (bytes === null || bytes === undefined || isNaN(bytes) || bytes < 0) {
    return 'Unknown';
  }
  if (bytes === 0) {
    return '0 B';
  }

  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  let val = bytes;
  let unitIndex = 0;

  while (val >= 1000 && unitIndex < units.length - 1) {
    val /= 1000;
    unitIndex++;
  }

  if (unitIndex === 0) {
    return `${Math.round(val)} B`;
  }

  // 1 decimal place (or 2 for GB if needed per UI-SPEC '2.31 GB')
  const decimals = unitIndex >= 3 ? 2 : 1;
  const formatted = val.toFixed(decimals).replace(/\.0+$/, (match) => {
    return match === `.${'0'.repeat(decimals)}` ? '' : match;
  });

  return `${formatted} ${units[unitIndex]}`;
}

export function formatDuration(seconds: number | null | undefined, includeDecimals = false): string {
  if (seconds === null || seconds === undefined || isNaN(seconds) || seconds < 0) {
    return 'Unknown';
  }

  const totalSeconds = Math.floor(seconds);
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const secs = totalSeconds % 60;

  let base = '';
  if (hours > 0) {
    base = `${hours}:${minutes.toString().padStart(2, '0')}:${secs.toString().padStart(2, '0')}`;
  } else {
    base = `${minutes}:${secs.toString().padStart(2, '0')}`;
  }

  if (includeDecimals) {
    const fraction = Math.round((seconds - totalSeconds) * 100);
    return `${base}.${fraction.toString().padStart(2, '0')}`;
  }

  return base;
}

export function formatBitrate(bps: number | null | undefined, estimated = false): string {
  if (bps === null || bps === undefined || isNaN(bps) || bps <= 0) {
    return 'Unknown';
  }

  let formatted = '';
  if (bps >= 1_000_000) {
    const mbps = (bps / 1_000_000).toFixed(1);
    formatted = `${mbps} Mbps`;
  } else {
    const kbps = Math.round(bps / 1_000);
    formatted = `${kbps} kb/s`;
  }

  return estimated ? `${formatted} est.` : formatted;
}

export function formatSampleRate(hz: number | null | undefined): string {
  if (hz === null || hz === undefined || isNaN(hz) || hz <= 0) {
    return 'Unknown';
  }

  if (hz >= 1000) {
    const khz = hz / 1000;
    const formatted = khz % 1 === 0 ? khz.toFixed(0) : khz.toFixed(1);
    return `${formatted} kHz`;
  }

  return `${hz} Hz`;
}

export function channelsLabel(channels: number | null | undefined, layout?: string | null): string {
  if (layout) {
    const lower = layout.toLowerCase();
    if (lower === 'stereo') return 'Stereo';
    if (lower === 'mono') return 'Mono';
    if (lower === '5.1' || lower === '5.1(side)') return '5.1';
    if (lower === '7.1') return '7.1';
  }

  if (channels === 1) return 'Mono';
  if (channels === 2) return 'Stereo';
  if (channels === 6) return '5.1';
  if (channels === 8) return '7.1';
  if (channels && channels > 0) return `${channels} ch`;

  return 'Unknown';
}
