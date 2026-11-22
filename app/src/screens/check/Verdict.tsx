import type { FC } from 'react';
import { S } from '../../strings';
import type { CompatReport } from '../../types/CompatReport';
import type { ProfileSummary } from '../../types/ProfileSummary';

interface VerdictProps {
  profile?: ProfileSummary;
  report?: CompatReport;
}

export const Verdict: FC<VerdictProps> = ({ profile, report }) => {
  if (!profile || !report) {
    return (
      <div className="flex flex-wrap items-end justify-between gap-[16px] py-1">
        <div className="flex flex-col max-w-[520px]">
          <span className="text-[11px] font-medium uppercase tracking-[0.08em] text-text-muted">
            {profile ? S.verdict.for(profile.name) : 'Destination'}
          </span>
          <h2 className="font-display text-[26px] font-normal tracking-[-0.02em] leading-tight text-text mt-1">
            {S.output.checking}
          </h2>
        </div>
      </div>
    );
  }

  const { counts, readiness } = report;
  const profileName = profile.name;

  let headline = S.verdict.ready;
  let sub = S.verdict.subAll(profileName);

  if (counts.action > 0 || readiness === 'needs_changes') {
    headline = S.verdict.needs;
    sub = S.verdict.subNeeds(counts.action, profileName);
  } else if (readiness === 'uploadable') {
    headline = S.verdict.uploadable(counts.warning);
    sub = report.verdict_hint || profile.verdict_hint || S.verdict.subNotes(counts.warning);
  } else if (counts.warning > 0) {
    headline = S.verdict.readyNotes(counts.warning);
    sub = S.verdict.subNotes(counts.warning);
  }

  // If profile has verification_notes_short (e.g. TikTok conventions notice), append to sub
  if (profile.verification_notes_short) {
    sub = `${sub} ${profile.verification_notes_short}`;
  }

  return (
    <div className="flex flex-wrap items-end justify-between gap-[16px] py-1">
      {/* Left: Kicker + Headline + Sub */}
      <div className="flex flex-col max-w-[520px]">
        <span className="text-[11px] font-medium uppercase tracking-[0.08em] text-text-muted">
          {S.verdict.for(profileName)}
        </span>
        <h2 className="font-display text-[26px] font-normal tracking-[-0.02em] leading-tight text-text mt-1">
          {headline}
        </h2>
        <p className="text-[13px] text-text-muted leading-relaxed mt-1.5">
          {sub}
        </p>
      </div>

      {/* Right: Three counters */}
      <div className="flex items-center gap-[28px] shrink-0">
        {/* Passed counter */}
        <div className="flex flex-col items-end">
          <span className="font-display text-[26px] font-light leading-none text-pass">
            {counts.pass}
          </span>
          <span className="text-[12px] text-text-muted mt-1 leading-none">
            {S.verdict.passed}
          </span>
        </div>

        {/* Notes counter */}
        <div className="flex flex-col items-end">
          <span className="font-display text-[26px] font-light leading-none text-warn">
            {counts.warning}
          </span>
          <span className="text-[12px] text-text-muted mt-1 leading-none">
            {S.verdict.notes}
          </span>
        </div>

        {/* Required counter */}
        <div className="flex flex-col items-end">
          <span
            className={`font-display text-[26px] font-light leading-none ${
              counts.action > 0 ? 'text-action' : 'text-text'
            }`}
          >
            {counts.action}
          </span>
          <span className="text-[12px] text-text-muted mt-1 leading-none">
            {S.verdict.required}
          </span>
        </div>
      </div>
    </div>
  );
};