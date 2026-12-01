import { Plus } from 'lucide-react';
import { useStore } from '../../store';
import { S } from '../../strings';
import { Dot } from '../../components/ui/Dot';
import { FileRow } from './FileRow';
import { openVideoPicker } from '../../app/useShortcuts';

export function FilesColumn() {
  const files = useStore((s) => s.files);
  const fileOrder = useStore((s) => s.fileOrder);
  const selectedFileId = useStore((s) => s.selectedFileId);
  const selectedFileIds = useStore((s) => s.selectedFileIds);
  const toggleSelectFile = useStore((s) => s.toggleSelectFile);
  const tools = useStore((s) => s.tools);
  const setScreen = useStore((s) => s.setScreen);

  const ffmpegReady = tools?.ffmpeg !== null && tools?.ffmpeg !== undefined;
  const rawVersion = tools?.ffmpeg?.version ?? '7.1';
  const ffmpegVersion = rawVersion.split('-')[0].replace(/^n/, '');

  return (
    <aside className="flex h-full w-[280px] shrink-0 flex-col border-r border-line bg-transparent p-[24px_14px_16px]">
      {/* Header */}
      <div className="flex items-center justify-between px-2 pb-3.5">
        <span className="text-[11px] font-semibold uppercase tracking-[0.08em] text-text-muted">
          {S.files.header(fileOrder.length)}
        </span>
        <button
          type="button"
          onClick={openVideoPicker}
          title={S.files.add}
          className="flex h-7 w-7 items-center justify-center rounded-[8px] bg-raised-2 text-text transition-colors hover:bg-seg-on cursor-pointer"
        >
          <Plus className="h-[13px] w-[13px]" />
        </button>
      </div>

      {/* File List */}
      <div className="flex-1 overflow-y-auto space-y-1 pr-1">
        {fileOrder.map((id) => {
          const file = files[id];
          if (!file) return null;
          return (
            <FileRow
              key={id}
              file={file}
              isSelected={selectedFileIds.includes(id) || (selectedFileIds.length === 0 && selectedFileId === id)}
              onSelect={toggleSelectFile}
            />
          );
        })}
      </div>

      {/* Footer */}
      <div className="mt-auto pt-3 px-2 border-t border-line">
        <button
          type="button"
          onClick={() => setScreen('settings')}
          className="flex items-center gap-2 text-[12px] transition-colors hover:text-text cursor-pointer w-full text-left"
        >
          <Dot status={ffmpegReady ? 'pass' : 'action'} size="md" />
          <span className={ffmpegReady ? 'text-text-muted' : 'text-action font-medium'}>
            {ffmpegReady ? S.files.toolsReady(ffmpegVersion) : S.files.toolsMissing}
          </span>
        </button>
        <div className="ml-3.5 mt-0.5 text-[11px] text-text-faint">
          {S.files.localOnly}
        </div>
      </div>
    </aside>
  );
}
