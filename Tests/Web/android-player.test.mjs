import test from "node:test";
import assert from "node:assert/strict";
import { createPlayer } from "../../web/player.mjs";

test("le lecteur Android utilise le transport du média choisi et le libère au changement de chaîne", (t) => {
  const commands = [];
  let allowed = true;
  const app = new URL("https://appassets.androidplatform.net/index.html");
  t.after(() => { delete globalThis.location; delete globalThis.window; });
  globalThis.location = app;
  globalThis.window = { prompt(name, payload) {
    assert.equal(name, "flux-android-media-v1");
    const command = JSON.parse(payload);
    commands.push(command);
    if (command.action === "close") return '{"ok":true}';
    return JSON.stringify(allowed ? {ok:true, url:"https://test.flux-media.invalid/video.mp4", session:"fixture"} : {ok:false});
  }};
  const video = Object.assign(new EventTarget(), {
    dataset:{kind:"movie"}, pause(){}, load(){}, removeAttribute(key){delete this[key];},
  });
  const player = createPlayer(video, () => {});
  const external = "https://provider.example/movie.mp4";
  player.play(external, false);
  assert.equal(video.src, "https://test.flux-media.invalid/video.mp4");
  assert.deepEqual(commands[0], {action:"open", url:external, interactive:true});
  player.play(app.origin + "/assets/film.mp4", false);
  assert.equal(video.src, app.origin + "/assets/film.mp4");
  assert.deepEqual(commands[1], {action:"close", session:"fixture"});
  allowed = false;
  player.play(external, false, [], 0, false);
  assert.deepEqual(commands[2], {action:"open", url:external, interactive:false});
  assert.equal(video.dataset.failed, "true");
  assert.equal(video.src, undefined);
  player.stop();
  assert.equal(commands.length, 3);
});
