import test from "node:test";
import assert from "node:assert/strict";
import { trimHistory } from "../../web/watched.mjs";
import { restorePortable } from "../../web/personal-backup.mjs";

test("playing again after a large import keeps older marks and the matching positions", async () => {
  // Apple exports by ID, which is not the order of the viewing dates.
  const history = Array.from({length: 1100}, (_, n) => ({
    id: "film-" + n, updated: new Date(1700000000000 - n * 1000).toISOString(),
    seconds: 50, duration: 3600, completed: false
  }));
  const { viewed, progress } = await restorePortable({favoriteLists: [], dockSections: [], history}, async id => id);
  viewed["film-0"].time = 1800000000000;
  progress["film-0"] = 91;
  trimHistory(viewed, progress, 1100);
  assert.equal(Object.keys(viewed).length, 1100);
  assert.equal(Object.keys(progress).length, 1100);
  assert.equal(progress["film-0"], 91);
  viewed.new = {time: 1800000000001, completed: true};
  trimHistory(viewed, progress, 1100);
  assert.equal(Object.keys(viewed).length, 1100);
  assert.equal(viewed["film-1099"], undefined);
  assert.equal(progress["film-1099"], undefined);
  assert.equal(progress["film-0"], 91);
  assert.equal(viewed.new.completed, true);
});

test("a regular profile stays bounded and marking a batch does not raise its limit", () => {
  const viewed = {}, progress = {};
  for (let i = 0; i < 1200; i++) {
    viewed["ep-" + i] = {time: i};
    progress["ep-" + i] = 90;
  }
  trimHistory(viewed, progress, 900);
  assert.equal(Object.keys(viewed).length, 1000);
  assert.deepEqual(Object.keys(progress), Object.keys(viewed));
  assert.equal(viewed["ep-199"], undefined);
  assert.equal(progress["ep-200"], 90);
});
