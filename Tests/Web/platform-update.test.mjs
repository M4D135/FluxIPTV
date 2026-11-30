import assert from "node:assert/strict";
import test from "node:test";
import { shouldOfferRelease } from "../../web/platform-update.mjs";

test("compares release numbers numerically, including rebuilds", () => {
  const installed = {version: "0.9.30", build: 72};
  for (const latest of [{version:"0.10.0", build:1}, {version:"1", build:0}, {version:"0.9.30", build:73}])
    assert.ok(shouldOfferRelease(installed, latest));
  for (const latest of [installed, {version:"0.9.30", build:71}, {version:"0.9.3", build:999}])
    assert.equal(shouldOfferRelease(installed, latest), false);
});

test("offers each release once, even on an application restart", () => {
  const installed = {version:"1", build:8};
  assert.equal(shouldOfferRelease(installed, {version:"1.0", build:9}, "1.0.0.9"), false);
  assert.ok(shouldOfferRelease(installed, {version:"1.0", build:10}, "1.0.0.9"));
});

test("ignores invalid manifests and invalid installed metadata", () => {
  const installed = {version:"0.9.30", build:72};
  for (const invalid of [null, {}, {version:"2.bad", build:1}, {version:"1..0", build:1},
    {version:"2", build:"1"}, {version:"2", build:-1}, {version:"2", build:1.5}, {version:"1234567890", build:2}]) {
    assert.equal(shouldOfferRelease(installed, invalid), false);
    assert.equal(shouldOfferRelease(invalid, installed), false);
  }
});
