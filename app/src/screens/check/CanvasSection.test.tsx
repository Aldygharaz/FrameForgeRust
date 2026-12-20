// @vitest-environment jsdom
import { describe, it, expect, beforeEach, afterEach } from 'vitest';
import { render, screen, cleanup } from '@testing-library/react';
import { CanvasSection } from './CanvasSection';
import { defaultExportSettings, useStore } from '../../store';

describe('CanvasSection', () => {
  beforeEach(() => {
    useStore.setState({
      exportSettings: { ...defaultExportSettings, action: 'optimize' },
      planSummary: null,
      files: {},
      selectedFileId: null,
    });
  });

  afterEach(() => {
    cleanup();
  });

  it('switches optimize -> check -> optimize cleanly without hooks errors', () => {
    const { rerender } = render(<CanvasSection />);
    expect(screen.getByText('Canvas')).toBeTruthy();

    useStore.setState({
      exportSettings: { ...defaultExportSettings, action: 'check' },
    });
    rerender(<CanvasSection />);
    expect(screen.queryByText('Canvas')).toBeNull();

    useStore.setState({
      exportSettings: { ...defaultExportSettings, action: 'optimize' },
    });
    rerender(<CanvasSection />);
    expect(screen.getByText('Canvas')).toBeTruthy();
  });
});
