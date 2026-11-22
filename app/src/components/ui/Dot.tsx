import type { FC } from 'react';

export type DotStatus = 'pass' | 'warn' | 'action' | 'faint' | 'hollow' | 'gold';

interface DotProps {
  status: DotStatus;
  size?: 'sm' | 'md';
  className?: string;
}

export const Dot: FC<DotProps> = ({ status, size = 'md', className = '' }) => {
  const sizeClass = size === 'sm' ? 'w-[5px] h-[5px]' : 'w-[6px] h-[6px]';

  const colorClass = {
    pass: 'bg-pass',
    warn: 'bg-warn',
    action: 'bg-action',
    faint: 'bg-text-faint',
    gold: 'bg-gold',
    hollow: 'bg-transparent border border-text-muted',
  }[status];

  return (
    <span
      className={`inline-block shrink-0 rounded-full ${sizeClass} ${colorClass} ${className}`}
      aria-hidden="true"
    />
  );
};
