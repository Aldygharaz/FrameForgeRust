import type { FC, ReactNode } from 'react';

interface LabelCapsProps {
  children: ReactNode;
  className?: string;
  as?: 'span' | 'div' | 'h2' | 'h3' | 'label';
}

export const LabelCaps: FC<LabelCapsProps> = ({
  children,
  className = '',
  as: Component = 'span',
}) => {
  return (
    <Component
      className={`label-caps ${className}`}
    >
      {children}
    </Component>
  );
};
