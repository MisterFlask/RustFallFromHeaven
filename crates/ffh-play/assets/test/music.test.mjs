// node --test: the music's player (app/music.js, docs/MUSIC.md) without Web Audio: the remembered
// switch, volume and piece. The recordings and their loading: music_tracks.test.mjs.
import test from "node:test";
import assert from "node:assert/strict";

// The player reads its remembered choice from localStorage in `init()`: a fake one, in place
// before the module is loaded.
const stored = new Map();
globalThis.localStorage = {
  getItem: (k) => (stored.has(k) ? stored.get(k) : null),
  setItem: (k, v) => stored.set(k, String(v)),
  removeItem: (k) => stored.delete(k),
};

const { music } = await import("../app/music.js");

test("music is off by default and remembers when the player turns it on", async () => {
  stored.delete("ffh.music");
  const { music: firstVisit } = await import("../app/music.js?firstVisit");
  firstVisit.init();
  assert.equal(firstVisit.on, false);
  firstVisit.setOn(true);
  const { music: nextVisit } = await import("../app/music.js?nextVisit");
  nextVisit.init();
  assert.equal(nextVisit.on, true);
});

test("music without Web Audio: no sound, no throw, the choice remembered", () => {
  assert.equal(music.available, false);
  stored.set("ffh.music", JSON.stringify({ on: false, volume: 0.3 }));
  assert.doesNotThrow(() => music.init());
  assert.equal(music.on, false, "init reads the remembered choice");
  assert.equal(music.volume, 0.3);
  assert.doesNotThrow(() => music.init(), "a second init is harmless");
  assert.equal(music.playing, false);
  assert.doesNotThrow(() => music.setOn(true));
  assert.equal(music.on, true);
  assert.equal(music.playing, false);
  assert.doesNotThrow(() => music.setVolume(2));
  assert.equal(music.volume, 1);
  assert.doesNotThrow(() => music.setVolume(-1));
  assert.equal(music.volume, 0);
  assert.doesNotThrow(() => music.setVolume(0.5));
  assert.equal(music.volume, 0.5);
  assert.doesNotThrow(() => music.setOn(false));
  assert.equal(music.on, false);
  const saved = JSON.parse(stored.get("ffh.music"));
  assert.equal(saved.on, false);
  assert.equal(saved.volume, 0.5);
});

test("music: the pieces, and the one chosen", async () => {
  // After the test above: init has read a remembered choice with no piece in it.
  assert.equal(music.piece, "soundtrack", "the mix when none is remembered");
  assert.equal(music.pieces.some((p) => p.id === "morn-came-and-went"), false);
  music.setPiece("morn-came-and-went");
  assert.equal(music.piece, "soundtrack", "the menu song is not a game choice");
  assert.doesNotThrow(() => music.setPiece("nope"));
  assert.equal(music.piece, "soundtrack", "an unknown id is ignored");
  music.setPiece("wordless");
  assert.equal(music.piece, "wordless");
  assert.equal(JSON.parse(stored.get("ffh.music")).piece, "wordless", "the choice remembered");
  assert.equal(music.playing, false);
  // A piece the game no longer has (the synthesized ones, removed 2027-01-01).
  stored.set("ffh.music", JSON.stringify({ on: true, volume: 0.3, piece: "vigil" }));
  const { music: later } = await import("../app/music.js?removedPiece");
  later.init();
  assert.equal(later.piece, "soundtrack", "a removed piece gives the mix");
  assert.equal(later.on, true);
  assert.equal(later.volume, 0.3);
});
