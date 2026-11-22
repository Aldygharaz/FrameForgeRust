import { describe, expect, it } from 'vitest';
import {
  channelsLabel,
  formatBitrate,
  formatBytes,
  formatDuration,
  formatSampleRate,
} from './format';

describe('formatBytes', () => {
  it('formats zero and unknown bytes', () => {
    expect(formatBytes(0)).toBe('0 B');
    expect(formatBytes(null)).toBe('Unknown');
    expect(formatBytes(undefined)).toBe('Unknown');
    expect(formatBytes(-1)).toBe('Unknown');
  });

  it('formats bytes into KB, MB, GB with base 1000', () => {
    expect(formatBytes(500)).toBe('500 B');
    expect(formatBytes(148_600_000)).toBe('148.6 MB');
    expect(formatBytes(2_310_000_000)).toBe('2.31 GB');
  });
});

describe('formatDuration', () => {
  it('formats unknown values', () => {
    expect(formatDuration(null)).toBe('Unknown');
    expect(formatDuration(undefined)).toBe('Unknown');
    expect(formatDuration(-5)).toBe('Unknown');
  });

  it('formats seconds into MM:SS and HH:MM:SS', () => {
    expect(formatDuration(58)).toBe('0:58');
    expect(formatDuration(252)).toBe('4:12');
    expect(formatDuration(3735)).toBe('1:02:15');
  });

  it('formats seconds with decimals for specs tab', () => {
    expect(formatDuration(58.4, true)).toBe('0:58.40');
  });
});

describe('formatBitrate', () => {
  it('formats unknown values', () => {
    expect(formatBitrate(null)).toBe('Unknown');
    expect(formatBitrate(0)).toBe('Unknown');
  });

  it('formats kbps and Mbps', () => {
    expect(formatBitrate(128_000)).toBe('128 kb/s');
    expect(formatBitrate(20_100_000)).toBe('20.1 Mbps');
    expect(formatBitrate(20_100_000, true)).toBe('20.1 Mbps est.');
  });
});

describe('formatSampleRate', () => {
  it('formats unknown values', () => {
    expect(formatSampleRate(null)).toBe('Unknown');
  });

  it('formats Hz and kHz', () => {
    expect(formatSampleRate(44100)).toBe('44.1 kHz');
    expect(formatSampleRate(48000)).toBe('48 kHz');
    expect(formatSampleRate(800)).toBe('800 Hz');
  });
});

describe('channelsLabel', () => {
  it('resolves channel layout and count', () => {
    expect(channelsLabel(1)).toBe('Mono');
    expect(channelsLabel(2)).toBe('Stereo');
    expect(channelsLabel(6)).toBe('5.1');
    expect(channelsLabel(8)).toBe('7.1');
    expect(channelsLabel(null, 'stereo')).toBe('Stereo');
    expect(channelsLabel(null, '5.1(side)')).toBe('5.1');
    expect(channelsLabel(null, null)).toBe('Unknown');
  });
});
