import type { FC, ReactNode } from 'react';
import { List, Layers, Sliders, Info } from 'lucide-react';
import { useStore, Screen } from '../store';
import { S } from '../strings';

export const Rail: FC = () => {
  const screen = useStore((s) => s.screen);
  const setScreen = useStore((s) => s.setScreen);
  const jobs = useStore((s) => s.jobs);

  const hasRunningJobs = Object.values(jobs).some(
    (j) => j.state === 'preparing' || j.state === 'encoding' || j.state === 'validating'
  );

  const navItems: { id: Screen; label: string; icon: ReactNode; hasBadge?: boolean }[] = [
    {
      id: 'check',
      label: S.nav.check,
      icon: (
        <svg
          width="18"
          height="18"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
          strokeLinecap="round"
          strokeLinejoin="round"
          aria-hidden="true"
        >
          <path d="M3 7V5a2 2 0 0 1 2-2h2" />
          <path d="M17 3h2a2 2 0 0 1 2 2v2" />
          <path d="M21 17v2a2 2 0 0 1-2 2h-2" />
          <path d="M7 21H5a2 2 0 0 1-2-2v-2" />
          <circle cx="12" cy="12" r="3" />
        </svg>
      ),
    },
    {
      id: 'queue',
      label: S.nav.queue,
      icon: <List size={18} strokeWidth={1.6} />,
      hasBadge: hasRunningJobs,
    },
    {
      id: 'profiles',
      label: S.nav.profiles,
      icon: <Layers size={18} strokeWidth={1.6} />,
    },
  ];

  const bottomItems: { id: Screen; label: string; icon: ReactNode }[] = [
    {
      id: 'settings',
      label: S.nav.settings,
      icon: <Sliders size={18} strokeWidth={1.6} />,
    },
    {
      id: 'about',
      label: S.nav.about,
      icon: <Info size={18} strokeWidth={1.6} />,
    },
  ];

  return (
    <nav
      aria-label="Main navigation"
      className="w-16 shrink-0 flex flex-col items-center py-5 pb-4 gap-1.5 select-none bg-bg"
    >
      {/* Brand mark */}
      <div className="w-9 h-9 flex items-center justify-center mb-[22px] text-gold" aria-hidden="true">
        <svg width="20" height="20" viewBox="0 0 24 24" role="img" aria-label={S.empty.brand}>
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

      {/* Main navigation items */}
      {navItems.map((item) => {
        const isActive = screen === item.id;
        return (
          <button
            key={item.id}
            type="button"
            title={item.label}
            aria-label={item.label}
            aria-current={isActive ? 'page' : undefined}
            onClick={() => setScreen(item.id)}
            className={`relative w-11 h-11 rounded-[12px] flex items-center justify-center cursor-pointer transition-colors duration-140 focus-visible:outline-2 focus-visible:outline-ivory focus-visible:outline-offset-2 ${
              isActive
                ? 'bg-raised-2 text-ivory'
                : 'bg-transparent text-text-faint hover:bg-raised hover:text-text'
            }`}
          >
            {item.icon}
            {item.hasBadge && (
              <span
                className="absolute top-[9px] right-[9px] w-1.5 h-1.5 rounded-full bg-gold"
                aria-hidden="true"
              />
            )}
          </button>
        );
      })}

      <div className="flex-1" />

      {/* Bottom navigation items */}
      {bottomItems.map((item) => {
        const isActive = screen === item.id;
        return (
          <button
            key={item.id}
            type="button"
            title={item.label}
            aria-label={item.label}
            aria-current={isActive ? 'page' : undefined}
            onClick={() => setScreen(item.id)}
            className={`w-11 h-11 rounded-[12px] flex items-center justify-center cursor-pointer transition-colors duration-140 focus-visible:outline-2 focus-visible:outline-ivory focus-visible:outline-offset-2 ${
              isActive
                ? 'bg-raised-2 text-ivory'
                : 'bg-transparent text-text-faint hover:bg-raised hover:text-text'
            }`}
          >
            {item.icon}
          </button>
        );
      })}
    </nav>
  );
};
