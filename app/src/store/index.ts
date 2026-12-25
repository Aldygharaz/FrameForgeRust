import { create } from 'zustand';
import type { FileEntry } from '../types/FileEntry';
import type { ToolsStatus } from '../types/ToolsStatus';
import type { ProfileSummary } from '../types/ProfileSummary';
import type { CompatSummary } from '../types/CompatSummary';
import type { CompatReport } from '../types/CompatReport';
import type { ExportSettings } from '../types/ExportSettings';
import type { PlanSummary } from '../types/PlanSummary';
import type { Job } from '../types/Job';
import type { AppSettings } from '../types/AppSettings';
import type { PreviewResult } from '../types/PreviewResult';
import type { BatchPlanResult } from '../types/BatchPlanResult';

export type Screen = 'check' | 'queue' | 'profiles' | 'settings' | 'about';
export type CheckTab = 'summary' | 'specs';
export type ZoomMode = 'fit' | '100';

export const defaultExportSettings: ExportSettings = {
  profile_id: '',
  action: 'optimize',
  canvas: { type: 'keep' },
  fit: 'fit',
  enhance: null,
  quality: { mode: 'balanced' },
  video_codec: 'h264',
  force_cfr: false,
  deinterlace: null,
  audio: { mode: 'auto' },
  output_dir: null,
  encoder: { mode: 'auto' },
  resolution: 'auto',
};

export interface StoreState {
  screen: Screen;
  tools: ToolsStatus | null;
  files: Record<string, FileEntry>;
  fileOrder: string[];
  selectedFileId: string | null;
  selectedFileIds: string[];
  activeTab: CheckTab;
  zoomMode: ZoomMode;

  // Profiles & Compat state
  profiles: ProfileSummary[];
  selectedProfileId: string | null;
  selectedProfileIds: string[];
  compatAll: Record<string, CompatSummary[]>; // file_id -> summaries
  compat: Record<string, CompatReport>; // `${file_id}:${profile_id}` -> report

  // Export & Plan
  exportSettings: ExportSettings;
  planSummary: PlanSummary | null;
  batchPlanResult: BatchPlanResult | null;
  appSettings: AppSettings | null;

  // Previews & Viewer
  previews: Record<string, PreviewResult>;
  previewProgress: Record<string, { done: number; total: number } | null>;
  viewerSampleIndex: number;
  viewerSplit: number;
  activeFullResFrame: string | null;

  // Jobs / Queue
  jobs: Record<string, Job>;
  jobOrder: string[];
  selectedJobId: string | null;

  // Toast
  toast: { text: string; action?: { label: string; onClick: () => void } } | null;

  setScreen: (screen: Screen) => void;
  setTools: (tools: ToolsStatus | null) => void;
  setFiles: (files: FileEntry[]) => void;
  upsertFile: (file: FileEntry) => void;
  removeFile: (id: string) => void;
  selectFile: (id: string | null) => void;
  toggleSelectFile: (id: string, isCtrl: boolean, isShift: boolean) => void;
  setActiveTab: (tab: CheckTab) => void;
  setZoomMode: (mode: ZoomMode) => void;

  setProfiles: (profiles: ProfileSummary[]) => void;
  setSelectedProfileId: (id: string | null) => void;
  toggleSelectProfile: (id: string, isShift: boolean) => void;
  setCompatAll: (fileId: string, summaries: CompatSummary[]) => void;
  setCompatReport: (fileId: string, profileId: string, report: CompatReport) => void;

  setExportSettings: (partial: Partial<ExportSettings>) => void;
  setPlanSummary: (plan: PlanSummary | null) => void;
  setBatchPlanResult: (res: BatchPlanResult | null) => void;
  setAppSettings: (settings: AppSettings) => void;

  setPreviewResult: (fileId: string, result: PreviewResult) => void;
  setPreviewProgress: (fileId: string, progress: { done: number; total: number } | null) => void;
  setViewerSampleIndex: (idx: number) => void;
  setViewerSplit: (split: number) => void;
  setActiveFullResFrame: (path: string | null) => void;

  setJobs: (jobs: Job[]) => void;
  upsertJob: (job: Job) => void;
  removeJobState: (id: string) => void;
  clearFinishedJobs: () => void;
  selectJob: (id: string | null) => void;

  showToast: (text: string, action?: { label: string; onClick: () => void }) => void;
  hideToast: () => void;
}

export const useStore = create<StoreState>((set) => ({
  screen: 'check',
  tools: null,
  files: {},
  fileOrder: [],
  selectedFileId: null,
  selectedFileIds: [],
  activeTab: 'summary',
  zoomMode: 'fit',

  profiles: [],
  selectedProfileId: null,
  selectedProfileIds: [],
  compatAll: {},
  compat: {},

  exportSettings: defaultExportSettings,
  planSummary: null,
  batchPlanResult: null,
  appSettings: null,

  previews: {},
  previewProgress: {},
  viewerSampleIndex: 0,
  viewerSplit: 0.5,
  activeFullResFrame: null,

  jobs: {},
  jobOrder: [],
  selectedJobId: null,

  toast: null,

  setScreen: (screen) => set({ screen }),
  setTools: (tools) => set({ tools }),

  setFiles: (files) => {
    const fileMap: Record<string, FileEntry> = {};
    const order: string[] = [];
    for (const f of files) {
      fileMap[f.id] = f;
      order.push(f.id);
    }
    set((state) => {
      const selected = state.selectedFileId && fileMap[state.selectedFileId] ? state.selectedFileId : order[0] ?? null;
      return {
        files: fileMap,
        fileOrder: order,
        selectedFileId: selected,
        selectedFileIds: selected ? [selected] : [],
      };
    });
  },

  upsertFile: (file) =>
    set((state) => {
      const exists = !!state.files[file.id];
      const newOrder = exists ? state.fileOrder : [...state.fileOrder, file.id];
      const newSelected = state.selectedFileId ?? file.id;
      const newSelectedIds = state.selectedFileIds.length > 0 ? state.selectedFileIds : [newSelected];
      const initialAction = (!exists && state.appSettings?.default_action)
        ? state.appSettings.default_action
        : state.exportSettings.action;
      return {
        files: { ...state.files, [file.id]: file },
        fileOrder: newOrder,
        selectedFileId: newSelected,
        selectedFileIds: newSelectedIds,
        exportSettings: {
          ...state.exportSettings,
          action: initialAction,
        },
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
      const newSelectedIds = state.selectedFileIds.filter((fId) => fId !== id);
      return {
        files: remaining,
        fileOrder: newOrder,
        selectedFileId: newSelected,
        selectedFileIds: newSelectedIds.length > 0 ? newSelectedIds : (newSelected ? [newSelected] : []),
      };
    }),

  selectFile: (selectedFileId) =>
    set({
      selectedFileId,
      selectedFileIds: selectedFileId ? [selectedFileId] : [],
    }),

  toggleSelectFile: (id, isCtrl, isShift) =>
    set((state) => {
      if (isShift && state.selectedFileId) {
        const idxA = state.fileOrder.indexOf(state.selectedFileId);
        const idxB = state.fileOrder.indexOf(id);
        if (idxA !== -1 && idxB !== -1) {
          const start = Math.min(idxA, idxB);
          const end = Math.max(idxA, idxB);
          const range = state.fileOrder.slice(start, end + 1);
          return {
            selectedFileIds: Array.from(new Set([...state.selectedFileIds, ...range])),
            selectedFileId: id,
          };
        }
      }
      if (isCtrl) {
        const already = state.selectedFileIds.includes(id);
        let next: string[];
        if (already) {
          next = state.selectedFileIds.filter((x) => x !== id);
        } else {
          next = [...state.selectedFileIds, id];
        }
        return {
          selectedFileIds: next,
          selectedFileId: next[0] ?? null,
        };
      }
      return {
        selectedFileIds: [id],
        selectedFileId: id,
      };
    }),

  setActiveTab: (activeTab) => set({ activeTab }),
  setZoomMode: (zoomMode) => set({ zoomMode }),

  setProfiles: (profiles) =>
    set((state) => {
      const pinned = profiles.filter((p) => p.enabled && p.pinned);
      const defaultId = state.selectedProfileId ?? pinned[0]?.id ?? profiles[0]?.id ?? null;
      return {
        profiles,
        // Rules may have changed; reports are fetched again when shown.
        compat: {},
        selectedProfileId: defaultId,
        selectedProfileIds: defaultId ? [defaultId] : [],
        exportSettings: {
          ...state.exportSettings,
          profile_id: state.exportSettings.profile_id || (defaultId ?? ''),
        },
      };
    }),

  setSelectedProfileId: (selectedProfileId) =>
    set((state) => ({
      selectedProfileId,
      selectedProfileIds: selectedProfileId ? [selectedProfileId] : [],
      exportSettings: {
        ...state.exportSettings,
        profile_id: selectedProfileId ?? state.exportSettings.profile_id,
      },
    })),

  toggleSelectProfile: (id, isShift) =>
    set((state) => {
      if (isShift) {
        const already = state.selectedProfileIds.includes(id);
        let next = already
          ? state.selectedProfileIds.filter((x) => x !== id)
          : [...state.selectedProfileIds, id];
        if (next.length === 0) {
          next = [id];
        }
        return {
          selectedProfileIds: next,
          selectedProfileId: next[0] ?? id,
          exportSettings: {
            ...state.exportSettings,
            profile_id: next[0] ?? id,
          },
        };
      }
      return {
        selectedProfileIds: [id],
        selectedProfileId: id,
        exportSettings: {
          ...state.exportSettings,
          profile_id: id,
        },
      };
    }),

  setCompatAll: (fileId, summaries) =>
    set((state) => ({
      compatAll: { ...state.compatAll, [fileId]: summaries },
      // New results: drop this file's cached reports so they are fetched again.
      compat: Object.fromEntries(
        Object.entries(state.compat).filter(([key]) => !key.startsWith(`${fileId}:`))
      ),
    })),

  setCompatReport: (fileId, profileId, report) =>
    set((state) => ({
      compat: { ...state.compat, [`${fileId}:${profileId}`]: report },
    })),

  setExportSettings: (partial) =>
    set((state) => ({
      exportSettings: { ...state.exportSettings, ...partial },
    })),

  setPlanSummary: (planSummary) => set({ planSummary }),
  setBatchPlanResult: (batchPlanResult) => set({ batchPlanResult }),

  setAppSettings: (appSettings) => set({ appSettings }),

  setPreviewResult: (fileId, result) =>
    set((state) => ({
      previews: { ...state.previews, [fileId]: result },
      previewProgress: { ...state.previewProgress, [fileId]: null },
    })),

  setPreviewProgress: (fileId, progress) =>
    set((state) => ({
      previewProgress: { ...state.previewProgress, [fileId]: progress },
    })),

  setViewerSampleIndex: (viewerSampleIndex) =>
    set({ viewerSampleIndex, activeFullResFrame: null }),

  setViewerSplit: (viewerSplit) => set({ viewerSplit }),

  setActiveFullResFrame: (activeFullResFrame) => set({ activeFullResFrame }),

  setJobs: (jobs) => {
    const jobMap: Record<string, Job> = {};
    const order: string[] = [];
    for (const j of jobs) {
      jobMap[j.id] = j;
      order.push(j.id);
    }
    set((state) => {
      const selected = state.selectedJobId && jobMap[state.selectedJobId] ? state.selectedJobId : order[0] ?? null;
      return {
        jobs: jobMap,
        jobOrder: order,
        selectedJobId: selected,
      };
    });
  },

  upsertJob: (job) =>
    set((state) => {
      const exists = !!state.jobs[job.id];
      const newOrder = exists ? state.jobOrder : [job.id, ...state.jobOrder];
      const newSelected = state.selectedJobId ?? job.id;
      return {
        jobs: { ...state.jobs, [job.id]: job },
        jobOrder: newOrder,
        selectedJobId: newSelected,
      };
    }),

  removeJobState: (id) =>
    set((state) => {
      const { [id]: _, ...remaining } = state.jobs;
      const newOrder = state.jobOrder.filter((jId) => jId !== id);
      let newSelected = state.selectedJobId;
      if (newSelected === id) {
        newSelected = newOrder[0] ?? null;
      }
      return {
        jobs: remaining,
        jobOrder: newOrder,
        selectedJobId: newSelected,
      };
    }),

  clearFinishedJobs: () =>
    set((state) => {
      const remaining: Record<string, Job> = {};
      const newOrder: string[] = [];
      for (const id of state.jobOrder) {
        const j = state.jobs[id];
        if (j && j.state !== 'done' && j.state !== 'done_with_warnings' && j.state !== 'failed' && j.state !== 'cancelled') {
          remaining[id] = j;
          newOrder.push(id);
        }
      }
      return {
        jobs: remaining,
        jobOrder: newOrder,
        selectedJobId: state.selectedJobId && remaining[state.selectedJobId] ? state.selectedJobId : newOrder[0] ?? null,
      };
    }),

  selectJob: (selectedJobId) => set({ selectedJobId }),

  showToast: (text, action) => set({ toast: { text, action } }),
  hideToast: () => set({ toast: null }),
}));
