import { useState, type FC } from 'react';
import { useStore } from '../../store';
import { S } from '../../strings';
import type { Check } from '../../types/Check';
import type { CompatReport } from '../../types/CompatReport';
import type { ProfileSummary } from '../../types/ProfileSummary';

interface SummaryTabProps {
  profile?: ProfileSummary;
  report?: CompatReport;
}

export const SummaryTab: FC<SummaryTabProps> = ({ profile, report }) => {
  const selectedFileId = useStore((s) => s.selectedFileId);
  const files = useStore((s) => s.files);
  const setViewerSampleIndex = useStore((s) => s.setViewerSampleIndex);

  const [passedOpenState, setPassedOpen] = useState<boolean | null>(null);

  const selectedFile = selectedFileId ? files[selectedFileId] : null;
  const isScanning = selectedFile?.state && typeof selectedFile.state === 'object' && 'scanning' in selectedFile.state;
  const scanProgress = isScanning
    ? `${(selectedFile.state as { scanning: { done: number; total: number } }).scanning.done} of ${(selectedFile.state as { scanning: { done: number; total: number } }).scanning.total}`
    : '';

  const findings = selectedFile?.quality?.findings ?? [];
  const totalSamples = selectedFile?.quality?.samples.length ?? 6;
  if (!profile || !report) {
    return (
      <div className="py-6 text-center text-text-muted text-[13px]">
        {S.output.checking}
      </div>
    );
  }

  // ActionNeeded and Warning checks
  const noteChecks = report.checks.filter(
    (c) => c.status === 'action_needed' || c.status === 'warning'
  );

  // Passed checks
  const passedChecks = report.checks.filter((c) => c.status === 'pass');

  // Default passed toggle open if no notes exist
  const passedOpen = passedOpenState ?? noteChecks.length === 0;

  const getSourceLabel = (check: Check): string => {
    switch (check.source_type) {
      case 'official':
        return check.verified
          ? S.summary.src.official
          : S.summary.src.officialUnverified;
      case 'community':
        return S.summary.src.community;
      case 'app_default':
        return S.summary.src.app;
      default:
        return S.summary.src.app;
    }
  };

  const formatComparison = (check: Check) => {
    if (!check.actual && !check.expected) return null;
    if (check.actual && check.expected) {
      return `${check.actual} → ${check.expected}`;
    }
    return check.actual ?? check.expected;
  };

  return (
    <div className="flex flex-col gap-[22px] -mt-2">
      {/* Scanning status indicator */}
      {isScanning && (
        <div className="flex items-center gap-2.5 py-3 px-3.5 rounded-[10px] bg-raised border border-line text-[12px] text-text-muted">
          <div className="w-3.5 h-3.5 border-2 border-ivory/30 border-t-ivory rounded-full animate-spin shrink-0" />
          <span>Scanning video quality… {scanProgress}</span>
        </div>
      )}

      {/* Visual Quality Findings */}
      {findings.length > 0 && (
        <div className="flex flex-col">
          {findings.map((finding, idx) => {
            const confLabel =
              finding.confidence === 'high'
                ? S.summary.conf.high
                : finding.confidence === 'medium'
                ? S.summary.conf.medium
                : S.summary.conf.low;

            const n = finding.sample_indexes.length;
            const seenInLabel = S.summary.seenIn(n, totalSamples);

            return (
              <div
                key={finding.id + idx}
                className="grid grid-cols-[18px_1fr_auto] gap-x-[12px] gap-y-[4px] py-[14px] border-b border-line items-start"
              >
                {/* Col 1: Hollow Dot */}
                <div className="flex justify-center pt-[7px]">
                  <span className="w-[7px] h-[7px] rounded-full border border-warn shrink-0 bg-transparent" />
                </div>

                {/* Col 2, Row 1: Title */}
                <div className="flex flex-col gap-0.5">
                  <div className="text-[13px] font-medium text-text">
                    {finding.title}
                  </div>
                  {idx === 0 && (
                    <div className="text-[11px] text-text-muted italic">
                      {S.summary.visualNote}
                    </div>
                  )}
                </div>

                {/* Col 3, Row 1: Confidence Tag */}
                <div className="text-[11px] uppercase tracking-[0.06em] text-text-muted whitespace-nowrap text-right">
                  {confLabel}
                </div>

                {/* Empty Col 1 for Row 2 */}
                <div />

                {/* Col 2, Row 2: Detail */}
                <div className="text-[13px] text-text-muted leading-relaxed">
                  {finding.detail}
                </div>

                {/* Col 3, Row 2: Jump to Sample Button */}
                {finding.sample_indexes.length > 0 && (
                  <button
                    type="button"
                    onClick={() => setViewerSampleIndex(finding.sample_indexes[0])}
                    className="text-[11px] font-mono text-ivory/80 hover:text-ivory underline underline-offset-2 whitespace-nowrap text-right cursor-pointer select-none transition-colors"
                    title={`Jump viewer to sample ${finding.sample_indexes[0] + 1}`}
                  >
                    {seenInLabel}
                  </button>
                )}
              </div>
            );
          })}
        </div>
      )}

      {/* Note rows (ActionNeeded & Warning) */}
      {noteChecks.length > 0 && (
        <div className="flex flex-col">
          {noteChecks.map((check) => {
            const isAction = check.status === 'action_needed';
            const comparison = formatComparison(check);
            const sourceLabel = getSourceLabel(check);

            return (
              <div
                key={check.id}
                className="grid grid-cols-[18px_1fr_auto] gap-x-[12px] gap-y-[4px] py-[14px] border-b border-line items-start"
              >
                {/* Col 1: Status Dot */}
                <div className="flex justify-center pt-[7px]">
                  <span
                    className={`w-[6px] h-[6px] rounded-full shrink-0 ${
                      isAction ? 'bg-action' : 'bg-warn'
                    }`}
                  />
                </div>

                {/* Col 2, Row 1: Title */}
                <div className="text-[13px] font-medium text-text">
                  {check.label}
                </div>

                {/* Col 3, Row 1: Actual -> Expected */}
                {comparison && (
                  <div className="font-mono text-[12px] text-text-muted whitespace-nowrap text-right">
                    {comparison}
                  </div>
                )}

                {/* Empty Col 1 for Row 2 */}
                <div />

                {/* Col 2, Row 2: Explanation */}
                <div className="text-[13px] text-text-muted leading-relaxed">
                  {check.explanation}
                </div>

                {/* Col 3, Row 2: Source Tag */}
                <div className="text-[11px] uppercase tracking-[0.06em] text-text-muted whitespace-nowrap text-right pt-0.5">
                  {sourceLabel}
                </div>
              </div>
            );
          })}
        </div>
      )}

      {/* Passed Toggle & Chips */}
      {passedChecks.length > 0 && (
        <div className="flex flex-col gap-[12px]">
          <button
            type="button"
            onClick={() => setPassedOpen(!passedOpen)}
            className="flex items-center gap-[8px] text-[13px] text-text-muted hover:text-text cursor-pointer select-none self-start"
          >
            <span className="w-[6px] h-[6px] rounded-full bg-pass shrink-0" />
            <span>{S.summary.passed(passedChecks.length)}</span>
            <span
              className={`text-[12px] text-text-muted transition-transform duration-150 ${
                passedOpen ? 'rotate-180' : ''
              }`}
            >
              ⌄
            </span>
          </button>

          {passedOpen && (
            <div className="flex flex-wrap gap-[8px]">
              {passedChecks.map((check) => (
                <div
                  key={check.id}
                  className="flex items-center bg-raised px-[10px] py-[6px] rounded-[8px] text-[12px]"
                >
                  <span className="text-text-muted">{check.label}</span>
                  {check.actual && (
                    <span className="font-mono text-text ml-1.5">
                      {check.actual}
                    </span>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {/* Unpublished Line */}
      {report.unpublished.length > 0 && (
        <div className="text-[12px] text-text-muted">
          {S.summary.unpublished(
            profile.platform,
            report.unpublished.join(', ')
          )}
        </div>
      )}
    </div>
  );
};