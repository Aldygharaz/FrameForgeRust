import { describe, it, expect } from 'vitest';

export function resolveTheme(theme: 'dark' | 'light' | 'system', prefersDark: boolean): 'dark' | 'light' {
  if (theme === 'system') {
    return prefersDark ? 'dark' : 'light';
  }
  return theme;
}

describe('Theme Resolution', () => {
  it('resolves dark theme directly', () => {
    expect(resolveTheme('dark', false)).toBe('dark');
    expect(resolveTheme('dark', true)).toBe('dark');
  });

  it('resolves light theme directly', () => {
    expect(resolveTheme('light', false)).toBe('light');
    expect(resolveTheme('light', true)).toBe('light');
  });

  it('resolves system theme matching prefers-color-scheme', () => {
    expect(resolveTheme('system', true)).toBe('dark');
    expect(resolveTheme('system', false)).toBe('light');
  });
});
