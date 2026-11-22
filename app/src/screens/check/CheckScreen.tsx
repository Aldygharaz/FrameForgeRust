import type { FC } from 'react';
import { EmptyState } from './EmptyState';

interface CheckScreenProps {
  isDragOver?: boolean;
}

export const CheckScreen: FC<CheckScreenProps> = ({ isDragOver }) => {
  return (
    <div className="flex flex-1 min-w-0 h-full overflow-hidden bg-canvas">
      <EmptyState isDragOver={isDragOver} />
    </div>
  );
};
