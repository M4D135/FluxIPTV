import test from "node:test";
import assert from "node:assert/strict";
import { versionRecovery } from "../../web/playback-experience.mjs";

test("an alternative keeps its own resume position even when both cuts have the same length", () => {
  const input = {from: 3600, to: 3600.5, position: 114, saved: 821, resumable: true};
  assert.deepEqual(versionRecovery(input), {compatible: true, seconds: 821});
  assert.deepEqual(versionRecovery({...input, to: 4600}), {compatible: false, seconds: 821});
  assert.deepEqual(versionRecovery({...input, resumable: false}), {compatible: true, seconds: 114});
  assert.deepEqual(versionRecovery({...input, to: undefined, saved: undefined}), {compatible: false, seconds: 0});
  assert.deepEqual(versionRecovery({...input, to: 700}), {compatible: false, seconds: 0});
  assert.deepEqual(versionRecovery({...input, saved: 3595, position: 3599}), {compatible: false, seconds: 0});
});
