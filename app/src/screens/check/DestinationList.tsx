import type { FC } from 'react';
import { useStore } from '../../store';
import { S } from '../../strings';
import type { ProfileSummary } from '../../types/ProfileSummary';

interface DestinationListProps {
  fileId?: string;
}

export const DestinationList: FC<DestinationListProps> = ({ fileId }) => {
  const profiles = useStore((s) => s.profiles);
  const selectedProfileId = useStore((s) => s.selectedProfileId);
  const selectedProfileIds = useStore((s) => s.selectedProfileIds);
  const toggleSelectProfile = useStore((s) => s.toggleSelectProfile);
  const setScreen = useStore((s) => s.setScreen);
  const compatAll = useStore((s) => s.compatAll);

  const isMultiProfile = selectedProfileIds.length > 1;

  // Pinned & enabled profiles, max 5
  const pinnedProfiles = profiles
    .filter((p) => p.enabled && p.pinned)
    .slice(0, 5);

  const summaries = fileId ? compatAll[fileId] : undefined;

  const renderStatus = (profile: ProfileSummary) => {
    if (!summaries) {
      return (
        <span className="text-[12px] text-text-muted">
          {S.output.checking}
        </span>
      );
    }

    const summ = summaries.find((s) => s.profile_id === profile.id);
    if (!summ) {
      return (
        <span className="text-[12px] text-text-muted">
          {S.output.checking}
        </span>
      );
    }

    if (summ.counts.action > 0) {
      return (
        <span className="flex items-center gap-[6px] text-[12px] text-text-muted">
          <span className="w-[6px] h-[6px] rounded-full bg-action shrink-0" />
          {S.output.required(summ.counts.action)}
        </span>
      );
    }

    if (summ.counts.warning > 0) {
      return (
        <span className="flex items-center gap-[6px] text-[12px] text-text-muted">
          <span className="w-[6px] h-[6px] rounded-full bg-warn shrink-0" />
          {S.output.notes(summ.counts.warning)}
        </span>
      );
    }

    return (
      <span className="flex items-center gap-[6px] text-[12px] text-text-muted">
        <span className="w-[6px] h-[6px] rounded-full bg-pass shrink-0" />
        {S.output.ready}
      </span>
    );
  };

  return (
    <div className="flex flex-col gap-[10px]">
      {/* Header */}
      <div className="flex items-center justify-between">
        <span className="text-[11px] font-medium uppercase tracking-[0.08em] text-text-muted">
          {S.output.destination}
        </span>
        <button
          type="button"
          onClick={() => setScreen('profiles')}
          className="text-[12px] text-text-muted hover:text-ivory transition-colors cursor-pointer select-none"
        >
          {S.output.allProfiles}
        </button>
      </div>

      {/* Radio or multi-variant list */}
      <div role={isMultiProfile ? 'group' : 'radiogroup'} className="flex flex-col gap-[2px]">
        {pinnedProfiles.map((p) => {
          const isSelected = isMultiProfile
            ? selectedProfileIds.includes(p.id)
            : selectedProfileId === p.id;
          return (
            <div
              key={p.id}
              role={isMultiProfile ? 'checkbox' : 'radio'}
              aria-checked={isSelected}
              tabIndex={0}
              onClick={(e) => toggleSelectProfile(p.id, e.shiftKey)}
              onKeyDown={(e) => {
                if (e.key === ' ' || e.key === 'Enter') {
                  e.preventDefault();
                  toggleSelectProfile(p.id, e.shiftKey);
                }
              }}
              className={`flex items-center justify-between gap-[12px] p-[10px_12px] rounded-[10px] border cursor-pointer select-none transition-colors ${
                isSelected
                  ? 'bg-raised-2 border-line text-text'
                  : 'bg-transparent border-transparent hover:bg-raised text-text-muted hover:text-text'
              }`}
            >
              <div className="flex items-center gap-2.5 min-w-0">
                {isMultiProfile && (
                  <div
                    className={`w-3.5 h-3.5 rounded-[3px] border flex items-center justify-center shrink-0 transition-colors ${
                      isSelected ? 'bg-ivory border-ivory text-ivory-ink' : 'border-line bg-transparent'
                    }`}
                  >
                    {isSelected && (
                      <svg className="w-2.5 h-2.5" fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth={3}>
                        <path strokeLinecap="round" strokeLinejoin="round" d="M5 13l4 4L19 7" />
                      </svg>
                    )}
                  </div>
                )}
                <div className="flex flex-col min-w-0">
                  <span className="text-[13px] font-medium text-text truncate">
                    {p.name}
                  </span>
                  <span className="text-[12px] text-text-muted truncate mt-0.5">
                    {p.context_label}
                  </span>
                </div>
              </div>
              <div className="shrink-0">
                {renderStatus(p)}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
};