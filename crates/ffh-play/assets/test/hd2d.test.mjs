// node --test: the HD-2D mode's pure parts (app/r3d/hd2d, docs/HD2D.md) on the lab's scenes and the
// real type tables: what stands as a card where, the unit groups and their banners, the per-plot mood
// channel -- deterministic and a function of what the player knows. No WebGL here.
import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import zlib from "node:zlib";
import { fileURLToPath } from "node:url";
import * as St from "../app/state.js";

const data = JSON.parse(fs.readFileSync(fileURLToPath(new URL("../../r3d-lab/data.json", import.meta.url)), "utf8"));
St.setData(data);
const { buildMap, buildView, hd2d, settlements, riverBits, moods: moodScene, squads, wonders } = await import("../../r3d-lab/scenes.js");
const { World, KIND, RIVER_BANK, RIVER_HALF, RIVER_WANDER } = await import("../app/r3d/world.js");
await import("../app/r3d/assets/index.js");
const { SPRITES } = await import("../app/iso/sprites.js");
const { CARDS, GROUNDS, IMPROVEMENTS, RESOURCES } = await import("../app/r3d/hd2d/art/index.js");
const { unitSpriteKeys, civShortName } = await import("../app/iso.js");
const { stackFigures } = await import("../app/stacks.js");
const { dyeFor } = await import("../app/r3d/hd2d/civdye.js");
const { POSE_CLOTH } = await import("../app/pose_cloth.js");
const { KEY_POSES } = await import("../app/key_poses.js");
const { paintUnit } = await import("../app/unit_art.js");
const { bannerKey, boatCard, dressSpriteStatic, dressSpriteUnits, PX, SQUAD, squadSpots, WONDER, SITE_VIEW, standingSite } = await import("../app/r3d/hd2d/dress.js");
const { CITY_TIERS, cityKeys } = await import("../app/r3d/hd2d/cities.js");
const { IDLE, IDLE_FRAME, idleCard, idleLayout, SpriteLayer } = await import("../app/r3d/hd2d/sprites.js");
const { plotMoods, moodEmitters, M, CIV_MOOD, RELIGION_MOOD, combine } = await import("../app/r3d/hd2d/mood.js");
const { CLIFF } = await import("../app/r3d/hd2d/config.js");
const { Scene } = await import("../app/r3d/scene.js");
const { riverPoints, riverLevel, riverFall, cascadeFeet, riverMesh, SHEET, SHEET_SPAN, POOL } = await import("../app/r3d/rivers.js");

/** The atlas as the dressing sees it (hd2d/sprites.js SpriteAtlas): the PNG sprites, their owners'
 *  variants (`key@css`, recoloured as they load), their civilizations' dyes (`key~civ`) and the
 *  banners, which are drawn by code in the browser. */
const plain = (k) => k.split(/[@~]/)[0];
const atlas = {
  has: (k) => Object.hasOwn(SPRITES, plain(k)) || Object.hasOwn(CARDS, plain(k)) || k.startsWith("banner:") || k.startsWith("boat:"),
  info: (k) => SPRITES[plain(k)] ?? CARDS[plain(k)] ?? { w: 40, h: 150, box: [0, 0, 40, 150] },
  owned: (k, css) => `${k}@${css}`,
  dyed: (k, civ) => `${k}~${civ}`,
  put() {},
};

function scene(s) {
  St.setView(s.view);
  St.setMap(s.map);
  return new World(s.map, { cliff: CLIFF });
}

test("a large reveal replaces all static art and a farm only redraws nearby plots", async () => {
  const { Map3D } = await import("../app/r3d/map3d.js");
  const ground = Array(9).fill(".........");
  const map = buildMap(data, ground);
  const covered = { ...map, vis: map.vis.map(() => 0) };
  scene({ map: covered, view: buildView(data, {}) });
  const mv = Object.create(Map3D.prototype);
  const updates = [];
  const noop = () => {};
  Object.assign(mv, {
    view: { map: covered, overlay: {}, cam: { ts: 96 }, reduceMotion: () => true },
    cfg: {}, ts: 96, syncMs: {}, syncMeasures: 0,
    sea: { sync: noop }, ritual: { set: noop },
    scene: {
      setWorld: (_world, _map, changes) => updates.push(changes),
      setOwnerColors: noop, setInstances: noop, setPaint: noop,
      setParticles: noop, setMarks: noop, setMarkers: noop,
    },
  });
  mv.sync();
  mv.view.map = map;
  St.setMap(map);
  mv.sync();
  assert.equal(mv.syncMs.redressed, 81);
  assert.equal(updates[1], null, "rebuild in plot order instead of merging overlapping regions");
  const farm = buildMap(data, ground, { improvements: [[4, 4, "IMPROVEMENT_FARM"]] });
  mv.view.map = farm;
  St.setMap(farm);
  mv.sync();
  assert.deepEqual(updates[2], [40]);
  assert.equal(mv.syncMs.redressed, 25);
});

test("landscape and units expand a shared texture once, keeping every old and new image", async () => {
  const { SpriteAtlas } = await import("../app/r3d/hd2d/sprites.js");
  const capacities = [], uploads = [], released = [];
  const gl = {
    createTexture: () => ({}), getParameter: () => 8,
    bindTexture() {}, texParameteri() {}, pixelStorei() {}, generateMipmap() {},
    texStorage3D: (...args) => capacities.push(args.at(-1)),
    texSubImage3D: (...args) => uploads.push([args[4], args.at(-1)]),
    deleteTexture: (t) => released.push(t),
  };
  const atlas = new SpriteAtlas(gl, () => {}, 1);
  const tex = atlas.tex;
  const images = Array.from({ length: 4 }, (_, i) => ({ width: 30 + i, height: 17 }));
  function add(i) {
    atlas.put("card" + i, images[i]);
    return atlas.get("card" + i).layer;
  }
  assert.equal(add(0), 0);
  atlas.flush();
  uploads.length = 0;
  atlas.reserve(2);
  assert.equal(add(1), 1);
  atlas.reserve(4);
  assert.equal(add(2), 2);
  assert.equal(add(3), 3);
  atlas.flush();
  atlas.flush();
  assert.deepEqual(capacities, [1, 4]);
  assert.deepEqual(uploads, images.map((im, i) => [i, im]));
  assert.deepEqual(released, [tex]);
  assert.equal(atlas.stats.mips, 2);
});

test("software rendering waits for both sprite atlases and resumes if a drawing stalls", async () => {
  const { MapHd2d } = await import("../app/r3d/hd2d/index.js");
  const m = Object.create(MapHd2d.prototype);
  const atlas = { pending: 8 }, cityAtlas = { pending: 2 };
  m.sprites = { atlas, cityAtlas };
  assert.equal(m.waitForArt(10), false, "hardware rendering continues");
  m.software = true;
  assert.equal(m.waitForArt(20), true);
  atlas.pending = 0;
  cityAtlas.pending = 1;
  assert.equal(m.waitForArt(120), true);
  assert.equal(m.waitForArt(5020), false, "an unresponsive image cannot freeze the map");
  assert.equal(m.waitForArt(5100), false, "same batch does not restart the wait");
  cityAtlas.pending = 0;
  assert.equal(m.waitForArt(5120), false);
  atlas.pending = 5;
  assert.equal(m.waitForArt(5130), true);
  atlas.pending = 0;
  assert.equal(m.waitForArt(5140), false, "ready art appears immediately");
});

test("a requested map draws once, even if the renderer runs before the other overlays", async () => {
  const { MapView } = await import("../app/map.js");
  const { Map3D } = await import("../app/r3d/map3d.js");
  const pending = [], deleted = [];
  const raf = globalThis.requestAnimationFrame, doc = globalThis.document;
  try {
    globalThis.requestAnimationFrame = (f) => pending.push(f);
    globalThis.document = { body: { classList: { contains: () => false } } };
    const mv = Object.create(MapView.prototype), r = Object.create(Map3D.prototype);
    let draws = 0, mini = 0, hud = 0, busy = true;
    const fence = {};
    Object.assign(mv, {
      r3d: r, cam: { ts: 96 }, overlay: {}, reduceMotion: () => true,
      ctx: { setTransform() {}, clearRect() {} },
      drawMarkers() { hud++; }, drawMini() { mini++; },
    });
    Object.assign(r, {
      running: true, compiled: true, view: mv, cfg: {}, ts: 96, top: 0, renderedAt: null,
      frameFence: fence, render() { draws++; },
      gl: {
        TIMEOUT_EXPIRED: 1,
        clientWaitSync: (s, flags, timeout) => {
          assert.equal(s, fence);
          assert.equal(flags, 0);
          assert.equal(timeout, 0);
          return busy ? 1 : 2;
        },
        deleteSync: (s) => deleted.push(s),
      },
    });
    r.cam = {};
    r.hudDirty = true;
    r.loop();
    assert.equal(hud, 1, "pins and labels can refresh while the world is drawing");
    assert.equal(draws, 0);
    pending.length = 0;
    mv.request();
    r.loop();
    assert.equal(draws, 0);
    assert.equal(r.dirty, true);
    busy = false;
    r.loop();
    assert.equal(draws, 1);
    assert.deepEqual(deleted, [fence]);
    pending[0]();
    assert.equal(mini, 1);
    assert.equal(r.dirty, false, "the overlay callback leaves a painted map alone");
    mv.draw();
    assert.equal(r.dirty, true, "an immediate draw still asks for the map");
  } finally {
    if (raf === undefined) delete globalThis.requestAnimationFrame;
    else globalThis.requestAnimationFrame = raf;
    if (doc === undefined) delete globalThis.document;
    else globalThis.document = doc;
  }
});

test("standing hill improvements occupy the crown, with five individually grounded tribal huts", () => {
  const types = ["GOODY_HUT", "MINE", "COTTAGE", "FORT", "TOWER", "RUINS", "MANA_FIRE"];
  const improvements = types.map((type, n) => [n * 3 + 2, 4, `IMPROVEMENT_${type}`]);
  const map = buildMap(data, Array(9).fill("h".repeat(25)), { improvements,
    rivers: improvements.map(([x, y]) => [x, y, 1]) });
  const world = scene({ map, view: buildView(data, {}) });
  const dressed = dressSpriteStatic(world, map, atlas);
  for (const [x, y, type] of improvements) {
    const cards = dressed.list.filter((c) => c.vis?.[0] === x + 0.5 && c.vis?.[1] === y + 0.5);
    assert.equal(cards.length, type === "IMPROVEMENT_GOODY_HUT" ? 5 : 1);
    const oldBase = world.heightAt(x + 0.5, y);
    for (const c of cards) {
      assert.equal(c.landmark, type === "IMPROVEMENT_GOODY_HUT" || type === "IMPROVEMENT_RUINS", type);
      assert.ok(c.w < 0.8, "each building fits the plot");
      assert.ok(Math.abs(c.x - x - 0.5) < 0.5 && Math.abs(-c.z - y - 0.5) < 0.5, "inside the hill plot");
      assert.ok(c.y > oldBase + 0.04, "stands above the old front-edge hill foot");
      assert.ok(world.riverDist(c.x, -c.z) >= RIVER_BANK, "outside the river channel");
      if (cards.length === 5) {
        assert.ok(Math.abs(c.y - world.heightAt(c.x, -c.z)) < 1e-9, "each hut's foot meets its own terrain");
        continue;
      }
      // A work's painted ground (a diamond reaching back from the foot, as deep as the card is wide)
      // lies on the land. At the summit it lay over the ground falling away behind the foot, which
      // read as floating: its middle stood well over the land, and the whole of it on average.
      const half = c.w / 2;
      const over = [[0, 0], [0, 0.5], [0, 1], [-1, 0.5], [1, 0.5]].map(([u, v]) => c.y - world.heightAt(c.x + u * half, -c.z + v * c.w));
      assert.ok(over[1] < 0.03, `${type}: the middle of its painted ground is on the land (${over[1].toFixed(3)} over it)`);
      assert.ok(Math.abs(over.reduce((a, b) => a + b) / over.length) < 0.04, `${type}: its painted ground lies on the land on average`);
      // An isometric work's painted ground is draped on the land: every ground vertex at the
      // land's height where it lies, the top row standing over the corners' row.
      if (!c.key.startsWith("bld_site_")) {
        assert.ok(c.drape, `${type}: draped`);
        const { cols, rows, v } = c.drape;
        for (let j = 0; j < rows; j++) for (let i = 0; i < cols; i++) {
          const k = (j * cols + i) * 6;
          if (j < rows - 1) {
            assert.equal(v[k + 5], 0);
            assert.ok(Math.abs(v[k + 3] - world.heightAt(v[k + 2], -v[k + 4])) < 0.01, `${type}: draped vertex on the land`);
          } else assert.ok(v[k + 5] > 0 && v[k + 3] === v[k - cols * 6 + 3], `${type}: the top row stands over the corners`);
        }
      }
    }
    if (cards.length === 5) {
      assert.equal(new Set(cards.map((c) => `${c.x},${c.z}`)).size, 5, "five separate buildings");
      assert.ok(cards.every((c) => c.w < 0.25), "huts are smaller than the original building");
    }
  }
  const flat = buildMap(data, Array(5).fill("....."), { improvements: [[2, 2, "IMPROVEMENT_GOODY_HUT"]] });
  assert.equal(dressSpriteStatic(scene({ map: flat, view: buildView(data, {}) }), flat, atlas).list.length, 5);
});

test("Quarry exposes the cut rock, Smoke paints the ash under its plume and Mine uses its own card", async () => {
  const { staticEnv, dressStatic } = await import("../app/r3d/dress.js");
  for (const [terrain, type, asset] of [["h", "QUARRY", "imp.quarry"], [".", "QUARRY", "imp.quarry"],
    ["f", "SMOKE", null], ["j", "SMOKE", null], ["h", "MINE", null]]) {
    const map = buildMap(data, Array(5).fill(terrain.repeat(5)), { improvements: [[2, 2, "IMPROVEMENT_" + type]] });
    const world = scene({ map, view: buildView(data, {}) });
    const env = staticEnv(world);
    const cards = dressSpriteStatic(world, map, atlas, env);
    env.claims = cards.claims;
    const site = standingSite(world, map, atlas, 12);
    assert.equal(site?.key ?? null, type === "MINE" ? "bld_site_mine" : null);
    assert.equal(env.claims.improvement.has(12), type === "MINE");
    const { list, emitters } = dressStatic(world, map, null, env).byPlot.get(12);
    assert.deepEqual(list.filter((p) => p.asset.startsWith("imp.")).map((p) => p.asset), asset ? [asset] : []);
    if (type === "SMOKE") {
      assert.equal(cards.list.filter((c) => c.key === "yard_ash").length, 1);
      assert.ok(dressStatic(world, map).byPlot.get(12).list.some((p) => p.asset === "imp.ash"));
      assert.ok(emitters.some((e) => e.smoke && e.count && e.rise > 0), "plume above the ash");
      assert.ok(emitters.every((e) => e.smoke), "no sparks until a fire starts");
    }
  }
});

test("painted farm buildings keep the field layout, vines, paddock and livestock", async () => {
  const { staticEnv, dressStatic } = await import("../app/r3d/dress.js");
  for (const [type, buildings, retained] of [
    ["FARM", ["imp.barn", "imp.haystacks"], []],
    ["PLANTATION", ["imp.shed"], ["imp.croprows"]],
    ["WINERY", ["imp.press"], ["imp.vines"]],
    ["PASTURE", ["imp.shelter"], ["imp.paddock", "anim.cow"]],
  ]) {
    const map = buildMap(data, Array(5).fill("....."), { improvements: [[2, 2, "IMPROVEMENT_" + type]] });
    const world = scene({ map, view: buildView(data, {}) });
    const env = staticEnv(world);
    const cards = dressSpriteStatic(world, map, atlas, env);
    assert.equal(cards.list.filter((c) => c.key.startsWith("yard_")).length, buildings.length, type);
    assert.deepEqual(cards.claims.parts.get(12), new Set(buildings));
    assert.ok(!cards.claims.improvement.has(12));
    const models = () => dressStatic(world, map, null, env).byPlot.get(12).list.map((p) => p.asset);
    const before = models();
    env.claims = cards.claims;
    const after = models();
    for (const model of buildings) assert.ok(before.includes(model) && !after.includes(model), model);
    for (const model of retained) assert.ok(after.includes(model), model);
  }
});

test("turning the map keeps each planted yard, the ash and the quarry on their own plots", async () => {
  const { setTurn, turnedMap, plotTo } = await import("../app/r3d/turn.js");
  const { staticEnv, dressStatic } = await import("../app/r3d/dress.js");
  const { fieldLayout, riversAround } = await import("../app/r3d/fields.js");
  const game = buildMap(data, Array(7).fill(".".repeat(12)), {
    wrap: true, rivers: [[3, 2, 2]],
    improvements: [[3, 2, "IMPROVEMENT_FARM"], [5, 3, "IMPROVEMENT_SMOKE"], [8, 4, "IMPROVEMENT_QUARRY"]],
  });
  scene({ map: game, view: buildView(data, {}) });
  let barnKey;
  try {
    for (const dir of [0, 1, 2, 3]) {
      setTurn(dir, 1, game);
      const map = turnedMap(game), world = new World(map, { cliff: CLIFF });
      const env = staticEnv(world);
      const cards = dressSpriteStatic(world, map, atlas, env);
      env.claims = cards.claims;
      const [x, y] = plotTo(3, 2);
      const barn = cards.list.find((c) => /^yard_(barn|granary)/.test(c.key));
      const { yard } = fieldLayout(2 * game.w + 3, "IMPROVEMENT_FARM", null, riversAround(world, map, x, y));
      barnKey ??= barn.key;
      assert.equal(barn.key, barnKey);
      assert.ok(Math.abs(barn.x - (x + 0.5 + yard.x)) < 1e-6);
      assert.ok(Math.abs(barn.z - (yard.z + 0.07 - y - 0.5)) < 1e-6);
      const index = ([u, v]) => v * map.w + u;
      const smoke = index(plotTo(5, 3)), quarry = index(plotTo(8, 4));
      const { byPlot } = dressStatic(world, map, [smoke, quarry], env);
      assert.ok(cards.claims.parts.get(smoke).has("imp.ash"));
      assert.ok(byPlot.get(smoke).emitters.some((e) => e.smoke));
      assert.ok(byPlot.get(quarry).list.some((p) => p.asset === "imp.quarry"));
    }
  } finally {
    setTurn(0, 0, game);
  }
});

test("card sites have distinct art and successive settlements and pirate ports grow", () => {
  const keys = ["CANAL", "CAUSEWAY", "SIEGE_LINES", "TRENCH", "WAYSIDE_SHRINE", "TRADING_POST", "CAIRN", "SPIDER_NEST"];
  for (const type of keys) {
    assert.equal(IMPROVEMENTS["IMPROVEMENT_" + type], "bld_site_" + type.toLowerCase());
  }
  for (const line of [["COTTAGE", "HAMLET", "VILLAGE", "TOWN", "ENCLAVE"], ["PIRATE_COVE", "PIRATE_HARBOR", "PIRATE_PORT"]]) {
    let last = 0;
    for (const type of line) {
      const art = CARDS[IMPROVEMENTS["IMPROVEMENT_" + type]];
      const width = art.w * (art.pixelScale ?? 1);
      assert.ok(width > last, type + " widens the footprint");
      last = width;
    }
  }
});

test("mana-producing landmarks replace their own deposits in sprite and model dressing", async () => {
  const { SITE_MANA, improvementContainsMana } = await import("../app/mana-art.js");
  const { dressStatic } = await import("../app/r3d/dress.js");
  const rules = JSON.parse(fs.readFileSync(new URL("../../../../data/json/improvements.jsonc", import.meta.url), "utf8").replace(/^\s*\/\/.*$/gm, ""));
  const sites = rules.filter((r) => r.bonus_convert?.startsWith("BONUS_MANA_"));
  assert.equal(Object.keys(SITE_MANA).length, sites.length, "covers every mana-producing world improvement");
  for (const site of sites) {
    for (const bonus of [site.bonus_convert, "BONUS_MANA"]) {
      assert.ok(improvementContainsMana(site.type, bonus));
      const map = buildMap(data, Array(5).fill("....."), { improvements: [[2, 2, site.type]], bonuses: [[2, 2, bonus]] });
      const world = scene({ map, view: buildView(data, {}) });
      const sprites = dressSpriteStatic(world, map, atlas);
      assert.ok(sprites.claims.bonus.has(12), "claims the hidden resource model too");
      assert.equal(sprites.list.length, 1, "only the landmark card is drawn");
      assert.ok(!dressStatic(world, map).list.some((r) => r.asset.startsWith("res.")), "no 3D resource underneath");
    }
  }
  assert.equal(improvementContainsMana("IMPROVEMENT_MINE", "BONUS_MANA_FIRE"), false);
  assert.equal(improvementContainsMana("IMPROVEMENT_MIRROR_OF_HEAVEN", "BONUS_GOLD"), false);
  assert.equal(improvementContainsMana("IMPROVEMENT_MIRROR_OF_HEAVEN", "BONUS_MANA_WATER"), false);
});

test("mana deposits and connected nodes retain distinct sphere cards", async () => {
  const { mana } = await import("../../r3d-lab/scenes.js");
  const s = mana(data);
  const world = scene(s);
  const dressed = dressSpriteStatic(world, s.map, atlas);
  const deposits = dressed.list.filter((c) => c.key.startsWith("res_mana_") || c.key === "res_site_mana_ice");
  assert.ok(deposits.every((r) => r.resource && !r.landmark), "bare mana uses the resource treatment");
  assert.equal(deposits.length, 18, "connected shrines and Letum Frigus contain their deposits");
  assert.equal(new Set(deposits.map((c) => c.key)).size, 18);
  const nodes = dressed.list.filter((c) => c.key.startsWith("feat_mana_"));
  assert.equal(new Set(nodes.map((c) => c.key)).size, 17, "every ordinary connected node has its own art");
  assert.equal(nodes.length, 34, "a deposit whose mana counts stands as its node");
  assert.equal(dressed.claims.bonus.size, 53, "the renderer replaces every generic marker");
});

test("a deposit whose mana counts (mana_on) is drawn as its sphere's shrine, one that does not as a deposit", async () => {
  const { drawnImprovement } = await import("../app/mana-art.js");
  assert.equal(drawnImprovement(null, "BONUS_MANA_FIRE", true), "IMPROVEMENT_MANA_FIRE");
  assert.equal(drawnImprovement(null, "BONUS_MANA_FIRE", false), null);
  assert.equal(drawnImprovement("IMPROVEMENT_MINE", "BONUS_MANA_FIRE", true), "IMPROVEMENT_MINE");
  assert.equal(drawnImprovement(null, "BONUS_GOLD", true), null);
  const { dressStatic } = await import("../app/r3d/dress.js");
  for (const on of [false, true]) {
    const map = buildMap(data, Array(5).fill("....."), { bonuses: [[2, 2, "BONUS_MANA_FIRE"]], mana_on: on ? [[2, 2]] : [] });
    const world = scene({ map, view: buildView(data, {}) });
    const keys = dressSpriteStatic(world, map, atlas).list.map((c) => c.key);
    assert.deepEqual(keys, [on ? "feat_mana_fire" : "res_mana_fire"], `mana_on ${on}`);
    if (on) assert.equal(dressStatic(world, map).list.some((r) => r.asset.startsWith("res.")), false, "no 3D resource under the shrine");
  }
});

/** The pixels of an 8-bit RGBA, non-interlaced PNG (the app's sprites and strips all are):
 *  `{ w, h, px }`, `px` row-major RGBA. */
function readPng(file) {
  const b = fs.readFileSync(file);
  const w = b.readUInt32BE(16);
  const h = b.readUInt32BE(20);
  assert.deepEqual([b[24], b[25], b[28]], [8, 6, 0], `${file}: 8-bit RGBA, not interlaced`);
  const idat = [];
  for (let o = 8; o < b.length; o += 12 + b.readUInt32BE(o)) {
    if (b.toString("latin1", o + 4, o + 8) === "IDAT") idat.push(b.subarray(o + 8, o + 8 + b.readUInt32BE(o)));
  }
  const raw = zlib.inflateSync(Buffer.concat(idat));
  const px = new Uint8Array(w * h * 4);
  const row = w * 4;
  for (let y = 0; y < h; y++) {
    const f = raw[y * (row + 1)];
    for (let x = 0; x < row; x++) {
      const v = raw[y * (row + 1) + 1 + x];
      const a = x >= 4 ? px[y * row + x - 4] : 0;
      const up = y ? px[(y - 1) * row + x] : 0;
      const c = x >= 4 && y ? px[(y - 1) * row + x - 4] : 0;
      const p = a + up - c;
      const pa = Math.abs(p - a), pb = Math.abs(p - up), pc = Math.abs(p - c);
      const pred = [0, a, up, (a + up) >> 1, pa <= pb && pa <= pc ? a : pb <= pc ? up : c][f];
      px[y * row + x] = (v + pred) & 255;
    }
  }
  return { w, h, px };
}

test("each local cloth sample reaches the owner's colour in its shipped drawing", () => {
  const saved = globalThis.document;
  try {
    for (const [key, poses] of Object.entries(POSE_CLOTH)) {
      const short = key.slice(5);
      assert.ok(SPRITES[key], key);
      for (const [name, regions] of Object.entries(poses)) {
        const pose = name === "idle" ? null : name;
        assert.ok(!pose || KEY_POSES[short].includes(pose), key);
        const file = pose ? `../app/pose/${short}_${pose}.png` : `../app/iso/${key}.png`;
        const { w, h, px } = readPng(new URL(file, import.meta.url));
        for (const [x, y, right, bottom, rgb, radius] of regions) {
          assert.ok(0 <= x && x < right && right <= w && 0 <= y && y < bottom && bottom <= h, file);
          assert.ok(0 <= rgb && rgb <= 0xffffff && radius > 0, file);
        }
        const paint = (dye) => {
          const data = px.slice();
          const ctx = { drawImage() {}, getImageData: () => ({ data }), putImageData() {}, setTransform() {} };
          globalThis.document = { createElement: () => ({ getContext: () => ctx }) };
          paintUnit({ width: w, height: h }, { key, drawn: true, dye }, w, h, { pose });
          return data;
        };
        const red = paint("bannor"), green = paint("ljosalfar");
        assert.ok(red.some((v, i) => v !== green[i]), file);
      }
    }
  } finally {
    if (saved === undefined) delete globalThis.document;
    else globalThis.document = saved;
  }
});

test("every unit type of the game stands as a sprite of the isometric renderer's", () => {
  for (let t = 0; t < data.tables.UnitType.length; t++) {
    const key = unitSpriteKeys(t, null).find((k) => Object.hasOwn(SPRITES, k));
    assert.ok(key, `${data.tables.UnitType[t].type} has no sprite`);
    assert.ok(IDLE[key], `${key} has no idle`);
  }
});

/** A stack's figures in a dressing: the cards whose uid is one of its units' ids. */
const figuresOf = (list, st) => {
  const ids = new Set(st.units.map((u) => String(u.id)));
  return list.filter((r) => !r.banner && ids.has(r.uid));
};
const spriteOf = (u) => {
  const civ = civShortName(u.owner);
  const key = unitSpriteKeys(u.type, civ).find((k) => atlas.has(k));
  return dyeFor(key, civ) ? atlas.dyed(key, civ) : key;
};

/** A field standard travels with its stack. A garrison can share the town's static one. */
function checkBanner(list, towns, st) {
  const standard = list.filter((r) => r.banner && r.uid === `${st.top.id}:b`);
  const city = St.cityAt(st.x, st.y);
  const shared = city?.owner === st.top.owner;
  const flags = towns.filter((r) => r.banner && Math.floor(r.x) === st.x && Math.floor(-r.z) === st.y);
  assert.equal(flags.length, city ? 1 : 0, "one civic flag per town");
  assert.equal(standard.length, shared ? 0 : 1, "one standard per owner on this plot");
  assert.equal(st.anchor.banner, standard[0], "badge follows the field standard");
  if (city && !shared) assert.notEqual(standard[0].key, flags[0].key, "a visitor keeps its own colours");
}

test("a stack without squads is one figure, its head, under its owner's banner", () => {
  const s = hd2d(data);
  const w = scene(s);
  const towns = dressSpriteStatic(w, s.map, atlas).list;
  const { list, stacks } = dressSpriteUnits(w, s.map, atlas);
  assert.equal(stacks.length, St.S.unitsAt.size);
  for (const st of stacks) {
    const figures = figuresOf(list, st);
    assert.equal(figures.length, 1, `${figures.length} figures`);
    assert.equal(figures[0].uid, String(st.top.id));
    assert.equal(figures[0].key, spriteOf(st.top));
    checkBanner(list, towns, st);
    assert.equal(st.reach, 0);
    for (const r of figures) assert.ok(r.shadow && r.bias > 0, "figures cast shadows and stand before the buildings");
  }
  // The same state, the same cards.
  assert.deepEqual(dressSpriteUnits(w, s.map, atlas).list, list);
});

test("every figure keeps its own tier shield, however alike its squad", () => {
  const city = { id: 8, owner: 0, x: 4, y: 4, size: 2 };
  const map = buildMap(data, Array(8).fill("........"), { cities: [city] });
  const players = [{ civ: "CIVILIZATION_BANNOR" }];
  const drawn = [];
  const cache = { ...atlas, dyed(key, civ, style) {
    drawn.push(style);
    return `${key}~${style.id}`;
  } };
  const draw = (units, x = 2) => {
    const view = buildView(data, { players, cities: [city], units:
      units.map(([type]) => ({ type: "UNIT_" + type, x, y: 4 })) });
    view.units.forEach((unit, i) => { unit.look = { primary: i, metal: units[i][1] }; });
    drawn.length = 0;
    const { list } = dressSpriteUnits(scene({ map, view }), map, cache);
    return list.find((r) => r.banner)?.key;
  };
  const PromotionType = ["MAULER", "DUELIST"].map((p) => ({ type: "PROMOTION_ARCHETYPE_" + p }));
  St.setData({ ...data, tables: { ...data.tables, PromotionType } });
  try {
    const axe = ["AXEMAN", 1], sword = ["SWORDSMAN", 1], basic = ["WARRIOR", 1];
    const flag = draw([axe]);
    assert.ok(flag);
    assert.deepEqual(drawn.map((s) => [s.tier, s.metal]), [[2, 1]]);
    // One tier, or several: the same flag, and each its own shield.
    assert.equal(draw([axe, sword]), flag);
    assert.deepEqual(drawn.map((s) => [s.tier, s.metal]), [[2, 1], [2, 1]]);
    assert.equal(draw([axe, basic]), flag);
    assert.deepEqual(drawn.map((s) => s.tier), [2, 1]);
    assert.equal(draw([axe, ["SWORDSMAN", 3]]), flag);
    assert.deepEqual(drawn.map((s) => [s.tier, s.metal]), [[2, 1], [2, 3]]);
    assert.equal(draw([axe, sword], city.x), undefined);
    assert.deepEqual(drawn.map((s) => s.tier), [2, 2]);
  } finally {
    St.setData(data);
  }
});

test("the shared flag never borrows the first fighter's primary seal", () => {
  const saved = globalThis.OffscreenCanvas;
  const render = (seal) => {
    const pixels = [];
    globalThis.OffscreenCanvas = class {
      constructor(w, h) { this.height = h; }
      getContext() {
        return { canvas: this, fillRect(...args) { pixels.push([this.fillStyle, ...args]); } };
      }
    };
    const key = bannerKey({ has: () => false, put() {} }, "#b3262a", "bannor", { tier: 3, metal: 2, seal });
    return { key, pixels };
  };
  try {
    assert.deepEqual(render("duelist"), render(null));
  } finally {
    if (saved === undefined) delete globalThis.OffscreenCanvas;
    else globalThis.OffscreenCanvas = saved;
  }
});

test("a visiting stack and its host show both owners' standards", () => {
  const s = squads(data);
  const town = s.view.cities[0];
  town.owner = 1;
  const w = scene(s);
  const towns = dressSpriteStatic(w, s.map, atlas).list;
  const { list, stacks } = dressSpriteUnits(w, s.map, atlas);
  const visitor = stacks.find((st) => st.x === town.x && st.y === town.y);
  assert.notEqual(visitor.top.owner, town.owner);
  checkBanner(list, towns, visitor);
});

async function checkBadgeClearance(worldMap, list, stacks) {
  const { MapHd2d } = await import("../app/r3d/hd2d/index.js");
  const { DEFAULTS_HD2D } = await import("../app/r3d/hd2d/config.js");
  const { BANNER_SWAY } = await import("../app/r3d/hd2d/shaders.js");
  const view = { vw: 900, vh: 580, map: worldMap, cam: {} };
  const map = Object.assign(Object.create(MapHd2d.prototype), { view, top: 0, cfg: { ...DEFAULTS_HD2D, lean: 1 } });
  for (const st of stacks) {
    const figures = figuresOf(list, st);
    view.cam = { cx: st.x + 0.5, cy: st.y + 0.5 };
    for (const zoom of [46, 96, 220]) {
      const cam = map.camera(zoom);
      // A camera-facing card has constant depth. Its screen height follows directly
      // from its visible art and the focal length, independent of the camera pitch.
      const top = Math.min(...figures.map((f) => {
        const art = atlas.info(f.key);
        const foot = map.project(cam, [f.x, f.y, f.z]);
        const ink = f.h * (art.h - art.box[1]) / art.h;
        return foot.y - ink * cam.vh / (2 * cam.tan[1] * foot.depth);
      }));
      const p = map.projectStack(cam, st.anchor);
      assert.ok(Math.abs(p.y - top) < 0.001, `zoom ${zoom}: ${p.y} vs ${top}`);
      assert.ok(map.projectStack(cam, st.anchor, 0.04).y < p.y, "space above the health bar");
      if (zoom < 60) continue;
      const width = 58;
      const left = map.stackBadgeX(cam, st, p.x, zoom, width);
      if (st.onCity) {
        assert.ok(st.anchor.x < st.x + 0.5 ? left + width < p.x : left > p.x, "outside the gate");
      } else {
        const b = st.anchor.banner;
        const foot = map.project(cam, [b.x, b.y, b.z]);
        const px = cam.vh / (2 * cam.tan[1] * foot.depth);
        const right = foot.x + (b.w * (1 - b.anchor) + BANNER_SWAY) * px;
        assert.ok(left > right, "crest stays clear at full stretch");
      }
      assert.ok(map.stackBadgeX(cam, st, cam.vw - 1, zoom, width) + width <= cam.vw);
      assert.ok(map.stackBadgeX(cam, st, 1, zoom, width) >= 0);
    }
  }
}

test("badges clear every rank and the waving standard as the camera pitches down", async () => {
  const s = squads(data);
  const { list, stacks } = dressSpriteUnits(scene(s), s.map, atlas);
  await checkBadgeClearance(s.map, list, stacks);
});

test("resource pins meet the painted top of a deposit, including on hills and wrapped copies", async () => {
  const { MapHd2d } = await import("../app/r3d/hd2d/index.js");
  const { DEFAULTS_HD2D } = await import("../app/r3d/hd2d/config.js");
  const map = buildMap(data, Array(7).fill("hhhhhhh"), {
    owners: [[0, 0, 6, 6, 0]], bonuses: [[3, 3, "BONUS_MANA_SPIRIT"], [1, 2, "BONUS_PIG"]], hidden: [[1, 2]],
  });
  const players = [{ civ: "CIVILIZATION_SHEAIM" }];
  const w = scene({ map, view: buildView(data, { players }) });
  const spriteStatic = dressSpriteStatic(w, map, atlas, { unitAt: new Set(), cityAt: new Map() });
  const view = { vw: 900, vh: 580, map, cam: { cx: 3.5, cy: 3.5 } };
  const r = Object.assign(Object.create(MapHd2d.prototype), { view, top: 0, cfg: DEFAULTS_HD2D, spriteStatic, sprites: { atlas } });
  const i = 3 * map.w + 3;
  const c = spriteStatic.resources.get(i);
  assert.equal(c.key, "res_mana_spirit");
  assert.equal(spriteStatic.resources.size, 1);
  assert.equal(r.projectResource(r.camera(96), 2 * map.w + 1, 0), null);
  const art = atlas.info(c.key);
  for (const zoom of [46, 96, 220]) {
    for (const copy of [0, map.w]) {
      view.cam.cx = 3.5 + copy;
      const cam = r.camera(zoom);
      const foot = r.project(cam, [c.x + copy, c.y, c.z]);
      const ink = c.h * (1 - (art.box?.[1] ?? 0) / art.h);
      const pin = r.projectResource(cam, i, copy);
      const px = cam.vh / (2 * cam.tan[1] * foot.depth);
      assert.ok(Math.abs(pin.y - (foot.y - ink * px)) < 0.001);
      assert.ok(Math.abs(pin.x - foot.x) < c.w * px / 2);
    }
  }
  view.cam.cx = 3.5;
  const cam = r.camera(96);
  const pin = r.projectResource(cam, i, 0);
  St.setView(buildView(data, { players, units: [{ type: "UNIT_WARRIOR", x: 3, y: 3 }] }));
  assert.ok(r.projectResource(cam, i, 0).x < pin.x, "give the unit the centre");
});

test("a garrison clears the city plate, its capital star and its Wonder ribbon", async () => {
  const { cityPlateLayout } = await import("../app/r3d/hud.js");
  for (const city of [{}, { capital: true }, { wonder: 0 }, { capital: true, wonder: 1 }, { winter: "x" }, { capital: true, wonder: 1, winter: "x" }, { capital: true, hold: { state: "target" } }, { wonder: 1, hold: { state: "held" } }]) {
    for (const fs of [10, 12, 15]) {
      const plate = cityPlateLayout(city, fs, 110, 120);
      assert.ok(plate.centre - plate.h / 2 - plate.above >= 122 - 1e-6);
      assert.equal(plate.wfs > 0, city.wonder != null || !!city.winter || city.hold?.state === "held");
      if (city.wonder != null && (city.winter || city.hold)) assert.ok(plate.above >= 2 * (plate.wfs + 7), "a ribbon each");
      if (city.capital) assert.ok(plate.above >= fs * 0.77);
      assert.equal(cityPlateLayout(city, fs, 110, 32).centre, 110);
      assert.equal(cityPlateLayout(city, fs, 110).centre, 110);
      // Over a painted town the plate and the guard pips under it clear the roofs, whoever is at the gate.
      const over = cityPlateLayout(city, fs, 110, 120, 60);
      assert.ok(over.centre + over.h / 2 + 3 + Math.max(7, fs * 0.72) < 60);
    }
  }
});

test("strategic zoom only repeats an owner's label for a detached or focused stack", async () => {
  const { OwnerLabelLayout } = await import("../app/r3d/hud.js");
  const layout = new OwnerLabelLayout({ vw: 940, vh: 330 });
  const pin = (x, y, owner = 0) => ({ s: { top: { owner } }, x, y, rw: 12, r: 10 });
  const put = (p) => layout.placeOwner(p, 80, 28);
  assert.equal(put(pin(120, 0)), null, "offscreen label");
  assert.ok(put(pin(120, 70)), "failed placement does not claim the area");
  assert.equal(put(pin(220, 135)), null, "same group");
  assert.ok(put(pin(230, 135, 1)), "a different army");
  assert.ok(put({ ...pin(75, 170), hovered: true }), "inspecting a neighbour");
  assert.ok(put(pin(560, 135)), "a separate front");
});

test("the strategic view names only enemies and the stack in focus, and drops the small marks", async () => {
  const { namesOwner, smallMarkAlpha } = await import("../app/r3d/hud.js");
  const pin = (rel, o = {}) => ({ s: { picked: !!o.picked }, rel, hovered: !!o.hovered });
  assert.ok(namesOwner(pin("enemy")));
  for (const rel of ["own", "peace", "ally"]) {
    assert.ok(!namesOwner(pin(rel)), rel);
    assert.ok(namesOwner(pin(rel, { picked: true })) && namesOwner(pin(rel, { hovered: true })), rel);
  }
  assert.equal(smallMarkAlpha(96), 1);
  assert.equal(smallMarkAlpha(72), 1);
  assert.ok(smallMarkAlpha(56) > 0.3 && smallMarkAlpha(56) < 0.9);
  assert.ok(smallMarkAlpha(40) < 0.05);
  assert.equal(smallMarkAlpha(28), 0);
});

test("an army beside a city keeps the nameplate clear when its own front is open", async () => {
  const { OwnerLabelLayout } = await import("../app/r3d/hud.js");
  const { world, map, view } = garrisonScene(riders, { field: true });
  const [stack] = dressSpriteUnits(world, map, atlas).stacks;
  const layout = new OwnerLabelLayout({ vw: 800, vh: 540, map, labelObstacles: [[380, 210, 780, 407]] });
  const tag = (s = stack, x = 291) => ({ s, p: { x: x + 19, y: 212 }, x, y: 186, w: 38, h: 19, foot: () => 259 });
  assert.deepEqual(layout.placeTag(tag(), [], 96), { spot: 0, x: 291, y: 186 }, "over its figures while that is free");
  const plate = [226, 181, 417, 211];
  layout.add(plate);
  const clear = (at, box) => at.x >= box[2] || at.x + 38 <= box[0] || at.y >= box[3] || at.y + 19 <= box[1];
  const at = layout.placeTag(tag(), [], 96);
  assert.ok(at.spot > 0 && clear(at, plate), "off the city's plate");
  assert.ok(Math.hypot(at.x - 291, at.y - 186) < 96 / 2, "still by its own ranks");
  assert.ok(layout.footFree(stack));
  assert.ok(!layout.footFree({ ...stack, onCity: true }));
  assert.ok(!layout.footFree({ ...stack, halfDepth: undefined }));
  const front = (stack.y - 1) * map.w + stack.x;
  map.city[front] = 3;
  assert.ok(!layout.footFree(stack), "a city just below");
  map.city[front] = -1;
  try {
    St.setView({ ...view, units: [{ ...view.units[0], y: stack.y - 1 }] });
    assert.ok(!layout.footFree(stack), "another army just below");
  } finally {
    St.setView(view);
  }
});

test("stack tags never cover each other: moved apart, or shared by one owner with no room left", async () => {
  const { OwnerLabelLayout, layoutTags } = await import("../app/r3d/hud.js");
  const map = { w: 10, city: Array(100).fill(-1) };
  const tag = (k, x, y, extra = {}) => ({
    s: { k, x: k, y: 5, top: { owner: 1 }, onCity: true }, rel: "enemy", own: false, F: 100, level: 1,
    p: { x: x + 15, y: y + 26 }, x, y, w: 30, h: 19, foot: () => y + 80, ...extra,
  });
  const covers = (a, b) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
  // A column of stacks closer together than their tags are tall.
  const column = () => [tag(1, 200, 200, { level: 3 }), tag(2, 204, 210), tag(3, 198, 219), tag(4, 202, 228)];
  const tags = column();
  const spots = layoutTags(new OwnerLabelLayout({ vw: 800, vh: 540, map }), tags, [], 96);
  assert.deepEqual([tags[0].x, tags[0].y], [200, 200], "the greatest threat keeps its place");
  for (const a of tags) for (const b of tags) if (a !== b) assert.ok(!covers(a, b), `${a.s.k} over ${b.s.k}`);
  assert.ok(tags.every((t) => !t.host));
  // The next frame's places are this one's.
  const again = column();
  layoutTags(new OwnerLabelLayout({ vw: 800, vh: 540, map }), again, [], 96, spots);
  assert.deepEqual(again.map((t) => [t.x, t.y]), tags.map((t) => [t.x, t.y]));
  // Walled in: the weaker stack shares the tag of its owner's stronger one; another owner's, and
  // your own, stay over their figures.
  const boxed = (extra) => {
    const labels = new OwnerLabelLayout({ vw: 800, vh: 540, map, labelObstacles: [[0, 0, 800, 199], [0, 220, 800, 540], [0, 0, 199, 540], [231, 0, 800, 540]] });
    const pair = [tag(1, 200, 200, { level: 2 }), tag(2, 200, 200, extra)];
    layoutTags(labels, pair, [], 96);
    return pair;
  };
  const [host, guest] = boxed({});
  assert.equal(guest.host, host);
  assert.equal(boxed({ s: { k: 2, x: 2, y: 5, top: { owner: 7 }, onCity: true } })[1].host, undefined);
  assert.equal(boxed({ own: true, rel: "own" })[1].host, undefined);
});

test("a garrison name stays outside the walls and clears a Delve marker on that side", async () => {
  const { OwnerLabelLayout } = await import("../app/r3d/hud.js");
  const { drawMarksR3d } = await import("../app/marks.js");
  const layout = new OwnerLabelLayout({ vw: 390, vh: 300 });
  const pin = { x: 180, y: 112, rw: 13, r: 10, box: [163, 98, 197, 127] };
  const name = (side) => layout.beside({ ...pin, s: { anchor: { side } } }, 80, 28);
  const left = name(-1), right = name(1);
  assert.ok(left[2] < pin.box[0] && right[0] > pin.box[2]);
  const noop = () => {};
  const g = {
    save: noop, restore: noop, beginPath: noop, moveTo: noop, arcTo: noop, closePath: noop,
    fill: noop, stroke: noop, fillText: noop, measureText: () => ({ width: 26 }),
  };
  const map = { ts: 52, nearX: (x) => x, world: { plotHeight: () => 0 }, project: () => ({ x: 120, y: 125 }) };
  const previous = St.S.view;
  try {
    St.setView({ ...buildView(data, {}), delves: [{ x: 3, y: 3 }] });
    drawMarksR3d(map, {}, g, () => true, "serif", layout);
  } finally {
    St.setView(previous);
  }
  assert.ok(layout.hits(left));
  const above = name(-1);
  assert.ok(above[3] < pin.box[1] && above[0] < pin.x && above[2] > pin.x);
  assert.deepEqual(name(1), right);
  layout.add(above);
  assert.equal(name(-1), null, "leave the shield alone when both positions are occupied");
});

test("owner labels fit beside their shield without clipping or covering a city or another label", async () => {
  const { OwnerLabelLayout } = await import("../app/r3d/hud.js");
  const p = { x: 140.3, y: 70.2, rw: 13, r: 10 };
  const view = { vw: 320, vh: 200 };
  const grid = new OwnerLabelLayout(view);
  const fit = (pin) => grid.beside(pin, 80, 28);
  assert.deepEqual(fit(p), [159, 59, 239, 87]);
  assert.deepEqual(fit({ ...p, x: 296 }), [198, 59, 278, 87], "right edge");
  assert.equal(fit({ ...p, y: 0 }), null, "too close to the top");
  grid.add([231, 62, 260, 101]);
  const left = fit(p);
  assert.deepEqual(left, [42, 59, 122, 87], "a city occupies the right");
  grid.add(left);
  assert.equal(fit(p), null, "the shield stays even when the name cannot fit");
  const rail = new OwnerLabelLayout({ ...view, clearRect: () => ({ x0: 10, y0: 40, x1: 220, y1: 150 }) });
  assert.deepEqual(rail.beside(p, 80, 28), left, "prefer clear space beside the controls");
  const dock = new OwnerLabelLayout({ ...view, labelObstacles: [[163, 50, 293, 82]] });
  assert.deepEqual(dock.beside(p, 80, 28), left, "a floating panel obscures the right");
  dock.add([12, 80, 94, 118]);
  assert.equal(dock.beside(p, 80, 28), null, "even a partial overlap would cut a name in half");
});

test("a stack with squads shows its strongest squad, the units in no squad beside it: one figure per unit, in formation", () => {
  const s = squads(data);
  const w = scene(s);
  const towns = dressSpriteStatic(w, s.map, atlas).list;
  const { list, stacks } = dressSpriteUnits(w, s.map, atlas);
  assert.equal(stacks.length, St.S.unitsAt.size);
  const counts = {};
  for (const st of stacks) {
    const want = stackFigures(st.units, st.top);
    const figures = figuresOf(list, st);
    counts[`${st.x},${st.y}`] = figures.length;
    assert.deepEqual(figures.map((r) => r.uid), want.map((u) => String(u.id)), "the figures are the head's squad and the units beside it, one per unit");
    want.forEach((u, n) => assert.equal(figures[n].key, spriteOf(u), "each its own type's sprite"));
    checkBanner(list, towns, st);
    // Front rows nearer the camera than the rows behind; no two figures on one spot.
    const row = (u) => (u.stand ? Math.floor(u.stand.cell / 3) : 0);
    for (let a = 0; a < want.length; a++) {
      for (let b = 0; b < want.length; b++) {
        if (want[a].stand && want[b].stand && row(want[a]) < row(want[b])) assert.ok(figures[a].z > figures[b].z, "the front row before the rows behind");
        if (a < b) assert.ok(Math.hypot(figures[a].x - figures[b].x, figures[a].z - figures[b].z) > 0.05, "two figures on one spot");
      }
    }
    assert.ok(st.reach >= 0 && (want.length > 1 || st.reach === 0));
  }
  // Every stack as the scene lays them out (scenes.js squads).
  assert.deepEqual(counts, { "1,6": 1, "3,6": 2, "5,6": 4, "7,6": 5, "9,6": 6, "1,3": 3, "3,3": 4, "5,3": 4, "7,3": 1, "12,6": 6, "12,3": 2 });
  // On the two-squad tile the stronger squad (rank 0) stands with the worker beside it; the weaker
  // squad not.
  const two = stacks.find((st) => st.x === 3 && st.y === 3);
  const unitOf = (st, r) => st.units.find((u) => String(u.id) === r.uid);
  assert.ok(figuresOf(list, two).every((r) => !unitOf(two, r).stand || unitOf(two, r).stand.rank === 0));
  assert.equal(figuresOf(list, two).filter((r) => !unitOf(two, r).stand).length, 1, "the worker stands");
  // The escorted settler stands in the front row at the squad's right, and so it does when selected
  // (the squad stays).
  const esc = stacks.find((st) => st.x === 5 && st.y === 6);
  const settlerAt = (figs) => figs.find((r) => !unitOf(esc, r).stand);
  let figs = figuresOf(list, esc);
  assert.ok(figs.every((r) => r === settlerAt(figs) || r.x < settlerAt(figs).x), "at the squad's right");
  assert.ok(Math.abs(settlerAt(figs).z - figs[0].z) < 1e-9, "in the front row");
  const settler = esc.units.find((u) => !u.stand);
  const wagon = list.filter((r) => r.uid === `${settler.id}:wagon`);
  assert.equal(wagon.length, 1);
  assert.match(wagon[0].key, /^wagon_/);
  assert.equal(wagon[0].id, settlerAt(figs).id, "the wagon selects its own group");
  assert.ok(wagon[0].z < settlerAt(figs).z && wagon[0].x > settlerAt(figs).x, "behind the settler");
  St.S.sel = { units: [settler.id], x: 5, y: 6 };
  try {
    const picked = dressSpriteUnits(w, s.map, atlas);
    const st = picked.stacks.find((q) => q.x === 5 && q.y === 6);
    assert.equal(st.top.id, settler.id, "the selected settler leads");
    assert.ok(st.picked, "the group gets the selection ring");
    assert.deepEqual(picked.list.filter((r) => r.selected).map((r) => r.uid), [String(settler.id)], "only the selected figure takes the warm edge");
    figs = figuresOf(picked.list, st);
    assert.equal(figs.length, 4, "its escort stands with it");
  } finally {
    St.S.sel = null;
  }
  // A large unit takes two cells' width: the War Elephant (cells 0-1) and the swordsman (cell 2) of
  // a four-cell squad stand a cell and a half apart.
  const ele = stacks.find((st) => st.x === 1 && st.y === 3);
  const [e, sw] = figuresOf(list, ele);
  assert.ok(Math.abs(sw.x - e.x - 1.5 * SQUAD.big.dx) < 1e-9, `${sw.x - e.x}`);
  // A garrison is the same squad, smaller.
  const garrison = figuresOf(list, stacks.find((st) => st.x === 12 && st.y === 6));
  const field = figuresOf(list, stacks.find((st) => st.x === 9 && st.y === 6));
  assert.ok(Math.abs(garrison[0].h / field[0].h - SQUAD.city * (spriteH(garrison[0]) / spriteH(field[0]))) < 1e-9);
  // The same state, the same list.
  assert.deepEqual(dressSpriteUnits(w, s.map, atlas).list, list);
});
const spriteH = (r) => atlas.info(r.key).h;

// Build actual standing cells and sprites. A city can also have independent
// figures on its plot, e.g. three more riders alongside a four-unit squad.
function garrisonScene(units, { rows = Array(7).fill("......."), rivers = [], field = false } = {}) {
  const cities = field ? [] : [{ id: 1, owner: 0, x: 3, y: 3, name: "Gate", capital: true, size: 10 }];
  const view = buildView(data, {
    players: [{ civ: "CIVILIZATION_KURIOTATES" }], cities,
    units: units.map(([type, cell, large = false, rank = 0]) =>
      ({ type, x: 3, y: 3, stand: cell == null ? null : { rank, cell, large } })),
  });
  const map = buildMap(data, rows, { cities, rivers });
  return { map, view, world: scene({ map, view }) };
}

const riders = [0, 1, 2, 4, null, null, null].map((cell) => ["UNIT_CENTAUR_CHARGER", cell]);

test("a crowded gate fits the visible squad and three extra mounts in the gaps on one plot", async () => {
  const { MapHd2d } = await import("../app/r3d/hd2d/index.js");
  const { map, view, world } = garrisonScene(riders);
  const { list, stacks } = dressSpriteUnits(world, map, atlas);
  const [s] = stacks;
  const figures = figuresOf(list, s);
  const byX = (a, b) => a.x - b.x;
  const front = figures.filter((f) => !f.rear).sort(byX), back = figures.filter((f) => f.rear).sort(byX);
  assert.deepEqual(figures.map((f) => f.uid), view.units.map((u) => String(u.id)));
  assert.deepEqual([front.length, back.length], [4, 3]);
  assert.equal(new Set(figures.map((f) => f.id)).size, 1, "all seven still pick the same stack");
  for (const [i, rear] of back.entries()) {
    const left = front[i], right = front[i + 1];
    assert.ok(right.x - left.x > 0.75 * left.w, "neighbouring riders have separate torsos");
    assert.ok(Math.abs((right.x + left.x) / 2 - rear.x) < 0.01);
    assert.ok(rear.z < left.z - 0.18 && rear.h < left.h);
  }
  const ring = MapHd2d.prototype.ringOf(s);
  assert.ok(ring.ry < ring.r * 0.6, "shallow marker along the formation");
  for (const f of figures) {
    assert.ok(Math.abs(f.x - ring.x) < ring.r && Math.abs(-f.z - ring.y) < ring.ry);
    assert.equal(Math.floor(f.x), s.x);
    assert.equal(Math.floor(-f.z), s.y);
  }
  await checkBadgeClearance(map, list, stacks);
});

test("the giant keeps its scale and leaves the three archers an open flank", () => {
  const army = [["UNIT_HILL_GIANT", 0, true], ...[3, 4, 5].map((cell) => ["UNIT_ARCHER", cell])];
  const { map, world } = garrisonScene(army);
  const { list, stacks } = dressSpriteUnits(world, map, atlas);
  const [giant, ...others] = figuresOf(list, stacks[0]);
  assert.equal(giant.key, "unit_hill_giant");
  assert.ok(Math.abs(giant.h / spriteH(giant) - PX.unit * SQUAD.city * SQUAD.big.scale) < 1e-9);
  assert.equal(others.length, 3);
  for (const a of others) {
    assert.ok(Math.abs(a.x - giant.x) > giant.w * 0.6, "no archer directly behind the giant");
    assert.ok(a.z < giant.z && a.h < giant.h);
  }
  const [left, middle, right] = others.sort((a, b) => a.x - b.x);
  assert.ok(middle.z < Math.min(left.z, right.z) - 0.12, "triangle on the open flank");
});

test("a change of selected squad restores the gate and the lone guard's original size", async () => {
  const { MapHd2d } = await import("../app/r3d/hd2d/index.js");
  const { map, view, world } = garrisonScene([
    ...[0, 1, 2].map((cell) => ["UNIT_CENTAUR_CHARGER", cell]),
    ["UNIT_WARRIOR", 1, false, 1],
  ]);
  const towns = dressSpriteStatic(world, map, atlas).list.filter((r) => r.city);
  const packed = [];
  const layer = Object.assign(Object.create(SpriteLayer.prototype), {
    records: { cities: towns }, build(name) { packed.push(name); },
  });
  const draw = () => {
    const { list, stacks } = dressSpriteUnits(world, map, atlas);
    layer.shadeGates(stacks, map.w);
    return { figures: figuresOf(list, stacks[0]), ring: MapHd2d.prototype.ringOf(stacks[0]) };
  };
  const initial = draw();
  assert.equal(towns[0].shadeGate, true);
  assert.deepEqual(draw(), initial);
  assert.deepEqual(packed, ["cities"], "unchanged formation requires no upload");
  const id = view.units.at(-1).id;
  St.S.sel = { units: [id], x: 3, y: 3 };
  try {
    const { figures, ring } = draw();
    assert.equal(towns[0].shadeGate, false);
    assert.equal(figures.length, 1);
    assert.ok(figures[0].selected && figures[0].uid === String(id));
    assert.equal(figures[0].h, spriteH(figures[0]) * (PX.unit * SQUAD.city));
    assert.equal(ring.ry, undefined);
    assert.ok(ring.fill > 0, "selected guard keeps its gold ring");
  } finally {
    St.S.sel = null;
  }
  assert.deepEqual(draw(), initial);
  assert.deepEqual(packed, ["cities", "cities", "cities"]);
});

test("a wide garrison keeps every foot out of rivers, coves and neighbouring plots", () => {
  const edge = (x, y, dx, dy) => riverBits(Array.from({ length: 8 }, (_, n) => [x + n * dx, y + n * dy]));
  const island = Array(7).fill("~~~~~~~");
  island[3] = "~~~.~~~";
  for (const settings of [{ rows: island }, { rivers: edge(3, 0, 0, 1) }, { rivers: edge(4, 0, 0, 1) }, { rivers: edge(0, 3, 1, 0) }]) {
    const { map, world } = garrisonScene(riders, settings);
    const { list, stacks } = dressSpriteUnits(world, map, atlas);
    const figures = figuresOf(list, stacks[0]);
    assert.equal(figures.length, 7);
    for (const f of figures) {
      assert.ok(Math.abs(f.x - 3.5) < 0.5 && Math.abs(-f.z - 3.5) < 0.5);
      assert.ok(world.shoreAt(f.x, -f.z) > 0, "on dry land");
      assert.ok(world.riverDist(f.x, -f.z) >= RIVER_HALF + RIVER_WANDER, "clear of river wander");
      assert.ok(figures.every((b) => b === f || Math.hypot(f.x - b.x, f.z - b.z) > 0.1));
    }
  }
});

test("a field army keeps three occupied ranks, a single banner and a clear badge on a ridge", async () => {
  const { MapHd2d } = await import("../app/r3d/hd2d/index.js");
  const army = [0, 1, 2, 3, 4, 5, 6, 7, 8].map((cell) => [cell < 3 ? "UNIT_WARRIOR" : "UNIT_ARCHER", cell]);
  const rows = Array(7).fill(".......");
  rows[3] = "..hh...";
  const rivers = riverBits(Array.from({ length: 8 }, (_, y) => [4, y]));
  const { map, world, view } = garrisonScene(army, { field: true, rows, rivers });
  const { list, stacks } = dressSpriteUnits(world, map, atlas);
  const [s] = stacks, figures = figuresOf(list, s);
  const ring = MapHd2d.prototype.ringOf(s);
  assert.equal(s.onCity, false);
  assert.equal(list.filter((r) => r.banner).length, 1);
  assert.deepEqual(figures.map((r) => r.uid), view.units.map((u) => String(u.id)));
  for (const [i, f] of figures.entries()) {
    assert.ok(world.riverDist(f.x, -f.z) >= RIVER_HALF + RIVER_WANDER);
    const dx = Math.abs(f.x - ring.x) / ring.r, dy = Math.abs(-f.z - ring.y) / ring.ry;
    assert.ok(dx ** (2 / 0.72) + dy ** (2 / 0.72) < 1, "even the corners stand inside the oval");
    assert.equal(!!f.rear, i >= 3);
    if (i >= 3) {
      const ahead = figures[i - 3];
      assert.ok(f.z < ahead.z && Math.abs(f.x - ahead.x) > 0.05);
    }
  }
  await checkBadgeClearance(map, list, stacks);
});

test("formation rings stay on the shelf and rebuild when just their depth changes", () => {
  const noop = () => {}, uploads = [];
  const gl = {
    createBuffer: noop, bindBuffer: noop, deleteBuffer: noop, bufferData: (_, data) => uploads.push(data),
    createVertexArray: noop, bindVertexArray: noop, deleteVertexArray: noop,
    enableVertexAttribArray: noop, vertexAttribPointer: noop, vertexAttrib4f: noop,
  };
  const world = { heightAt: (x) => x > 1.25 ? 0.2 : 0.8, riverCells: new Set() };
  const renderer = Object.assign(Object.create(Scene.prototype), { gl, world });
  const ring = { x: 1, y: 2, r: 0.45, ry: 0.15, level: 0.1, width: 0.02, color: "#fff2a8", fill: 0.2 };
  const draw = () => {
    renderer.setMarkers([ring], null);
    const vertex = (axis) => uploads.at(-1).filter((_, i) => i % renderer.ringMesh.stride === axis);
    return { height: Math.min(...vertex(1)), depth: Math.max(...vertex(2)) + 2 };
  };
  const first = draw();
  assert.ok(first.height > 0.69 && Math.abs(first.depth - 0.16) < 0.001);
  assert.deepEqual(draw(), first);
  assert.equal(uploads.length, 1);
  ring.ry = 0.26;
  assert.ok(Math.abs(draw().depth - 0.27) < 0.001);
  assert.equal(uploads.length, 2);
  delete ring.ry;
  delete ring.level;
  const plain = draw();
  assert.ok(plain.height < 0.3 && Math.abs(plain.depth - 0.46 * 0.92) < 0.001, "a ring without a level retains its drape");
});

test("a unit's ring keeps its width on screen, stays on its shelf and goes far out unless picked", async () => {
  const { MapHd2d } = await import("../app/r3d/hd2d/index.js");
  const s = { x: 3, y: 4, spot: [0, 0], team: "#30a0a0" };
  const ring = (px, picked) => MapHd2d.prototype.ringOf({ ...s, picked }, px);
  for (const px of [96, 136, 192]) assert.ok(Math.abs(ring(px).width * px - 4) < 0.05);
  assert.ok(ring(96).level > 0);
  assert.equal(ring(40), null);
  assert.ok(ring(40, true).fill > 0);
});

test("squadSpots: rows centred, front nearest the camera, each row's figures side by side, staggered", () => {
  const f = (cell, large = false) => ({ stand: { rank: 0, cell, ...(large ? { large } : {}) } });
  const near = (a, b) => Math.abs(a - b) < 1e-9;
  const S3 = SQUAD.small, SB = SQUAD.big;
  assert.deepEqual(squadSpots([f(1)]).map((p) => [p.ox, p.oz]), [[0, 0]], "a lone figure on the spot");
  // One front row of three: centred, one cell apart, at the full scale.
  let p = squadSpots([f(2), f(0), f(1)]);
  assert.deepEqual(p.map((q) => q.row), [0, 0, 0]);
  [S3.dx, -S3.dx, 0].forEach((x, k) => assert.ok(near(p[k].ox, x) && near(p[k].oz, 0) && p[k].scale === S3.scale));
  // Front and middle, one each: the rows centred in depth, the one behind shifted half a cell (the
  // same parity), smaller.
  p = squadSpots([f(4), f(1)]);
  assert.ok(near(p[1].oz, S3.dz / 2) && near(p[0].oz, -S3.dz / 2) && p[1].row === 0 && p[0].row === 1);
  assert.ok(near(p[1].ox, 0) && near(Math.abs(p[0].ox), S3.dx / 2));
  assert.ok(near(p[0].scale, S3.scale * SQUAD.rear));
  // Three front, two middle: different parity, so no shift; a squad of five cells takes the big step.
  p = squadSpots([f(0), f(1), f(2), f(3), f(4)]);
  assert.ok(near(p[3].ox, -SB.dx / 2) && near(p[4].ox, SB.dx / 2) && near(p[0].ox, -SB.dx));
  assert.ok(near(p[0].scale, SB.scale));
  // Three front, three rear (the middle row empty): two drawn rows, one dz apart; the rear shifted.
  p = squadSpots([f(0), f(1), f(2), f(6), f(7), f(8)]);
  assert.ok(near(p[0].oz - p[3].oz, SB.dz) && near(p[0].oz, SB.dz / 2));
  assert.ok(near(Math.abs(p[3].ox - p[0].ox), SB.dx / 2));
  // Three rows of two: the middle row shifted, the rear one not (it does not line up with the shifted
  // middle row), so every row shows between the shoulders of the one in front.
  p = squadSpots([f(0), f(1), f(3), f(4), f(6), f(7)]);
  const xs = (r) => p.filter((q) => q.row === r).map((q) => q.ox / SB.dx);
  const phase = (r) => ((xs(r)[0] % 1) + 1) % 1;
  assert.ok(!near(phase(0), phase(1)) && !near(phase(1), phase(2)));
  assert.ok(near(p[0].oz, SB.dz) && near(p[4].oz, -SB.dz));
  // A large unit is two cells wide, standing at their middle.
  p = squadSpots([f(0, true), f(2)]);
  assert.ok(near(p[0].ox, -S3.dx / 2) && near(p[1].ox, S3.dx));
  // Figures without a stand beside a squad: a file at its right, the first in the front row, the
  // next a row back and half a cell left where its row leaves room; the whole centred on the spot.
  p = squadSpots([f(0), f(1), f(2), {}]);
  assert.ok(p.slice(0, 3).every((q) => q.row === 0) && p[3].row === 0, "the squad's row and the file's first");
  [-1.5, -0.5, 0.5, 1.5].forEach((x, k) => assert.ok(near(p[k].ox, x * SB.dx), `${k}: ${p[k].ox / SB.dx}`));
  p = squadSpots([f(0), f(1), f(2), {}, {}]);
  assert.ok(p[4].row === 1 && near(p[3].oz - p[4].oz, SB.dz), "the next one a row back");
  assert.ok(near(p[3].ox - p[4].ox, SB.dx / 2), "half a cell left: between the shoulders");
  const lo = Math.min(...p.map((q) => q.ox)), hi = Math.max(...p.map((q) => q.ox));
  assert.ok(near(lo + hi, 0), "centred");
  // Without a squad, the figures in no squad stand side by side in one front row.
  p = squadSpots([{}, {}, {}]);
  assert.ok(p.every((q) => q.row === 0 && near(q.oz, 0)));
  [-S3.dx, 0, S3.dx].forEach((x, k) => assert.ok(near(p[k].ox, x)));
});

test("every unit sprite has a moving idle, with the original art and foot anchor intact", () => {
  for (const [key, info] of Object.entries(SPRITES)) {
    if (!key.startsWith("unit_")) continue;
    const name = IDLE[key];
    assert.equal(name, key.slice(5));
    const { w, h, cols, rows, layers } = idleLayout(info);
    assert.ok(info.w <= w && info.h <= h && w * cols <= 256 && h * rows <= 256, key);
    assert.equal(cols * rows * layers, IDLE_FRAME.n, key);
    const strip = readPng(fileURLToPath(new URL(`../app/anim/${name}_idle.png`, import.meta.url)));
    assert.deepEqual([strip.w, strip.h], [IDLE_FRAME.w * IDLE_FRAME.n, h], `${name}_idle.png`);
    // Frame 0 is the sprite itself, pixel for pixel, at x = floor(80 - w / 2) on its foot row, and
    // nothing else (a strip made from an older export of the sprite would show that one on the map).
    const sp = readPng(fileURLToPath(new URL(`../app/iso/${key}.png`, import.meta.url)));
    const x0 = Math.floor(IDLE_FRAME.w / 2 - sp.w / 2);
    const y0 = h - sp.h;
    const trim = (IDLE_FRAME.w - w) / 2;
    let moving = false;
    let wrong = 0;
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < IDLE_FRAME.w; x++) {
        const f = (y * strip.w + x) * 4;
        // Side trimming for the atlas must be lossless on all four frames.
        for (let i = 0; i < IDLE_FRAME.n; i++) {
          const j = f + i * IDLE_FRAME.w * 4;
          const alpha = strip.px[j + 3];
          if (alpha && (x < trim || x >= IDLE_FRAME.w - trim)) assert.fail(`${key} clipped in frame ${i}`);
          if (!moving && alpha > 32 && [0, 1, 2, 3].some((c) => Math.abs(strip.px[j + c] - strip.px[f + c]) > 12)) moving = true;
        }
        const inside = x >= x0 && x < x0 + sp.w && y >= y0;
        const s = inside ? ((y - y0) * sp.w + x - x0) * 4 : -1;
        const a = inside ? sp.px[s + 3] : 0;
        if (strip.px[f + 3] !== a) wrong++;
        else if (a && [0, 1, 2].some((i) => strip.px[f + i] !== sp.px[s + i])) wrong++;
      }
    }
    assert.equal(wrong, 0, `${name}_idle.png frame 0 is ${key}.png`);
    assert.ok(moving, `${name} stands still`);
    const r = { w: info.w * PX.unit, h: info.h * PX.unit, flip: false };
    const c = idleCard(r, info);
    assert.ok(Math.abs(c.w - w * PX.unit) < 1e-9 && Math.abs(c.h - h * PX.unit) < 1e-9);
    const mid = x0 - trim + sp.w / 2;
    assert.equal(c.anchor * w, mid);
    assert.equal(idleCard({ ...r, flip: true }, info).anchor * w, w - mid);
  }
});

test("a city without available painted art stands as its modelled town under its owner's banner", async () => {
  const { dressStatic, staticEnv } = await import("../app/r3d/dress.js");
  const s = hd2d(data);
  const w = scene(s);
  const withoutTowns = { ...atlas, has: (k) => !k.startsWith("city_") && atlas.has(k) };
  const { list, claims } = dressSpriteStatic(w, s.map, withoutTowns);
  for (const r of list) assert.ok(atlas.has(r.key), r.key);
  assert.ok(!list.some((r) => r.key.startsWith("bld_city") || r.key.startsWith("city_") || plain(r.key).startsWith("town_")), "a city stood as a card");
  assert.equal(claims.city.size, 0);
  const cities = [...St.S.cities.values()];
  assert.equal(list.filter((r) => r.banner && r.key.startsWith("banner:")).length >= cities.length, true, "each city flies its owner's banner");
  const models = dressStatic(w, s.map, null, { ...staticEnv(w), claims }).list;
  for (const c of cities) {
    const mine = models.filter((it) => it.plot === c.y * w.w + c.x && it.asset.startsWith("bld."));
    assert.ok(mine.length >= 3, `${c.name ?? c.id}: ${mine.length} modelled buildings`);
  }
});

test("every civilization has its own three city sizes and fortifications, including the local player's", (t) => {
  // The lab table omits civilizations that can enter play through a card.
  const dir = new URL("../../../../data/json/", import.meta.url);
  const read = (file) => JSON.parse(fs.readFileSync(new URL(file, dir), "utf8").replace(/^\s*\/\/.*$/gm, ""));
  const files = fs.readdirSync(new URL("cards/", dir)).filter((f) => f.endsWith(".jsonc"));
  const types = [...read("civilizations.jsonc"), ...files.flatMap((f) => read("cards/" + f).civilizations ?? [])];
  const all = { ...data, tables: { ...data.tables, CivilizationType: types } };
  St.setData(all);
  t.after(() => St.setData(data));
  const civs = types.map((c) => c.type).filter((type) => type !== "CIVILIZATION_RANDOM");
  const sizes = [1, 2, 3, 5, 6, 18];
  const checked = new Set();
  for (const walls of [false, true]) {
    const s = settlements(all, civs, sizes, [], { walls: walls ? 0 : 100 });
    // A human view has our civilization on me, not necessarily in view.players.
    delete s.view.players[0].civ;
    const w = scene(s);
    for (const c of St.S.cities.values()) c.capital = false; // a capital has its own art (below)
    const { list, claims } = dressSpriteStatic(w, s.map, atlas);
    const cards = list.filter((r) => r.city);
    assert.equal(cards.length, civs.length * sizes.length);
    assert.equal(claims.city.size, cards.length);
    const byPlot = new Map(cards.map((r) => [Math.floor(r.vis[1]) * w.w + Math.floor(r.vis[0]), r]));
    for (const c of St.S.cities.values()) {
      const civ = civs[c.owner].slice("CIVILIZATION_".length).toLowerCase();
      const tier = c.size < CITY_TIERS[1] ? 1 : c.size < CITY_TIERS[2] ? 2 : 3;
      const key = `city_${civ}${walls ? "_walls" : ""}_${tier}`;
      const i = c.y * w.w + c.x;
      const card = byPlot.get(i);
      assert.equal(card?.key, key, c.name);
      assert.ok(claims.city.has(i));
      if (c.size === CITY_TIERS[1] || c.size === CITY_TIERS[2]) assert.ok(card.w >= byPlot.get(i - 2).w, `${c.name} grows at the tier boundary`);
      assert.ok(Math.abs(card.x - c.x - 0.5) + card.w / 2 <= 0.500001, `${key} fits the plot`);
      assert.ok(-card.z >= c.y && -card.z < c.y + 1, `${key} stands on its plot`);
      if (checked.has(key)) continue;
      checked.add(key);
      const { w: width, h: height } = CARDS[key];
      assert.ok(width <= 256 && height <= 256, `${key} fits one atlas layer`);
      const png = fs.readFileSync(new URL(`../app/r3d/hd2d/art/${key}.png`, import.meta.url));
      assert.deepEqual([png.readUInt32BE(16), png.readUInt32BE(20)], [width, height], key);
    }
  }
  assert.equal(checked.size, civs.length * 6, "each has its own art");
});

test("a capital stands as its civilization's monument, and as its city where there is none", () => {
  const civs = data.tables.CivilizationType.map((c) => c.type).filter((type) => type !== "CIVILIZATION_RANDOM");
  const missing = (k) => k.startsWith("city_bannor_capital_");
  for (const walls of [false, true]) {
    const s = settlements(data, civs, [2, 5, 12], [], { walls: walls ? 0 : 100 });
    const w = scene(s);
    for (const c of St.S.cities.values()) c.capital = true;
    for (const lacking of [false, true]) {
      const art = lacking ? { ...atlas, has: (k) => !missing(k) && atlas.has(k) } : atlas;
      const cards = dressSpriteStatic(w, s.map, art).list.filter((r) => r.city);
      const at = new Map(cards.map((r) => [`${Math.floor(r.vis[0])},${Math.floor(r.vis[1])}`, r]));
      for (const c of St.S.cities.values()) {
        const civ = civs[c.owner].slice("CIVILIZATION_".length).toLowerCase();
        const tail = `${walls ? "walls_" : ""}${[2, 5, 12].indexOf(c.size) + 1}`;
        const card = at.get(`${c.x},${c.y}`);
        assert.equal(card?.key, lacking && civ === "bannor" ? `city_bannor_${tail}` : `city_${civ}_capital_${tail}`);
        assert.ok(Math.abs(card.x - c.x - 0.5) + card.w / 2 <= 0.500001, `${card.key} fits the plot`);
        assert.ok(card.id > 1, "a force behind it shows through (the ghost pass)");
      }
    }
  }
  assert.deepEqual(cityKeys("khazad", { size: 1, walls: true }), ["city_khazad_walls_1"], "an ordinary city is never the monument");
});

test("every civilization's capital has its three stages, open and walled", () => {
  const keys = Object.keys(CARDS).filter((k) => k.startsWith("city_"));
  const civs = new Set(keys.map((k) => /^city_(.+?)_(capital_)?(walls_)?[123]$/.exec(k)[1]));
  assert.ok(civs.size >= 33, `${civs.size} civilizations have art`);
  assert.equal(keys.length, civs.size * 12);
  for (const civ of civs) for (const w of ["", "walls_"]) for (const n of [1, 2, 3]) {
    const key = `city_${civ}_capital_${w}${n}`;
    assert.ok(CARDS[key], key);
    assert.ok(CARDS[key].w <= 256 && CARDS[key].h <= 256, `${key} fits one atlas layer`);
  }
});

test("a full set of unit layers still leaves every city available at the WebGL2 minimum", () => {
  // Skip the GPU calls and use loaded stand-ins so the real allocation and batching run in Node.
  const noop = () => {};
  const gl = {
    getParameter: () => 256, createTexture: () => ({}), bindTexture: noop, texStorage3D: noop,
    texParameteri: noop, deleteTexture: noop, pixelStorei: noop, texSubImage3D: noop,
    createBuffer: noop, bindBuffer: noop, bufferData: noop, deleteBuffer: noop,
    createVertexArray: noop, bindVertexArray: noop, deleteVertexArray: noop,
    enableVertexAttribArray: noop, vertexAttribPointer: noop, vertexAttribDivisor: noop,
  };
  const sprites = new SpriteLayer(gl, noop);
  const record = (key, city) => {
    (city ? sprites.cityAtlas : sprites.atlas).put(key, { width: 1, height: 1 });
    return { key, city, x: 0, y: 0, z: 0, w: 1, h: 1 };
  };
  const all = Object.keys(CARDS).filter((key) => key.startsWith("city_"));
  const civs = [...new Set(all.map((k) => /^city_(.+?)_(capital_)?(walls_)?[123]$/.exec(k)[1]))];
  // The most a map shows at once: each civilization's six ordinary cards and its one capital. Then
  // the capitals grow and take walls, so in time every card has been asked for.
  const stages = ["1", "2", "3", "walls_1", "walls_2", "walls_3"];
  sprites.set("units", Array.from({ length: 256 }, (_, i) => record(`figure-${i}`, false)));
  const seen = new Set();
  for (const stage of stages) {
    const cities = civs.flatMap((civ) => [...stages.map((s) => `city_${civ}_${s}`), `city_${civ}_capital_${stage}`]);
    for (const k of cities) seen.add(k);
    sprites.set("static", cities.map((k) => record(k, true)));
    assert.equal(sprites.bufs.cities.n, cities.length, `every town is drawn at capitals' stage ${stage}`);
    const layers = cities.map((k) => sprites.cityAtlas.entries.get(k).layer);
    assert.equal(new Set(layers).size, cities.length, "no two share a layer");
    assert.ok(Math.max(...layers) < 256);
  }
  assert.equal(seen.size, all.length);
  assert.equal(sprites.bufs.units.n, 256);
  sprites.set("static", []);
  assert.equal(sprites.bufs.cities.n, 0, "the previous towns leave the map");
  sprites.dispose();
});

test("a hill town stands on its crown, not sunk in the slope before it", () => {
  const rows = Array(7).fill(".......");
  rows[3] = "...h...";
  const cities = [{ id: 1, name: "Khazak", owner: 0, x: 3, y: 3, capital: true, walls: true, size: 6 }];
  const map = buildMap(data, rows, { cities });
  const world = scene({ map, view: buildView(data, { players: [{ civ: "CIVILIZATION_KHAZAD" }], cities, units: [] }) });
  const card = dressSpriteStatic(world, map, atlas).list.find((c) => c.city);
  assert.equal(card.key, "city_khazad_capital_walls_3");
  let crown = -Infinity;
  for (let i = -3; i <= 3; i++) for (let j = -3; j <= 3; j++) crown = Math.max(crown, world.heightAt(3.5 + i * 0.08, 3.5 + j * 0.08));
  assert.ok(card.y > crown - 0.2, `${card.y} against a crown at ${crown}`);
  assert.ok(card.y >= world.heightAt(card.x, -card.z) - 1e-9, "its foot is not under the ground");
});

test("a painted city draws back from the river and leaves the garrison in front", () => {
  const cities = [{ id: 1, name: "Midgar", owner: 0, x: 3, y: 3, capital: true, walls: true, size: 12 }];
  const units = [{ type: "UNIT_WARRIOR", x: 3, y: 3 }];
  for (const bank of ["left", "right", "front", "none"]) {
    const corners = Array.from({ length: 8 }, (_, i) => bank === "front" ? [i, 3] : [bank === "right" ? 4 : 3, i]);
    const rivers = bank === "none" ? [] : riverBits(corners);
    const map = buildMap(data, Array(7).fill("......."), { cities, rivers });
    const view = buildView(data, { players: [{ civ: "CIVILIZATION_GRIGORI" }], cities, units });
    const world = scene({ map, view });
    const card = dressSpriteStatic(world, map, atlas).list.find((c) => c.city);
    const guard = dressSpriteUnits(world, map, atlas).list.find((c) => c.uid === String(view.units[0].id));
    assert.equal(card.key, "city_grigori_capital_walls_3");
    assert.deepEqual(card.vis, [3.5, 3.5]);
    assert.ok(guard.bias > card.bias);
    if (bank === "none") assert.equal(card.w, 1);
    if (bank === "right") assert.ok(card.x + card.w / 2 < 4 && card.x < 3.5);
    if (bank === "left") assert.ok(card.x - card.w / 2 > 3 && card.x > 3.5);
    if (bank === "front") assert.ok(world.riverDist(card.x, -card.z) >= RIVER_BANK);
  }
});

test("only the missing painting falls back to a model, preserving banners, plates and light pools", async () => {
  const { dressStatic, staticEnv } = await import("../app/r3d/dress.js");
  const civs = ["CIVILIZATION_KHAZAD", "CIVILIZATION_LUCHUIRP"];
  const s = settlements(data, civs, [2, 5, 12], [], { walls: 8 });
  const w = scene(s);
  const missing = "city_luchuirp_walls_3";
  const { list, claims } = dressSpriteStatic(w, s.map, { ...atlas, has: (k) => k !== missing && atlas.has(k) });
  const env = { ...staticEnv(w), claims };
  const models = dressStatic(w, s.map, null, env);
  const civOf = (c) => data.tables.CivilizationType[St.S.players.get(c.owner).civ].type;
  const cities = [...St.S.cities.values()];
  assert.equal(cities.length, 6);
  for (const c of cities) {
    const i = c.y * w.w + c.x;
    const here = list.filter((r) => /^city_/.test(r.key) && r.vis?.[0] === c.x + 0.5 && r.vis?.[1] === c.y + 0.5);
    const parts = models.list.filter((it) => it.plot === i && it.asset.startsWith("bld."));
    assert.ok(models.cities.some((e) => e.city.id === c.id), `${c.name}: listed in cities (its plate and light pool)`);
    assert.ok(list.some((r) => r.banner && r.key.startsWith("banner:") && Math.floor(r.x) === c.x && Math.floor(-r.z) === c.y), `${c.name}: its banner`);
    if (civOf(c) === "CIVILIZATION_KHAZAD" || !c.walls || c.size < CITY_TIERS[2]) {
      assert.equal(here.length, 1, `${c.name}: its card`);
      assert.ok(claims.city.has(i), `${c.name}: claimed`);
      assert.equal(parts.length, 0, `${c.name}: no modelled building`);
      assert.equal(models.byPlot.get(i).emitters.length, 0, `${c.name}: no town smoke of the model's`);
    } else {
      assert.equal(here.length, 0, `${c.name}: no card`);
      assert.ok(!claims.city.has(i));
      assert.ok(parts.length >= 3, `${c.name}: ${parts.length} modelled buildings`);
    }
  }
  // Without HD-2D claims the 3D dressing still models every town.
  const plainModels = dressStatic(w, s.map, null, staticEnv(w)).list;
  for (const c of cities) assert.ok(plainModels.filter((it) => it.plot === c.y * w.w + c.x && it.asset.startsWith("bld.")).length >= 3, `${c.name}: modelled in 3D`);
});

test("landmarks, lairs and formerly shared resource markers use their own HD-2D art", () => {
  const items = [...Object.entries(IMPROVEMENTS), ...Object.entries(RESOURCES)];
  assert.equal(new Set(items.map(([, key]) => key)).size, items.length, "each site has distinct artwork");
  const n = Math.ceil(items.length / 6) * 2 + 2;
  const improvements = [], bonuses = [];
  items.forEach(([type], i) => {
    const spot = [1 + (i % 6) * 2, 1 + Math.floor(i / 6) * 2, type];
    (type.startsWith("BONUS_") ? bonuses : improvements).push(spot);
  });
  const map = buildMap(data, Array.from({ length: n }, () => ".".repeat(14)), { improvements, bonuses });
  const view = buildView(data, { players: [{ civ: "CIVILIZATION_BANNOR" }] });
  const { list, claims } = dressSpriteStatic(scene({ map, view }), map, atlas);
  assert.equal(claims.improvement.size, improvements.length);
  assert.equal(claims.bonus.size, bonuses.length);
  for (const [type, key] of items) {
    assert.equal(list.filter((r) => r.key === key).length, type === "IMPROVEMENT_GOODY_HUT" ? 5 : 1, `${type} draws its site artwork`);
    const info = CARDS[key];
    assert.ok(info && info.w <= 256 && info.h <= 256, `${key} fits the atlas without resampling`);
    const png = fs.readFileSync(fileURLToPath(new URL(`../app/r3d/hd2d/art/${key}.png`, import.meta.url)));
    assert.deepEqual([png.readUInt32BE(16), png.readUInt32BE(20)], [info.w, info.h], `${key} metadata matches its PNG`);
  }
  const types = JSON.parse(fs.readFileSync(new URL("../../../../data/json/improvements.jsonc", import.meta.url), "utf8").replace(/^\s*\/\/.*$/gm, ""));
  const unique = types.filter((t) => t.unique);
  assert.ok(unique.length > 0, "read unique landmarks from the rules data, not the lab's name-only table");
  for (const type of unique) {
    assert.ok(IMPROVEMENTS[type.type], `${type.type} has bespoke landmark art`);
  }
  assert.notEqual(IMPROVEMENTS.IMPROVEMENT_BARROW, IMPROVEMENTS.IMPROVEMENT_DUNGEON);
  const barrow = list.find((r) => r.key === IMPROVEMENTS.IMPROVEMENT_BARROW);
  assert.ok(Math.abs(barrow.w - 120 * PX.building) <= 2 * PX.building + 1e-9, "Barrows keeps its footprint within one coarse pixel");
  assert.equal(barrow.h, 80 * PX.building);
});

test("a site's own card stands inside its plot; a world improvement's is larger", () => {
  const types = Object.keys(IMPROVEMENTS).filter((t) => t !== "IMPROVEMENT_GOODY_HUT");
  const improvements = types.map((type, i) => [1 + (i % 6) * 2, 1 + Math.floor(i / 6) * 2, type]);
  const n = Math.ceil(types.length / 6) * 2 + 2;
  const map = buildMap(data, Array.from({ length: n }, () => ".".repeat(14)), { improvements });
  const world = scene({ map, view: buildView(data, { players: [{ civ: "CIVILIZATION_BANNOR" }] }) });
  const { list } = dressSpriteStatic(world, map, atlas);
  // (The page's data reply carries the rules' flag; the lab's tables, read here, are a copy of it:
  // the same set as the rules data's.)
  const unique = new Set(data.tables.ImprovementType.filter((t) => t.unique).map((t) => t.type));
  const rules = JSON.parse(fs.readFileSync(new URL("../../../../data/json/improvements.jsonc", import.meta.url), "utf8").replace(/^\s*\/\/.*$/gm, ""));
  assert.deepEqual([...unique].sort(), rules.filter((t) => t.unique).map((t) => t.type).sort(), "the lab's tables carry the rules' unique flag");
  assert.ok(unique.size > 0);
  for (const [x, y, type] of improvements) {
    const c = list.find((r) => r.key === IMPROVEMENTS[type]);
    const art = CARDS[c.key];
    // Its foot: before the plot's middle and behind its front edge (the card's z is the foot's).
    const lz = y + 0.5 + c.z;
    assert.ok(Math.abs(c.x - x - 0.5) < 1e-9 && lz > 0.1 && lz < 0.45, `${type}: its foot stands inside its plot (${lz.toFixed(2)} before the middle)`);
    assert.ok(!c.fade, `${type}: an object down to its foot, not dithered into the ground`);
    const ordinary = art.w * PX.building * (art.pixelScale ?? 1);
    if (unique.has(type)) {
      assert.ok(c.landmark, `${type} gets the landmark lighting`);
      assert.ok(c.w > ordinary * 1.2, `${type}: a world improvement is drawn larger than an ordinary site`);
      assert.ok(c.w <= WONDER.wide + 1e-9, `${type}: no wider than a world improvement may be`);
      assert.ok(Math.abs(c.h / c.w - art.h / art.w) < 1e-9, `${type}: its art's proportions`);
    } else {
      assert.ok(Math.abs(c.w - ordinary) < 1e-9, `${type}: an ordinary site keeps its size`);
      assert.ok(c.w < 1, `${type}: within its plot's width`);
    }
  }
});

test("a wood opens before a site's card, and a stack stands before it", () => {
  const s = wonders(data);
  const w = scene(s);
  const env = { unitAt: new Set(s.view.units.map((u) => u.y * w.w + u.x)), cityAt: new Map() };
  const { list } = dressSpriteStatic(w, s.map, atlas, env);
  const imp = (x, y) => data.tables.ImprovementType[s.map.improvement[y * w.w + x]]?.type;
  // Odio's Prison and a bear den, each on a wooded plot with a wood south of it.
  for (const [x, y, type] of [[1, 5, "IMPROVEMENT_ODIOS_PRISON"], [3, 5, "IMPROVEMENT_BEAR_DEN"]]) {
    assert.equal(imp(x, y), type);
    const site = standingSite(w, s.map, atlas, y * w.w + x);
    // (The scene has two bear dens: the one of this plot.)
    const c = list.find((r) => r.key === IMPROVEMENTS[type] && Math.floor(-r.z) === y);
    assert.ok(site && Math.abs(c.w - site.w) < 1e-9 && Math.abs(c.x - (x + 0.5 + site.lx)) < 1e-9 && Math.abs(-c.z - (y + 0.5 - site.lz)) < 1e-9, `${type}: the card is the site's`);
    const trees = list.filter((r) => r.key.startsWith("tree_"));
    assert.ok(trees.some((r) => Math.floor(r.x) === x && Math.floor(-r.z) === y), `${type}: its plot is still a wood`);
    // No tree of its own plot within the card's width from its base to the plot's front edge; a
    // tree of the plots before it only if too short to reach over the card's foot (SITE_VIEW).
    const within = trees.filter((r) => Math.abs(r.x - c.x) < c.w / 2 && r.z > c.z - Math.max(0.2, c.w * 0.3));
    const edge = c.z + (0.5 - site.lz);
    assert.deepEqual(within.filter((r) => r.z <= edge).map((r) => [r.key, r.x.toFixed(2), r.z.toFixed(2)]), [], `${type}: no tree of its plot stands before its card`);
    assert.ok(within.some((r) => r.z > edge), `${type}: the wood before its plot is still there`);
    for (const r of within.filter((t) => t.z > edge && t.z < edge + 1)) {
      assert.ok(r.h <= (r.z - c.z) * SITE_VIEW.sin + SITE_VIEW.slack + 1e-9, `${type}: ${r.key} before it leaves its foot in view`);
    }
  }
  // A stack on a site's plot stands before the card's foot, on the plot.
  const { stacks } = dressSpriteUnits(w, s.map, atlas);
  for (const [x, y, type] of [[1, 2, "IMPROVEMENT_POOL_OF_TEARS"], [3, 2, "IMPROVEMENT_BEAR_DEN"]]) {
    assert.equal(imp(x, y), type);
    const site = standingSite(w, s.map, atlas, y * w.w + x);
    const stack = stacks.find((k) => k.x === x && k.y === y);
    assert.ok(stack.spot[1] > site.lz && stack.spot[1] < 0.5, `${type}: the stack stands before the card (${stack.spot[1].toFixed(2)} against ${site.lz.toFixed(2)})`);
  }
});

test("towns keep within their plots and grow denser and taller, walled cities have a wall ring, deterministic", async () => {
  const { dressStatic, staticEnv } = await import("../app/r3d/dress.js");
  const civs = ["CIVILIZATION_CALABIM", "CIVILIZATION_LJOSALFAR", "CIVILIZATION_KHAZAD", "CIVILIZATION_BANNOR"];
  const s = settlements(data, civs, [2, 8, 16], [], { walls: 8 });
  const w = scene(s);
  const env = { ...staticEnv(w), claims: { improvement: new Set(), bonus: new Set(), trees: true, flora: true, rocks: true } };
  const { list } = dressStatic(w, s.map, null, env);
  const parts = (c) => list.filter((it) => it.plot === c.y * w.w + c.x && it.asset.startsWith("bld."));
  for (const civ of civs) {
    const short = civ.replace("CIVILIZATION_", "").toLowerCase();
    const mine = [...St.S.cities.values()].filter((c) => St.S.players.get(c.owner)?.civ === data.tables.CivilizationType.findIndex((t) => t.type === civ)).sort((a, b) => a.size - b.size);
    assert.equal(mine.length, 3, civ);
    for (const c of mine) {
      const p = parts(c);
      // Within the plot: every building's place inside its edges (the owner's rule, 2026-12-16).
      for (const it of p) assert.ok(Math.abs(it.x - c.x - 0.5) < 0.5 && Math.abs(-it.z - c.y - 0.5) < 0.5, `${short} ${c.size}: ${it.asset} at ${(it.x - c.x - 0.5).toFixed(2)}, ${(-it.z - c.y - 0.5).toFixed(2)}`);
      const walls = p.filter((it) => it.asset === "bld.wall").length;
      if (c.walls) assert.ok(walls >= 5 && p.some((it) => it.asset === "bld.gate") && p.filter((it) => it.asset === "bld.walltower").length >= 3, `${short} ${c.size}: walls ${walls}`);
      else assert.equal(walls, 0, `${short} ${c.size}: no walls`);
      assert.ok(!list.some((it) => it.plot === c.y * w.w + c.x && it.asset.startsWith("tree.")), "a town's trees are the land's cards");
    }
    // The populous town is the denser and the taller (the owner, 2026-12-16).
    const houses = mine.map((c) => parts(c).filter((it) => it.asset === "bld.house").length);
    assert.ok(houses[0] >= 1 && houses[0] < houses[2], `${short}: houses by size ${houses}`);
    // (Taller for their width as the town fills in, and the largest town's the tallest outright.)
    const hs = mine.map((c) => parts(c).filter((it) => it.asset === "bld.house"));
    const slim = hs.map((h) => Math.max(...h.map((it) => it.sy / it.sx)));
    const height = hs.map((h) => Math.max(...h.map((it) => it.sy)));
    assert.ok(slim[0] < slim[1] && slim[1] < slim[2] && height[0] < height[2], `${short}: the houses' height for their width ${slim.map((h) => h.toFixed(2))}, outright ${height.map((h) => h.toFixed(2))}`);
  }
  assert.deepEqual(dressStatic(w, s.map, null, env).list, list, "the same state, the same town");
});

test("a town stands on a clearing, as the panel asks", () => {
  const civs = ["CIVILIZATION_KHAZAD"];
  const s = settlements(data, civs, [12], [], { walls: 8 });
  const w = scene(s);
  const plainEnv = { unitAt: new Set(), cityAt: new Map() };
  const env = { ...plainEnv, town: { clearing: 1 } };
  const plainList = dressSpriteStatic(w, s.map, atlas, plainEnv).list;
  const { list } = dressSpriteStatic(w, s.map, atlas, env);
  const [c] = St.S.cities.values();
  // On a clearing, nothing tall (trees, bushes, rocks) stands near it, and no fields are added.
  const near = (r) => Math.hypot(r.x - c.x - 0.5, -r.z - c.y - 0.5) < 1.3;
  const tall = (l) => l.filter((r) => near(r) && /^(tree|bush|rock)_/.test(r.key)).length;
  assert.ok(tall(list) < tall(plainList) || tall(plainList) === 0, `tall props near the town: ${tall(list)} against ${tall(plainList)}`);
  // No card of the land's stands inside the town itself.
  assert.ok(!list.some((r) => r.id === 0.0002 && Math.hypot(r.x - c.x - 0.5, -r.z - c.y - 0.5) < 0.35), "a prop inside the town");
  assert.equal(list.filter((r) => /^(garden|hay|fence)_/.test(r.key)).length, plainList.filter((r) => /^(garden|hay|fence)_/.test(r.key)).length, "a clearing does not add farmland to bare plots");
  assert.deepEqual(dressSpriteStatic(w, s.map, atlas, env).list, list, "the same state, the same town");
});

test("woods stand as single tree cards and open ground as scattered props, claimed from the 3D dressing", () => {
  assert.ok(GROUNDS.includes("gnd_grass") && Object.keys(CARDS).some((k) => k.startsWith("tree_oak_")), "the mode's art is there");
  const rows = ["ffff..", "ffff..", "aa....", "......"];
  const map = buildMap(data, rows, { hidden: [[5, 0]] });
  const view = buildView(data, { players: [{ civ: "CIVILIZATION_BANNOR" }] });
  const w = scene({ map, view });
  const env = { unitAt: new Set(), cityAt: new Map() };
  const { list, claims } = dressSpriteStatic(w, map, atlas, env);
  assert.ok(claims.trees && claims.flora && claims.rocks);
  const at = (r) => [Math.floor(r.x), Math.floor(-r.z)];
  const wooded = list.filter((r) => r.key.startsWith("tree_"));
  for (let y = 2; y < 4; y++) {
    for (let x = 0; x < 4; x++) {
      const n = wooded.filter((r) => at(r)[0] === x && at(r)[1] === y).length;
      assert.ok(n >= 5, `a wooded plot (${x}, ${y}) holds a stand of trees, not ${n}`);
    }
  }
  assert.ok(list.some((r) => r.key.startsWith("tree_ancient_")), "an ancient wood has its giants");
  assert.ok(!list.some((r) => /^(rock|pebbles|lava_rock|hut|hay|fence)_/.test(r.key)), "bare inland terrain has no scattered buildings, farm props or rocks");
  for (const r of list) assert.ok(atlas.has(r.key), r.key);
  // The hidden plot (5, 0) holds nothing.
  assert.ok(!list.some((r) => at(r)[0] === 5 && at(r)[1] === 0), "a card on an unrevealed plot");
  assert.deepEqual(dressSpriteStatic(w, map, atlas, env).list, list, "the same state, the same cards");
});

test("stones stand in the shallows along a shore and open ground is filled with small props in clumps", () => {
  const rows = ["~~~~~~", "------", "......", "......", "......"];
  const map = buildMap(data, rows);
  const view = buildView(data, { players: [{ civ: "CIVILIZATION_BANNOR" }] });
  const w = scene({ map, view });
  const env = { unitAt: new Set(), cityAt: new Map() };
  const { list } = dressSpriteStatic(w, map, atlas, env);
  const shore = list.filter((r) => r.key.startsWith("shore_"));
  // Along the coast (the land's last row, y 2 -- the rows are listed north first -- and the warped
  // waterline about it), not inland: in the water at the foot of the land's face, at its surface.
  assert.ok(shore.length >= 4, `a coast six plots long has a loose row of stones, not ${shore.length}`);
  for (const r of shore) assert.ok(-r.z > 1.6 && -r.z < 3.5, `a shore stone inland at ${-r.z}`);
  for (const r of shore) {
    assert.ok(w.shoreAt(r.x, -r.z) < 0, "a shore stone stands in the water");
    assert.ok(Math.abs(r.y) < 0.03, "a shore stone at the waterline");
  }
  // Open grassland carries grass tufts, on every inland plot.
  for (let x = 0; x < 6; x++) {
    const n = list.filter((r) => r.key.startsWith("grass_") && Math.floor(r.x) === x && Math.floor(-r.z) === 0).length;
    assert.ok(n >= 2, `grass tufts on (${x}, 0): ${n}`);
  }
  assert.deepEqual(dressSpriteStatic(w, map, atlas, env).list, list, "the same state, the same cards");
});

test("boats carry the visible squad and settler, leaving real ships and water walkers alone", async () => {
  const map = buildMap(data, Array(7).fill("--------"));
  const types = ["UNIT_WARRIOR", "UNIT_SCOUT", "UNIT_ARCHER", "UNIT_SETTLER"];
  const view = buildView(data, {
    players: [{ civ: "CIVILIZATION_BANNOR" }],
    units: [...types.map((type) => ({ type, x: 3, y: 3 })),
      { type: "UNIT_GALLEY", x: 5, y: 3 }, { type: "UNIT_WARRIOR", x: 1, y: 3 }],
  });
  for (const u of view.units) u.boats = u.x === 3;
  const world = scene({ map, view });
  const { list, stacks } = dressSpriteUnits(world, map, atlas);
  const crew = list.filter((r) => r.embarked);
  assert.deepEqual(crew.map((r) => r.key), view.units.slice(0, 4).map(spriteOf));
  assert.ok(crew.every((r) => !r.ground && !r.shadow));
  assert.ok(!list.some((r) => r.key.startsWith("wagon_")));
  const hulls = crew.filter((r) => r.hull).map(boatCard);
  assert.equal(hulls.length, 2);
  const { tops } = stacks.find((s) => s.x === 3).anchor;
  assert.deepEqual(new Set(tops.map((t) => t.z)), new Set(hulls.map((b) => b.z)), "the badge considers both boats");
  await checkBadgeClearance(map, list, stacks);
  for (const p of crew) {
    const boat = hulls.find((r) => r.z === p.z);
    assert.ok(boat.key.startsWith("boat:") && boat.id === p.id);
    assert.ok(boat.y === 0 && boat.bias > p.bias && Math.abs(boat.x - p.x) < boat.w / 2);
    assert.ok(boat.x - boat.w / 2 >= 3 && boat.x + boat.w / 2 <= 4);
  }
});

test("a lone passenger boards at the shore, glides with the boat and walks again on landing", async () => {
  const { Map3D } = await import("../app/r3d/map3d.js");
  const map = buildMap(data, [".......", ".......", "-------", "-------", "-------"]);
  const view = buildView(data, { players: [{ civ: "CIVILIZATION_BANNOR" }], units: [{ type: "UNIT_WARRIOR", x: 3, y: 3 }] });
  const mv = Object.create(Map3D.prototype);
  mv.view = { reduceMotion: () => false };
  const unit = view.units[0], id = String(unit.id);
  function move(y, boats) {
    Object.assign(unit, { y, boats });
    mv.world = scene({ map, view });
    mv.unitList = dressSpriteUnits(mv.world, map, atlas).list;
    mv.startTweens(mv.unitList);
  }
  function at(t) {
    const { t0, dur } = mv.tweens.get(id);
    return mv.tweened(t0 + t * dur).find((r) => r.uid === id);
  }
  move(3, false);
  move(2, true);
  assert.ok(at(0.25).ground && !at(0.25).hull);
  assert.ok(at(0.75).hull);
  move(1, true);
  const p = at(0.5);
  assert.equal(boatCard(p).z, p.z);
  assert.equal(boatCard(p).y, 0);
  move(3, false);
  assert.ok(at(0.25).hull);
  assert.ok(at(0.75).ground && !at(0.75).hull);
});

test("a starting wagon keeps both wheels on the bank when a river runs down the right of the plot", () => {
  const rivers = riverBits(Array.from({ length: 8 }, (_, y) => [4, y]));
  const map = buildMap(data, Array(7).fill("........"), { rivers });
  const view = buildView(data, {
    players: [{ civ: "CIVILIZATION_KURIOTATES" }],
    units: ["UNIT_SETTLER", "UNIT_WARRIOR", "UNIT_SCOUT"].map((type) => ({ type, x: 3, y: 3 })),
  });
  const world = scene({ map, view });
  const { list } = dressSpriteUnits(world, map, atlas);
  const settler = list.find((c) => c.uid === String(view.units[0].id));
  const cart = list.find((c) => c.uid === settler.uid + ":wagon");
  assert.ok(cart.x > settler.x && cart.z < settler.z);
  assert.equal(cart.id, settler.id);
  for (const dx of [-0.09, 0.09]) {
    assert.ok(world.riverDist(cart.x + dx, -cart.z) >= RIVER_HALF + RIVER_WANDER);
    assert.ok(world.heightAt(cart.x + dx, -cart.z) > 0.13);
  }
  for (const c of list) assert.equal(Math.floor(c.x), 3, c.key);
});

test("on a narrow hill the wagon, escort and standard fit on the same crown", () => {
  // Vary the hill's position. Each plot has its own offset summit and its own exposed face.
  for (const [x, y] of [[2, 1], [2, 2], [5, 5], [3, 9], [15, 11], [12, 16], [16, 17]]) {
    const rows = Array(19).fill(".".repeat(19));
    rows[18 - y] = ".".repeat(x) + "h" + ".".repeat(18 - x);
    const map = buildMap(data, rows);
    const view = buildView(data, {
      players: [{ civ: "CIVILIZATION_KURIOTATES" }],
      units: ["UNIT_SETTLER", "UNIT_WARRIOR", "UNIT_SCOUT"].map((type) => ({ type, x, y })),
    });
    const world = scene({ map, view });
    const { list } = dressSpriteUnits(world, map, atlas);
    const settler = list.find((c) => c.uid === String(view.units[0].id));
    const cart = list.find((c) => c.uid === settler.uid + ":wagon");
    assert.ok(cart.x - settler.x > 0.18, "the wagon remains visible beside the settler");
    for (const c of list) {
      for (const dx of c === cart ? [-0.09, 0.09] : [0]) {
        const ground = world.heightAt(c.x + dx, -c.z);
        assert.ok(world.scarp > 0, `${c.key} on the rim of hill ${x},${y}`);
        if (c === cart) assert.ok(cart.y - ground < 0.085, "wheel follows the slope");
      }
    }
  }
});

test("the woodland fringe, rock ledges and reefs respect the known bank and leave ships a passage", () => {
  const map = buildMap(data, ["ff..hh.ff.hh....", ".hF.f..h..f.F.h.", "....hh..hh......", "----------------", "~~~~~~~~~~~~~~~~"],
    { hidden: [[0, 2], [7, 2], [7, 1], [11, 3]], bonuses: [[1, 1, "BONUS_FISH"]], wrap: true });
  const w = scene({ map, view: buildView(data, {}) });
  const env = { unitAt: new Set(), cityAt: new Map() };
  const dress = () => dressSpriteStatic(w, map, atlas, env).list;
  const list = dress();
  for (const family of ["bracken", "bluff", "shore_reef"]) {
    assert.ok(list.some((c) => c.key.startsWith(family + "_")), family);
  }
  for (const c of list.filter((c) => c.landscape)) {
    const i = w.index(Math.floor(c.x), Math.floor(-c.z));
    assert.ok(i >= 0 && w.kind[i] !== KIND.VOID, c.key);
    if (c.key.startsWith("shore_")) {
      assert.ok(w.shoreAt(c.x, -c.z) < 0 && Math.abs(c.y) < 0.01, c.key);
      if (c.key.startsWith("shore_reef")) {
        assert.equal(w.kind[i], KIND.COAST);
        assert.ok(map.bonus[i] < 0);
        assert.ok(Math.hypot(c.x % 1 - 0.5, -c.z % 1 - 0.5) >= 0.27);
        env.unitAt.add(i);
      }
    } else {
      assert.ok(w.shoreAt(c.x, -c.z) > 0 && c.y > 0.1, c.key);
      if (/^(tree|bluff)_/.test(c.key)) assert.equal(c.flip, false, "the sun stays to the west");
    }
  }
  assert.equal(dress().filter((c) => c.key.startsWith("shore_reef")).length, 0, "underway ships keep their water free");
});

test("what stands on a plot above the sea stands on its land, not at the foot of the land's face", () => {
  // Land with the coast due south of it (rows are listed north first): improvements, a resource,
  // a city and a stack on the land's last row.
  const rows = ["........", "........", "--------", "~~~~~~~~"];
  const imps = ["IMPROVEMENT_COTTAGE", "IMPROVEMENT_FARM", "IMPROVEMENT_TOWER", "IMPROVEMENT_FORT", "IMPROVEMENT_WORKSHOP", "IMPROVEMENT_LUMBERMILL", "IMPROVEMENT_WINDMILL", "IMPROVEMENT_CAMP"];
  const map = buildMap(data, rows, { improvements: imps.map((t, x) => [x, 2, t]), bonuses: [[1, 2, "BONUS_WHEAT"], [3, 3, "BONUS_COW"]] });
  const view = buildView(data, { players: [{ civ: "CIVILIZATION_BANNOR" }], units: [{ type: "UNIT_WARRIOR", x: 2, y: 2 }, { type: "UNIT_WARRIOR", x: 5, y: 2 }] });
  const w = scene({ map, view });
  const env = { unitAt: new Set(), cityAt: new Map() };
  const { list } = dressSpriteStatic(w, map, atlas, env);
  const standing = list.filter((r) => !/^(shore|rock|pebbles)_/.test(plain(r.key)) && -r.z > 2 && -r.z < 4);
  assert.ok(standing.length > 20, `cards on the land's rows: ${standing.length}`);
  for (const r of standing) {
    assert.ok(w.shoreAt(r.x, -r.z) > 0, `${r.key} stands past the land's rim at ${r.x.toFixed(2)}, ${(-r.z).toFixed(2)}`);
    assert.ok(r.y > 0.1, `${r.key} stands at ${r.y.toFixed(3)}, under its land`);
  }
  const units = dressSpriteUnits(w, map, atlas).list;
  assert.ok(units.length >= 2);
  for (const r of units) assert.ok(r.y > 0.1 && w.shoreAt(r.x, -r.z) > 0, `${r.key} stands at ${r.y.toFixed(3)}`);
});

test("only real fields get farm props, and regional lighting never puts objects on bare ground", () => {
  const s = hd2d(data);
  const w = scene(s);
  const { list } = dressSpriteStatic(w, s.map, atlas, { unitAt: new Set(), cityAt: new Map() });
  const scenery = list.filter((r) => r.landscape);
  assert.ok(scenery.some((r) => r.key.startsWith("grass_")));
  assert.ok(scenery.some((r) => r.key.startsWith("tree_")));
  for (const r of scenery) {
    assert.ok(!r.glow && !r.landmark && !r.resource, r.key);
    if (/^(hay|fence)_/.test(r.key)) {
      const i = Math.floor(r.vis[1]) * w.w + Math.floor(r.vis[0]);
      assert.match(St.tname("ImprovementType", s.map.improvement[i]), /FARM|PASTURE|COTTAGE|HAMLET|VILLAGE|PLANTATION|WINERY/);
    } else {
      assert.match(r.key, /^(grass|tree|flowers|bush|bracken|sedge|reeds|bluff|shore|pebbles)_/);
    }
  }
});

/** How steeply each river's water runs, point by point (rivers.js riverFall, the ribbon's aExtra.w). */
function riverFalls(map) {
  const w = new World(map, { cliff: CLIFF });
  return w.rivers.flatMap((line) => {
    const pts = riverPoints(w, line);
    const along = [0];
    for (let k = 1; k < pts.length; k++) along.push(along[k - 1] + Math.hypot(pts[k][0] - pts[k - 1][0], pts[k][1] - pts[k - 1][1]));
    return riverFall(pts.map((p) => riverLevel(w, p[0], p[1])), along);
  });
}

test("one plume at the foot of a continuous fall, none on a shallow ripple or a flat river", () => {
  const levels = [0.65, 0.65, 0.52, 0.31, 0.25, 0.25, 0.25, 0.25, 0.02, 0.02];
  const pts = levels.map((_, i) => [2, i]);
  const falls = [0, 0.64, 1, 0.96, 0.58, 0.39, 0, 0.78, 0.61, 0.3];
  assert.deepEqual(cascadeFeet(pts, levels, falls), [{ x: 2, y: 0.25, z: -4 }, { x: 2, y: 0.02, z: -8 }]);
  assert.deepEqual(cascadeFeet(pts, levels, levels.map(() => 0)), []);
  assert.deepEqual(cascadeFeet(pts, levels.map((h) => h * 0.1), falls), []);
});

test("rivers turn to white water where they fall off the hills, not on level land", () => {
  // The water shader's white water starts at a drop of 0.24 a plot and is full by 0.45.
  assert.ok(Math.max(...riverFalls(hd2d(data).map)) >= 0.45, "the lab's river falls off its hills");
  const corners = (turns) => {
    const out = [turns[0]];
    for (const [tx, ty] of turns.slice(1)) {
      let [x, y] = out[out.length - 1];
      while (x !== tx || y !== ty) {
        if (x !== tx) x += Math.sign(tx - x);
        else y += Math.sign(ty - y);
        out.push([x, y]);
      }
    }
    return out;
  };
  const level = Array(8).fill(".,..,,.,.,,.");
  for (const turns of [[[5, 8], [5, 0]], [[6, 8], [6, 0]], [[2, 8], [2, 6], [5, 6], [5, 3], [8, 3], [8, 0]]]) {
    const top = Math.max(...riverFalls(buildMap(data, level, { rivers: riverBits(corners(turns)) })));
    assert.ok(top < 0.24, `a river on level land runs at most ${top.toFixed(3)} a plot`);
  }
});

/** A river's mesh by its parts (rivers.js): the ribbon's triangles, the sheet's and the pool's
 *  vertices, [{x, y, h, u, part}] in map coordinates. */
function riverParts(w) {
  const { data, cascades } = riverMesh(w);
  const all = [];
  for (let k = 0; k < data.length; k += 9) all.push({ x: data[k], y: -data[k + 2], h: data[k + 1], u: data[k + 3], part: data[k + 5] });
  return { all, cascades, ribbon: all.filter((q) => q.part <= 1), sheet: all.filter((q) => q.part >= SHEET && q.part < POOL), pool: all.filter((q) => q.part >= POOL) };
}

test("a river runs on to the sea it ends beside, and falls from the land there whichever way it faces", () => {
  // The sea along one side of the map, and a river straight down to it.
  const land = Array(8).fill("........");
  const sides = [
    ["south", land.map((r, k) => (k >= 5 ? "~~~~~~~~" : r)), [[4, 7], [4, 6], [4, 5], [4, 4], [4, 3]], [0, -1]],
    ["north", land.map((r, k) => (k < 3 ? "~~~~~~~~" : r)), [[4, 1], [4, 2], [4, 3], [4, 4], [4, 5]], [0, 1]],
    ["east", land.map(() => ".....~~~"), [[1, 4], [2, 4], [3, 4], [4, 4], [5, 4]], [1, 0]],
    ["west", land.map(() => "~~~....."), [[7, 4], [6, 4], [5, 4], [4, 4], [3, 4]], [-1, 0]],
  ];
  for (const [name, rows, corners, [dx, dy]] of sides) {
    const w = new World(buildMap(data, rows, { rivers: riverBits(corners) }), { cliff: CLIFF });
    assert.equal(w.mouths.length, 1, `${name}: one mouth, none at the source`);
    const [o] = w.mouths;
    assert.ok(Math.abs(w.shoreAt(o.x, o.y)) < 0.01, `${name}: the mouth is on the shore`);
    assert.ok(o.dx * dx + o.dy * dy > 0.7, `${name}: the river runs seaward there`);
    const { sheet, pool, cascades } = riverParts(w);
    assert.ok(sheet.length > 0 && pool.length > 0, `${name}: a fall`);
    const lip = sheet.filter((q) => q.part === SHEET), foot = sheet.filter((q) => q.part >= SHEET + SHEET_SPAN - 1e-9);
    for (const q of lip) assert.ok(q.h > 0.1, `${name}: the lip stands high over the sea (${q.h})`);
    for (const q of foot) {
      assert.ok(Math.abs(q.h) < 0.01, `${name}: the sheet reaches the sea`);
      assert.ok(w.shoreAt(q.x, q.y) < 0, `${name}: clear of the rock`);
    }
    // The lip follows the shore under the water that is drawn.
    for (const q of lip) if (Math.abs(q.u) < 1) assert.ok(Math.abs(w.shoreAt(q.x, q.y)) < 0.06, `${name}: the lip is on the rim`);
    assert.ok(cascades.filter((c) => w.shoreAt(c.x, -c.z) < 0).length >= 3, `${name}: spray at its foot`);
  }
});

test("a river far from water, and one on low ground, have no fall", () => {
  const corners = [[2, 4], [3, 4], [4, 4], [5, 4]];
  const inland = new World(buildMap(data, Array(8).fill("........"), { rivers: riverBits(corners) }), { cliff: CLIFF });
  assert.equal(inland.mouths.length, 0);
  assert.equal(riverParts(inland).sheet.length, 0);
  // Without the land's face (the 3D renderer) the river runs out level.
  const flat = new World(buildMap(data, Array(8).fill("......~~"), { rivers: riverBits([...corners, [6, 4]]) }));
  assert.equal(flat.mouths.length, 1);
  assert.equal(riverParts(flat).sheet.length, 0);
});

test("a broad river's ribbon does not fold over itself in its turns", () => {
  const corners = [[2, 9], [2, 7], [3, 7], [3, 6], [4, 6], [4, 4], [3, 4], [3, 3], [5, 3], [5, 1]];
  const line = [corners[0]];
  for (const [tx, ty] of corners.slice(1)) {
    let [x, y] = line[line.length - 1];
    while (x !== tx || y !== ty) line.push([(x += Math.sign(tx - x)), (y += Math.sign(ty - y))]);
  }
  const w = new World(buildMap(data, Array(10).fill("........"), { rivers: riverBits(line) }), { cliff: CLIFF });
  const { ribbon } = riverParts(w);
  assert.ok(ribbon.length > 100);
  let sign = 0;
  for (let k = 0; k < ribbon.length; k += 3) {
    const [a, b, c] = ribbon.slice(k, k + 3);
    const area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    if (Math.abs(area) < 1e-6) continue;
    sign ||= Math.sign(area);
    assert.equal(Math.sign(area), sign, `folded at ${a.x.toFixed(2)}, ${a.y.toFixed(2)}`);
  }
});

test("nothing stands on, and no mood comes from, what the player has not seen", () => {
  const rows = ["..,,..", "..ff..", "xx..pp", "......"];
  const hidden = [[1, 1], [2, 1], [4, 1]];
  const map = buildMap(data, rows, {
    hidden,
    owners: [[0, 0, 5, 3, 1]],
    improvements: [[2, 1, "IMPROVEMENT_TOWER"], [4, 2, "IMPROVEMENT_TOWER"]],
    bonuses: [[1, 1, "BONUS_GOLD"]],
  });
  for (const [x, y] of hidden) map.owner[y * map.w + x] = -1;
  const view = buildView(data, { players: [{ civ: "CIVILIZATION_BANNOR" }, { civ: "CIVILIZATION_SHEAIM" }] });
  const w = scene({ map, view });
  const { list } = dressSpriteStatic(w, map, atlas);
  for (const r of list) {
    const i = Math.floor(-r.z - 0.01 + 0.5) * map.w + Math.floor(r.x);
    assert.notEqual(w.kind[Math.max(0, i)], KIND.VOID, `${r.key} on an unrevealed plot`);
  }
  assert.equal(list.filter((r) => r.key === IMPROVEMENTS.IMPROVEMENT_TOWER).length, 1, "only the seen tower");
  const { data: mood } = plotMoods(w, map);
  for (const [x, y] of hidden) assert.deepEqual([...mood.slice((y * map.w + x) * 4, (y * map.w + x) * 4 + 4)], [0, 0, 0, 0]);
  // The Sheaim's land is corrupted, hell terrain is hell.
  assert.equal(mood[(3 * map.w + 0) * 4 + 1], 255);
  const hell = 1 * map.w + 0;
  assert.equal(mood[hell * 4], 255);
});

test("the second mood texture: frost, arcane, holy and ash, by the land's owner", () => {
  const s = moodScene(data);
  const w = scene(s);
  const { data: first, data2, moods, civs } = plotMoods(w, s.map);
  assert.equal(data2.length, first.length);
  // The scene's four lands (y from the south): Illians north-west, Amurites north-east,
  // Mercurians south-west, Khazad south-east.
  const at = (x, y) => y * s.map.w + x;
  const byte = (x, y, k) => data2[at(x, y) * 4 + k - 4];
  assert.ok(byte(2, 9, M.frost) > 200, "the Illians' land is frost");
  assert.ok(byte(20, 9, M.arcane) > 200, "the Amurites' land is arcane");
  assert.ok(byte(2, 2, M.holy) > 180, "the Mercurians' land is holy");
  assert.ok(byte(20, 2, M.ash) > 120, "the Khazad's land is ash");
  assert.equal(byte(20, 2, M.frost), 0);
  assert.equal(civs[at(2, 9)], "CIVILIZATION_ILLIANS");
  // Every civilization's table entry and every religion's has the eight moods.
  for (const m of [...Object.values(CIV_MOOD), ...Object.values(RELIGION_MOOD)]) assert.equal(m.length, 8);
  // The particles: snow over frost, ley motes over the arcane, falling ash.
  const em = moodEmitters(w, moods, civs);
  assert.ok(em.some((e) => e.color === "#eef4ff" && e.rise < 0), "snow falls on the Illians");
  assert.ok(em.some((e) => e.color === "#57514c" && e.rise < 0), "ash falls on the Khazad");
  assert.ok(em.some((e) => e.color === "#7fe2ff" && e.rise > 0), "arcane motes rise over the Amurites");
});

test("a state religion adds its mood to its civilization's, never takes from it", () => {
  const sheaim = CIV_MOOD.CIVILIZATION_SHEAIM;
  const order = combine(sheaim, RELIGION_MOOD.RELIGION_THE_ORDER);
  assert.equal(order[M.corruption], 1, "the Sheaim stay fully corrupted under the Order");
  assert.ok(order[M.holy] > 0.6, "and take its holy light");
  const plain = combine(CIV_MOOD.CIVILIZATION_HIPPUS, RELIGION_MOOD.RELIGION_THE_ASHEN_VEIL);
  assert.ok(plain[M.corruption] >= 0.5, "the Ashen Veil corrupts a plain land enough for its motes");
  for (const m of Object.values(RELIGION_MOOD)) assert.ok(combine(null, m).some((v) => v >= 0.5), "each religion reaches the particle threshold on a plain land");
  // In a scene: the same civilization, one land under the Veil.
  const s = moodScene(data, ["CIVILIZATION_HIPPUS", "CIVILIZATION_HIPPUS", "CIVILIZATION_HIPPUS", "CIVILIZATION_HIPPUS"], ["", "RELIGION_THE_ASHEN_VEIL"]);
  const w = scene(s);
  const { moods } = plotMoods(w, s.map);
  assert.equal(moods[9 * s.map.w + 2][M.corruption], 0, "no religion, no mood");
  assert.ok(moods[9 * s.map.w + 20][M.corruption] > 0.5, "the Veil's land is corrupted");
});

test("changing owners or religions colours the same terrain without planting false sites or deposits", () => {
  const dress = (civs, religions) => {
    const s = moodScene(data, civs, religions);
    const w = scene(s);
    const { list, claims } = dressSpriteStatic(w, s.map, atlas, { unitAt: new Set(), cityAt: new Map() });
    assert.equal(claims.bonus.size, 0);
    assert.ok(list.some((r) => /^bld_.*mine/.test(r.key)), "the actual mine still stands");
    return list.filter((r) => r.landscape);
  };
  const baseline = dress(Array(4).fill("CIVILIZATION_HIPPUS"));
  assert.ok(baseline.some((r) => /^(hay|fence)_/.test(r.key)), "fields still dress their land");
  const civs = Object.keys(CIV_MOOD);
  const faiths = Object.keys(RELIGION_MOOD);
  for (let i = 0; i < civs.length; i += 4) {
    const owners = Array.from({ length: 4 }, (_, j) => civs[(i + j) % civs.length]);
    assert.deepEqual(dress(owners, faiths.slice(i, i + 4)), baseline, owners.join(", "));
  }
});

test("the HD-2D camera: 50° far out, about 42° at the gameplay zoom, 32° closest; the board's defaults", async () => {
  const { MapHd2d, DEFAULT_ZOOM } = await import("../app/r3d/hd2d/index.js");
  const { DEFAULTS_HD2D, PRESETS_HD2D, PANEL_HD2D, STORE } = await import("../app/r3d/hd2d/config.js");
  const { DEFAULTS } = await import("../app/r3d/config.js");
  // (map3d.js camera: zt from the zoom steps, 28 to 220 px a plot.)
  const zt = (ts) => Math.log(ts / 28) / Math.log(220 / 28);
  const at = (ts, cfg = DEFAULTS_HD2D) => MapHd2d.prototype.pitchAt.call({ cfg }, zt(ts));
  assert.ok(Math.abs(at(28) - 50) < 1e-9, `${at(28)}`);
  assert.ok(Math.abs(at(DEFAULT_ZOOM) - 42) < 0.5, `${at(DEFAULT_ZOOM)}`);
  assert.ok(Math.abs(at(220) - 32) < 1e-9, `${at(220)}`);
  for (let ts = 28; ts < 220; ts += 4) assert.ok(at(ts + 4) <= at(ts), `falls toward the closest zoom at ${ts}`);
  // The panel's pitch shifts the whole curve.
  assert.ok(Math.abs(at(DEFAULT_ZOOM, { ...DEFAULTS_HD2D, pitch: 38 }) - (at(DEFAULT_ZOOM) - 4)) < 1e-9);
  // The grid as a faint seam round each plot, borders that tint their owner's side; the 3D renderer's own
  // defaults keep whole lines and no tint, as does the plain preset.
  assert.equal(DEFAULTS_HD2D.grid, 0.36);
  assert.equal(DEFAULTS_HD2D.gridSeam, 1);
  assert.equal(DEFAULTS_HD2D.borderTint, 1);
  assert.equal(DEFAULTS.gridSeam, 0);
  assert.equal(DEFAULTS.borderTint, 0);
  assert.equal(PRESETS_HD2D.plain.borderTint, 0);
  assert.ok(PANEL_HD2D.some(([k]) => k === "borderTint"));
  assert.equal(STORE, "ffh.hd2d.config.6");
  const rows = MapHd2d.prototype.panelRows.call({}).map(([k]) => k);
  assert.ok(rows.includes("grid") && !rows.includes("dabs"));
  // Resources keep their pins at every zoom from 36 px up, including beside an army.
  assert.equal(MapHd2d.prototype.resourceChips.call({ ts: 40 }), true);
  assert.equal(MapHd2d.prototype.resourceChips.call({ ts: 168 }), true);
});

test("the opening frames nearby companions across a wrap and leaves headroom on a hill", async () => {
  const { MapHd2d } = await import("../app/r3d/hd2d/index.js");
  const { DEFAULTS_HD2D } = await import("../app/r3d/hd2d/config.js");
  const map = buildMap(data, ["........", "h.......", "........"], { wrap: true });
  scene({ map, view: buildView(data, { players: [{ civ: "CIVILIZATION_BANNOR" }] }) });
  const camp = { x: 0, y: 1, owner: 0 };
  const friend = { x: 6, y: 0, owner: 0 };
  const r = Object.assign(Object.create(MapHd2d.prototype), { view: { map, opening: camp }, cfg: DEFAULTS_HD2D });
  const solo = r.openingAim(camp, [camp]);
  const group = r.openingAim(camp, [camp, friend]);
  assert.ok(group.x < solo.x && group.x >= -0.25 && group.y < solo.y);
  assert.ok(solo.y > r.openingAim({ x: 1, y: 1 }, []).y);
  r.view.vw = 390;
  r.ts = 96;
  const portrait = r.openingAim(camp, [friend]);
  assert.ok(portrait.x < group.x && portrait.x >= -0.5);
  r.view.vw = 1440;
  assert.deepEqual(group, r.openingAim(camp, [camp, friend, friend, { x: 2, y: 2, owner: 1 }, { x: 3, y: 2, owner: 0 }]));
  assert.ok(r.pitchAt(1) > 38 && r.pitchAt(1) < 46);
  r.view.opening = null;
  assert.equal(r.pitchAt(1), 32);
});

test("the opening light stays with the camp, and order previews restore the exact movement line", async () => {
  const { MapHd2d } = await import("../app/r3d/hd2d/index.js");
  const camp = { x: 2, y: 4 }, other = { x: 3, y: 4 };
  const view = { opening: camp, layer: "terrain", overlay: {}, reduceMotion: () => true };
  const r = Object.assign(Object.create(MapHd2d.prototype), {
    view, cfg: {}, ts: 220, top: 0, focusClock: 0, pipeline: { ext: {} }, scene: { tex: {} },
    sprites: { refresh() {} }, screenAt: () => ({ x: 0, y: 0 }), world: { w: 8, h: 7 },
    qualityCfg: () => ({}), doom: () => ({ land: 0, light: 0 }), waterLight: () => ({}),
  });
  const frame = (overlay = {}) => {
    view.overlay = { sel: camp, ...overlay };
    const fr = { uniforms: {}, exposure: 1 };
    r.beforeFrame({ dist: 10 }, fr);
    return fr.uniforms;
  };
  assert.deepEqual(frame().uClearing, [2.5, 4.5, 1]);
  assert.ok(frame().uQuietReach > 0 && frame().uQuietReach < 1);
  for (const overlay of [{ path: { ok: true } }, { targets: [] }, { waypoints: [other] }, { sel: other }, { city: {} }]) {
    const u = frame({ hover: other, ...overlay });
    assert.deepEqual(u.uClearing, [2.5, 4.5, 1]);
    assert.equal(u.uQuietReach, 0);
  }
  view.layer = "yield";
  assert.equal(frame().uQuietReach, 0);
  view.layer = "terrain";
  r.top = 1;
  assert.equal(frame().uClearing[2], 0);
  r.top = 0;
  view.opening = null;
  assert.deepEqual(frame().uClearing, [0, 0, 0]);
  assert.equal(frame().uQuietReach, 0);
});

test("the grid by zoom and layer (map3d.js gridOpts)", async () => {
  const { Map3D } = await import("../app/r3d/map3d.js");
  const { DEFAULTS_HD2D } = await import("../app/r3d/hd2d/config.js");
  const { DEFAULTS } = await import("../app/r3d/config.js");
  const opts = (ts, layer = null, cfg = DEFAULTS_HD2D) => Map3D.prototype.gridOpts.call({ cfg, ts, view: { layer } });
  assert.deepEqual(opts(96), { grid: 0.36, gridSeam: 1 });
  assert.deepEqual(opts(72), { grid: 0.36, gridSeam: 1 });
  assert.equal(opts(52).grid, 0);
  assert.equal(opts(44).grid, 0);
  assert.ok(opts(62).grid > 0 && opts(62).grid < 0.36);
  // The Yields layer: whole lines, at strength 0.35 or more, from 40 px a plot.
  assert.deepEqual(opts(96, "yield"), { grid: 0.36, gridSeam: 0 });
  assert.deepEqual(opts(40, "yield"), { grid: 0.36, gridSeam: 0 });
  // The 3D renderer: whole lines at every zoom.
  assert.deepEqual(opts(44, null, DEFAULTS), { grid: DEFAULTS.grid, gridSeam: 0 });
});

test("every resource's map marker has its own art", async () => {
  const { resourceArtKey, resourceArtInfo } = await import("../app/r3d/hud.js");
  const types = data.tables.BonusType.map((b) => b.type);
  assert.ok(types.length > 20, "the data's resources");
  const owner = new Map();
  for (const t of types) {
    const key = resourceArtKey(t);
    assert.ok(key && resourceArtInfo(key), `${t} resolves to an art key with a sprite (${key})`);
    assert.ok(!owner.has(key), `${t} and ${owner.get(key)} share the marker art ${key}`);
    owner.set(key, t);
  }
});

test("the controller's cursor steps along rows and columns, whatever the hills and the perspective (map3d.js stepOf)", async () => {
  const { MapHd2d, DEFAULT_ZOOM } = await import("../app/r3d/hd2d/index.js");
  const { DEFAULTS_HD2D } = await import("../app/r3d/hd2d/config.js");
  const { cursorStep } = await import("../app/pad.js");
  const map = { w: 64, h: 40, wrap_x: false, wrap_y: false };
  // A phone on its side, the camera on (30, 14); hills on a checkerboard.
  const hill = (x, y) => ((x + y) % 2 === 0 ? 0.45 : 0);
  const r3d = Object.assign(Object.create(MapHd2d.prototype), { cfg: DEFAULTS_HD2D, ts: DEFAULT_ZOOM, top: 0, view: { vw: 844, vh: 390, map, cam: { cx: 30.5, cy: 14.5 } }, world: { plotHeight: hill } });
  const dirs = { right: [1, 0, 1, 0], left: [-1, 0, -1, 0], up: [0, -1, 0, 1], down: [0, 1, 0, -1] };
  const step = (of, from, [sx, sy]) => cursorStep(from, { x: sx, y: sy }, map, (x, y) => of.call(r3d, x, y));
  let drawnOff = 0;
  // From the view's middle out to its left edge (the columns lean most there).
  for (let x = 26; x <= 31; x++) {
    for (let y = 13; y <= 16; y++) {
      for (const [name, [sx, sy, dx, dy]] of Object.entries(dirs)) {
        const want = { x: x + dx, y: y + dy };
        assert.deepEqual(step(MapHd2d.prototype.stepOf, { x, y }, [sx, sy]), want, `${name} from ${x},${y}`);
        const drawn = step(MapHd2d.prototype.screenOf, { x, y }, [sx, sy]);
        if (!drawn || drawn.x !== want.x || drawn.y !== want.y) drawnOff++;
      }
    }
  }
  // Where the plots are drawn would not do: the hills' height turns steps off their row.
  assert.ok(drawnOff > 0, "the drawn places step along rows and columns too: stepOf is not needed");
  // A diagonal goes to the diagonal neighbour.
  assert.deepEqual(step(MapHd2d.prototype.stepOf, { x: 28, y: 14 }, [1, -1]), { x: 29, y: 15 });
});
