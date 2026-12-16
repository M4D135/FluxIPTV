import test from "node:test";
import assert from "node:assert/strict";
import {deskScale, catalogGroups, catalogComparator, releaseYear, channelLayout, posterLayout, displayDefaults} from "../../web/windows-display.mjs";
import {providerScore} from "../../web/metadata.mjs";

const groups=name=>catalogGroups(name,false,"fr",text=>text);
test("Windows reproduces the AppKit 1366 × 768 channel frames with a bottom dock",()=>{
  assert.equal(deskScale(1366,768),.71);
  assert.equal(deskScale(3840,2160),1.8);
  assert.equal(deskScale(720,405),.5);
  const a=channelLayout(1073,569.5,.71);
  assert.deepEqual([a.columns,a.rows],[5,3]);
  const first=[267.5+a.x,70+a.y,a.width,a.height], mac=[280.5,101,207,148.5];
  first.forEach((v,n)=>assert.ok(Math.abs(v-mac[n])<.5));
  assert.ok(Math.abs(3*a.height+4*a.rowGap-569.5)<.01);
});

test("Windows sizes the four layouts with whole rows, margins, captions and the banner",()=>{
  for(const [catalogLook,columns,rows] of [["sleeves",9,2],["large",5,1],["wide",4,2],["list",2,4]]) {
    const a=posterLayout({width:1073,height:569.5,scale:.71,prefs:{...displayDefaults,catalogLook}});
    assert.deepEqual([a.columns,a.rows],[columns,rows]);
    assert.ok(Math.abs(a.width*columns+(columns-1)*a.gap+2*a.x-1073)<.01);
    assert.ok(Math.abs(a.header+a.height*rows+(rows-1)*a.rowGap+2*a.y-569.5)<.01);
    for(const scale of [.5,.71,1,1.8]) for(const catalogSpacing of ["tight","airy","wide"]) {
      const prefs={...displayDefaults,catalogLook,catalogSpacing,sleeveNames:"shown",catalogDensity:"compact"};
      const b=posterLayout({width:1500*scale,height:820*scale,scale,prefs});
      assert.ok(b.width>0 && b.height>0 && b.columns>=2 && b.rows>=1 && b.header>=0);
      assert.ok(b.header+b.height+2*b.y<=820*scale+.01);
    }
  }
});
test("Letter, release year, primary genre, provider and month groups match the catalogue facts",()=>{
  const letters=groups("letter");
  assert.deepEqual(["FR - L’Été","Les saisons","The Last","001","Œuvre","映画"].map(title=>letters.key({title})),["E","S","L","0–9","O","#"]);
  const item={title:"FR - Dune (1975) [2021 VF]",genre:"ACTION, Drame",group:"FR 4K",added:Date.UTC(2022,7,1)};
  assert.equal(releaseYear(item),2021);
  assert.equal(releaseYear({...item,year:"2020-05-01"}),2020);
  assert.equal(releaseYear({title:"2001 (12345) (1850)"}),0);
  const genre=groups("genre"), key=genre.key(item);
  assert.equal(genre.key({genre:"Action · Guerre"}),key);
  assert.equal(genre.label(key),"Action");
  assert.equal(groups("provider").key(item),"FR 4K");
  const month=groups("added");
  assert.equal(month.label(month.key(item)).toLowerCase(),"août 2022");
  assert.equal(month.key({}),"?");
  assert.deepEqual(["?","2020","2025"].map(k=>[k]).sort(groups("year").compare).flat(),["2025","2020","?"]);
});

test("Rating order preserves thousandths, including hundred point and five star providers",()=>{
  assert.deepEqual(["7,9999",72,100,0,101,"unknown"].map(rating=>providerScore({rating})),[7999,7200,10000,undefined,undefined,undefined]);
  assert.equal(providerScore({rating_5based:4.2}),8400);
  const items=["7.91","7.99","8.95",null].map(rating=>({ratingMillis:providerScore({rating})}));
  const order=[...items].sort(catalogComparator("rating"));
  assert.deepEqual(order,[items[2],items[1],items[0],items[3]]);
  const g=groups("rating");
  assert.deepEqual(order.map(i=>g.key(i)),["★ 9 – 10","★ 8 – 9","★ 7 – 8","?"]);
});

import {hlsSettings,networkProfiles,desktopNetwork,variantLimit} from "../../web/stream-policy.mjs";
test("Desktop HLS does not cap adaptive quality at the window size, respecting explicit limits",()=>{
  assert.equal(hlsSettings(true,1500,true).capLevelToPlayerSize,false);
  assert.equal(hlsSettings(true,1500,false).capLevelToPlayerSize,true);
  const levels=[1000000,7000000,22000000].map(bitrate=>({bitrate}));
  assert.deepEqual([0,2,8,50].map(n=>variantLimit(levels,n)),[-1,0,1,2]);
  assert.equal(variantLimit([],8),-1);
  assert.deepEqual(desktopNetwork({...networkProfiles.stable,reconnectLive:"off",bitrateMbps:"8"}),
    {cacheMS:5000,stallTimeout:30,retries:3,bitrateMbps:8,reconnectLive:false,reconnectOnDemand:true});
  assert.equal(desktopNetwork({retries:0}).retries,0);
  assert.equal(desktopNetwork({cacheMS:"-5"}).cacheMS,1500);
});
