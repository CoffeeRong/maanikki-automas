import assert from 'node:assert/strict';
import { test } from 'node:test';
import { buildAutoMasCompletionEvidence, type CompletionInput } from '../src/utils/autoMasCompletionEvidence.ts';

const valid: CompletionInput = {
  runId: '6ce30d85-6b90-4319-bc28-09c81a474182', instanceId: 'instance-a',
  requestedTasks: 2, startedTasks: 2, submissionComplete: true, runningObserved: true,
  backendStatus: 'Succeeded', cancelled: false,
};
test('仅完整提交且本次运行有明确成功终态时产生成功证据', () => {
  assert.equal(buildAutoMasCompletionEvidence(valid)?.status, 'succeeded');
  assert.equal(buildAutoMasCompletionEvidence({ ...valid, startedTasks: 1 })?.status, 'failed');
  assert.equal(buildAutoMasCompletionEvidence({ ...valid, backendStatus: 'Failed' })?.status, 'failed');
  assert.equal(buildAutoMasCompletionEvidence({ ...valid, cancelled: true })?.status, 'cancelled');
});
test('启动或终态不能确认时不报告成功', () => {
  for (const update of [
    { startedTasks: null }, { startedTasks: 3 }, { submissionComplete: false },
    { runningObserved: false }, { backendStatus: 'Running' as const }, { backendStatus: null },
  ]) assert.equal(buildAutoMasCompletionEvidence({ ...valid, ...update })?.status, 'unknown');
});
test('异常上下文拒绝产生记录', () => {
  for (const update of [
    { runId: 'bad-id' }, { instanceId: '' }, { requestedTasks: 0 },
    { requestedTasks: 10001 }, { startedTasks: -1 }, { startedTasks: 1.5 },
  ]) assert.equal(buildAutoMasCompletionEvidence({ ...valid, ...update }), null);
});
test('输出明确限定为实例任务证据，不包含游戏账号', () => {
  const value = buildAutoMasCompletionEvidence(valid)!;
  assert.equal(value.run_id, valid.runId);
  assert.equal(value.instance_id, valid.instanceId);
  assert.equal('account_id' in value, false);
  assert.equal(value.protocol, 'maanikki.auto-mas.run-result');
});
