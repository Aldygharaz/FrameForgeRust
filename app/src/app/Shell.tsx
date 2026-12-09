import type { FC } from 'react';
import { useStore } from '../store';
import { Rail } from './Rail';
import { CheckScreen } from '../screens/check/CheckScreen';
import { QueueScreen } from '../screens/queue/QueueScreen';
import { ProfilesScreen } from '../screens/profiles/ProfilesScreen';
import { SettingsScreen } from '../screens/settings/SettingsScreen';
import { AboutScreen } from '../screens/about/AboutScreen';
import { useDragDrop } from './useDragDrop';
import { useShortcuts } from './useShortcuts';
import { isFixturesMode } from '../lib/tauri';

export const Shell: FC = () => {
  const screen = useStore((s) => s.screen);
  const { isDragging } = useDragDrop();
  useShortcuts();

  return (
    <div className="relative flex h-full w-full bg-bg text-text select-none overflow-hidden">
      <Rail />
      <div className="flex min-w-0 flex-1 overflow-hidden rounded-l-canvas border-l border-hairline bg-canvas">
        {screen === 'check' && <CheckScreen isDragOver={isDragging} />}
        {screen === 'queue' && <QueueScreen />}
        {screen === 'profiles' && <ProfilesScreen />}
        {screen === 'settings' && <SettingsScreen />}
        {screen === 'about' && <AboutScreen />}
      </div>

      {/* Fixtures Indicator Chip */}
      {isFixturesMode && (
        <div className="pointer-events-none absolute right-4 top-3 z-50 rounded-[6px] border border-warn/30 bg-raised-2 px-2 py-0.5 font-mono text-[11px] font-semibold tracking-wider text-warn shadow-sm">
          FIXTURES
        </div>
      )}
    </div>
  );
};
