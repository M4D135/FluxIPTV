import test from "node:test";
import assert from "node:assert/strict";
import { historyKeys, firstEpisode } from "../../web/watched.mjs";

test("a long episode list yields and keeps provider order within a bounded batch", async () => {
  const entries = Array.from({length: 10000}, (_, id) => ({id}));
  let active = 0, peak = 0, yields = 0;
  const keys = await historyKeys(entries, async item => {
    peak = Math.max(peak, ++active);
    await Promise.resolve();
    active--;
    return "key-" + item.id;
  }, () => true, () => { yields++; });
  assert.ok(peak <= 128);
  assert.ok(yields > 1);
  assert.deepEqual(keys, entries.map(item => "key-" + item.id));
});

test("cancellation during the batch, between batches or before opening never publishes a partial list", async () => {
  for (const stop of ["before", "during", "between", "last"]) {
    let count = 0, active = stop !== "before";
    const keys = await historyKeys(Array(300).fill(1), async () => {
      count++;
      if ((stop === "during" && count === 3) || (stop === "last" && count === 300)) active = false;
      return count;
    }, () => active, () => { if (stop === "between") active = false; });
    assert.equal(keys, null);
    assert.equal(count, stop === "before" ? 0 : stop === "last" ? 300 : 128);
  }
});

test("the first suggested episode prefers the latest resume, then the earliest unwatched", () => {
  const a = {completed: true}, b = {completed: false}, c = {resumable: true, time: 30};
  const d = {resumable: true, time: 100}, e = {...d, completed: true};
  const state = ep => ep;
  assert.equal(firstEpisode([a, b, c, d, e], state), d);
  assert.equal(firstEpisode([a, b], state), b);
  assert.equal(firstEpisode([a], state), a);
  assert.equal(firstEpisode([], state), undefined);
});
