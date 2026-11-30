import assert from 'node:assert/strict';
import { test } from 'node:test';
import { AutoMasBatchObserver, type BatchSnapshot } from '../src/utils/autoMasBatchObserver.ts';
const run = '6ce30d85-6b90-4319-bc28-09c81a474182';
const snap = (isRunning: boolean, status: string, submitted = 2): BatchSnapshot => ({
  isRunning, taskRunState: { overallStatus: status, autoMasRunId: run,
    autoMasRequestedTasks: 2, autoMasSubmittedTasks: submitted },
});
const observer = () => new AutoMasBatchObserver(run, 'target');
test('匹配实例和运行标识后观察到运行，再确认完整成功', () => {
  const o = observer();
  assert.equal(o.observe('target', snap(true, 'Running'))?.status, 'unknown');
  assert.equal(o.observe('target', snap(false, 'Succeeded'))?.status, 'succeeded');
});
test('部分提交、后端失败和未观察到运行都不能报告成功', () => {
  const partial = observer(); partial.observe('target', snap(true, 'Running', 1));
  assert.equal(partial.observe('target', snap(false, 'Succeeded', 1))?.status, 'failed');
  const failure = observer(); failure.observe('target', snap(true, 'Running'));
  assert.equal(failure.observe('target', snap(false, 'Failed'))?.status, 'failed');
  assert.equal(observer().observe('target', snap(false, 'Succeeded'))?.status, 'unknown');
  assert.equal(observer().observe('target', snap(true, 'Succeeded'))?.status, 'unknown');
});
test('其他实例或旧运行不能建立运行证据', () => {
  const o = observer();
  assert.equal(o.observe('other', snap(true, 'Running')), null);
  const wrong = snap(true, 'Running'); wrong.taskRunState.autoMasRunId = 'old';
  assert.equal(o.observe('target', wrong), null);
  assert.equal(o.observe('target', snap(false, 'Succeeded'))?.status, 'unknown');
});
test('批次被替换或提交计数变化后永久失效', () => {
  const replaced = observer(); replaced.observe('target', snap(true, 'Running'));
  const other = snap(false, 'Succeeded'); other.taskRunState.autoMasRunId = null;
  assert.equal(replaced.observe('target', other), null);
  assert.equal(replaced.observe('target', snap(false, 'Succeeded')), null);
  const changed = observer(); changed.observe('target', snap(true, 'Running'));
  assert.equal(changed.observe('target', snap(false, 'Succeeded', 1)), null);
  assert.equal(changed.observe('target', snap(false, 'Succeeded')), null);
});
test('异常计数或未知终态不被误判为成功', () => {
  assert.equal(observer().observe('target', snap(true, 'Running', 3)), null);
  const o = observer(); o.observe('target', snap(true, 'Running'));
  const result = o.observe('target', snap(false, 'unrecognized'));
  assert.equal(result?.status, 'unknown');
  assert.equal(result?.cancelled, false);
});
