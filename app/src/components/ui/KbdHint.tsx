import type { FC, ReactNode } from 'react';

interface KbdHintProps {
  children: ReactNode;
  className?: string;
}

export const KbdHint: FC<KbdHintProps> = ({ children, className = '' }) => {
  return (
    <kbd
      className={`inline-flex items-center justify-center rounded px-1.5 py-0.5 font-mono text-[11px] font-normal tracking-wide bg-kbd-bg text-kbd-ink select-none ${className}`}
    >
      {children}
    </kbd>
  );
};
