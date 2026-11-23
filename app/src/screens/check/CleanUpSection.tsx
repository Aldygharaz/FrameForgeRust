import type { FC } from 'react';
import { useStore } from '../../store';
import { S } from '../../strings';
import { LabelCaps } from '../../components/ui/LabelCaps';
import type { Strength } from '../../types/Strength';

export const CleanUpSection: FC = () => {
  const exportSettings = useStore((s) => s.exportSettings);
  const setExportSettings = useStore((s) => s.setExportSettings);

  const currentStrength = exportSettings.enhance?.strength ?? 'low';

  const handleStrengthChange = (strength: Strength) => {
    setExportSettings({
      enhance: {
        preset: exportSettings.enhance?.preset ?? 'clean_up',
        strength,
        deblock: exportSettings.enhance?.deblock ?? false,
        denoise: exportSettings.enhance?.denoise ?? null,
        sharpen: exportSettings.enhance?.sharpen ?? false,
      },
    });
  };

  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-baseline justify-between">
        <LabelCaps>{S.output.cleanUp}</LabelCaps>
        <span className="text-[11px] text-text-muted">deblock · denoise · sharpen</span>
      </div>
      <div
        role="group"
        className="grid grid-cols-3 p-[3px] rounded-[10px] bg-raised gap-1"
      >
        {(['low', 'medium', 'high'] as Strength[]).map((st) => (
          <button
            key={st}
            type="button"
            aria-pressed={currentStrength === st}
            onClick={() => handleStrengthChange(st)}
            className={`h-[34px] rounded-[8px] text-[12px] font-medium transition-colors cursor-pointer select-none focus-visible:outline-2 focus-visible:outline-ivory focus-visible:outline-offset-2 ${
              currentStrength === st
                ? 'bg-seg-on text-text'
                : 'bg-transparent text-text-muted hover:text-text'
            }`}
          >
            {st === 'low'
              ? S.output.low
              : st === 'medium'
              ? S.output.medium
              : S.output.high}
          </button>
        ))}
      </div>
    </div>
  );
};
