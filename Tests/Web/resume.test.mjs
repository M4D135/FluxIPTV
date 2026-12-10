import test from "node:test";
import assert from "node:assert/strict";
import { READING, resumeCandidates, resumeSaid } from "../../web/resume.mjs";

test("la tuile « À reprendre » ne digère que l’épisode que sa marque nomme (audit 0.9.61, constat 9)", () => {
  const sequence = [
    { id: "a", season: 1, episode: 1 }, { id: "b", season: 1, episode: 2 },
    { id: "c", season: 2, episode: 5 }, { id: "d", season: 2, episode: 6 },
  ];
  assert.deepEqual(resumeCandidates(sequence, "S2 · E5"), [sequence[2]]);
  // Les numéros sont lus comme des nombres : « 02 » et « 2 » nomment le même épisode.
  assert.deepEqual(resumeCandidates([{ id: "c", season: "02", episode: "5" }], "S2 · E5"), [{ id: "c", season: "02", episode: "5" }]);
  // Une marque sans badge, ou une série qui ne le contient plus : la série entière, comme avant.
  assert.equal(resumeCandidates(sequence, ""), sequence);
  assert.equal(resumeCandidates(sequence, undefined), sequence);
  assert.equal(resumeCandidates(sequence, "S9 · E1"), sequence);
  // Deux épisodes du même badge (liste abîmée) : les deux sont lus, la clé départage.
  assert.deepEqual(resumeCandidates([...sequence, { id: "e", season: 2, episode: 5 }], "S2 · E5"), [sequence[2], { id: "e", season: 2, episode: 5 }]);
});

test("la reprise dit pourquoi elle retombe sur la fiche, et se tait quand elle le trouve (constat 9)", () => {
  assert.equal(resumeSaid(true), "La série n’a pas pu être relue à temps ; ouverture de la fiche.");
  assert.equal(resumeSaid(false), "");
  assert.equal(READING, 8000);
});