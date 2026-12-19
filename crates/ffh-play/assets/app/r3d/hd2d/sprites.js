// The HD-2D mode's sprites on the GPU (docs/HD2D.md): the isometric renderer's pixel art
// (assets/app/iso/*.png, indexed by iso/sprites.js) and the mode's own prop cards (hd2d/art/*.png,
// indexed by hd2d/art/index.js) in texture arrays, a sprite a layer, and the
// cards that stand them in the 3D world, built from the records hd2d/dress.js makes. Drawn by the
// HD-2D passes (hd2d/passes.js) in the scene, the sun's shadow map and the overlays.
//
// A unit sprite with an anim-sprint idle (IDLE) is stored as its idle strip instead: the four
// frames, two to a layer, and its card plays them (the cards' vertex shader picks the frame).

import { SPRITES } from "../../iso/sprites.js";
import { ownerBand } from "../../iso.js";
import { civDye } from "./civdye.js";
import { CARDS } from "./art/index.js";
import { ATTR } from "../gl.js";

/** Texels a side of each layer: every unit, building, feature and resource sprite fits (the 2x2
 *  city, 384 wide, is drawn at two thirds). */
const LAYER = 256;
const LEVELS = 9;
/** Floats a card instance: iPosRot, iScale, iTint, iTeam, aExtra. */
const FLOATS = 20;

/** The unit sprites that breathe: sprite key -> its idle strip (`app/anim/<name>_idle.png`, a copy
 *  of anim-sprint's `final_<name>/sheet_idle.png`: four 160 x 128 frames side by side, 250 ms each,
 *  frame 0 the sprite itself, its feet at (80, 126); anim-sprint/ANIMATING_UNITS.md). */
export const IDLE = {
  unit_adept: "adept",
  unit_amurites_adept: "amurites_adept",
  unit_amurites_horseman: "amurites_horseman",
  unit_amurites_settler: "amurites_settler",
  unit_amurites_warrior: "amurites_warrior",
  unit_amurites_worker: "amurites_worker",
  unit_axeman: "axeman",
  unit_balor: "balor",
  unit_balseraphs_adept: "balseraphs_adept",
  unit_balseraphs_horseman: "balseraphs_horseman",
  unit_balseraphs_settler: "balseraphs_settler",
  unit_balseraphs_warrior: "balseraphs_warrior",
  unit_balseraphs_worker: "balseraphs_worker",
  unit_bannor_adept: "bannor_adept",
  unit_bannor_axeman: "bannor_axeman",
  unit_bannor_horseman: "bannor_horseman",
  unit_bannor_settler: "bannor_settler",
  unit_bannor_warrior: "bannor_warrior",
  unit_bannor_worker: "bannor_worker",
  unit_barbarian_axeman: "barbarian_axeman",
  unit_barbarian_warrior: "barbarian_warrior",
  unit_barbarian_worker: "barbarian_worker",
  unit_basium: "basium",
  unit_calabim_adept: "calabim_adept",
  unit_calabim_horseman: "calabim_horseman",
  unit_calabim_settler: "calabim_settler",
  unit_calabim_worker: "calabim_worker",
  unit_champion: "champion",
  unit_chaos_marauder: "chaos_marauder",
  unit_clan_of_embers_axeman: "clan_of_embers_axeman",
  unit_clan_of_embers_settler: "clan_of_embers_settler",
  unit_clan_of_embers_warrior: "clan_of_embers_warrior",
  unit_clan_of_embers_worker: "clan_of_embers_worker",
  unit_donal: "donal",
  unit_doviello_horseman: "doviello_horseman",
  unit_doviello_settler: "doviello_settler",
  unit_doviello_worker: "doviello_worker",
  unit_eidolon: "eidolon",
  unit_elohim_adept: "elohim_adept",
  unit_elohim_axeman: "elohim_axeman",
  unit_elohim_horseman: "elohim_horseman",
  unit_elohim_settler: "elohim_settler",
  unit_elohim_warrior: "elohim_warrior",
  unit_elohim_worker: "elohim_worker",
  unit_goblin: "goblin",
  unit_grigori_adept: "grigori_adept",
  unit_grigori_axeman: "grigori_axeman",
  unit_grigori_horseman: "grigori_horseman",
  unit_grigori_medic: "grigori_medic",
  unit_grigori_settler: "grigori_settler",
  unit_grigori_warrior: "grigori_warrior",
  unit_grigori_worker: "grigori_worker",
  unit_guybrush: "guybrush",
  unit_hellhound: "hellhound",
  unit_herald: "herald",
  unit_hippus_adept: "hippus_adept",
  unit_hippus_axeman: "hippus_axeman",
  unit_hippus_horseman: "hippus_horseman",
  unit_hippus_settler: "hippus_settler",
  unit_hippus_warrior: "hippus_warrior",
  unit_hippus_worker: "hippus_worker",
  unit_horseman: "horseman",
  unit_hyborem: "hyborem",
  unit_illians_adept: "illians_adept",
  unit_illians_axeman: "illians_axeman",
  unit_illians_horseman: "illians_horseman",
  unit_illians_settler: "illians_settler",
  unit_illians_warrior: "illians_warrior",
  unit_illians_worker: "illians_worker",
  unit_imp: "imp",
  unit_infernal_axeman: "infernal_axeman",
  unit_infernal_horseman: "infernal_horseman",
  unit_infernal_settler: "infernal_settler",
  unit_infernal_warrior: "infernal_warrior",
  unit_infernal_worker: "infernal_worker",
  unit_khazad_adept: "khazad_adept",
  unit_khazad_axeman: "khazad_axeman",
  unit_khazad_settler: "khazad_settler",
  unit_khazad_warrior: "khazad_warrior",
  unit_khazad_worker: "khazad_worker",
  unit_kuriotates_adept: "kuriotates_adept",
  unit_kuriotates_settler: "kuriotates_settler",
  unit_kuriotates_warrior: "kuriotates_warrior",
  unit_kuriotates_worker: "kuriotates_worker",
  unit_lanun_adept: "lanun_adept",
  unit_lanun_horseman: "lanun_horseman",
  unit_lanun_settler: "lanun_settler",
  unit_lanun_warrior: "lanun_warrior",
  unit_lanun_worker: "lanun_worker",
  unit_lizardman: "lizardman",
  unit_ljosalfar_adept: "ljosalfar_adept",
  unit_ljosalfar_archer: "ljosalfar_archer",
  unit_ljosalfar_horseman: "ljosalfar_horseman",
  unit_ljosalfar_settler: "ljosalfar_settler",
  unit_ljosalfar_warrior: "ljosalfar_warrior",
  unit_ljosalfar_worker: "ljosalfar_worker",
  unit_losha: "losha",
  unit_luchuirp_adept: "luchuirp_adept",
  unit_luchuirp_settler: "luchuirp_settler",
  unit_luchuirp_warrior: "luchuirp_warrior",
  unit_malakim_adept: "malakim_adept",
  unit_malakim_horseman: "malakim_horseman",
  unit_malakim_settler: "malakim_settler",
  unit_malakim_warrior: "malakim_warrior",
  unit_malakim_worker: "malakim_worker",
  unit_manes: "manes",
  unit_mardero: "mardero",
  unit_maros: "maros",
  unit_mercurians_adept: "mercurians_adept",
  unit_mercurians_axeman: "mercurians_axeman",
  unit_mercurians_horseman: "mercurians_horseman",
  unit_mercurians_settler: "mercurians_settler",
  unit_mercurians_worker: "mercurians_worker",
  unit_ogre_embers: "ogre",
  unit_ophanim: "ophanim",
  unit_paladin: "paladin",
  unit_phalanx: "phalanx",
  unit_pit_beast: "pit_beast",
  unit_repentant_angel: "repentant_angel",
  unit_seraph: "seraph",
  unit_settler: "settler",
  unit_sheaim_adept: "sheaim_adept",
  unit_sheaim_horseman: "sheaim_horseman",
  unit_sheaim_mage: "sheaim_mage",
  unit_sheaim_settler: "sheaim_settler",
  unit_sheaim_warrior: "sheaim_warrior",
  unit_sheaim_worker: "sheaim_worker",
  unit_sidar_adept: "sidar_adept",
  unit_sidar_axeman: "sidar_axeman",
  unit_sidar_horseman: "sidar_horseman",
  unit_sidar_settler: "sidar_settler",
  unit_sidar_warrior: "sidar_warrior",
  unit_sidar_worker: "sidar_worker",
  unit_skeleton: "skeleton",
  unit_sphener: "sphener",
  unit_succubus: "succubus",
  unit_svartalfar_adept: "svartalfar_adept",
  unit_svartalfar_horseman: "svartalfar_horseman",
  unit_svartalfar_settler: "svartalfar_settler",
  unit_svartalfar_warrior: "svartalfar_warrior",
  unit_svartalfar_worker: "svartalfar_worker",
  unit_swordsman: "swordsman",
  unit_tar_demon: "tar_demon",
  unit_warrior: "warrior",
  unit_worker: "worker",
};
/** An idle frame (art px) and the frames of a strip. The cards' shader plays them (SPRITE_VS). */
export const IDLE_FRAME = { w: 160, h: 128, n: 4 };
/** The card flag of an idle strip (iScale.w; SPRITE_VS). */
export const IDLE_FLAG = 32;
/** A card drawn draped (SPRITE_VS): its record's `drape` is a grid of vertices in the world
 *  (dress.js `drapeGrid`), drawn as triangles of their own rather than as an instanced quad. */
export const DRAPE_FLAG = 64;
/** Towns and important sites share the lighter regional grade (SPRITE_VS, MOOD_FS). */
const SITE_FLAG = 128;
/** Keep the same lighting for upright cards and those draped over a hillside. */
function cardFlags(r) {
  return (r.flip ? 1 : 0) | (r.banner ? 2 : 0) | (r.shadow ? 4 : 0) | (r.fade ? 8 : 0) |
    (r.landscape ? 16 : 0) | (r.city || r.landmark ? SITE_FLAG : 0) | (r.resource ? 256 : 0) | (r.selected ? 512 : 0) |
    (r.rear ? 1024 : 0) | (r.shadeGate ? 2048 : 0);
}
/** A draped vertex: aPos (3), aWorld (4), then the card's instance floats. */
const DRAPED_FLOATS = 7 + FLOATS;

/** A figure's card over the idle frame instead of its sprite (`info`, the sprite's size): the frame
 *  is wider and taller, the sprite in it centred across and standing on its foot, so the figure
 *  stands where its sprite would. `{ w, h, anchor }` for a card of `w` x `h` world units (record
 *  `r` is the sprite's card); flipped, the anchor mirrors with the art. */
export function idleCard(r, info) {
  const px = r.w / info.w;
  // (The recipe places the sprite at x = floor(80 - w / 2): an odd width is half a pixel left.)
  const mid = Math.floor(IDLE_FRAME.w / 2 - info.w / 2) + info.w / 2;
  const anchor = mid / IDLE_FRAME.w;
  return { w: IDLE_FRAME.w * px, h: IDLE_FRAME.h * px, anchor: r.flip ? 1 - anchor : anchor };
}

function canvas(w, h) {
  if (typeof OffscreenCanvas !== "undefined") return new OffscreenCanvas(w, h);
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  return c;
}

/** Image `im` recoloured by `paint` (RGBA pixels, in place), on a canvas. */
function recoloured(im, paint) {
  const c = canvas(im.width, im.height);
  const g = c.getContext("2d", { willReadFrequently: true });
  g.drawImage(im, 0, 0);
  const d = g.getImageData(0, 0, c.width, c.height);
  paint(d.data);
  g.putImageData(d, 0, 0);
  return c;
}

/** The sprites in a texture array (premultiplied colour, mipmapped), each loaded on first use.
 *  Each sprite goes to the GPU from where it is on the CPU -- the decoded image, or a canvas in
 *  memory (a recoloured or scaled one) -- into its corner of the layer (the rest stays clear: a new
 *  array is zeroed). Not through a 256-square 2D canvas (the original): Chrome keeps such a canvas
 *  on the GPU, so uploading it reads it back, a round trip to the GPU process that waits for all
 *  the work queued before it -- a frame being drawn, a shader compiling at its first draw on
 *  Direct3D (docs/R3D.md §11.1). */
export class SpriteAtlas {
  constructor(gl, onload, initialLayers = 64) {
    this.gl = gl;
    this.onload = onload;
    /** key -> { layer, layers, ready, failed, w, h, u, v, idle } (`idle`: the layers hold its
     *  idle strip, two frames each, the first above). */
    this.entries = new Map();
    /** The next free layer (an idle strip takes two). */
    this.next = 0;
    /** layer -> the 256-square canvas uploaded there (kept for a re-upload when the array grows). */
    this.sources = [];
    this.drawn = new Map();
    /** A recoloured variant -- an owner's (`key@css`, `owned`) or a civilization's dye
     *  (`key~civ`, `dyed`) -> { key, paint }. */
    this.base = new Map();
    this.pending = 0;
    this.waiters = [];
    this.cap = 0;
    this.tex = null;
    this.mipsDirty = false;
    /** Start-up counters (performance marks). */
    this.stats = { loads: 0, uploads: 0, allocs: 0, mips: 0, recolours: 0 };
    this.alloc(initialLayers);
  }

  alloc(n) {
    const gl = this.gl;
    const old = this.tex;
    this.tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D_ARRAY, this.tex);
    gl.texStorage3D(gl.TEXTURE_2D_ARRAY, LEVELS, gl.RGBA8, LAYER, LAYER, n);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    this.cap = n;
    this.stats && this.stats.allocs++;
    this.sources.forEach((c, layer) => c && this.upload(layer, c));
    if (old) gl.deleteTexture(old);
    this.mipsDirty = true;
  }

  has(key) {
    return Object.hasOwn(SPRITES, key) || Object.hasOwn(CARDS, key) || this.drawn.has(key) || this.base.has(key);
  }

  /** Sprite `key` in its owner's colour `css`: the art's owner-colour band (iso.js ownerBand, its
   *  stock saturated blue) turned to `css` as it loads. Returns the variant's key. */
  owned(key, css) {
    const id = `${key}@${css}`;
    if (!this.base.has(id)) this.base.set(id, { key, paint: (p) => ownerBand(p, css) });
    return id;
  }

  /** Sprite `key` dyed in civilization `civ`'s colours (civdye.js) as it loads. Returns the
   *  variant's key. */
  dyed(key, civ) {
    const id = `${key}~${civ}`;
    if (!this.base.has(id)) this.base.set(id, { key, paint: (p) => civDye(p, civ) });
    return id;
  }

  /** The sprite's native size and opaque box (art px). */
  info(key) {
    const b = this.base.get(key);
    if (b) return this.info(b.key);
    const s = SPRITES[key] ?? CARDS[key];
    if (s) return s;
    const c = this.drawn.get(key);
    return c ? { w: c.width, h: c.height, box: [0, 0, c.width, c.height] } : null;
  }

  /** A sprite drawn by code (a banner) under `key`. */
  put(key, c) {
    if (this.drawn.has(key)) return;
    this.drawn.set(key, c);
  }

  /** The idle strip of sprite `key` (or of the sprite an owner's variant recolours), or null. */
  idle(key) {
    const b = this.base.get(key);
    return IDLE[b ? b.key : key] ?? null;
  }

  /** The layers sprite `key` takes: two for an idle strip's four frames, else one. */
  layersOf(key) {
    return this.idle(key) ? IDLE_FRAME.n / 2 : 1;
  }

  /** Room for `n` layers in all: the array grows once to the next power of two (the original
   *  doubled as the sprites were asked for, each time a new array and every loaded sprite again). */
  reserve(n) {
    if (n <= this.cap) return;
    const max = this.gl.getParameter(this.gl.MAX_ARRAY_TEXTURE_LAYERS);
    let cap = this.cap;
    while (cap < n && cap < max) cap *= 2;
    this.alloc(Math.min(cap, max));
  }

  /** Sprite `key` in the array: `{ layer, u, v, idle }` (its extent in the layer; `idle`: its idle
   *  strip's frames, IDLE_FRAME), or null while it loads (it starts loading) or when there is no
   *  such sprite. */
  get(key) {
    let e = this.entries.get(key);
    if (!e) {
      const info = this.info(key);
      if (!info) return null;
      const layers = this.layersOf(key);
      const layer = this.next;
      if (layer + layers > this.cap) {
        // The array doubles, up to what the GPU allows (WebGL2 guarantees 256 layers).
        const max = this.gl.getParameter(this.gl.MAX_ARRAY_TEXTURE_LAYERS);
        if (layer + layers > max) {
          if (!this.full) console.warn(`hd2d: the sprite atlas is full (${max} layers); ${key} and later sprites are not drawn`);
          this.full = true;
          return null;
        }
        this.alloc(Math.min(this.cap * 2, max));
      }
      this.next += layers;
      e = { layer, layers, ready: false, failed: false, idle: false };
      this.entries.set(key, e);
      const drawn = this.drawn.get(key);
      if (drawn) this.store(e, drawn);
      else if (layers > 1) this.loadIdle(key, e);
      else this.load(key, e);
    }
    return e.ready ? e : null;
  }

  load(key, e) {
    if (this.pending === 0) performance.mark("hd2d:sprites-busy");
    this.pending++;
    this.stats.loads++;
    if (this.base.has(key)) this.stats.recolours++;
    const b = this.base.get(key);
    const src = b ? b.key : key;
    const im = new Image();
    im.src = new URL(Object.hasOwn(CARDS, src) ? `./art/${src}.png` : `../../iso/${src}.png`, import.meta.url).href;
    im.decode()
      .then(() => this.store(e, b ? recoloured(im, b.paint) : im))
      .catch(() => {
        e.failed = true;
        console.warn(`hd2d: sprite ${key} did not load`);
      })
      .finally(() => {
        this.pending--;
        this.changed();
      });
  }

  /** Sprite `key`'s idle strip into its two layers, frames 0 and 1 in the first (one above the
   *  other: 160 x 256), 2 and 3 in the second. A strip that does not load leaves the sprite. */
  loadIdle(key, e) {
    if (this.pending === 0) performance.mark("hd2d:sprites-busy");
    this.pending++;
    this.stats.loads++;
    const b = this.base.get(key);
    const im = new Image();
    im.src = new URL(`../../anim/${this.idle(key)}_idle.png`, import.meta.url).href;
    im.decode()
      .then(() => {
        const { w, h, n } = IDLE_FRAME;
        for (let l = 0; l < n / 2; l++) {
          // (In memory: willReadFrequently keeps Chrome's 2D canvas off the GPU.)
          const c = canvas(w, 2 * h);
          const g = c.getContext("2d", { willReadFrequently: true });
          g.drawImage(im, 2 * l * w, 0, w, h, 0, 0, w, h);
          g.drawImage(im, (2 * l + 1) * w, 0, w, h, 0, h, w, h);
          const src = b ? recoloured(c, b.paint) : c;
          this.sources[e.layer + l] = src;
          this.upload(e.layer + l, src);
        }
        if (b) this.stats.recolours++;
        Object.assign(e, { ready: true, idle: true, w, h, u: w / LAYER, v: h / LAYER });
        this.mipsDirty = true;
      })
      .catch(() => {
        console.warn(`hd2d: the idle strip of ${key} did not load; it stands still`);
        this.load(key, e);
      })
      .finally(() => {
        this.pending--;
        this.changed();
      });
  }

  /** The image into its layer: at the top-left, scaled down only when it does not fit. */
  store(e, im) {
    const w = im.width, h = im.height;
    const k = Math.min(1, LAYER / w, LAYER / h);
    let src = im;
    if (k < 1) {
      // (A canvas in memory: willReadFrequently keeps Chrome's 2D canvas off the GPU.)
      src = canvas(Math.round(w * k), Math.round(h * k));
      const g = src.getContext("2d", { willReadFrequently: true });
      g.imageSmoothingEnabled = true;
      g.drawImage(im, 0, 0, src.width, src.height);
    }
    this.sources[e.layer] = src;
    this.upload(e.layer, src);
    Object.assign(e, { ready: true, w, h, u: (w * k) / LAYER, v: (h * k) / LAYER });
    this.mipsDirty = true;
  }

  upload(layer, c) {
    const gl = this.gl;
    this.stats && this.stats.uploads++;
    gl.bindTexture(gl.TEXTURE_2D_ARRAY, this.tex);
    // A 2D canvas holds premultiplied colour: kept so, the mipmaps average colour and coverage
    // together (no dark fringe where a sprite meets its transparent surround).
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
    // (A source covers its own corner of the layer.)
    const w = c.naturalWidth || c.width, h = c.naturalHeight || c.height;
    gl.texSubImage3D(gl.TEXTURE_2D_ARRAY, 0, 0, 0, layer, w, h, 1, gl.RGBA, gl.UNSIGNED_BYTE, c);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
  }

  changed() {
    if (this.pending === 0) performance.mark("hd2d:sprites-idle", { detail: { ...this.stats, layers: this.next, cap: this.cap } });
    if (this.pending === 0) for (const f of this.waiters.splice(0)) f();
    this.onload();
  }

  /** Resolves once every sprite asked for so far has loaded (or failed). */
  whenLoaded() {
    return this.pending === 0 ? Promise.resolve() : new Promise((r) => this.waiters.push(r));
  }

  /** The mipmaps, once before drawing after an upload. */
  flush() {
    if (!this.mipsDirty) return;
    const gl = this.gl;
    gl.bindTexture(gl.TEXTURE_2D_ARRAY, this.tex);
    gl.generateMipmap(gl.TEXTURE_2D_ARRAY);
    this.stats.mips++;
    this.mipsDirty = false;
  }

  dispose() {
    this.gl.deleteTexture(this.tex);
  }
}

/** The cards: sets of records (`cities`: painted towns; `static`: buildings, resources and banners; `units`:
 *  the figures and banners of the stacks; `beams`: light columns) packed into instance buffers.
 *  A record whose sprite is still loading is left out until it has loaded (`stale`). */
export class SpriteLayer {
  constructor(gl, onload) {
    this.gl = gl;
    const changed = () => {
      this.stale = true;
      onload();
    };
    this.atlas = new SpriteAtlas(gl, changed);
    // City paintings alone can take 195 layers. Keep the main array's space for units and
    // scenery on GPUs with the WebGL2 minimum of 256 layers per texture.
    this.cityAtlas = new SpriteAtlas(gl, changed, 1);
    this.records = { static: [], cities: [], units: [], beams: [] };
    this.bufs = {};
    this.stale = false;
    this.quad = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, this.quad);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-0.5, 0, 0, 0.5, 0, 0, 0.5, 1, 0, -0.5, 0, 0, 0.5, 1, 0, -0.5, 1, 0]), gl.STATIC_DRAW);
  }

  whenLoaded() {
    return Promise.all([this.atlas.whenLoaded(), this.cityAtlas.whenLoaded()]);
  }

  set(name, records) {
    if (name === "static") {
      const cities = [], other = [];
      for (const r of records) (r.city ? cities : other).push(r);
      this.set("cities", cities);
      records = other;
    }
    this.records[name] = records;
    this.build(name);
  }

  /** The visible squad can change on selection alone. Shade just the crowded
   *  gates, without uploading the rest of the landscape or adding a pass. */
  shadeGates(stacks, width) {
    const crowded = new Set();
    for (const s of stacks) if (s.onCity && s.halfDepth != null && s.anchor.tops.length >= 3) crowded.add(s.k);
    let changed = false;
    for (const city of this.records.cities ?? []) {
      const [x, y] = city.vis;
      const shade = crowded.has(Math.floor(y) * width + Math.floor(x));
      if (!!city.shadeGate === shade) continue;
      city.shadeGate = shade;
      changed = true;
    }
    if (changed) this.build("cities");
  }

  /** Re-packs the sets whose sprites have loaded since they were built. */
  refresh() {
    if (!this.stale) return;
    this.stale = false;
    for (const name of Object.keys(this.records)) this.build(name);
  }

  build(name) {
    const gl = this.gl;
    const atlas = name === "cities" ? this.cityAtlas : this.atlas;
    let list = this.records[name];
    {
      // The array sized once for every sprite these records ask for.
      const fresh = new Set();
      for (const r of this.records[name]) if (r.key && !atlas.entries.has(r.key)) fresh.add(r.key);
      let layers = 0;
      for (const k of fresh) layers += atlas.layersOf(k);
      if (layers) atlas.reserve(atlas.next + layers);
    }
    if (name === "static") {
      // The draped cards (hill works) go in their own set, drawn as triangles.
      this.buildDraped(list.filter((r) => r.drape));
      list = list.filter((r) => !r.drape);
    }
    const arr = new Float32Array(list.length * FLOATS);
    let n = 0;
    for (const r of list) {
      let layer = 0, u = 1, v = 1;
      let { w, h } = r, anchor = r.anchor ?? 0.5, idle = false;
      if (r.key) {
        const e = atlas.get(r.key);
        if (!e) continue;
        [layer, u, v] = [e.layer, e.u, e.v];
        if (e.idle) {
          ({ w, h, anchor } = idleCard(r, atlas.info(r.key)));
          idle = true;
        }
      }
      const flags = cardFlags(r) | (idle ? IDLE_FLAG : 0);
      const team = r.team ?? [1, 1, 1];
      const vis = r.vis ? [r.vis[0], r.vis[1], 1] : [0, 0, 0];
      arr.set([r.x, r.y, r.z, layer, w, h, r.phase ?? 0, flags, u, v, r.id ?? 0, r.glow ?? 0, team[0], team[1], team[2], r.bias ?? 0, anchor, ...vis], n * FLOATS);
      n++;
    }
    let b = this.bufs[name];
    if (!b) {
      b = this.bufs[name] = { vao: gl.createVertexArray(), ibuf: gl.createBuffer(), n: 0 };
      gl.bindVertexArray(b.vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.quad);
      gl.enableVertexAttribArray(ATTR.aPos);
      gl.vertexAttribPointer(ATTR.aPos, 3, gl.FLOAT, false, 12, 0);
      gl.bindBuffer(gl.ARRAY_BUFFER, b.ibuf);
      ["iPosRot", "iScale", "iTint", "iTeam", "aExtra"].forEach((a, k) => {
        gl.enableVertexAttribArray(ATTR[a]);
        gl.vertexAttribPointer(ATTR[a], 4, gl.FLOAT, false, FLOATS * 4, k * 16);
        gl.vertexAttribDivisor(ATTR[a], 1);
      });
      gl.bindVertexArray(null);
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, b.ibuf);
    gl.bufferData(gl.ARRAY_BUFFER, arr.subarray(0, n * FLOATS), gl.DYNAMIC_DRAW);
    b.n = n;
    // Shadow casters and contact shadows are the figures and the props that stand up (trees,
    // rocks): a building's card carries its painted ground, which would cast a slab of shadow.
    if (name === "units" || name === "static") {
      const casts = [...this.records.units, ...this.records.static].filter((r) => r.shadow);
      this.set("casters", casts);
    }
  }

  /** The draped cards as triangles: each cell of a card's grid two, each vertex carrying its
   *  place (aPos: the card's u - 0.5 and y; aWorld) and the card's instance floats. */
  buildDraped(list) {
    const gl = this.gl;
    const out = [];
    for (const r of list) {
      const e = this.atlas.get(r.key);
      if (!e) continue;
      const flags = cardFlags(r) | DRAPE_FLAG;
      const team = r.team ?? [1, 1, 1];
      const vis = r.vis ? [r.vis[0], r.vis[1], 1] : [0, 0, 0];
      const inst = [r.x, r.y, r.z, e.layer, r.w, r.h, r.phase ?? 0, flags, e.u, e.v, r.id ?? 0, r.glow ?? 0, team[0], team[1], team[2], r.bias ?? 0, r.anchor ?? 0.5, ...vis];
      const { cols, rows, v } = r.drape;
      const vert = (i, j) => {
        const k = (j * cols + i) * 6;
        out.push(v[k] - 0.5, v[k + 1], 0, v[k + 2], v[k + 3], v[k + 4], v[k + 5], ...inst);
      };
      for (let j = 0; j + 1 < rows; j++) {
        for (let i = 0; i + 1 < cols; i++) {
          vert(i, j); vert(i + 1, j); vert(i + 1, j + 1);
          vert(i, j); vert(i + 1, j + 1); vert(i, j + 1);
        }
      }
    }
    let b = this.bufs.draped;
    if (!b) {
      b = this.bufs.draped = { vao: gl.createVertexArray(), ibuf: gl.createBuffer(), n: 0, verts: true };
      gl.bindVertexArray(b.vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, b.ibuf);
      const stride = DRAPED_FLOATS * 4;
      gl.enableVertexAttribArray(ATTR.aPos);
      gl.vertexAttribPointer(ATTR.aPos, 3, gl.FLOAT, false, stride, 0);
      gl.enableVertexAttribArray(ATTR.aWorld);
      gl.vertexAttribPointer(ATTR.aWorld, 4, gl.FLOAT, false, stride, 12);
      ["iPosRot", "iScale", "iTint", "iTeam", "aExtra"].forEach((a, k) => {
        gl.enableVertexAttribArray(ATTR[a]);
        gl.vertexAttribPointer(ATTR[a], 4, gl.FLOAT, false, stride, 28 + k * 16);
      });
      gl.bindVertexArray(null);
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, b.ibuf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(out), gl.DYNAMIC_DRAW);
    b.n = out.length / DRAPED_FLOATS;
  }

  /** Draws set `name` (each copy of the map in `copies`) with `prog`, which is in use. */
  draw(prog, name, copies) {
    const b = this.bufs[name];
    if (!b || !b.n) return;
    const gl = this.gl;
    gl.bindVertexArray(b.vao);
    for (const copy of copies) {
      prog.set({ uCopyX: copy });
      if (b.verts) gl.drawArrays(gl.TRIANGLES, 0, b.n);
      else gl.drawArraysInstanced(gl.TRIANGLES, 0, 6, b.n);
    }
    gl.bindVertexArray(null);
  }

  dispose() {
    const gl = this.gl;
    for (const b of Object.values(this.bufs)) {
      gl.deleteVertexArray(b.vao);
      gl.deleteBuffer(b.ibuf);
    }
    gl.deleteBuffer(this.quad);
    this.atlas.dispose();
    this.cityAtlas.dispose();
  }
}
