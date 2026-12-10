import test from "node:test";
import assert from "node:assert/strict";
import {automaticPreset, effectivePreset, followsPreset, isTelevision, machinePlatform, measureSpeed, migratedChoice,
  presetSettings, speedLimits} from "../../web/device-quality.mjs";

test("la plateforme vient de l’adresse des applications, sinon du navigateur", () => {
  assert.equal(machinePlatform("?platform=androidtv", "Mozilla/5.0 (Linux; Android 9)"), "androidtv");
  assert.equal(machinePlatform("?platform=webos", ""), "webos");
  assert.equal(machinePlatform("", "Mozilla/5.0 (Web0S; Linux/SmartTV) Chrome/79"), "webos");
  assert.equal(machinePlatform("", "Mozilla/5.0 (Linux; Android 11; SHIELD Android TV)"), "androidtv");
  assert.equal(machinePlatform("", "Mozilla/5.0 (SMART-TV; Linux; Tizen 6.0)"), "tv");
  assert.equal(machinePlatform("", "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)"), "mobile");
  assert.equal(machinePlatform("", "Mozilla/5.0 (Linux; Android 14; Pixel 8) Mobile"), "mobile");
  assert.equal(machinePlatform("", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Chrome/131"), "desktop");
  for (const platform of ["androidtv", "webos", "tv"]) assert.ok(isTelevision(platform));
  for (const platform of ["mobile", "desktop"]) assert.ok(!isTelevision(platform));
});

test("dans le doute, une box Android ou une télé LG part en Fluide", () => {
  for (const platform of ["androidtv", "webos", "tv"]) {
    assert.equal(automaticPreset({platform}), "fluid");
    assert.equal(automaticPreset({platform, memory: 8, cores: 8}), "fluid", "sans mesure de vitesse");
    assert.equal(automaticPreset({platform, speed: 3}), "fluid", "sans mémoire ni cœurs connus");
    assert.equal(automaticPreset({platform, memory: 2, cores: 4, speed: 55}), "fluid", "une box d’ancienne génération");
    assert.equal(automaticPreset({platform, memory: 1, cores: 4, speed: 5}), "fluid", "trop peu de mémoire");
  }
});

test("Qualité seulement pour une machine clairement capable, Équilibré entre les deux", () => {
  assert.equal(automaticPreset({platform: "androidtv", memory: 4, cores: 8, speed: speedLimits.quality}), "quality");
  assert.equal(automaticPreset({platform: "androidtv", memory: 4, cores: 8, speed: speedLimits.quality + 1}), "balanced");
  assert.equal(automaticPreset({platform: "androidtv", memory: 2, cores: 4, speed: speedLimits.balanced}), "balanced");
  assert.equal(automaticPreset({platform: "androidtv", memory: 2, cores: 4, speed: speedLimits.balanced + 1}), "fluid");
  assert.equal(automaticPreset({platform: "androidtv", memory: 3, cores: 4, speed: 5}), "balanced", "Qualité veut 4 Go");
  assert.equal(automaticPreset({platform: "webos", memory: 8, cores: 4, speed: 5}), "balanced", "Qualité veut six cœurs");
});

test("un ordinateur part en Qualité ; un téléphone modeste en Équilibré", () => {
  assert.equal(automaticPreset({platform: "desktop"}), "quality");
  assert.equal(automaticPreset({platform: "desktop", memory: 2, cores: 2, speed: 80}), "quality");
  assert.equal(automaticPreset({platform: "mobile"}), "quality");
  assert.equal(automaticPreset({platform: "mobile", memory: 8}), "quality");
  assert.equal(automaticPreset({platform: "mobile", memory: 2}), "balanced");
  assert.equal(automaticPreset(), "quality");
});

test("un préréglage choisi l’emporte sur Automatique", () => {
  const box = {platform: "androidtv"};
  assert.equal(effectivePreset("auto", box), "fluid");
  assert.equal(effectivePreset(undefined, box), "fluid");
  assert.equal(effectivePreset("quality", box), "quality");
  assert.equal(effectivePreset("balanced", {platform: "desktop"}), "balanced");
});

test("les réglages détaillés suivent le préréglage ; en changer un donne Personnalisé", () => {
  assert.deepEqual(presetSettings("fluid"), {glass: "off", motion: "off", preview: "on"});
  assert.deepEqual(presetSettings("fluid", true), {glass: "off", motion: "off", preview: "off"});
  assert.deepEqual(presetSettings("balanced", true), {glass: "on", motion: "on", preview: "on"});
  assert.deepEqual(presetSettings("quality"), {glass: "on", motion: "on", preview: "on"});
  assert.ok(followsPreset({glass: "off", motion: "off"}, "fluid"));
  assert.ok(!followsPreset({glass: "on", motion: "off"}, "fluid"));
  assert.ok(followsPreset({glass: "on", motion: "on"}, "quality"));
  assert.ok(!followsPreset({glass: "off", motion: "on"}, "balanced"));
});

test("le choix d’une version précédente, qui n’avait que deux cases, est repris", () => {
  assert.equal(migratedChoice({glass: "on", motion: "on"}), "auto");
  assert.equal(migratedChoice({}), "auto");
  assert.equal(migratedChoice({glass: "off", motion: "off"}), "fluid");
  assert.equal(migratedChoice({glass: "off", motion: "on"}), "balanced");
  assert.equal(migratedChoice({glass: "on", motion: "off"}), "balanced");
  assert.equal(migratedChoice({quality: "quality", glass: "off", motion: "off"}), "quality");
  assert.equal(migratedChoice({quality: "auto", glass: "off", motion: "off"}), "auto");
});

test("la mesure de vitesse rend un nombre positif, la meilleure de deux", () => {
  // Each run reads the clock at its start and at its end: 10 ms, then 7 ms.
  const times = [0, 10, 100, 107];
  assert.equal(measureSpeed(() => times.shift()), 7);
  const real = measureSpeed();
  assert.ok(Number.isFinite(real) && real > 0);
});
