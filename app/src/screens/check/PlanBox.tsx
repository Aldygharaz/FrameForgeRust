import type { FC } from 'react';
import { useStore } from '../../store';
import { S } from '../../strings';
import { LabelCaps } from '../../components/ui/LabelCaps';

export const PlanBox: FC = () => {
  const planSummary = useStore((s) => s.planSummary);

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
