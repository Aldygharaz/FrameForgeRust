import type { FC } from 'react';
import { useStore } from '../../store';
import { S } from '../../strings';
import { LabelCaps } from '../../components/ui/LabelCaps';
import { Button } from '../../components/ui/Button';
import { api } from '../../lib/tauri';
import { JobRow } from './JobRow';
import { JobDetail } from './JobDetail';

export const QueueScreen: FC = () => {
  const setScreen = useStore((s) => s.setScreen);
  const jobs = useStore((s) => s.jobs);
  const jobOrder = useStore((s) => s.jobOrder);
  const selectedJobId = useStore((s) => s.selectedJobId);
  const selectJob = useStore((s) => s.selectJob);
  const removeJobState = useStore((s) => s.removeJobState);
  const clearFinishedJobs = useStore((s) => s.clearFinishedJobs);
  const upsertJob = useStore((s) => s.upsertJob);

  const jobList = jobOrder.map((id) => jobs[id]).filter(Boolean);

  const waitingCount = jobList.filter((j) => j.state === 'queued').length;
  const runningCount = jobList.filter(
    (j) => j.state === 'preparing' || j.state === 'encoding' || j.state === 'validating'
  ).length;
  const doneCount = jobList.filter(
    (j) => j.state === 'done' || j.state === 'done_with_warnings'
  ).length;
  const failedCount = jobList.filter((j) => j.state === 'failed').length;
  const finishedCount = jobList.filter(
    (j) =>
      j.state === 'done' ||
      j.state === 'done_with_warnings' ||
      j.state === 'failed' ||
      j.state === 'cancelled'
  ).length;

  // Headline
  const headline =
    runningCount > 0
      ? S.queue.running(runningCount)
      : jobList.length === 0
      ? S.queue.emptyTitle
      : S.queue.allDone;

  // Selected job for detail view
  // Default: selectedJobId, or most recently finished job, or null
  const selectedJob =
    selectedJobId && jobs[selectedJobId]
      ? jobs[selectedJobId]
      : jobList.find(
          (j) =>
            j.state === 'done' ||
            j.state === 'done_with_warnings' ||
            j.state === 'failed'
        ) ?? null;

  const handleClearFinished = async () => {
    try {
      await api.clearFinished();
      clearFinishedJobs();
    } catch (err) {
      console.warn('Failed to clear finished jobs:', err);
    }
  };

  const handleCancelJob = async (id: string) => {
    try {
      await api.cancelJob(id);
    } catch (err) {
      console.warn('Failed to cancel job:', err);
    }
  };

  const handleRetryJob = async (id: string) => {
    try {
      const newJob = await api.retryJob(id);
      upsertJob(newJob);
    } catch (err) {
      console.warn('Failed to retry job:', err);
    }
  };

  const handleRemoveJob = async (id: string) => {
    try {
      await api.removeJob(id);
      removeJobState(id);
    } catch (err) {
      console.warn('Failed to remove job:', err);
    }
  };

  return (
    <div className="flex flex-1 min-w-0 h-full overflow-hidden bg-canvas">
      {/* Left Column: Job List */}
      <div className="flex-[999] min-w-[560px] h-full overflow-y-auto p-[28px_36px] flex flex-col gap-[28px]">
        {/* Header */}
        <div className="flex items-end justify-between">
          <div className="flex flex-col gap-1">
            <LabelCaps>{S.queue.title}</LabelCaps>
            <h1 className="font-display text-[26px] font-normal text-text m-0">
              {headline}
            </h1>
          </div>

          <div className="flex items-center gap-6">
            {/* Counters */}
            <div className="flex items-baseline gap-5">
              <div className="flex items-baseline gap-1.5">
                <span className="font-display text-[22px] font-light text-text">
                  {waitingCount}
                </span>
                <span className="text-[12px] text-text-muted">{S.queue.waiting}</span>
              </div>
              <div className="flex items-baseline gap-1.5">
                <span className="font-display text-[22px] font-light text-text">
                  {doneCount}
                </span>
                <span className="text-[12px] text-text-muted">{S.queue.done}</span>
              </div>
              <div className="flex items-baseline gap-1.5">
                <span
                  className={`font-display text-[22px] font-light ${
                    failedCount > 0 ? 'text-action' : 'text-text'
                  }`}
                >
                  {failedCount}
                </span>
                <span className="text-[12px] text-text-muted">{S.queue.failed}</span>
              </div>
            </div>

            {/* Clear finished button */}
            <button
              type="button"
              onClick={handleClearFinished}
              disabled={finishedCount === 0}
              className="h-[34px] px-3 rounded-[10px] border border-line text-[12px] text-text hover:bg-raised disabled:border-hairline disabled:text-text-faint disabled:hover:bg-transparent cursor-pointer disabled:cursor-not-allowed select-none transition-colors"
            >
              {S.queue.clear}
            </button>
          </div>
        </div>

        {/* List Content */}
        {jobList.length === 0 ? (
          <div className="flex flex-col items-center justify-center py-24 gap-3 text-center">
            <p className="text-[14px] text-text-muted">{S.queue.emptyBody}</p>
            <Button variant="outline" onClick={() => setScreen('check')}>
              {S.queue.goCheck}
            </Button>
          </div>
        ) : (
          <div className="flex flex-col">
            {jobList.map((job) => (
              <JobRow
                key={job.id}
                job={job}
                isSelected={selectedJob?.id === job.id}
                onSelect={() => selectJob(job.id)}
                onCancel={() => handleCancelJob(job.id)}
                onRetry={() => handleRetryJob(job.id)}
                onRemove={() => handleRemoveJob(job.id)}
              />
            ))}
          </div>
        )}
      </div>

      {/* Right Column: Detail Panel */}
      <aside className="w-[400px] shrink-0 border-l border-line p-[28px_28px_24px] flex flex-col overflow-y-auto">
        <JobDetail job={selectedJob} />
      </aside>
    </div>
  );
};
