import { useState, useEffect } from 'react';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { useStore } from '../store';
import { Rail } from './Rail';
import { CheckScreen } from '../screens/check/CheckScreen';
import { QueueScreen } from '../screens/queue/QueueScreen';
import { ProfilesScreen } from '../screens/profiles/ProfilesScreen';
import { SettingsScreen } from '../screens/settings/SettingsScreen';
import { AboutScreen } from '../screens/about/AboutScreen';

export const Shell: React.FC = () => {
  const { screen } = useStore();
  const [isDragOver, setIsDragOver] = useState(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;

    const setup = async () => {
      try {
        const webview = getCurrentWebview();
        unlisten = await webview.onDragDropEvent((event) => {
          const type = event.payload.type;
          if (type === 'enter' || type === 'over') {
            setIsDragOver(true);
          } else if (type === 'leave' || type === 'drop') {
            setIsDragOver(false);
          }
        });
      } catch (err) {
        // Not in Tauri environment (e.g. dev browser)
        console.warn('Drag drop event listener could not be registered:', err);
      }
    };

    setup();

    return () => {
      if (unlisten) {
        unlisten();
      }
    };
  }, []);

  return (
    <div className="flex h-full w-full bg-bg text-text select-none overflow-hidden">
      <Rail />
      <div className="flex min-w-0 flex-1 overflow-hidden rounded-l-canvas border-l border-hairline bg-canvas">
        {screen === 'check' && <CheckScreen isDragOver={isDragOver} />}
        {screen === 'queue' && <QueueScreen />}
        {screen === 'profiles' && <ProfilesScreen />}
        {screen === 'settings' && <SettingsScreen />}
        {screen === 'about' && <AboutScreen />}
      </div>
    </div>
  );
};
