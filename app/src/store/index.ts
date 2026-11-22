import { create } from 'zustand';
import type { FileEntry } from '../types/FileEntry';
import type { ToolsStatus } from '../types/ToolsStatus';

export type Screen = 'check' | 'queue' | 'profiles' | 'settings' | 'about';
export type CheckTab = 'summary' | 'specs';
export type ZoomMode = 'fit' | '100';

export interface StoreState {
  screen: Screen;
  tools: ToolsStatus | null;
  files: Record<string, FileEntry>;
  fileOrder: string[];
  selectedFileId: string | null;
  activeTab: CheckTab;
  zoomMode: ZoomMode;

  setScreen: (screen: Screen) => void;
  setTools: (tools: ToolsStatus | null) => void;
  setFiles: (files: FileEntry[]) => void;
  upsertFile: (file: FileEntry) => void;
  removeFile: (id: string) => void;
  selectFile: (id: string | null) => void;
  setActiveTab: (tab: CheckTab) => void;
  setZoomMode: (mode: ZoomMode) => void;
}

export const useStore = create<StoreState>((set) => ({
  screen: 'check',
  tools: null,
  files: {},
  fileOrder: [],
  selectedFileId: null,
  activeTab: 'specs',
  zoomMode: 'fit',

  setScreen: (screen) => set({ screen }),
  setTools: (tools) => set({ tools }),

  setFiles: (files) => {
    const fileMap: Record<string, FileEntry> = {};
    const order: string[] = [];
    for (const f of files) {
      fileMap[f.id] = f;
      order.push(f.id);
    }
    set((state) => ({
      files: fileMap,
      fileOrder: order,
      selectedFileId: state.selectedFileId && fileMap[state.selectedFileId] ? state.selectedFileId : order[0] ?? null,
    }));
  },

  upsertFile: (file) =>
    set((state) => {
      const exists = !!state.files[file.id];
      const newOrder = exists ? state.fileOrder : [...state.fileOrder, file.id];
      const newSelected = state.selectedFileId ?? file.id;
      return {
        files: { ...state.files, [file.id]: file },
        fileOrder: newOrder,
        selectedFileId: newSelected,
      };
    }),

  removeFile: (id) =>
    set((state) => {
      const { [id]: _, ...remaining } = state.files;
      const newOrder = state.fileOrder.filter((fId) => fId !== id);
      let newSelected = state.selectedFileId;
      if (newSelected === id) {
        newSelected = newOrder[0] ?? null;
      }
      return {
        files: remaining,
        fileOrder: newOrder,
        selectedFileId: newSelected,
      };
    }),

  selectFile: (selectedFileId) => set({ selectedFileId }),
  setActiveTab: (activeTab) => set({ activeTab }),
  setZoomMode: (zoomMode) => set({ zoomMode }),
}));
