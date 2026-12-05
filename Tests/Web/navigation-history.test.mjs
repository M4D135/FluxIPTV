import test from "node:test";
import assert from "node:assert/strict";
import { transitionRoomHistory, previousRoom } from "../../web/desktop.mjs";

test("Accueil → Recherche → Retour revient sur Accueil avec la cible Recherche", () => {
  let history = [];
  let step = transitionRoomHistory(history, "accueil", "recherche");
  history = step.history;
  assert.deepEqual(history, ["accueil"]);
  assert.equal(previousRoom(history, "recherche"), "accueil");

  step = transitionRoomHistory(history, "recherche", "accueil");
  history = step.history;
  assert.deepEqual(history, []);
  assert.equal(step.homeRoom, "recherche");
});

test("Accueil → Séries → Recherche → Retour → Séries → Précédent → Accueil sans boucle", () => {
  let history = [];
  history = transitionRoomHistory(history, "accueil", "series").history;
  assert.deepEqual(history, ["accueil"]);
  assert.equal(previousRoom(history, "series"), "accueil");

  history = transitionRoomHistory(history, "series", "recherche").history;
  assert.deepEqual(history, ["accueil", "series"]);
  assert.equal(previousRoom(history, "recherche"), "series");

  history = transitionRoomHistory(history, "recherche", "series").history;
  assert.deepEqual(history, ["accueil"]);
  assert.equal(previousRoom(history, "series"), "accueil");

  const home = transitionRoomHistory(history, "series", "accueil");
  assert.deepEqual(home.history, []);
  assert.equal(home.homeRoom, "series");
});

test("previousRoom ne renvoie jamais la page courante", () => {
  assert.equal(previousRoom(["accueil", "series"], "series"), "accueil");
  assert.equal(previousRoom(["series"], "series"), null);
});
