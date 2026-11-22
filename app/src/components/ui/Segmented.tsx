import type { ReactNode } from 'react';

export interface SegmentOption<T extends string> {
  value: T;
  label: ReactNode;
  ariaLabel?: string;
}

interface SegmentedProps<T extends string> {
  options: SegmentOption<T>[];
  value: T;
  onChange: (value: T) => void;
  className?: string;
  size?: 'sm' | 'md';
}

export function Segmented<T extends string>({
  options,
  value,
  onChange,
  className = '',
  size = 'md',
}: SegmentedProps<T>) {
  const isSm = size === 'sm';
  const trackClasses = isSm
    ? 'p-[3px] rounded-[9px] bg-raised'
    : 'p-1 rounded-[10px] bg-raised';
  const itemHeight = isSm ? 'h-[26px] text-[12px]' : 'h-8 text-[13px]';
  const itemRadius = isSm ? 'rounded-[7px]' : 'rounded-seg';

  return (
    <div
      role="group"
      className={`inline-flex items-center gap-1 ${trackClasses} ${className}`}
    >
      {options.map((opt) => {
        const isSelected = opt.value === value;
        return (
          <button
            key={opt.value}
            type="button"
            aria-pressed={isSelected}
            aria-label={opt.ariaLabel}
            onClick={() => onChange(opt.value)}
            className={`px-3 ${itemHeight} ${itemRadius} font-medium transition-colors duration-140 cursor-pointer select-none focus-visible:outline-2 focus-visible:outline-ivory focus-visible:outline-offset-2 ${
              isSelected
                ? 'bg-seg-on text-text shadow-sm'
                : 'bg-transparent text-text-muted hover:text-text'
            }`}
          >
            {opt.label}
          </button>
        );
      })}
    </div>
  );
}
