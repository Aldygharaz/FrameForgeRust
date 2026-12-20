// @vitest-environment jsdom
import { describe, it, expect, beforeEach, afterEach } from 'vitest';
import { render, screen, cleanup } from '@testing-library/react';
import { SummaryTab } from './SummaryTab';
import { useStore } from '../../store';
import type { ProfileSummary } from '../../types/ProfileSummary';
import type { CompatReport } from '../../types/CompatReport';
import realReportJson from '../../test/report.json';

const mockProfile: ProfileSummary = {
  id: 'tiktok-vertical',
  version: 1,
  name: 'TikTok Vertical',
  platform: 'TikTok',
  placement: 'Vertical feed',
  context: 'vertical_9x16',
  context_label: 'Vertical 9:16',
  enabled: true,
  pinned: true,
  last_verified: '2026-11-01',
  sources: [],
  verification_notes: '',
  verification_notes_short: null,
  verdict_hint: null,
  is_builtin: true,
};

const realReport = realReportJson as unknown as CompatReport;

describe('SummaryTab', () => {
  beforeEach(() => {
    useStore.setState({ selectedFileId: null, files: {} });
  });

  afterEach(() => {
    cleanup();
  });

  it('transitions cleanly between missing report and loaded report without hooks errors', () => {
    const { rerender } = render(<SummaryTab profile={mockProfile} report={undefined} />);
    expect(screen.getByText('Checking…')).toBeTruthy();

    // First re-render intentionally has NO key (same instance: undefined -> defined) to catch C1/H1
    rerender(<SummaryTab profile={mockProfile} report={realReport} />);

    expect(screen.getByText('Aspect ratio')).toBeTruthy();
    expect(screen.getByText('10 checks passed')).toBeTruthy();

    // Switching to another file (new key) whose report has not arrived yet must also work
    rerender(<SummaryTab key="file-2:tiktok-vertical" profile={mockProfile} report={undefined} />);
    expect(screen.getByText('Checking…')).toBeTruthy();
  });
});
