import type { FC } from 'react';
import { S } from '../../strings';
import { LabelCaps } from '../../components/ui/LabelCaps';

export const ProfilesScreen: FC = () => {
  return (
    <div className="flex flex-1 min-w-0 h-full overflow-hidden bg-canvas p-8">
      <div className="flex flex-col gap-6 w-full max-w-4xl">
        <div className="flex items-center justify-between pb-4 border-b border-hairline">
          <div>
            <LabelCaps>{S.nav.profiles}</LabelCaps>
            <h1 className="m-0 mt-1 font-display text-[26px] font-normal text-text">
              Platform Profiles
            </h1>
          </div>
        </div>
        <div className="py-12 text-center text-text-muted text-[14px]">
          Profiles will be loaded and managed here in Phase 3.
        </div>
      </div>
    </div>
  );
};
