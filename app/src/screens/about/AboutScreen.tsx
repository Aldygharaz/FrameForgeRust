import type { FC } from 'react';
import { useStore } from '../../store';
import { S } from '../../strings';
import { LabelCaps } from '../../components/ui/LabelCaps';

export const AboutScreen: FC = () => {
  const { tools } = useStore();

  return (
    <div className="flex flex-1 min-w-0 h-full overflow-hidden bg-canvas p-8">
      <div className="flex flex-col gap-6 w-full max-w-2xl">
        <div className="flex items-center gap-4 pb-4 border-b border-hairline">
          <div className="w-12 h-12 rounded-card bg-raised flex items-center justify-center text-gold" aria-hidden="true">
            <svg width="24" height="24" viewBox="0 0 24 24" role="img" aria-label={S.empty.brand}>
              <path
                d="M3 8V3h5M16 3h5v5M21 16v5h-5M8 21H3v-5"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.6"
                strokeLinecap="round"
              />
              <rect x="9" y="9" width="6" height="6" rx="1" fill="currentColor" />
            </svg>
          </div>
          <div>
            <h1 className="m-0 font-display text-[26px] font-normal text-text">
              {S.empty.brand}
            </h1>
            <p className="m-0 text-[13px] text-text-muted">v0.1.0 (Phase 1)</p>
          </div>
        </div>

        <p className="text-[14px] text-text-soft leading-relaxed">{S.about.tagline}</p>
        <p className="text-[13px] text-text-muted leading-relaxed">{S.about.localOnly}</p>

        <div className="p-4 rounded-card bg-raised flex flex-col gap-3 border border-hairline mt-4">
          <LabelCaps>{S.about.componentsHeader}</LabelCaps>
          <div className="flex items-center justify-between text-[13px] border-b border-hairline pb-2">
            <span className="text-text-muted">{S.about.tauriLabel}</span>
            <span className="font-mono text-[12px] text-text">v2.12</span>
          </div>
          <div className="flex items-center justify-between text-[13px] border-b border-hairline pb-2">
            <span className="text-text-muted">{S.about.ffmpegEngine}</span>
            <span className="font-mono text-[12px] text-text">
              {tools?.ffmpeg?.version || 'External GPL build'}
            </span>
          </div>
          <div className="flex items-center justify-between text-[13px]">
            <span className="text-text-muted">{S.about.frontendLabel}</span>
            <span className="font-mono text-[12px] text-text">React 19 + Tailwind CSS</span>
          </div>
        </div>
      </div>
    </div>
  );
};
