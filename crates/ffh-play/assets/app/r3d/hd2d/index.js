// The HD-2D map (docs/HD2D.md): the isometric renderer's pixel-art sprites standing in the 3D
// renderer's lit world, as in Octopath Traveler or Triangle Strategy -- a perspective camera tilted
// toward the horizon, figures, towns and props as flat cards facing it, the light painted in the
// sprites matched by a sun from the upper left, glow, a mood for each region,
// glowing borders, and a tilt-shift blur. The default map (look.js rendererChoice; the isometric
// map where it cannot run); this module is loaded on demand (map.js useR3d), so the 3D renderer
// alone (the r3d lab's own mode) never loads it.
//
// It is the 3D renderer (../map3d.js Map3D) with its mode hooks set: its own look (hd2d/config.js),
// the cards' dressing (hd2d/dress.js) in place of the modelled figures, cities, buildings and
// resource markers, the per-plot mood channel (hd2d/mood.js), and its passes in the pipeline
// (hd2d/passes.js). Everything else -- the ground, water, trees, picking, camera, HUD, lab and
// tools -- is the 3D renderer's.

import { texture } from "../gl.js";
import { Map3D } from "../map3d.js";
import { loadConfig, saveConfig, withPreset, PANEL } from "../config.js";
import { clamp, smoothstep } from "../math.js";
import { STORE, LIGHT, doomLight, doomOf, DEFAULTS_HD2D, PRESETS_HD2D, PANEL_HD2D, TERRAIN_LEAN, TERRAIN_STANDIN, CLIFF } from "./config.js";
import { SpriteLayer } from "./sprites.js";
import { Hd2dPasses } from "./passes.js";
import { BANNER_SWAY } from "./shaders.js";
import { boatCard, dressSpriteStatic, dressSpriteUnits } from "./dress.js";
import { plotMoods, moodEmitters } from "./mood.js";
import { staticEnv } from "../dress.js";
import { MAT, bakeLayer } from "../materials.js";
import { GROUNDS } from "./art/index.js";
import { me, tname } from "../../state.js";
import { unitsAt } from "../turn.js";

/** The mode's compile-time savings in the props' and the water's programs (shaders.js).
 *  Props: NO_LEAVES -- no crown of leaf clusters stands in the mode (its trees, bushes and saplings
 *  are cards); DABS_1 -- a brush mark from the one plane that carries the face, not a blend of three;
 *  NO_FINE_PIGMENT -- the fine pigment noise (under the brush marks, a few percent) left out.
 *  Water: CALM_FADE -- the frontier's drifts fade toward their means instead of being mixed twice;
 *  BODY_LITE -- the body's mottle in two octaves; GRAD_NORMALS -- the sea's normals from noise
 *  gradients. (And the rivers are a program of their own: riverSplit.) */
const LITE_PROP = { NO_LEAVES: 1, DABS_1: 1, NO_FINE_PIGMENT: 1 };
const LITE_WATER = { CALM_FADE: 1, BODY_LITE: 1, GRAD_NORMALS: 1 };

/** The 3D renderer's gameplay zoom: on the full-bleed map (the isometric screen's floating
 *  panels) it shows about fifteen plots across, as the look target does, and its figures are about
 *  the target's share of the screen. */
export const DEFAULT_ZOOM = 96;

/** How long the start waits at most for the sprites its first frame asks for (ms; `modeReady`). */
const SPRITE_WAIT_MS = 3000;

/** The strips of the ground's faces (art/gnd_face.png, tools/hd2d/cliffs.py): their art pixels a
 *  plot (the small cards' density, as the ground's: PIX_TILES) and a strip's rows. */
const CLIFF_ART = { density: 124, rows: 64 };

/** The ground's art (hd2d/art/gnd_*.png, drawn by code: tools/hd2d/ground.py; docs/HD2D.md §5g) and
 *  the material layer each fills: those of the 3D renderer's ground it replaces (materials.js), and
 *  after them the mode's own (`extraMaterials`; shaders.js M_PIX ...): the utility tile and the
 *  three hell grounds. A tile is 256 art pixels a side, a texel each. */
const MAT_OWN = Object.keys(MAT).length;
const GROUND_LAYER = {
  gnd_grass: MAT.GRASS, gnd_straw: MAT.STRAW, gnd_dirt: MAT.DIRT, gnd_sand: MAT.SAND, gnd_lichen: MAT.LICHEN, gnd_snow: MAT.SNOW,
  gnd_rock: MAT.ROCK, gnd_marsh: MAT.REEDS, gnd_soil: MAT.SOIL, gnd_veg: MAT.VEG, gnd_grain: MAT.GRAIN,
  gnd_pix: MAT_OWN, gnd_burning: MAT_OWN + 1, gnd_broken: MAT_OWN + 2, gnd_perdition: MAT_OWN + 3,
};

/** The ground's tiles a plot (shaders.js uPix): east-west an art pixel is the small cards' (dress.js
 *  PX.prop * FINE: 124 a plot, about a screen pixel at the gameplay zoom); north-south fewer, by
 *  about the sine of the camera's pitch at the gameplay zoom (42°: 0.67) -- the view foreshortens
 *  the ground, and the art's pixels should come out square on the screen, as the cards' do. */
const PIX_TILES = [124 / 256, (124 / 256) * 0.67];

/** Overlap the outer eighth of each painting to make the sampled tile periodic. The
 *  join runs through the middle of the overlap, away from the edge of the source. Do
 *  this once at upload so every mip and both sides of the map seam agree. */
function repeatTile(image) {
  const size = 1024, lap = 128;
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = size + lap;
  const g = canvas.getContext("2d");
  g.drawImage(image, 0, 0, canvas.width, canvas.height);
  for (const horizontal of [true, false]) {
    const strip = document.createElement("canvas");
    strip.width = horizontal ? lap : canvas.width;
    strip.height = horizontal ? canvas.height : lap;
    const s = strip.getContext("2d");
    s.drawImage(canvas, horizontal ? -size : 0, horizontal ? 0 : -size);
    const fade = s.createLinearGradient(0, 0, horizontal ? lap : 0, horizontal ? 0 : lap);
    fade.addColorStop(0, "black");
    fade.addColorStop(1, "transparent");
    s.globalCompositeOperation = "destination-in";
    s.fillStyle = fade;
    s.fillRect(0, 0, strip.width, strip.height);
    g.drawImage(strip, 0, 0);
  }
  const tile = document.createElement("canvas");
  tile.width = tile.height = size;
  tile.getContext("2d").drawImage(canvas, 0, 0);
  return tile;
}

export class MapHd2d extends Map3D {
  constructor(view) {
    super(view);
    this.mode = "hd2d";
    this.focus = null;
    // The 3D renderer is up (its canvas, loop and panel button): if the mode's own setup fails (a
    // program that does not compile), it goes again, so the caller's fallback finds a clean map.
    try {
      this.sprites = new SpriteLayer(this.gl, () => {
        this.dirty = true;
      });
      this.pipeline.ext = new Hd2dPasses(this.gl, this.pipeline, this.sprites);
    } catch (e) {
      this.dispose();
      throw e;
    }
    performance.mark("hd2d:ctor");
    this.groundReady = Promise.all([this.loadGround(), this.loadPainting("clouds"), this.loadPainting("waves")]).then(() => performance.mark("hd2d:ground"));
  }

  /** Shared by the land and water programs. Transparent black selects the procedural
   *  fallback during warm-up, on a missing asset or on a failed decode. */
  async loadPainting(name) {
    const gl = this.gl;
    const tex = texture(gl, 1, 1, { wrap: gl.REPEAT, mips: true });
    this.scene[name] = tex;
    const im = new Image();
    im.src = new URL(`./art/${name}.webp`, import.meta.url).href;
    try {
      await im.decode();
      if (!this.running) return;
      const tile = repeatTile(im);
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, tile);
      gl.generateMipmap(gl.TEXTURE_2D);
      gl.bindTexture(gl.TEXTURE_2D, null);
      this.dirty = true;
    } catch (e) {
      console.warn(`hd2d: failed to load ${name}`, e);
    }
  }

  /** The pixel-art ground into the 3D renderer's material layers (this scene's own: the 3D
   *  renderer's are untouched), with their means; resolves when done (a layer that fails to load
   *  keeps the painted one). */
  async loadGround() {
    const gl = this.gl, mats = this.scene.materials;
    const T = gl.TEXTURE_2D_ARRAY;
    let n = 0;
    const done = new Set();
    const face = this.loadCliff();
    this.scene.pixArt = PIX_TILES;
    await Promise.all(
      GROUNDS.filter((name) => GROUND_LAYER[name] !== undefined).map(async (name) => {
        try {
          const im = new Image();
          im.src = new URL(`./art/${name}.png`, import.meta.url).href;
          await im.decode();
          if (!this.running || im.width !== 256 || im.height !== 256) return;
          const c = document.createElement("canvas");
          c.width = c.height = 256;
          const g = c.getContext("2d", { willReadFrequently: true });
          g.drawImage(im, 0, 0);
          const px = g.getImageData(0, 0, 256, 256).data;
          let r = 0, gg = 0, b = 0;
          for (let k = 0; k < px.length; k += 4) {
            r += px[k];
            gg += px[k + 1];
            b += px[k + 2];
          }
          const m = 255 * 256 * 256;
          gl.bindTexture(T, mats.tex);
          // The PNG as it is: colour not premultiplied (alpha is the layer's height), no colour
          // conversion (the shader treats the layers' colours as authored).
          // Its first row the tile's north: a tile is drawn as the screen shows it, north up, and
          // the layers' rows run northward (materials.js).
          gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
          gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.NONE);
          gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true);
          gl.texSubImage3D(T, 0, 0, 0, GROUND_LAYER[name], 256, 256, 1, gl.RGBA, gl.UNSIGNED_BYTE, im);
          gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
          gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.BROWSER_DEFAULT_WEBGL);
          mats.mean.set([r / m, gg / m, b / m], GROUND_LAYER[name] * 3);
          done.add(GROUND_LAYER[name]);
          n++;
        } catch (e) {
          console.warn(`hd2d: ground ${name} did not load`, e);
        }
      }),
    );
    // (The scene left the replaced layers clear, replacedMaterials; one whose art did not load is
    // painted now, as the 3D renderer paints it.)
    if (this.running) {
      for (const layer of this.replacedMaterials()) {
        if (done.has(layer)) continue;
        const b = bakeLayer(layer);
        gl.bindTexture(T, mats.tex);
        gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
        gl.texSubImage3D(T, 0, 0, 0, layer, 256, 256, 1, gl.RGBA, gl.UNSIGNED_BYTE, b.data);
        mats.mean.set(b.mean, layer * 3);
        n++;
      }
    }
    if (n && this.running) {
      gl.bindTexture(T, mats.tex);
      gl.generateMipmap(T);
      gl.bindTexture(T, null);
      this.dirty = true;
    }
    await face;
  }

  /** The strips of the land's face into a texture of their own (Scene.cliffArt): it tiles along
   *  the shore, its alpha is the turf lip's shade, not coverage. */
  async loadCliff() {
    const gl = this.gl;
    // Until the strips are in (or if they do not come): one texel of bare rock, so the faces'
    // sampler is never without a texture.
    const blank = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, blank);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([104, 101, 97, 0]));
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.bindTexture(gl.TEXTURE_2D, null);
    this.scene.cliffArt = { tex: blank, ...CLIFF_ART };
    try {
      const im = new Image();
      im.src = new URL("./art/gnd_face.png", import.meta.url).href;
      await im.decode();
      if (!this.running) return;
      const t = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, t);
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
      gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.NONE);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, im);
      gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.BROWSER_DEFAULT_WEBGL);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      gl.generateMipmap(gl.TEXTURE_2D);
      gl.bindTexture(gl.TEXTURE_2D, null);
      this.scene.cliffArt = { tex: t, ...CLIFF_ART };
      gl.deleteTexture(blank);
      this.dirty = true;
    } catch (e) {
      console.warn("hd2d: the land's face did not load", e);
    }
  }

  /** The pixel-art ground's layers: the scene does not paint them. */
  replacedMaterials() {
    return new Set(Object.values(GROUND_LAYER).filter((l) => l < MAT_OWN));
  }

  /** The mode's own layers after the 3D renderer's (GROUND_LAYER). */
  extraMaterials() {
    return Math.max(...Object.values(GROUND_LAYER)) + 1 - MAT_OWN;
  }

  /** Resolves once the ground's layers have loaded (left clear by the scene): the first
   *  frame never shows them empty -- and the sprites the first frame asks for, or SPRITE_WAIT_MS
   *  have passed: it shows its figures, towns and props, rather than each popping in as it loads.
   *  (They load while the programs compile, the dressing having asked for them -- `prepare`, asked
   *  again in case the game's map came after; Map3D.ready waits for them before the loop draws, so
   *  what MapView draws meanwhile stays until then.) */
  modeReady() {
    this.prepare();
    const sprites = Promise.race([this.sprites.whenLoaded(), new Promise((r) => setTimeout(r, SPRITE_WAIT_MS))]);
    return Promise.all([this.groundReady, sprites]);
  }

  /** On software GL, keep the last complete map while a batch of new drawings
   *  loads. Rebuilding the mipmaps and rendering a partial frame for each arrival
   *  can otherwise delay the complete one by seconds. Bound the wait as at start. */
  waitForArt(now) {
    if (!this.software) return false;
    const pending = this.sprites.atlas.pending + this.sprites.cityAtlas.pending;
    if (!pending) this.artDeadline = null;
    else if (pending > 1) this.artDeadline ??= now + SPRITE_WAIT_MS;
    return now < (this.artDeadline ?? 0);
  }

  /** Resolves once the sprites asked for and the ground have loaded (a capture waits for it). */
  async whenReady() {
    await this.groundReady;
    await this.sprites.whenLoaded();
  }

  dispose() {
    try {
      this.sprites?.dispose();
      if (this.scene?.clouds) this.gl.deleteTexture(this.scene.clouds);
      if (this.scene?.waves) this.gl.deleteTexture(this.scene.waves);
      if (this.scene?.cliffArt) this.gl.deleteTexture(this.scene.cliffArt.tex);
    } catch {
      /* the context may be gone */
    }
    super.dispose();
  }

  loadCfg() {
    return loadConfig(STORE, DEFAULTS_HD2D, PRESETS_HD2D, { hd2d: LIGHT });
  }

  /** Low coves and raised headlands along the shore (world.js `cliff`). */
  worldOpts() {
    return { cliff: CLIFF };
  }

  /** The ground's brush dabs compiled out (shaders.js NO_DABS): the pixel-art ground carries its
   *  own marks, and they showed only as a few flower flecks at the closest zoom, for 0.5 ms a 1080p
   *  frame and about a second of the start on Direct3D (docs/HD2D.md §8). The lean terrain
   *  (config.js TERRAIN_LEAN): the parts of the ground's painting this mode shows little of,
   *  computed more cheaply (shaders.js LEAN_*). And the ground is the stand-in's painting (config.js
   *  TERRAIN_STANDIN; docs/HD2D.md §5b): in play it reads as the full one, and it is half the
   *  program. */
  terrainDefines() {
    return { NO_DABS: 1, ...TERRAIN_LEAN, ...TERRAIN_STANDIN, CLIFF_FACE: 1, PIXEL_GROUND: 1, PAINTED_CLOUDS: 1, WORLD_EDGE: 1 };
  }

  /** The scene packed into one target (pipeline.js `packed`): on Direct3D 11 the scene's programs
   *  then compile at link -- on ANGLE's worker threads, the page live, kept in the browser's program
   *  cache -- instead of at their first draws, one at a time with the browser frozen.
   *  Only there by default: other backends compile at link anyway, and on them the packing only adds
   *  its unpack pass (and on SwiftShader the first complete frame came at 12-13 s packed against
   *  4.3-4.9 s unpacked, its pipelines compiled in the first frame instead of the warm-up).
   *  `?r3d={"packScene":0}` draws the three targets everywhere, `{"packScene":1}` packs everywhere. */
  packedScene() {
    const on = this.cfg.packScene;
    return on === undefined ? /direct3d|d3d1/i.test(this.glName) : on > 0;
  }

  /** The value noise from a hash texture (shaders.js NOISE_TEX): the terrain's, water's and props'
   *  noise patterns move, their look stays, and Direct3D compiles them in about half the time
   *  (docs/R3D.md §11.1). */
  sceneDefines() {
    return { NOISE_TEX: 1, HD2D_LIGHT: 1 };
  }

  /** What the mode compiles out of the props' and the water's programs (LITE_PROP, LITE_WATER), to
   *  shorten Direct3D's compile of them at the first frame (docs/R3D.md §11.1, docs/HD2D.md §8). */
  propDefines() {
    return { ...LITE_PROP, PIXEL_TOWN: 1 };
  }

  waterDefines() {
    return { ...LITE_WATER, SHORE_FIELD: 1, PAINTED_CLOUDS: 1 };
  }

  /** The rivers a program of their own (the sea's then compiled without them). */
  riverSplit() {
    return true;
  }

  saveCfg(cfg) {
    saveConfig(cfg, STORE);
  }

  /** The light of the frame: LIGHT at every Armageddon counter (the owner's call, 2026-11-23: the
   *  counter changes the water only; `waterLight`). */
  light() {
    return LIGHT;
  }

  /** The light the water is drawn in, as uniforms over the frame's (pipeline.js, the water's
   *  draw): LIGHT turned red and dim as the Armageddon counter climbs (config.js doomLight), its
   *  exposure folded into its colours (the frame's exposure stays LIGHT's). Null at counter 0. */
  waterLight() {
    const t = this.doom().light;
    if (!(t > 0)) return null;
    if (this.waterLightAt?.t !== t) {
      const L = doomLight(t);
      const e = L.exposure / LIGHT.exposure;
      const lit = ([c, k]) => c.map((v) => v * k * e);
      this.waterLightAt = { t, U: { uSunColor: lit(L.sun), uSkyColor: lit(L.sky), uGroundColor: lit(L.ground), uHazeColor: L.haze.map((v) => v * e), uShadowTint: L.shadowTint } };
    }
    return this.waterLightAt.U;
  }

  /** How far the world has gone toward its end (config.js doomOf): from the counter of the player
   *  the view follows, or `?doom=<counter>` for one page (a preview: the tools' screenshots; never
   *  saved with the panel's settings). */
  doom() {
    let ac = me()?.armageddon ?? 0;
    try {
      const q = new URLSearchParams(globalThis.location?.search ?? "").get("doom");
      if (q !== null && q !== "" && Number.isFinite(Number(q))) ac = Number(q);
    } catch {
      /* no page */
    }
    if (this.doomAt?.ac !== ac) this.doomAt = { ac, ...doomOf(ac) };
    return this.doomAt;
  }

  presetNames() {
    return Object.keys(PRESETS_HD2D);
  }

  withPreset(name) {
    return withPreset(this.cfg, name, PRESETS_HD2D);
  }

  panelRows() {
    // (Brush dabs: compiled out, terrainDefines. The grid row tunes the plots' seam.)
    return [...PANEL.filter(([k]) => k !== "dabs"), ...PANEL_HD2D];
  }

  panelLabel() {
    return "HD-2D";
  }

  offersLight() {
    return false;
  }

  /** Leave a little room in the direction of nearby companions. Each flank
   *  counts once, however many units share it. Use only the player's pieces
   *  and the starting plot, which are known before the terrain mesh loads. */
  openingAim(camp, units) {
    const map = this.view.map;
    const player = me()?.player;
    let left = 0, right = 0, back = 0, front = 0;
    for (const u of units) {
      if (u.owner !== player) continue;
      let dx = u.x - camp.x, dy = u.y - camp.y;
      if (map.wrap_x) dx -= Math.round(dx / map.w) * map.w;
      if (map.wrap_y) dy -= Math.round(dy / map.h) * map.h;
      if (Math.max(Math.abs(dx), Math.abs(dy)) > 2) continue;
      left = Math.min(left, dx);
      right = Math.max(right, dx);
      back = Math.max(back, dy);
      front = Math.min(front, dy);
    }
    const hill = tname("PlotType", map.plot_type[camp.y * map.w + camp.x]) === "PLOT_HILLS";
    // In portrait a companion two plots to the side sits against the
    // bezel. Bring its tag into the view, keeping the party near centre.
    const lean = this.view.vw < 4.7 * this.ts ? 0.25 : 0.1;
    return { x: camp.x + lean * (left + right), y: camp.y + (hill ? 0.9 : 0.59) + 0.08 * (front + back) };
  }

  /** High enough that the plots read as a board: 50° far out, about 42° at the gameplay zoom (96 px
   *  a plot), 32° at the closest (with `pitch` 42; the panel's pitch shifts the whole curve). It
   *  stays near the top through the middle zooms and drops toward the closest, where the figures
   *  and towns are looked at rather than the board. */
  pitchAt(zt) {
    // Never so low that the top of the view reaches the horizon (the visible rect would run off
    // to infinity), whatever the panel's pitch and lens.
    // Look over the foreground canopy into the starting clearing. The ordinary
    // play zoom, the city camera and a player's manual zoom keep their own angles.
    const rise = this.view?.opening ? 9 * smoothstep(0.64, 1, zt) : 0;
    return Math.max(this.cfg.fov / 2 + 8, this.cfg.pitch + 8 - 18 * Math.pow(zt, 1.6) + rise);
  }

  /** The cards claim the cities, standing improvements and resources from the 3D dressing; the
   *  static cards, the beams and the mood channel are made with it. */
  dressEnv(world) {
    const env = staticEnv(world);
    // How the towns stand out (config.js townClearing; townLight is the ground's light pools).
    env.town = { clearing: this.cfg.townClearing ?? 0 };
    this.moods = plotMoods(world, this.view.map);
    const st = dressSpriteStatic(world, this.view.map, this.sprites.atlas, env);
    env.claims = st.claims;
    this.spriteStatic = st;
    return env;
  }

  /** Lit towns light the ground round them more (config.js townLight). */
  cityLight() {
    return 1 + 2 * (this.cfg.townLight ?? 0);
  }

  /** A change to how the towns are dressed (their size, clearing or light pools) redresses the map. */
  setConfig(cfg) {
    const redress = ["townClearing", "townLight"].some((k) => cfg[k] !== this.cfg[k]);
    super.setConfig(cfg);
    if (redress) this.viewSeen = null;
  }

  staticExtras(map, env, emitters) {
    const st = this.spriteStatic;
    this.sprites.set("static", st?.list ?? []);
    this.sprites.set("beams", st?.beams ?? []);
    const { data, data2, moods, civs } = this.moods ?? plotMoods(this.world, map);
    this.scene.tex.setMood(this.world, data, data2);
    for (const e of moodEmitters(this.world, moods, civs)) emitters.push(e);
    // A few drops suspended in the sunlight, carried by the existing
    // particle pass with its visibility, motion and quality settings.
    for (const foot of this.scene.cascades) {
      emitters.push({ ...foot, color: "#c1f4ff", size: 0.005, rise: 0.59, count: 9, spread: 0.12 });
      emitters.push({ ...foot, color: "#b7dce9", size: 0.028, rise: 0.44, count: 3, spread: 0.08, smoke: true });
    }
  }

  /** Match SPRITE_VS's blend of world up and camera up. Projecting an upright height would
   *  foreshorten the clearance and put badges over faces as the camera pitches down. */
  projectCard(cam, x, y, z, height) {
    const lean = this.cfg.lean ?? 1;
    const uy = 1 + (cam.view[5] - 1) * lean, uz = cam.view[9] * lean;
    const h = height / Math.hypot(uy, uz);
    return this.project(cam, [x, y + h * uy, z + h * uz]);
  }

  projectStack(cam, a, pad = 0) {
    const x = this.nearX(a.x);
    let top = null;
    for (const t of a.tops) {
      const p = this.projectCard(cam, x, t.y, t.z, t.height + pad);
      if (p && (!top || p.y < top.y)) top = p;
    }
    return top;
  }

  /** The top of a town's painting on screen (its name plate stands over its roofs), or null for a
   *  town that stands as a model. */
  projectTown(cam, city) {
    this.towns ??= new WeakMap();
    let byPlot = this.towns.get(this.spriteStatic);
    if (!byPlot) {
      byPlot = new Map();
      for (const r of this.spriteStatic?.list ?? []) if (r.city) byPlot.set(`${Math.floor(r.vis[0])},${Math.floor(r.vis[1])}`, r);
      if (this.spriteStatic) this.towns.set(this.spriteStatic, byPlot);
    }
    const r = byPlot.get(`${city.x},${city.y}`);
    if (!r) return null;
    const art = this.sprites.atlas.info(r.key);
    return this.projectCard(cam, this.nearX(r.x), r.y, r.z, r.h * (1 - (art.box?.[1] ?? 0) / art.h));
  }

  /** Put a garrison's force beside the gate on its own bank. In the field, leave room
   *  for the standard at full stretch so its crest stays visible as the cloth moves. */
  stackBadgeX(cam, s, x, ts, width) {
    let left = x + 0.08 * ts - width / 2;
    if (s.onCity) {
      left = (s.anchor.side ?? s.spot[0]) < 0 ? x - 0.2 * ts - width : x + 0.12 * ts;
    } else if (s.anchor.banner) {
      const b = s.anchor.banner;
      const right = this.nearX(b.x) + (1 - b.anchor) * b.w + BANNER_SWAY;
      const edge = this.projectCard(cam, right, b.y, b.z, b.h);
      if (edge) left = Math.max(left, edge.x + 2);
    }
    return x >= 0 && x <= cam.vw ? clamp(left, 2, cam.vw - width - 2) : left;
  }

  /** A group's ring: a thin one in the owner's colour round the whole group (the banner already
   *  says whose it is), gold and filled when it is selected. A thin one keeps about the same width
   *  on screen at every zoom (`px` a plot: map3d.js ringPx); far out only the selected group has a
   *  ring. */
  ringOf(s, px = 96) {
    if (px < 60 && !s.picked) return null;
    return {
      x: s.x + 0.5 + s.spot[0],
      y: s.y + 0.5 - s.spot[1] + (s.halfDepth == null ? 0.02 : 0),
      // At the widest rank's outer foot (0.39 / 0.485 across) the oval
      // has about 3/4 of its depth left. Keep the corners inside it too.
      r: Math.min(0.485, Math.max(0.26, (s.reach ?? 0) + 0.12)),
      ry: s.halfDepth == null ? undefined : Math.max(0.125, s.halfDepth * 1.4),
      color: s.picked ? "#fff2a8" : s.team,
      rim: s.picked ? "#3a2a08" : "#140e0a",
      width: s.picked ? 0.046 : clamp(4 / px, 0.018, 0.042),
      // It lies on the ground under the feet, not down the face of a cliff beside them.
      level: s.halfDepth == null ? 0.05 : 0.10,
      fill: s.picked ? 0.2 : 0,
    };
  }

  /** Pin a resource to its visible top, including on a slope or beside a mine. Some deposits
   *  are part of a shrine or settlement, in which case the HUD uses the plot instead. */
  projectResource(cam, i, copyX) {
    const r = this.spriteStatic?.resources.get(i);
    if (!r) return null;
    const art = this.sprites.atlas.info(r.key);
    const [left, top, right] = art.box ?? [0, 0, art.w];
    // The army stands toward the middle of the plot. When it shares a resource,
    // attach the pin on the outer shoulder of the artwork, away from the first rank.
    const occupied = unitsAt(Math.floor(r.vis[0]), Math.floor(r.vis[1])).length > 0;
    const pin = occupied ? left + (right - left) * 0.16 : (left + right) / 2;
    const x = r.x + copyX + (pin / art.w - r.anchor) * r.w;
    return this.projectCard(cam, x, r.y, r.z, r.h * (1 - top / art.h));
  }

  /** The resources are sprites, and the HUD marks each with a pin as well, from 36 px a plot up
   *  (hud.js): a prop can stand hidden behind a town or under a stack. */
  resourceChips() {
    return true;
  }

  dressUnitsOf(world, map) {
    // The seas' buoys stand with the figures while the Sea layer is on (sealayer.js `banners`).
    const sea = this.view.layer === "sea" && !this.view.overlay.city;
    const groups = dressSpriteUnits(world, map, this.sprites.atlas, sea ? this.sea.banners : null);
    this.sprites.shadeGates(groups.stacks, world.w);
    return groups;
  }

  /** The figures as they stand now: a walking one partway, and facing the way it last walked (the
   *  art faces right: a figure that walked west is mirrored). The 3D renderer's figure layer
   *  stays empty. */
  setUnits(list) {
    if (this.scene.layers.units.length) this.scene.setInstances("units", []);
    const out = [];
    for (const it of list) {
      const r = it.yaw < -0.35 && !it.banner ? { ...it, flip: true } : it;
      out.push(r);
      if (r.hull) out.push(boatCard(r));
    }
    this.sprites.set("units", out);
  }

  /** The frame's inputs to the HD-2D passes: the config in force, the tilt-shift's focus (the
   *  hovered plot, else the selection, else the middle of the view; eased so the band glides), its
   *  strength by zoom (none far out, where the whole map must read), the mood texture. */
  beforeFrame(cam, fr) {
    this.sprites.refresh();
    // Looking straight down (the city screen, map3d.js `top`) the ground is not foreshortened: its
    // art pixels square again north-south.
    this.scene.pixArt = [PIX_TILES[0], PIX_TILES[1] + (PIX_TILES[0] - PIX_TILES[1]) * this.top];
    const v = this.view;
    const o = v.overlay;
    const p = o.hover ?? o.sel ?? null;
    let want = 0.5;
    if (p) {
      // Only a mark in view moves the band (a selection scrolled away leaves it in the middle).
      const s = this.screenAt(p.x, p.y);
      if (s.y >= 0 && s.y <= v.vh && s.x >= 0 && s.x <= v.vw) want = clamp(1 - s.y / Math.max(1, v.vh), 0.25, 0.75);
    }
    // (A scripted film sets `focusClock`, its frame's time: tools/r3d-lab.mjs --capture.)
    const now = this.focusClock ?? performance.now();
    const dt = this.focusT ? Math.min(0.2, (now - this.focusT) / 1000) : 1;
    this.focusT = now;
    this.focus = this.focus === null || v.reduceMotion() ? want : this.focus + (want - this.focus) * (1 - Math.exp(-dt * 6));
    const tilt = smoothstep(48, 90, this.ts) * (1 - this.top);
    if (tilt && Math.abs(this.focus - want) > 0.002) this.dirty = true;
    const ext = this.pipeline.ext;
    ext.frame = {
      cfg: this.qualityCfg(),
      focus: this.focus,
      // (None looking straight down: the ground is all at one depth, and the city's plots must read.)
      tilt,
      farDepth: cam.dist * 2.2,
      mood: this.scene.tex.mood,
      mood2: this.scene.tex.mood2,
      // The visibility (the mood pass leaves the unexplored's cloud as drawn).
      vis: this.scene.tex.vis,
      // The water's grade toward the end of the world (the mood pass's uDoom).
      doom: this.doom().land,
      dusk: this.doom().light,
      mapSize: [this.world.w, this.world.h],
      wrapX: this.world.wrapX ? 1 : 0,
      // The figures breathe while the map animates (the frame's time runs: map3d.js loop).
      idle: this.cfg.animate && !v.reduceMotion() ? 1 : 0,
    };
    fr.uniforms.uExposure = fr.exposure;
    // Part the cloud shadow at the starting camp. It is a place on the map,
    // independent of the pointer, the current selection and the camera centre.
    const camp = v.opening;
    fr.uniforms.uClearing = camp ? [camp.x + 0.5, camp.y + 0.5, 1 - this.top] : [0, 0, 0];
    // At rest let the opening's gold ring lead. The perimeter still follows
    // the exact plots. The first path preview brings it back to full contrast.
    const atCamp = camp && o.sel?.x === camp.x && o.sel.y === camp.y;
    const planning = o.path || o.waypoints || o.targets || o.city || v.layer !== "terrain";
    fr.uniforms.uQuietReach = atCamp && !planning ? 0.79 : 0;
    fr.waterLight = this.waterLight();
    fr.doom = this.doom().land;
    // The fire under the world's edge (shaders.js WORLD_EDGE).
    fr.uniforms.uEdgeGlow = this.doom().light;
  }
}

export { MapHd2d as Map3D };
