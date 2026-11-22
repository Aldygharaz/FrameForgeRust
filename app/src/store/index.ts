import { create } from 'zustand';
import type { ToolsStatus } from '../types/ToolsStatus';

export type Screen = 'check' | 'queue' | 'profiles' | 'settings' | 'about';

export interface StoreState {
  screen: Screen;
  tools: ToolsStatus | null;
  setScreen: (screen: Screen) => void;
  setTools: (tools: ToolsStatus | null) => void;
}

export const useStore = create<StoreState>((set) => ({
  screen: 'check',
  tools: null,
  setScreen: (screen) => set({ screen }),
  setTools: (tools) => set({ tools }),
}));
