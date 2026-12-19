import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { request } from "node:http";
import { createRequire } from "node:module";
import { test } from "node:test";
const { trailerPage } = createRequire(import.meta.url)("../../ports/desktop/trailer-page.cjs");

function ask(address, { method = "GET", host } = {}) {
  return new Promise((resolve, reject) => {
    const url = new URL(address);
    request({ host: url.hostname, port: url.port, path: url.pathname + url.search, method, headers: host ? { host } : {} }, answer => {
      let body = "";
      answer.setEncoding("utf8").on("data", part => body += part).on("end", () => resolve({ status: answer.statusCode, headers: answer.headers, body }));
    }).on("error", reject).end();
  });
}

test("the page of the trailers answers on 127.0.0.1 only, under its own policy", async () => {
  const page = await trailerPage();
  try {
    assert.match(page.address, /^http:\/\/127\.0\.0\.1:\d+\/youtube\.html$/);
    const answer = await ask(page.address + "?v=aMTvdZBfZf4&mute=1");
    assert.equal(answer.status, 200);
    const policy = answer.headers["content-security-policy"];
    assert.match(policy, /default-src 'none'/);
    assert.match(policy, /frame-src https:\/\/www\.youtube-nocookie\.com(;|$)/);
    // The script and the look of the page are the ones the policy names, and nothing else runs.
    for (const [tag, rule] of [["script", "script-src"], ["style", "style-src"]]) {
      const inside = answer.body.match(new RegExp(`<${tag}>([\\s\\S]*?)</${tag}>`))[1];
      assert.ok(policy.includes(`${rule} 'sha256-${createHash("sha256").update(inside).digest("base64")}'`), tag);
    }
    assert.match(answer.body, /referrerpolicy="origin"/);
    assert.equal((await ask(page.origin + "/autre")).status, 404);
    assert.equal((await ask(page.address, { method: "POST" })).status, 404);
    // Another name of host, as a page of the Internet that would point its own at 127.0.0.1.
    assert.equal((await ask(page.address, { host: "exemple.invalid:" + new URL(page.origin).port })).status, 404);
  } finally { await page.close(); }
});
