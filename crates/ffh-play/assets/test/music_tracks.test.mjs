import test from "node:test";
import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { TITLE_TRACK, playlists } from "../app/music_tracks.js";

test("every recording ships, and only the title can play Morn Came and Went", () => {
  const game = new Set(playlists.flatMap((p) => p.tracks));
  assert.ok(!game.has(TITLE_TRACK));
  assert.equal(game.size, 5);
  assert.equal(new Set(playlists.find((p) => p.id === "soundtrack").tracks).size, 5);
  assert.deepEqual(playlists.find((p) => p.id === "wordless").tracks, ["lanterns-on-the-inland-sea", "the-first-thaw", "copper-market"]);
  for (const id of [...game, TITLE_TRACK]) assert.ok(existsSync(new URL(`../app/music/${id}.webm`, import.meta.url)), id);
});

test("no recording until a gesture and only the current one, including after a screen change", async () => {
  const loaded = [];
  const listeners = {};
  const addEventListener = (name, fn) => (listeners[name] = fn);
  const noop = () => {};
  const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  let audio;
  globalThis.document = { hidden: false, addEventListener };
  globalThis.addEventListener = addEventListener;
  globalThis.Audio = class {
    constructor() { audio = this; }
    set src(url) {
      this.url = new URL(url, "https://example.org/game/").href;
      loaded.push(this.url.split("/").pop());
    }
    hasAttribute() { return !!this.url; }
    removeAttribute() { this.url = null; }
    load() {}
    async play() { this.paused = false; }
    pause() { this.paused = true; }
  };
  globalThis.AudioContext = class {
    createMediaElementSource() { return { connect: noop }; }
    createGain() { return { connect: noop, gain: { cancelAndHoldAtTime: noop, linearRampToValueAtTime: noop } }; }
    async resume() { this.state = "running"; }
    async suspend() { this.state = "suspended"; }
  };
  const { music } = await import("../app/music.js");
  music.init();
  music.setTitle(true);
  listeners.keydown();
  assert.deepEqual(loaded, [], "a first visit stays silent until the player opts in");
  music.setOn(true);
  listeners.keydown();
  listeners.pointerup();
  assert.equal(audio.url, "https://example.org/game/app/music/morn-came-and-went.webm");
  assert.deepEqual(loaded, ["morn-came-and-went.webm"]);
  assert.equal(audio.loop, true);
  music.setPiece("wordless");
  assert.equal(loaded.length, 1);
  music.setTitle(false);
  await delay(350);
  assert.equal(audio.loop, false);
  assert.deepEqual(loaded, ["morn-came-and-went.webm", "lanterns-on-the-inland-sea.webm"]);
  audio.onended();
  assert.equal(loaded.at(-1), "the-first-thaw.webm");
  document.hidden = true;
  listeners.visibilitychange();
  assert.ok(audio.paused);
  music.setPiece("after-the-drums-of-time");
  assert.equal(loaded.length, 3);
  document.hidden = false;
  listeners.visibilitychange();
  assert.equal(loaded.at(-1), "after-the-drums-of-time.webm");
  assert.equal(audio.loop, true);
  music.setOn(false);
  music.setTitle(true);
  listeners.keydown();
  assert.equal(loaded.length, 4, "no track request with music off");
  music.setOn(true);
  assert.equal(loaded.at(-1), "morn-came-and-went.webm");
  assert.equal(music.piece, "after-the-drums-of-time");
  // A recording that fails: silence, no request per click, and another try on the next choice.
  audio.onerror();
  assert.equal(music.playing, false);
  const before = loaded.length;
  listeners.keydown();
  listeners.pointerup();
  assert.equal(loaded.length, before, "no retry on a click");
  music.setVolume(0.4);
  music.setTitle(false);
  assert.equal(loaded.at(-1), "after-the-drums-of-time.webm");
  assert.equal(music.playing, true);
  audio.onerror();
  music.setOn(false);
  music.setOn(true);
  assert.equal(loaded.length, before + 2, "switching the music on tries again");
  assert.equal(music.available, true);
});
