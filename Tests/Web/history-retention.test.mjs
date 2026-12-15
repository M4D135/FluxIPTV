import test from "node:test";
import assert from "node:assert/strict";
import { importedReferences, rememberEpisodes, trimHistory } from "../../web/watched.mjs";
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

test("marked episodes and long imports keep portable IDs without repeated cache writes", () => {
  const scope = "11111111-2222-4333-8444-555555555555";
  const refs = new Map(), episode = {id: "episode-7-19", seriesKey: "parent"};
  assert.equal(rememberEpisodes(refs, scope, [episode], ["mark"]), true);
  assert.equal(refs.get("mark"), scope + ":episode-7-19");
  assert.equal(rememberEpisodes(refs, scope, [episode], ["mark"]), false);
  assert.equal(rememberEpisodes(refs, scope, [{id: "movie-42"}, {id: "invalid/url", seriesKey: "parent"}], ["movie", "bad"]), false);

  const absent = {}, viewed = {};
  for (let i = 0; i < 1100; i++) absent["old-" + i] = scope + ":movie-" + i;
  for (let i = 0; i < 1200; i++) {
    absent["key-" + i] = scope + ":episode-7-" + i;
    viewed["key-" + i] = {time: i};
  }
  const imported = new Map(Object.entries(importedReferences(absent, viewed)));
  assert.equal(imported.size, 1200);
  assert.equal(imported.get("key-0"), scope + ":episode-7-0");
  assert.equal(imported.get("key-1199"), scope + ":episode-7-1199");
  assert.equal(rememberEpisodes(imported, scope, [episode], ["another"]), true);
  assert.equal(imported.size, 1200);
  assert.equal(imported.get("another"), scope + ":episode-7-19");
});
