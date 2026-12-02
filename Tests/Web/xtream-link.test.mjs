import assert from "node:assert/strict";
import test from "node:test";
import { xtreamAccountFromLink } from "../../web/sources.mjs";

test("the link of a playlist of an Xtream provider names its account", () => {
  assert.deepEqual(xtreamAccountFromLink("http://provider.invalid/get.php?username=abc&password=def&type=m3u_plus&output=ts"),
    { server: "http://provider.invalid/", username: "abc", password: "def", tvFormat: "ts" });
  assert.deepEqual(xtreamAccountFromLink("  https://provider.invalid:8443/panel/GET.PHP?password=d%20f&username=a%40b&output=hls "),
    { server: "https://provider.invalid:8443/panel/", username: "a@b", password: "d f", tvFormat: "m3u8" });
  // Without a format, the choice of the form stands.
  assert.equal(xtreamAccountFromLink("http://provider.invalid:8080/get.php?username=abc&password=def").tvFormat, null);
  assert.equal(xtreamAccountFromLink("http://provider.invalid/get.php?username=abc&password=def&output=mpegts").tvFormat, "ts");
});

test("any other address stays the address of a playlist", () => {
  for (const address of ["", "provider.invalid/get.php?username=abc&password=def", "http://provider.invalid/list.m3u",
    "http://provider.invalid/get.php", "http://provider.invalid/get.php?username=abc", "http://provider.invalid/get.php?username=&password=def",
    "http://provider.invalid/player_api.php?username=abc&password=def", "http://provider.invalid/get.php/list?username=abc&password=def",
    "ftp://provider.invalid/get.php?username=abc&password=def", "http://abc:def@provider.invalid/get.php?username=abc&password=def",
    "https://cdn.invalid/lists/get.phpx?username=abc&password=def", null, undefined, 42])
    assert.equal(xtreamAccountFromLink(address), null, String(address));
});
