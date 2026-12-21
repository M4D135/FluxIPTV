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
