import type { FC, ReactNode, ButtonHTMLAttributes } from 'react';

export type ButtonVariant = 'primary' | 'secondary' | 'outline' | 'ghost';

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  icon?: ReactNode;
  kbd?: ReactNode;
}

export const Button: FC<ButtonProps> = ({
  children,
  variant = 'primary',
  icon,
  kbd,
  className = '',
  disabled,
  ...props
}) => {
  const baseClasses =
    'inline-flex items-center justify-center gap-2 cursor-pointer transition-colors duration-140 disabled:cursor-not-allowed select-none focus-visible:outline-2 focus-visible:outline-ivory focus-visible:outline-offset-2';

  const variantClasses = {
    primary:
      'h-12 px-[22px] rounded-card bg-ivory text-ivory-ink text-[14px] font-medium hover:brightness-[1.04] active:brightness-[0.96] disabled:bg-disabled-bg disabled:text-text-faint disabled:hover:brightness-100',
    secondary:
      'h-10 px-4 rounded-card border border-line bg-transparent text-text hover:bg-raised active:bg-raised-2 text-[13px] font-normal disabled:border-hairline disabled:text-text-faint disabled:hover:bg-transparent',
    outline:
      'h-[34px] px-3 rounded-[10px] border border-line bg-transparent text-text hover:bg-raised active:bg-raised-2 text-[12px] font-normal disabled:border-hairline disabled:text-text-faint',
    ghost:
      'h-8 px-2.5 rounded-seg bg-transparent text-text-muted hover:text-text hover:bg-raised text-[12px] font-normal disabled:text-text-faint disabled:hover:bg-transparent',
  }[variant];

  return (
    <button
      className={`${baseClasses} ${variantClasses} ${className}`}
      disabled={disabled}
      {...props}
    >
      {icon && <span className="inline-flex shrink-0">{icon}</span>}
      <span>{children}</span>
      {kbd && <span className="ml-1 inline-flex shrink-0">{kbd}</span>}
    </button>
  );
};
