import type { FC } from 'react';
import { useStore } from '../../store';
import { S } from '../../strings';
import { LabelCaps } from '../../components/ui/LabelCaps';

export const PlanBox: FC = () => {
  const planSummary = useStore((s) => s.planSummary);
  const batchPlanResult = useStore((s) => s.batchPlanResult);
  const selectedFileIds = useStore((s) => s.selectedFileIds);
  const selectedProfileIds = useStore((s) => s.selectedProfileIds);

  const isBatch = selectedFileIds.length > 1 || selectedProfileIds.length > 1;

  if (isBatch) {
    if (!batchPlanResult) return null;

    const parts: string[] = [];
    if (batchPlanResult.remux_count > 0) parts.push(`${batchPlanResult.remux_count} remux`);
    if (batchPlanResult.encode_count > 0) parts.push(`${batchPlanResult.encode_count} encode`);
    const aggregateSummary = parts.length > 0 ? parts.join(' · ') : '0 jobs';

    return (
      <div className="flex flex-col gap-2.5 p-4 rounded-[12px] bg-raised border border-line">
        <div className="flex items-center justify-between">
          <LabelCaps>{S.output.plan}</LabelCaps>
          <span className="text-[12px] font-medium text-text-muted">{aggregateSummary}</span>
        </div>

        {/* Planned outputs list */}
        <div className="flex flex-col gap-1.5 max-h-[160px] overflow-y-auto pr-1">
          {batchPlanResult.plans.map((p, idx) => (
            <div key={idx} className="flex items-center justify-between text-[12px] py-0.5 border-b border-line/40 last:border-b-0">
              <span className="font-mono text-[11px] text-text truncate max-w-[200px]" title={p.output_name}>
                {p.output_name}
              </span>
              <span className="text-[11px] text-text-muted shrink-0 ml-2">
                {p.mode === 'remux' ? 'remux' : 'encode'}
              </span>
            </div>
          ))}
        </div>

        {/* Skipped files if any */}
        {batchPlanResult.skipped.length > 0 && (
          <div className="border-t border-line pt-2 mt-1 flex flex-col gap-1">
            <span className="text-[11px] font-medium text-warn">
              Skipped ({batchPlanResult.skipped.length})
            </span>
            <div className="flex flex-col gap-1 max-h-[100px] overflow-y-auto">
              {batchPlanResult.skipped.map((s, idx) => (
                <div key={idx} className="text-[11px] text-text-muted truncate" title={s.reason}>
                  <span className="text-text font-medium">{s.file_name}</span>: {s.reason}
                </div>
              ))}
            </div>
          </div>
        )}
      </div>
    );
  }

  if (!planSummary) return null;

  const estimateText = planSummary.estimate
    ? planSummary.estimate.low_bytes === planSummary.estimate.high_bytes
      ? `≈ ${Math.round(Number(planSummary.estimate.low_bytes) / 1e6)} MB`
      : `≈ ${Math.round(Number(planSummary.estimate.low_bytes) / 1e6)}–${Math.round(Number(planSummary.estimate.high_bytes) / 1e6)} MB`
    : '—';

  return (
    <div className="flex flex-col gap-2.5 p-4 rounded-[12px] bg-raised border border-line">
      <LabelCaps>{S.output.plan}</LabelCaps>

      {/* Bullets */}
      <ul className="flex flex-col gap-2 m-0 p-0 list-none">
        {planSummary.bullets.map((bullet, idx) => (
          <li key={idx} className="flex items-start gap-2.5">
            <span
              className="w-1 h-1 rounded-full bg-gold shrink-0 mt-[7px]"
              aria-hidden="true"
            />
            <span className="text-[13px] text-text leading-tight">{bullet}</span>
          </li>
        ))}
      </ul>

      {/* Divider */}
      <div className="border-t border-line pt-3 mt-1 flex flex-col gap-1.5">
        <div className="flex items-center justify-between">
          <span className="text-[12px] text-text-muted">{S.output.estimate}</span>
          <span className="font-display text-[18px] font-normal text-text">
            {estimateText}
          </span>
        </div>
        <span className="font-mono text-[11px] text-text-muted break-all">
          {planSummary.output_name}
        </span>
      </div>
    </div>
  );
};
