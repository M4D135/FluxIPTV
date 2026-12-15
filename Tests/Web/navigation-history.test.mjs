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

test("première liste ouverte depuis Films : le dernier Retour quitte l’accueil sans rouvrir Films", async () => {
  const { startRoomHistory } = await import("../../web/desktop.mjs");
  const entries = ["#accueil"];
  const browser = {
    replaceState(_, title, url) { entries[entries.length - 1] = url; },
    pushState(_, title, url) { entries.push(url); },
  };
  let history = startRoomHistory(browser, "films");
  assert.deepEqual(entries, ["#accueil", "#films"]);
  browser.pushState(null, "", "#recherche");
  history = transitionRoomHistory(history, "films", "recherche").history;
  for (const room of ["recherche", "films"]) {
    assert.equal(entries.pop(), "#" + room);
    const previous = previousRoom(history, room);
    assert.equal("#" + previous, entries.at(-1));
    history = transitionRoomHistory(history, room, previous).history;
  }
  assert.deepEqual(history, []);
  assert.deepEqual(entries, ["#accueil"]);
  assert.deepEqual(startRoomHistory(browser, "accueil"), []);
  assert.deepEqual(entries, ["#accueil"]);
});

test("revenir sur Films par le dock ajoute une visite, contrairement à Retour", () => {
  const before = ["accueil", "films"];
  const again = transitionRoomHistory(before, "series", "films", false).history;
  assert.deepEqual(again, ["accueil", "films", "series"]);
  const back = transitionRoomHistory(again, "films", "series", true).history;
  assert.deepEqual(back, before);
  assert.deepEqual(transitionRoomHistory(back, "series", "films", true).history, ["accueil"]);
});

test("la touche Accueil dépile les vraies visites au lieu d’en ajouter une", async () => {
  const {leaveRoom} = await import("../../web/desktop.mjs");
  const calls = [];
  const browser = {go:delta=>calls.push(delta), replaceState:(_,title,url)=>calls.push(url)};
  const rooms = ["accueil","films","series"];
  leaveRoom(browser, rooms, "films", true);
  leaveRoom(browser, rooms, "films", false);
  assert.deepEqual(calls, [-3,-1]);
  assert.equal(leaveRoom(browser, [], "reglages", false), true);
  assert.deepEqual(calls, [-3,-1,"#accueil"]);
  leaveRoom(browser, [], "accueil", false);
  assert.equal(calls.length, 3);
});

test("changer de source ou de profil depuis Réglages revient à la vraie racine", async () => {
  const {startRoomHistory} = await import("../../web/desktop.mjs");
  const entries = ["accueil", "films", "series", "reglages"];
  const calls = [];
  let at = entries.length - 1;
  const browser = {
    state:{fluxRoomDepth:at},
    replaceState(state, title, url) { this.state = state; entries[at] = url.slice(1); },
    go(delta) { calls.push(delta); },
  };
  assert.deepEqual(startRoomHistory(browser, "accueil", entries.slice(0,at)), []);
  assert.equal(entries[at], "accueil", "le nouveau profil ne garde pas les réglages pendant le trajet");
  assert.deepEqual(calls, [-3]);
  at += calls[0];
  assert.equal(entries[at], "accueil");
  assert.equal(at, 0, "Retour Android ne peut plus remonter aux anciens écrans");

  for (const [depth, path] of [[0,[]],[1,["accueil","films"]],[1,["reglages"]]]) {
    browser.state = {fluxRoomDepth:depth};
    startRoomHistory(browser, "accueil", path);
  }
  assert.equal(calls.length, 1, "aucun saut si la racine est absente ou la profondeur incertaine");
});
