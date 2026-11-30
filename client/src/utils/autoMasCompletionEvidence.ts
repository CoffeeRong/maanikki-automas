/**
 * Experimental AUTO-MAS completion evidence (not yet wired to the launcher).
 * This is a protocol codec only, not account identification or proof that the
 * record came from a trusted process. Never equate process exit with success.
 */
export type CompletionStatus = 'succeeded' | 'failed' | 'cancelled' | 'unknown';
export type BackendStatus = 'Running' | 'Succeeded' | 'Failed' | null;

export interface CompletionInput {
  runId: string;
  instanceId: string;
  requestedTasks: number;
  startedTasks: number | null;
  submissionComplete: boolean;
  runningObserved: boolean;
  backendStatus: BackendStatus;
  cancelled: boolean;
}

export interface CompletionEvidence {
  protocol: 'maanikki.auto-mas.run-result';
  version: 1;
  run_id: string;
  instance_id: string;
  status: CompletionStatus;
  requested_tasks: number;
  started_tasks: number | null;
  submission_complete: boolean;
  running_observed: boolean;
  backend_status: BackendStatus;
  cancelled: boolean;
}

/** The caller must bind these observations to one fresh, owned execution. */
export function buildAutoMasCompletionEvidence(input: CompletionInput): CompletionEvidence | null {
  const { runId, instanceId, requestedTasks, startedTasks, submissionComplete,
    runningObserved, backendStatus, cancelled } = input;
  if (typeof runId !== 'string' || !/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(runId)) return null;
  if (typeof instanceId !== 'string' || !instanceId.trim() || Array.from(instanceId).length > 256) return null;
  if (!Number.isInteger(requestedTasks) || requestedTasks < 1 || requestedTasks > 10000) return null;
  if (startedTasks !== null && (!Number.isInteger(startedTasks) || startedTasks < 0 || startedTasks > 10000)) return null;
  if (typeof submissionComplete !== 'boolean' || typeof runningObserved !== 'boolean' || typeof cancelled !== 'boolean') return null;
  if (backendStatus !== null && !['Running', 'Succeeded', 'Failed'].includes(backendStatus)) return null;

  let status: CompletionStatus = 'unknown';
  if (cancelled) status = 'cancelled';
  else if (submissionComplete && runningObserved && startedTasks !== null && startedTasks <= requestedTasks) {
    if (startedTasks < requestedTasks || backendStatus === 'Failed') status = 'failed';
    else if (backendStatus === 'Succeeded' && startedTasks === requestedTasks) status = 'succeeded';
  }
  return {
    protocol: 'maanikki.auto-mas.run-result', version: 1, run_id: runId, instance_id: instanceId,
    status, requested_tasks: requestedTasks, started_tasks: startedTasks,
    submission_complete: submissionComplete, running_observed: runningObserved,
    backend_status: backendStatus, cancelled,
  };
}
