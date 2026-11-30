/** Experimental snapshot observer. It is not wired to output or process ownership. */
import {
  buildAutoMasCompletionEvidence,
  type BackendStatus,
  type CompletionEvidence,
} from './autoMasCompletionEvidence.ts';

export interface BatchSnapshot {
  isRunning: boolean;
  taskRunState: {
    overallStatus: string | null;
    autoMasRunId: string | null;
    autoMasRequestedTasks: number | null;
    autoMasSubmittedTasks: number | null;
  };
}

/**
 * Feed only ordered, fresh snapshots from one owned process. The caller must
 * discard late responses: a run ID is correlation, not authentication or account identity.
 * Once an observed batch is replaced, this observer can never become valid again.
 */
export class AutoMasBatchObserver {
  private runningObserved = false;
  private matched = false;
  private invalidated = false;
  private counts: [number, number] | null = null;

  private readonly runId: string;
  private readonly instanceId: string;

  constructor(runId: string, instanceId: string) {
    this.runId = runId;
    this.instanceId = instanceId;
  }

  observe(instanceId: string, snapshot: BatchSnapshot): CompletionEvidence | null {
    if (this.invalidated || instanceId !== this.instanceId) return null;
    const state = snapshot.taskRunState;
    if (state.autoMasRunId !== this.runId) {
      if (this.matched) this.invalidated = true;
      return null;
    }
    this.matched = true;
    const requested = state.autoMasRequestedTasks;
    const submitted = state.autoMasSubmittedTasks;
    if (!Number.isInteger(requested) || !Number.isInteger(submitted) ||
        requested === null || submitted === null || requested < 1 || requested > 10000 ||
        submitted < 0 || submitted > requested || typeof snapshot.isRunning !== 'boolean') {
      this.invalidated = true;
      return null;
    }
    if (this.counts && (this.counts[0] !== requested || this.counts[1] !== submitted)) {
      this.invalidated = true;
      return null;
    }
    this.counts = [requested, submitted];
    if (snapshot.isRunning) this.runningObserved = true;
    const rawStatus = state.overallStatus;
    const backendStatus: BackendStatus = snapshot.isRunning ? 'Running' :
      rawStatus === 'Running' || rawStatus === 'Succeeded' || rawStatus === 'Failed' ? rawStatus : null;
    return buildAutoMasCompletionEvidence({
      runId: this.runId, instanceId: this.instanceId, requestedTasks: requested,
      startedTasks: submitted, submissionComplete: true, runningObserved: this.runningObserved,
      backendStatus, cancelled: false,
    });
  }
}
