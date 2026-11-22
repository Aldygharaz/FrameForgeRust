import type { FC } from 'react';
import { useStore } from '../../store';
import { S } from '../../strings';
import { LabelCaps } from '../../components/ui/LabelCaps';
import { Button } from '../../components/ui/Button';

export const QueueScreen: FC = () => {
  const { setScreen } = useStore();

  return (
    <div className="flex flex-1 min-w-0 h-full overflow-hidden bg-canvas p-8">
      <div className="flex flex-col gap-6 w-full max-w-4xl">
        <div className="flex items-center justify-between pb-4 border-b border-hairline">
          <div>
            <LabelCaps>{S.queue.title}</LabelCaps>
            <h1 className="m-0 mt-1 font-display text-[26px] font-normal text-text">
              {S.queue.emptyTitle}
            </h1>
          </div>
        </div>

        <div className="flex flex-col items-center justify-center py-24 gap-3 text-center">
          <p className="text-[14px] text-text-muted">{S.queue.emptyBody}</p>
          <Button variant="outline" onClick={() => setScreen('check')}>
            {S.queue.goCheck}
          </Button>
        </div>
      </div>
    </div>
  );
};
