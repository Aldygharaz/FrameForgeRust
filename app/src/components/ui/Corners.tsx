import type { FC } from 'react';

interface CornersProps {
  size?: 'lg' | 'sm';
  inset?: number;
  highlight?: boolean;
}

export const Corners: FC<CornersProps> = ({
  size = 'lg',
  inset = 22,
  highlight = false,
}) => {
  const isLg = size === 'lg';
  const boxSize = isLg ? 'w-7 h-7' : 'w-3.5 h-3.5';
  const strokeClass = highlight ? 'border-ivory' : isLg ? 'border-line-strong' : 'border-corner';
  const roundedClass = isLg ? 'rounded-tl-[6px]' : '';
  const roundedTrClass = isLg ? 'rounded-tr-[6px]' : '';
  const roundedBlClass = isLg ? 'rounded-bl-[6px]' : '';
  const roundedBrClass = isLg ? 'rounded-br-[6px]' : '';

  const insetStyle = {
    top: `${inset}px`,
    bottom: `${inset}px`,
    left: `${inset}px`,
    right: `${inset}px`,
  };

  return (
    <div className="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden="true">
      {/* Top Left */}
      <div
        className={`absolute border-t border-l ${boxSize} ${strokeClass} ${roundedClass}`}
        style={{ top: insetStyle.top, left: insetStyle.left }}
      />
      {/* Top Right */}
      <div
        className={`absolute border-t border-r ${boxSize} ${strokeClass} ${roundedTrClass}`}
        style={{ top: insetStyle.top, right: insetStyle.right }}
      />
      {/* Bottom Left */}
      <div
        className={`absolute border-b border-l ${boxSize} ${strokeClass} ${roundedBlClass}`}
        style={{ bottom: insetStyle.bottom, left: insetStyle.left }}
      />
      {/* Bottom Right */}
      <div
        className={`absolute border-b border-r ${boxSize} ${strokeClass} ${roundedBrClass}`}
        style={{ bottom: insetStyle.bottom, right: insetStyle.right }}
      />
    </div>
  );
};
