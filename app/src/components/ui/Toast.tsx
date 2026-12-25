import type { FC } from 'react';

interface ToastProps {
  text: string;
  action?: {
    label: string;
    onClick: () => void;
  };
  onDismiss?: () => void;
}

export const Toast: FC<ToastProps> = ({ text, action, onDismiss }) => {
  return (
    <div
      role="status"
      className="fixed bottom-[28px] left-1/2 -translate-x-1/2 z-50 flex items-center gap-4 rounded-[12px] bg-ivory px-4 py-3 text-ivory-ink shadow-2xl select-none"
    >
      <span className="text-[13px] font-medium">{text}</span>
      {action && (
        <button
          type="button"
          onClick={action.onClick}
          className="text-[13px] font-semibold underline underline-offset-2 hover:opacity-80 cursor-pointer"
        >
          {action.label}
        </button>
      )}
      {onDismiss && (
        <button
          type="button"
          onClick={onDismiss}
          className="ml-1 text-[13px] opacity-70 hover:opacity-100 cursor-pointer"
          aria-label="Dismiss"
        >
          ✕
        </button>
      )}
    </div>
  );
};
