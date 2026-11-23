import { describe, it, expect } from 'vitest';
import { getErrorDisplay } from './errors';
import type { ErrorCode } from '../types/ErrorCode';

describe('Error Headline Mapping', () => {
  const codes: ErrorCode[] = [
    'disk_full',
    'permission_denied',
    'encoder_failed',
    'not_a_video',
    'unreadable',
    'tools_missing',
    'tools_too_old',
    'filter_unavailable',
    'preview_outdated',
    'invalid_settings',
    'profile_invalid',
    'unsupported_stream',
    'cancelled',
    'internal',
  ];

  it('maps every error code to a user-friendly headline and explanation', () => {
    for (const code of codes) {
      const display = getErrorDisplay(code);
      expect(display.headline).toBeDefined();
      expect(display.headline.length).toBeGreaterThan(0);
      expect(display.sub).toBeDefined();
      expect(display.sub.length).toBeGreaterThan(0);
      // Ensure no raw unformatted rust internal error text in headline
      expect(display.headline).not.toContain('Err(');
      expect(display.headline).not.toContain('AppError');
    }
  });

  it('maps AppError objects correctly', () => {
    const err = {
      code: 'disk_full' as ErrorCode,
      message: 'No space left on device',
      path: 'D:/video.mp4',
    };
    const display = getErrorDisplay(err);
    expect(display.headline).toBe('The output drive ran out of space.');
    expect(display.sub).toContain('safe');
  });

  it('falls back gracefully on unknown errors', () => {
    const display = getErrorDisplay('some_completely_unknown_code');
    expect(display.headline).toBe('Something went wrong.');
  });
});
