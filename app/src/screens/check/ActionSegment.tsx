import type { FC } from 'react';
import { useStore } from '../../store';
import { S } from '../../strings';
import { LabelCaps } from '../../components/ui/LabelCaps';
import type { Action } from '../../types/Action';

export const ActionSegment: FC = () => {
  const exportSettings = useStore((s) => s.exportSettings);
  const setExportSettings = useStore((s) => s.setExportSettings);

  const action = exportSettings.action;

  const handleActionChange = (newAction: Action) => {
    if (newAction === 'enhance' && !exportSettings.enhance) {
      setExportSettings({
        action: newAction,
        enhance: {
          preset: 'clean_up',
          strength: 'low',
          deblock: false,
          denoise: null,
          sharpen: false,
        },
      });
    } else {
      setExportSettings({ action: newAction });
    }
  };

  const hint =
    action === 'check'
      ? S.output.hint.check
      : action === 'enhance'
      ? S.output.hint.enhance
      : S.output.hint.optimize;

  return (
    <div className="flex flex-col gap-2">
      <LabelCaps>{S.output.action}</LabelCaps>
      <div
        role="group"
        className="grid grid-cols-3 p-[3px] rounded-[10px] bg-raised gap-1"
      >
        <button
          type="button"
          aria-pressed={action === 'check'}
          onClick={() => handleActionChange('check')}
          className={`h-[34px] rounded-[8px] text-[12px] font-medium transition-colors cursor-pointer select-none focus-visible:outline-2 focus-visible:outline-ivory focus-visible:outline-offset-2 ${
            action === 'check'
              ? 'bg-seg-on text-text'
              : 'bg-transparent text-text-muted hover:text-text'
          }`}
        >
          {S.output.check}
        </button>
        <button
          type="button"
          aria-pressed={action === 'optimize'}
          onClick={() => handleActionChange('optimize')}
          className={`h-[34px] rounded-[8px] text-[12px] font-medium transition-colors cursor-pointer select-none focus-visible:outline-2 focus-visible:outline-ivory focus-visible:outline-offset-2 ${
            action === 'optimize'
              ? 'bg-seg-on text-text'
              : 'bg-transparent text-text-muted hover:text-text'
          }`}
        >
          {S.output.optimize}
        </button>
        <button
          type="button"
          aria-pressed={action === 'enhance'}
          onClick={() => handleActionChange('enhance')}
          className={`h-[34px] rounded-[8px] text-[12px] font-medium transition-colors cursor-pointer select-none focus-visible:outline-2 focus-visible:outline-ivory focus-visible:outline-offset-2 ${
            action === 'enhance'
              ? 'bg-seg-on text-text'
              : 'bg-transparent text-text-muted hover:text-text'
          }`}
        >
          {S.output.enhance}
        </button>
      </div>
      <p className="text-[12px] text-text-muted m-0">{hint}</p>
    </div>
  );
};
