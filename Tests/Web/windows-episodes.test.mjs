import test from "node:test";
import assert from "node:assert/strict";
import { episodeName } from "../../web/windows-episodes.mjs";

test("le bandeau ne répète pas la série ni le numéro de l’épisode", () => {
  const title = "FR - Horizons (2026) (IT)";
  assert.equal(episodeName(title + " - S01E01 - Épisode 1", title), "");
  assert.equal(episodeName("Horizons - S01E02 - La traversée", title), "La traversée");
  assert.equal(episodeName("S02E04 - Horizons - Départ", title), "Départ");
  assert.equal(episodeName("Episode 12", title), "");
  assert.equal(episodeName("Saison 1 Épisode 3 : Le port", title), "Le port");
  assert.equal(episodeName("Lost and Found", "Lost"), "Lost and Found");
  assert.equal(episodeName("E4 · Les ailes", "Ailes"), "Les ailes");
  assert.equal(episodeName("Episode 12B", "Titre"), "Episode 12B");
});
