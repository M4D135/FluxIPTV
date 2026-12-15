import test from "node:test";
import assert from "node:assert/strict";
import { followFacts } from "../../web/fiche-facts.mjs";

function fixture(t) {
  const calls = [], writes = [];
  globalThis.localStorage = { getItem: () => null, setItem: (_, value) => writes.push(value) };
  t.after(() => { delete globalThis.localStorage; });
  let release;
  const gate = new Promise(resolve => { release = resolve; });
  t.mock.method(globalThis, "fetch", async (_, {signal}) => {
    calls.push(signal);
    // Simulate a delayed transport which still replies after cancellation.
    await gate;
    return Response.json({search: []});
  });
  return {calls, writes, release};
}

test("closing one sheet keeps a shared lookup alive for the remaining reader", async t => {
  const {calls, writes, release} = fixture(t);
  const a = new AbortController(), b = new AbortController();
  const item = {kind: "movie", title: "Shared catalogue example", year: 2020};
  const first = followFacts(item, "fr", null, a.signal);
  const second = followFacts(item, "fr", null, b.signal);
  a.abort();
  release();
  assert.equal(calls.length, 1);
  assert.equal(calls[0].aborted, false);
  assert.equal(await first, null);
  assert.ok(await second);
  assert.equal(writes.length, 1);
});

test("the last reader aborts the request and a late reply cannot erase the next lookup", async t => {
  const {calls, writes, release} = fixture(t);
  const controller = new AbortController();
  const item = {kind: "series", title: "Another catalogue example", year: 2024};
  const old = followFacts(item, "fr", null, controller.signal);
  controller.abort();
  const cancelled = followFacts(item, "fr", null, controller.signal);
  const next = followFacts(item, "fr");
  const count = calls.length;
  release();
  const result = await Promise.all([old, cancelled, next]);
  assert.equal(calls[0].aborted, true);
  assert.equal(count, 2);
  assert.deepEqual(result.slice(0, 2), [null, null]);
  assert.ok(result[2]);
  assert.equal(writes.length, 1);
});

test("a malformed search cannot suppress the next lookup for the same film", async t => {
  let writes = 0, data;
  globalThis.localStorage = {getItem:()=>null,setItem:()=>writes++};
  t.after(()=>{delete globalThis.localStorage;});
  t.mock.method(globalThis,"fetch",async()=>Response.json(data));
  const item = {kind:"movie",title:"Retry invalid results",year:2022};
  for (data of [{search:[null]}, {search:[false]}, {search:["invalid"]}, {search:[[]]}]) {
    await followFacts(item,"fr");
    assert.equal(writes,0);
  }
  data={search:[]};
  await followFacts(item,"fr");
  assert.equal(writes,1);
});
