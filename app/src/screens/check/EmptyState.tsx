import type { FC } from 'react';
import { Lock } from 'lucide-react';
import { open } from '@tauri-apps/plugin-dialog';
import { openUrl } from '@tauri-apps/plugin-opener';
import { useStore } from '../../store';
import { S } from '../../strings';
import { Corners } from '../../components/ui/Corners';
import { Button } from '../../components/ui/Button';
import { api } from '../../lib/tauri';
import { openVideoPicker } from '../../app/useShortcuts';

interface EmptyStateProps {
  isDragOver?: boolean;
}

export const EmptyState: FC<EmptyStateProps> = ({ isDragOver = false }) => {
  const tools = useStore((s) => s.tools);
  const setTools = useStore((s) => s.setTools);
  const toolsMissing = tools ? !tools.ok : false;

  const handleChooseFfmpeg = async () => {
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: S.empty.chooseFfmpeg,
      });
      if (selected && typeof selected === 'string') {
        const status = await api.setFfmpegDir(selected);
        setTools(status);
      }
    } catch (err) {
      console.error('Failed to set FFmpeg directory:', err);
    }
  };

  const handleWhereToGet = async () => {
    try {
      await openUrl(S.settings.tools.whereToGetUrl);
    } catch (err) {
      console.error('Failed to open URL:', err);
    }
  };

  return (
    <div className="flex flex-1 flex-col items-center justify-center p-8 md:p-12 gap-11 select-none overflow-y-auto">
      {/* Drop / Hero Frame */}
      <div
        className={`relative w-full max-w-[760px] h-[400px] rounded-drop flex flex-col items-center justify-center gap-[18px] p-8 text-center transition-colors duration-140 ${
          isDragOver ? 'bg-drop-hover' : 'bg-drop'
        }`}
      >
        <Corners size="lg" inset={22} highlight={isDragOver} />

        {/* Brand Kicker */}
        <span className="text-[11px] font-normal tracking-[0.14em] uppercase text-gold">
          {S.empty.brand}
        </span>

        {/* Title */}
        <h1 className="m-0 font-display text-[44px] font-light tracking-[-0.03em] leading-[1.08] text-text">
          {toolsMissing
            ? S.empty.toolsTitle
            : isDragOver
              ? S.empty.release
              : S.empty.title}
        </h1>

        {/* Subtitle / Description */}
        <p className="m-0 max-w-[440px] text-text-muted text-[14px] leading-relaxed">
          {toolsMissing
            ? tools?.problem?.detail || tools?.problem?.message || S.files.toolsMissing
            : S.empty.body}
        </p>

        {/* Actions */}
        {toolsMissing ? (
          <div className="flex items-center gap-3.5 mt-2.5">
            <Button variant="primary" onClick={handleChooseFfmpeg}>
              {S.empty.chooseFfmpeg}
            </Button>
            <Button variant="ghost" onClick={handleWhereToGet}>
              {S.empty.whereToGet}
            </Button>
          </div>
        ) : (
          <>
            <div className="flex items-center gap-3.5 mt-2.5">
              <button
                type="button"
                onClick={openVideoPicker}
                className="h-[48px] flex items-center gap-3 px-[22px] rounded-[12px] bg-ivory text-[#121212] text-[14px] font-medium transition-colors hover:bg-ivory/90 cursor-pointer shadow-sm select-none"
              >
                <span>{S.empty.choose}</span>
                <span className="font-mono text-[11px] px-1.5 py-0.5 rounded-[5px] text-[#5B574F] bg-[#E2DCD0]">
                  Ctrl O
                </span>
              </button>
            </div>
            <p className="m-0 mt-1.5 font-mono text-[11px] tracking-[0.04em] text-text-faint">
              {S.empty.formats}
            </p>
          </>
        )}
      </div>

      {/* Steps (Hidden when tools missing) */}
      {!toolsMissing && (
        <ol className="m-0 p-0 w-full max-w-[760px] list-none grid grid-cols-1 md:grid-cols-3">
          {S.empty.steps.map(([title, desc], idx) => {
            const num = String(idx + 1).padStart(2, '0');
            const borderClass = idx > 0 ? 'border-t md:border-t-0 md:border-l border-hairline pt-4 md:pt-0' : '';
            const paddingClass =
              idx === 0
                ? 'md:pr-6'
                : idx === 1
                  ? 'md:px-6'
                  : 'md:pl-6';

            return (
              <li
                key={title}
                className={`flex flex-col gap-1.5 ${borderClass} ${paddingClass}`}
              >
                <span className="font-display text-[13px] text-gold">{num}</span>
                <span className="font-medium text-[13px] text-text">{title}</span>
                <span className="text-[12px] text-text-muted leading-relaxed">{desc}</span>
              </li>
            );
          })}
        </ol>
      )}

      {/* Footer local-only disclaimer */}
      <p className="m-0 flex items-center gap-2 text-[12px] text-text-muted">
        <Lock size={13} strokeWidth={1.6} className="text-text-muted shrink-0" aria-hidden="true" />
        <span>{S.empty.local}</span>
      </p>
    </div>
  );
};
