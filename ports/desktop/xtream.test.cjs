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
    assert.equal(options.redirect,"manual");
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

const moved = (location, status = 302) => ({location, status, method:"GET"});
test("521 at sign-in or during catalogue loading exposes only the stage and verified route", async t => {
  const {loadXtream} = await import("../../web/catalogue.mjs");
  const original = global.location;
  global.location = new URL("flux://app/index.html");
  t.after(() => { if (original === undefined) delete global.location; else global.location = original; });
  const source = {server:"http://fixture.invalid",username:"demo",password:"private-marker"};
  const fetch = t.mock.method(global,"fetch");
  for (const signed of [false,true]) for (const redirected of [false,true]) {
    const calls = [];
    fetch.mock.mockImplementation((url,options) => catalogue(new Request(url,options),async address => {
      const current = new URL(address);
      const action = current.searchParams.get("action");
      calls.push(action);
      if (redirected && current.protocol === "http:") return moved("https://fixture.invalid/player_api.php");
      if (signed && !action) return Response.json({user_info:{auth:1,status:"Active"}});
      return new Response("private-marker",{status:521,headers:{"X-Dock-Redirect":"HTTPS","Location":api}});
    }));
    const stage = signed ? "Compte vérifié. Catalogue indisponible." : "Vérification du compte impossible.";
    const route = redirected ? "Redirection suivie vers HTTPS." : "Requête HTTP.";
    await assert.rejects(loadXtream(source),{status:521,message:`HTTP 521 · ${stage} ${route}`});
    if (signed) await new Promise(resolve=>setTimeout(resolve,650));
    assert.equal(calls.filter(action=>!action).length,redirected ? 2 : 1);
    assert.equal(calls.filter(Boolean).length,signed ? 6 : 0);
  }
});

test("an API relocation keeps exactly the original operation and exposes only the new base",async()=>{
  for (const status of [301,302,303,307,308]) {
    const seen = [];
    const reply = await catalogue(post(api),async (url,options)=>{
      seen.push(url);
      assert.equal(options.redirect,"manual");
      if (seen.length===1) return moved("../new/player_api.php",status);
      return Response.json({ok:true},{headers:{"X-Dock-Endpoint":"https://other.invalid/"}});
    });
    assert.deepEqual(seen,[api,api.replace("/sub/","/new/")]);
    assert.equal(reply.headers.get("X-Dock-Endpoint"),"http://fixture.invalid:8080/new/");
    assert.deepEqual(await reply.json(),{ok:true});
  }
});

test("no credentials leave for a different server or port before explicit approval",async()=>{
  for(const origin of ["http://alt.invalid:8080","https://alt.invalid","http://fixture.invalid:88"]){
    for(const allow of [false,true]){
      const seen = [], prompts = [];
      const target = new URL("/next/player_api.php",origin);
      target.search=new URL(api).search;
      const reply=await catalogue(post(api),async url=>{
        seen.push(url);
        return seen.length===1 ? moved(target.href) : Response.json({ok:true});
      },async (from,to)=>{
        assert.deepEqual(seen,[api]);
        prompts.push([from,to]);
        return allow;
      });
      assert.deepEqual(prompts,[["http://fixture.invalid:8080",origin]]);
      assert.deepEqual(seen,allow?[api,target.href]:[api]);
      assert.equal(reply.headers.get("X-Dock-Endpoint"),allow?origin+"/next/":null);
      assert.equal(reply.headers.get("X-Dock-Reason"),allow?null:"REDIRECTION");
    }
  }
});

test("same-host secure upgrade, cancellation, unsafe redirects, changed queries and loops",async()=>{
  const plain=api.replace(":8080",""), secure=plain.replace("http:","https:");
  const upgrade=await catalogue(post(plain),async url=>url===plain?moved(secure):Response.json({ok:true}));
  assert.equal(upgrade.headers.get("X-Dock-Endpoint"),"https://fixture.invalid/sub/");
  for (const [from,to] of [[secure,plain],[api,api],[api,"/login"],[api,"file:///player_api.php"],
    [api,"http://user@other.invalid/player_api.php"],[api,"/player_api.php#info"],
    [api,"/player_api.php?username=other"],[api,api+"&action=get_series"],[api,"/x%2fy/player_api.php"],
    [api+"&action=get_series","http://other.invalid/player_api.php"]]) {
    let calls=0,prompts=0;
    const refusal=await catalogue(post(from),async()=>{calls++;return moved(to);},()=>{prompts++;return true;});
    assert.equal(refusal.headers.get("X-Dock-Reason"),"REDIRECTION");
    assert.equal(calls,1);
    assert.equal(prompts,0);
  }
  let calls=0;
  const loop=await catalogue(post(api),async()=>moved("/path"+(++calls)+"/player_api.php"));
  assert.equal(calls,5);
  assert.equal(loop.headers.get("X-Dock-Reason"),"REDIRECTION");
  const ctrl=new AbortController();
  calls=0;
  await assert.rejects(providerResponse(api,ctrl.signal,async()=>{calls++;return moved("https://alt.invalid/player_api.php");},
    ()=>{ctrl.abort();return true;}),{name:"AbortError"});
  assert.equal(calls,1);
});

test("the approved endpoint serves catalogue, playback, and episode details after reopening",async t=>{
  const {loadXtream}=await import("../../web/catalogue.mjs");
  const original=global.location;
  global.location=new URL("flux://app/index.html");
  t.after(()=>{if(original===undefined)delete global.location;else global.location=original;});
  let first=0,permissions=0;
  t.mock.method(global,"fetch",async (url,options)=>catalogue(new Request(url,options),async address=>{
    const current=new URL(address);
    if(current.hostname==="fixture.invalid") {
      first++;
      return moved("https://new.invalid/path/player_api.php");
    }
    assert.equal(current.origin+current.pathname,"https://new.invalid/path/player_api.php");
    const action=current.searchParams.get("action");
    if(!action)return Response.json({user_info:{auth:1,status:"Active"}});
    if(action.endsWith("_categories")) return Response.json([{category_id:"1",category_name:"Test"}]);
    if(action==="get_series")return Response.json([{series_id:90,name:"Test",category_id:"1"}]);
    if(action==="get_series_info")return Response.json({episodes:{1:[{id:7,episode_num:1,title:"T",container_extension:"mp4"}]}});
    return Response.json([{stream_id:101,name:"Test",category_id:"1",container_extension:"mp4"}]);
  },async()=>{permissions++;return true;}));
  const source={server:"http://fixture.invalid",username:"demo",password:"demo"};
  const list=await loadXtream(source);
  assert.equal(list.xtreamRoute,"Redirection suivie vers HTTPS.");
  assert.deepEqual(list.account.endpoints,["https://new.invalid/path/"]);
  assert.equal(list.items.length,3);
  for(const item of list.items.filter(x=>x.kind!=="series")) assert.match(item.url,/^https:\/\/new\.invalid\/path\//);
  const reopened=await loadXtream(source,undefined,undefined,list);
  assert.equal(reopened.xtreamRoute,undefined, "a cached list has not checked the current route");
  const episodes=await reopened.episodes("series-90");
  assert.match(episodes[0].url,/^https:\/\/new\.invalid\/path\/series\//);
  assert.equal(first,1);
  assert.equal(permissions,1);
});
