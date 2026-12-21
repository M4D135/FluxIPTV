const {test} = require("node:test");
const assert = require("node:assert/strict");
const {catalogue, providerResponse} = require("./xtream.cjs");

const api = "http://fixture.invalid:8080/sub/player_api.php?username=demo&password=demo%2B%26%2F";
const route = "flux://app/-/xtream";
const headers = {"Content-Type":"application/json","X-Dock-Catalogue":"xtream"};
const post = (address, extra = {}) => new Request(route, {
  method:"POST", headers:{...headers, ...extra}, body:JSON.stringify(address)
});

test("desktop Xtream preserves paths, ports, escaping, HTTP and HTTPS and returns a stream",async()=>{
  for (const address of [api, api.replace("http:", "https:")+"&action=get_series_info&series_id=8"]) {
    const calls = [];
    const reply = await catalogue(post(address), async (url,options)=>{
      calls.push({url,options});
      return new Response('{"ok":1}',{headers:{"Content-Type":"text/html","Set-Cookie":"ignored"}});
    });
    assert.equal(calls.length,1);
    const [{url,options}] = calls;
    assert.equal(url,address);
    assert.equal(options.method,"GET");
    assert.equal(options.credentials,"omit");
    assert.equal(options.redirect,"error");
    assert.equal(options.cache,"no-store");
    assert.equal(options.referrerPolicy,"no-referrer");
    assert.equal(reply.headers.get("set-cookie"),null);
    assert.equal(reply.headers.get("content-type"),"application/json");
    assert.equal(reply.headers.get("cache-control"),"no-store");
    assert.deepEqual(await reply.json(),{ok:1});
  }
});

test("desktop route accepts only app requests to known catalogue operations", async()=>{
  let called = false;
  const fetch = async()=>{ called=true; return new Response(); };
  for (const request of [new Request(route),post(api,{Origin:"https://other.invalid"}),
        post(api,{Origin:"null"}),post(api,{"X-Dock-Catalogue":""}),post(api,{"Content-Type":"text/plain"})]) {
    assert.equal((await catalogue(request,fetch)).status,403);
  }
  for(const url of ["invalid", "file:///player_api.php", api.replace("http:","ftp:"),
      api.replace("fixture","demo@fixture"),api.replace("player_api","other"),api+"#foot",api+"&username=again",
      api+"&unknown=1",api+"&action=unexpected",api.replace("password=","other=")]) {
    assert.equal((await catalogue(post(url),fetch)).status,400);
  }
  assert.equal(called,false);
});

test("provider refusals and temporary outages remain distinct from transport errors",async()=>{
  for(const status of [401,403,429,502,511]){
    const reply = await catalogue(post(api),async()=>new Response("untrusted",{status}));
    assert.equal(reply.status,status);
    assert.equal(reply.headers.has("X-Dock-Unreachable"),false);
    assert.equal(await reply.text(),"");
  }
  const offline = await catalogue(post(api),async()=>{throw new Error(api);});
  assert.equal(offline.headers.get("X-Dock-Unreachable"),"1");
  assert.equal(await offline.text(),"");
});

test("cancelling an import interrupts the active request and prevents another one",async()=>{
  const controller = new AbortController(), calls = [];
  const request = (url, {signal}) => {
    calls.push(signal);
    return new Promise((_,reject)=>signal.addEventListener("abort",()=>reject(signal.reason),{once:true}));
  };
  const pending = providerResponse(api,controller.signal,request);
  controller.abort();
  await assert.rejects(pending,{name:"AbortError"});
  await assert.rejects(providerResponse(api,controller.signal,request),{name:"AbortError"});
  assert.deepEqual(calls,[controller.signal]);
});

test("only fixed transport codes pass from Electron to the Xtream form", async t => {
  const {loadXtream} = await import("../../web/catalogue.mjs");
  const original = global.location;
  global.location = new URL("flux://app/index.html");
  t.after(() => { if (original === undefined) delete global.location; else global.location = original; });
  const source = {server:"http://fixture.invalid/sub",username:"demo",password:"private-marker"};
  let fail;
  const remote = t.mock.fn(async () => { throw fail; });
  t.mock.method(global, "fetch", (url,options) => {
    assert.equal(url,route);
    return catalogue(new Request(url,options),remote);
  });
  const cases = [
    ["ERR_NAME_NOT_RESOLVED","DNS"], ["ERR_DNS_SERVER_FAILED","DNS"],
    ["ERR_PROXY_CONNECTION_FAILED","PROXY"], ["ERR_CONNECTION_REFUSED","REFUS"],
    ["ERR_CONNECTION_TIMED_OUT","DELAI"], ["ERR_INTERNET_DISCONNECTED","HORS-LIGNE"],
    ["ERR_CONNECTION_RESET","COUPURE"], ["ERR_BLOCKED_BY_CLIENT","BLOCAGE"],
    ["ERR_CERT_AUTHORITY_INVALID","TLS"], ["ERR_ADDRESS_UNREACHABLE","INACCESSIBLE"],
    ["ERR_FAILED","RESEAU"],
  ].map(([code,reason])=>[new Error("net::"+code),reason]);
  cases.push([new Error("Attempted to redirect, but redirect policy was 'error'"),"REDIRECTION"],
    [new Error(api,{cause:{code:"ECONNREFUSED"}}),"REFUS"],
    [new Error(api+"private-marker"),"RESEAU"]);
  for (const [failure,reason] of cases) {
    fail = failure;
    const before = remote.mock.callCount();
    await assert.rejects(loadXtream(source), error => {
      assert.equal(error.connectionCode,reason);
      assert.ok(error.message.includes("Compte Xtream HTTP ["+reason+"]"));
      assert.doesNotMatch(error.message,/fixture|demo|private-marker|player_api|username|password|ERR_/);
      return true;
    });
    assert.equal(remote.mock.callCount(),before+1);
  }
  const offline = await catalogue(post(api),remote);
  assert.equal(offline.headers.get("X-Dock-Reason"),"RESEAU");
  assert.doesNotMatch(JSON.stringify([...offline.headers]),/fixture|demo|private-marker/);
});

test("desktop diagnostics distinguish local failure, aborted import, real HTTP errors and failed lists", async t => {
  const {loadXtream} = await import("../../web/catalogue.mjs");
  const original = global.location;
  global.location = new URL("flux://app/index.html");
  t.after(() => { if (original === undefined) delete global.location; else global.location = original; });
  const source = {server:"https://fixture.invalid",username:"demo",password:"private-marker"};
  const request = t.mock.method(global, "fetch",async()=>{throw new Error(api);});
  await assert.rejects(loadXtream(source),{connectionCode:"APP"});
  const aborted = AbortSignal.abort();
  await assert.rejects(loadXtream(source,aborted),{name:"AbortError"});
  request.mock.mockImplementation(async()=>new Response(null,{status:502}));
  await assert.rejects(loadXtream(source),{status:502});
  request.mock.mockImplementation(async()=>new Response(null,{status:403}));
  await assert.rejects(loadXtream(source),{refused:true});
  request.mock.mockImplementation(async()=>new Response(null,{status:502,headers:{
    "X-Dock-Unreachable":"1","X-Dock-Reason":"private-marker"
  }}));
  await assert.rejects(loadXtream(source),{connectionCode:"RESEAU"});
  request.mock.mockImplementation(async(_url,{body})=>{
    const action = new URL(JSON.parse(body)).searchParams.get("action");
    if (!action) return Response.json({user_info:{auth:1,status:"Active"}});
    if (action.endsWith("_categories")) return Response.json([]);
    return new Response(null,{status:502,headers:{"X-Dock-Unreachable":"1","X-Dock-Reason":"DELAI"}});
  });
  await assert.rejects(loadXtream(source),/Catalogue Xtream HTTPS \[DELAI\]/);
});
