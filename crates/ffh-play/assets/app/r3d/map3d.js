// The 3D renderer of the map (docs/R3D.md), the base of the HD-2D map (hd2d/, docs/HD2D.md, the
// default renderer). Its own mode, everything modelled, is no longer offered to players: the r3d
// lab still draws it, to work on the layers they share. Like the isometric one, MapView delegates
// draw(), screenToMap(), screenOf() and the drag-pan to it when `mapView.r3d` is set and keeps its
// own camera (cam.cx, cam.cy: the map point looked at; cam.ts: pixels per plot there), overlays
// and input; the game state comes from the same `S.map` / `S.view` the others draw.
//
// It draws into its own WebGL2 canvas under the map's 2D canvas; the 2D canvas stays on top for
// the input and the interface marks that must stay crisp (city names, stack badges, yields).
// Nothing here changes the game: it only reads the state.

import { me, tname } from "../state.js";
import * as T from "../tiles.js";
import { mul, perspective, lookAt, invert, xform4, ortho, vnorm, clamp, lerp, smoothstep } from "./math.js";
import { World, SEA } from "./world.js";
import { Pipeline } from "./pipeline.js";
import { whenCompiled, COMPILE_TIMEOUT_MS } from "./gl.js";
import { Scene, bucketOf } from "./scene.js";
import { dressStatic, dressUnits, staticEnv, teamColour, standHeight } from "./dress.js";
import { loadConfig, saveConfig, withPreset, LIGHTING, PANEL } from "./config.js";
import { drawHud } from "./hud.js";
import { SeaLayer } from "./sealayer.js";
import { RitualLayer, ritualCities, ritualEmitters } from "./ritual.js";
import { TS as S, turn, setTurn, plotTo, plotFrom, stepTo, stepFrom, turnedView } from "./turn.js";
import "./assets/index.js";

const ZOOMS = [28, 40, 56, 72, 96, 128, 168, 220];
export const DEFAULT_ZOOM = 96;
/** The plots kept between the view and the edge a turned map is cut at (Map3D.syncCut). */
const CUT_MARGIN = 1.5;
/** How many `sync:*` User Timing measures a renderer leaves (`syncMeasure`): the start-up's (its
 *  timeline reads them: two or three syncs of up to six stages), not a whole session's -- the
 *  frames' stop too (render). */
const SYNC_MEASURES = 60;

/** The WebGL2 renderer string and whether it is a software rasteriser (no usable GPU). Browsers
 *  expose the real adapter through WEBGL_debug_renderer_info; software fallbacks (SwiftShader,
 *  llvmpipe, Microsoft Basic Render, a software ANGLE adapter) are recognised by name. When the
 *  string is hidden (a privacy setting) `software` is false -- we cannot tell, so we do not block. */
export function rendererInfo(gl) {
  let name = "";
  try {
    const dbg = gl.getExtension("WEBGL_debug_renderer_info");
    name = String((dbg ? gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER)) || "");
  } catch {
    name = "";
  }
  return { name, software: /swiftshader|llvmpipe|software|basic render|microsoft basic/i.test(name) };
}

/** `?force3d=1` plays the 3D map even on a software renderer (for a test, or when the guess is wrong). */
function force3d() {
  // `globalThis.FFH_FORCE3D` is the same switch for pages that cannot take a query string (the GPU
  // bench published as an artifact, r3d-lab/bench.js).
  if (globalThis.FFH_FORCE3D === true) return true;
  try {
    return new URLSearchParams(globalThis.location?.search ?? "").get("force3d") === "1";
  } catch {
    return false;
  }
}

/** The contexts of renderers disposed while some of their programs still compiled, kept until
 *  those have (`releaseLater`). */
/** The cloud sea over the unexplored (docs/R3D.md §9; shaders.js cloudOver): its display colours
 *  -- hollows, body, lit puffs, the pale rim of its edge. The minimap's unknown takes the same
 *  (map.js). */
export const CLOUD = { lo: [0x4a, 0x43, 0x50], mid: [0x70, 0x67, 0x76], hi: [0xa0, 0x97, 0xa4], rim: [0xcf, 0xc6, 0xcc] };

/** A display colour (0..255 sRGB) as the scene's light: through the compose pass's filmic curve
 *  inverted (shaders.js invFilmic) and the exposure, so it comes out of the pipeline as itself. */
export function sceneLight(rgb, exposure) {
  return rgb.map((v) => {
    const y = Math.min(Math.max(Math.pow(v / 255, 2.2), 0), 0.96);
    const a = 2.43 * y - 2.51, b = 0.59 * y - 0.03, c = 0.14 * y;
    return (-b - Math.sqrt(Math.max(b * b - 4 * a * c, 0))) / (2 * a) / exposure;
  });
}

/** Where the map's edge nearest the viewer lies at the camera's limit there: this far down the view. */
export const NEAR_EDGE_AT = 0.7;

/** The cloud's colours as uniforms (COMMON uCloud*, uVeil), for a frame's exposure. */
let cloudAt = null;
export function cloudUniforms(exposure) {
  if (cloudAt?.exposure !== exposure) {
    const L = (c) => sceneLight(c, exposure);
    cloudAt = { exposure, U: { uCloudLo: L(CLOUD.lo), uCloudMid: L(CLOUD.mid), uCloudHi: L(CLOUD.hi), uCloudRim: L(CLOUD.rim), uVeil: L(CLOUD.mid) } };
  }
  return cloudAt.U;
}

const STRANDED = new Set();

/** Deletes `pending`, the programs of a disposed renderer that were still compiling, and lets its
 *  context go, once they have compiled (polled): deleting a compiling program, or losing its
 *  context, would have ANGLE wait for the compile, stalling the GPU process -- and the page --
 *  until then (docs/R3D.md §11.1). One that never ends keeps its context until the page goes. */
function releaseLater(gl, pending) {
  STRANDED.add(gl);
  const poll = () => {
    if (!gl.isContextLost() && !pending.every((p) => p.done)) return void setTimeout(poll, 500);
    try {
      for (const p of pending) p.dispose();
    } catch {
      /* the context may be gone */
    }
    gl.getExtension("WEBGL_lose_context")?.loseContext();
    STRANDED.delete(gl);
  };
  setTimeout(poll, 500);
}

export class Map3D {
  constructor(view) {
    /** "3d", or the mode built on this renderer that draws (the HD-2D mode sets "hd2d"). */
    this.mode = "3d";
    performance.mark("r3d:ctor");
    /** The MapView, its places turned to the heading (turn.js): nothing in the renderer reads the
     *  game's own coordinates. */
    this.view = turnedView(view);
    /** The MapView itself. */
    this.mapView = view;
    this.cfg = this.loadCfg();
    this.canvas = document.createElement("canvas");
    this.canvas.className = "map3d";
    Object.assign(this.canvas.style, { position: "absolute", inset: "0", width: "100%", height: "100%", display: "block", pointerEvents: "none" });
    // Hidden until its first frame (render), which shows at once over the map's backdrop or what
    // MapView drew. (Not faded in: a CSS fade on this canvas waits on the compositor's frames, which
    // a busy GPU process delays -- on SwiftShader the 0.3 s fade took 5 s, labels over black.)
    this.canvas.style.opacity = "0";
    view.canvas.before(this.canvas);
    // The 2D canvas on top now only carries marks: transparent.
    view.canvas.style.background = "transparent";
    const gl = this.canvas.getContext("webgl2", { antialias: false, alpha: false, depth: false, stencil: false, preserveDrawingBuffer: true, powerPreference: "high-performance" });
    if (!gl) {
      this.canvas.remove();
      throw new Error("WebGL2 is not available");
    }
    // Guard against a software WebGL2 rasteriser (no usable GPU): the painterly pipeline then runs
    // at seconds per frame and looks like a frozen tab (docs/R3D.md §14). Refuse and let the caller
    // fall back to the 2D map, unless `?force3d=1` says to try anyway.
    const { name: glName, software } = rendererInfo(gl);
    if (software && !force3d()) {
      this.canvas.remove();
      const err = new Error(`WebGL2 is rendering in software (${glName || "unknown renderer"}); the HD-2D map needs GPU acceleration.`);
      err.code = "software-webgl";
      throw err;
    }
    this.gl = gl;
    this.glName = glName;
    this.software = software;
    this.pipeline = new Pipeline(gl, ...this.pipelineArgs());
    performance.mark("r3d:pipeline");
    /** Whether the programs have compiled (`ready`): the loop draws nothing before. */
    this.compiled = false;
    this.scene = new Scene(gl, {
      // (The material layers the mode replaces are not painted, replacedMaterials.)
      skipMaterials: this.replacedMaterials(),
      extraMaterials: this.extraMaterials(),
      noiseTex: !!this.sceneDefines().NOISE_TEX,
    });
    performance.mark("r3d:scene");
    // The Sea layer in the world (sealayer.js), drawn by the pipeline after the water.
    this.sea = new SeaLayer(gl);
    this.sea.scene = this.scene;
    this.scene.sea = this.sea;
    // A city performing a ritual (ritual.js), drawn by the pipeline with the overlays.
    this.ritual = new RitualLayer(gl);
    this.ritual.scene = this.scene;
    this.scene.ritual = this.ritual;
    this.world = null;
    this.mapSeen = null;
    this.viewSeen = null;
    this.selSeen = null;
    this.overlaySeen = "";
    this.ts = view.cam.ts;
    /** How far the camera has turned to look straight down (0 its own pitch, 1 straight down):
     *  toward 1 while the city screen is open, so the city's plots read as a grid (`camera`). */
    this.top = 0;
    this.t0 = performance.now();
    this.time = 0;
    this.dirty = true;
    this.running = true;
    this.frameMs = [];
    // Quality ladder (docs/R3D.md §11): when the measured frame time (frameCost: the GPU's, where
    // the browser can time it) stays high, step down (0 full -> 1 water reflections off -> 2 + render
    // scale 0.75 -> 3 render scale 0.5) to keep the map responsive, and step back up when it is
    // fast again. Off with cfg.autoQuality = 0.
    this.autoLevel = 0;
    this.slowN = 0;
    this.fastN = 0;
    /** The level the ladder no longer steps up from (one that proved too slow right after a step
     *  up), when the last step up was (ms), and whether the slow-GPU hint went out (tuneQuality). */
    this.autoFloor = 0;
    this.raisedAt = -Infinity;
    this.slowSaid = false;
    /** When the last frame was drawn (ms; the next loop measures it, frameCost), and that frame
     *  cost estimate (ms). */
    this.renderedAt = null;
    this.costMs = 0;
    /** The last sync's costs by stage (ms): world, textures, dress, instances, paint, units. */
    this.syncMs = {};
    /** The `sync:*` measures left so far (syncMeasure). */
    this.syncMeasures = 0;
    this.raf = requestAnimationFrame(() => this.loop());
    this.panel = null;
    this.addPanelButton();
    // A lost context (driver reset, too many contexts) drops back to the isometric map: main.js
    // listens for "ffh:r3d-lost" (the stored choice stays the HD-2D map, so a reload tries again).
    this.canvas.addEventListener("webglcontextlost", (ev) => {
      // A disposed renderer loses its context on purpose (dispose): when the other mode of this
      // renderer replaces it, that must not take the new one down.
      if (!this.running) return;
      ev.preventDefault();
      console.warn("r3d: WebGL context lost");
      this.lost = true;
      setTimeout(() => globalThis.dispatchEvent?.(new CustomEvent("ffh:r3d-lost")), 0);
    });
  }

  /** The ground's material layers (materials.js MAT) the mode fills with its own art (a Set), so the
   *  scene does not paint them; null: none. */
  replacedMaterials() {
    return null;
  }

  /** How many material layers of its own the mode keeps after the 3D renderer's (left clear for it). */
  extraMaterials() {
    return 0;
  }

  /** The programs of the pipeline and of the mode's passes. */
  programs() {
    return [...Object.values(this.pipeline.p), ...Object.values(this.pipeline.ext?.p ?? {})];
  }

  /** Resolves once the renderer's programs have compiled -- in parallel, where the browser can, the
   *  page live meanwhile -- and rejects (code "slow-shaders") when they take longer than `timeoutMs`
   *  (gl.js, whenCompiled) or do not compile; the caller then disposes the renderer. Then the scene's
   *  programs are drawn once each (Pipeline.warm): on Direct3D that is where they compile, the
   *  browser drawing nothing meanwhile, so the page is told first ("ffh:r3d-compiling", main.js)
   *  and given a moment to show it. (A packed scene, pipeline.js `packed`, has none: its programs
   *  compile at link, inside the first wait.) Last, what the mode loads for its first frame
   *  (`modeReady`): the loop draws nothing until all of it is there. */
  async ready(timeoutMs) {
    // (The scene is built from the game state -- the world, its textures, the dressing and its
    // instances, the paint layers, the figures, and the HD-2D mode's sprites start loading -- while
    // the scene's programs compile, not after them in the first frame: that work is the page's
    // script's, the compile ANGLE's, so they overlap. Where the scene's programs compile at their
    // first draw (Direct3D: in the GPU process, seconds, the uploads queueing behind it) that is
    // during the warm-up's first draw, the terrain's; a packed scene (pipeline.js `packed`) has no
    // warm-up draws, its programs compiling at link on ANGLE's worker threads, so it is during the
    // wait for the links.)
    const packed = this.pipeline.packed;
    // A packed scene's programs compile whole at link, inside this wait: the page is live meanwhile,
    // so a slow machine is given longer before the renderer gives up.
    const timeout = timeoutMs ?? (packed ? 3 * COMPILE_TIMEOUT_MS : COMPILE_TIMEOUT_MS);
    const linked = whenCompiled(this.programs(), timeout);
    if (packed) await this.prepareWhile(linked);
    await linked;
    performance.mark("r3d:linked");
    // (A packed scene has no warm-up draws, so no frozen browser to announce.)
    const warmed = this.pipeline.scenePrograms();
    if (warmed.length && /direct3d|d3d1/i.test(this.glName)) {
      globalThis.dispatchEvent?.(new CustomEvent("ffh:r3d-compiling"));
      await new Promise((r) => setTimeout(r, 100));
    }
    // (The warm-up issues its first draw, the terrain's, before it first waits.)
    const warm = this.pipeline.warm(warmed);
    await this.prepareWhile(warm);
    await warm;
    performance.mark("r3d:warmed");
    // (It loaded while the programs compiled: the start waits for the later of the two, as before.
    // Until then the loop draws nothing -- the map MapView still draws keeps the 2D canvas.)
    await this.modeReady();
    this.compiled = true;
    this.dirty = true;
  }

  /** Resolves once what the mode's first frame needs beside the programs has loaded (`ready` waits
   *  for it before the loop draws): nothing for the 3D renderer. */
  modeReady() {
    return Promise.resolve();
  }

  /** The scene brought up to date before the first frame (`ready`); a failure is the first
   *  frame's to report. */
  prepare() {
    try {
      if (this.sync()) performance.mark("r3d:prepared");
    } catch (e) {
      console.error("r3d prepare:", e);
    }
  }

  /** `prepare` now, and again while `pending` (the links, or the warm-up) has not settled if the
   *  game's map has not come yet (the page still booting): prepared as soon as it does. */
  async prepareWhile(pending) {
    let settled = false;
    const end = () => (settled = true);
    pending.then(end, end);
    this.prepare();
    while (!settled && !this.mapSeen) {
      await new Promise((r) => setTimeout(r, 50));
      if (!this.mapSeen) this.prepare();
    }
  }

  dispose() {
    this.running = false;
    cancelAnimationFrame(this.raf);
    // Programs still compiling (ones `ready` gave up on) are deleted, and the context let go, once
    // they have compiled (`releaseLater`); the rest -- the targets, meshes, textures and the
    // programs that are done -- goes now.
    const pending = this.lost ? [] : this.programs().filter((p) => !p.done);
    try {
      if (this.frameFence) this.gl.deleteSync(this.frameFence);
      this.sea.dispose();
      this.ritual.dispose();
      this.scene.dispose();
      this.pipeline.dispose(pending);
    } catch {
      /* the context may be gone */
    }
    this.canvas.remove();
    this.panelBtn?.remove();
    this.panel?.remove();
    this.view.canvas.style.background = "";
    if (pending.length) releaseLater(this.gl, pending);
    else this.gl.getExtension("WEBGL_lose_context")?.loseContext();
  }

  zooms() {
    // (Facing east or west the world's width lies away from the camera, and is drawn once: no zoom
    // that would show past it.)
    const map = this.view.map;
    if (!map?.cut_y) return ZOOMS;
    const fit = ZOOMS.filter((ts) => {
      const [before, beyond] = this.reach(ts);
      return before + beyond <= map.h;
    });
    return fit.length ? fit : ZOOMS.slice(-1);
  }

  // --- what a mode built on this renderer changes (the HD-2D mode, hd2d/index.js) -------------

  /** The saved look (config.js). */
  loadCfg() {
    return loadConfig();
  }

  /** The world's options (world.js World): none for the 3D renderer; a mode may raise banks. */
  worldOpts() {
    return {};
  }

  /** The Pipeline's arguments from the hooks below (they read only `cfg` and `glName`, so
   *  r3d-lab/compile.html calls this on a bare object of the mode's class for the same programs). */
  pipelineArgs() {
    return [this.terrainDefines(), { scene: this.sceneDefines(), prop: this.propDefines(), water: this.waterDefines(), riverSplit: this.riverSplit(), packed: this.packedScene() }];
  }

  /** `#define`s the terrain program is compiled with (shaders.js): none for the 3D renderer; a
   *  mode may compile parts of the ground's painting out. */
  terrainDefines() {
    return {};
  }

  /** Whether the scene's programs write one packed target (pipeline.js `packed`, shaders.js
   *  SCENE_PACKED): not for the 3D renderer; a mode may (on Direct3D their compile then moves from
   *  the first draw to the link: in parallel, the page live, cached across starts). */
  packedScene() {
    return false;
  }

  /** `#define`s of the terrain, water and props: NOISE_TEX reads their value noise from a hash
   *  texture (shaders.js pnoise; its pattern moves, its look stays), for Direct3D's compile time
   *  (docs/R3D.md §11.1). None for the 3D renderer; the HD-2D mode sets it. */
  sceneDefines() {
    return {};
  }

  /** `#define`s the props' and the water's programs are compiled with (shaders.js): none for the 3D
   *  renderer; a mode may compile parts out (Direct3D's compile time, docs/R3D.md §11.1). */
  propDefines() {
    return {};
  }

  waterDefines() {
    return {};
  }

  /** Whether the rivers have a program of their own (the sea's then compiled without them): two
   *  shorter compiles instead of one long one, on Direct3D. */
  riverSplit() {
    return false;
  }

  /** How strongly the cities light the ground round them (decals.js rasterLight): 1 for the 3D
   *  renderer; a mode may light its towns more. */
  cityLight() {
    return 1;
  }

  saveCfg(cfg) {
    saveConfig(cfg);
  }

  /** The light of the frame (config.js LIGHTING). */
  light() {
    return LIGHTING[this.cfg.lighting] ?? LIGHTING.daylight;
  }

  /** The presets the panel offers, and the config with one applied. */
  presetNames() {
    return ["painterly", "plain"];
  }

  withPreset(name) {
    return withPreset(this.cfg, name);
  }

  panelRows() {
    return PANEL;
  }

  panelLabel() {
    return "3D";
  }

  /** Whether the panel offers config.js's lights (the HD-2D mode has one of its own). */
  offersLight() {
    return true;
  }

  /** What the static dressing reads from the view (dress.js staticEnv). */
  dressEnv(world) {
    return staticEnv(world);
  }

  /** More of the static scene, after the dressing: particle emitters to add to `emitters`. */
  staticExtras(map, env, emitters) {}

  /** The unit stacks' figures (dress.js dressUnits): `{list, stacks}`. */
  dressUnitsOf(world, map) {
    return dressUnits(world, map);
  }

  /** The units' instances as they stand at this moment (walking ones partway). */
  setUnits(list) {
    this.scene.setInstances("units", list);
  }

  /** Called before each frame renders, with its camera and frame state. */
  beforeFrame(cam, fr) {}

  /** The camera's pitch (degrees from the horizon) at zoom `zt` (0 the farthest step, 1 the
   *  closest). */
  pitchAt(zt) {
    return this.cfg.pitch + 12 - zt * 24;
  }

  /** The zoom the rings are drawn for (px a plot, in steps of a fifth, so that a pinch does not
   *  rebuild them every frame; 0: far out, where the shields mark the stacks, hud.js). */
  ringPx() {
    const ts = this.view.cam.ts;
    return ts < 60 ? 0 : 2 ** (Math.round(Math.log2(ts) * 4) / 4);
  }

  /** The team ring under stack `s` (scene.js setMarkers) at `ringPx`, or null for none. */
  ringOf(s) {
    return {
      x: this.nearXMap(s.x + 0.5 + s.spot[0]),
      y: s.y + 0.5 - s.spot[1],
      r: 0.17,
      color: s.picked ? "#fff2a8" : s.team,
      rim: s.picked ? "#3a2a08" : "#140e0a",
      width: s.picked ? 0.05 : 0.04,
      fill: s.picked ? 0.18 : 0.1,
    };
  }

  /** The grid in the overlay at the current zoom and layer (scene.js overlayOpts): `grid` its
   *  strength, `gridSeam` 1 for a faint seam round each plot (config.js gridSeam), 0 for whole lines.
   *  The seam fades out as the view zooms out (full at 72 px a plot, none at 52: far out it
   *  is noise); the Yields layer draws whole lines, at strength 0.35 or more, from 40 px a plot (its
   *  numbers need the plots' edges). */
  gridOpts() {
    const grid = this.cfg.grid ?? 0, seam = this.cfg.gridSeam ?? 0;
    if (this.view.layer === "yield" && this.ts >= 40) return { grid: Math.max(grid, 0.35), gridSeam: 0 };
    if (seam > 0) return { grid: grid * smoothstep(52, 72, this.ts), gridSeam: seam };
    return { grid, gridSeam: 0 };
  }

  /** Whether the HUD marks each resource with a chip (hud.js). */
  resourceChips() {
    return true;
  }

  // --- the heading ------------------------------------------------------------------------------

  /** Which way the view looks, in quarter turns clockwise from north (turn.js). */
  get heading() {
    return turn.dir;
  }

  /** Turns the view to heading `dir` (0-3): the next frame builds and dresses the map turned. */
  face(dir) {
    const map = this.mapView.map;
    if (map && setTurn(dir, this.farCut(dir), map)) this.turned();
  }

  /** How far the view reaches before and beyond the camera's plot at zoom `ts`, in plots. */
  reach(ts = this.ts) {
    const r = this.visibleRect(this.camera(ts)), { cy } = this.view.cam;
    return [cy - r.y0 + CUT_MARGIN, r.y1 - cy + CUT_MARGIN];
  }

  /** Where a wrapping map is cut open for heading `dir`: on the far side of the world, so that a
   *  view about the camera has as much of the map before it as beyond it. `dx`: and about the
   *  camera moved by dx of the game's columns. */
  farCut(dir, dx = 0) {
    const { cam, map } = this.mapView;
    const [before, beyond] = this.reach(this.mapView.cam.ts);
    const at = dir === 3 ? map.w - cam.cx : cam.cx, to = at + (dir === 3 ? -dx : dx);
    const lo = Math.min(at, to) - before, hi = Math.max(at, to) + beyond;
    return lo - (map.w - (hi - lo)) / 2;
  }

  /** Cuts a wrapping map elsewhere when the view, or the view after the camera moves by `dx` of the
   *  game's columns, would reach the edge it was cut at: true when it did. The land is the same
   *  land wherever it is cut (world.js setFrame), so nothing on screen changes. (`zooms` keeps a
   *  view from being wider than the world.) */
  syncCut(dx = 0) {
    const map = this.view.map;
    if (!map?.cut_y) return false;
    const [before, beyond] = this.reach();
    const cy = this.view.cam.cy, to = cy + (turn.dir === 3 ? -dx : dx);
    if (Math.min(cy, to) - before >= 0 && Math.max(cy, to) + beyond <= map.h) return false;
    if (!setTurn(turn.dir, this.farCut(turn.dir, dx), this.mapView.map)) return false;
    this.turned();
    return true;
  }

  /** The heading or the cut changed: everything built stands somewhere else now. */
  turned() {
    this.mapSeen = this.viewSeen = this.selSeen = this.dressSeen = this.paintSeen = this.byPlot = null;
    this.overlaySeen = "";
    this.sea.key = this.sea.laneKey = "";
    for (const m of [this.tweens, this.facing, this.lastPos]) m?.clear();
    this.dirty = true;
    this.rebuilt = true;
  }

  /** The game's step for one of (dx, dy) plots to the right and up on the screen. */
  stepFrom(dx, dy) {
    return stepFrom(dx, dy);
  }

  /** The step on the screen, in plots to the right and up, for the game's step (dx, dy). */
  stepTo(dx, dy) {
    return stepTo(dx, dy);
  }

  /** The game's plot at plot (x, y) of the turned map. */
  plotFrom(x, y) {
    return plotFrom(x, y);
  }

  // --- camera -----------------------------------------------------------------------------------

  /** The camera for the current view: eye, matrices, pitch, the plot rect seen. */
  camera(ts = this.ts) {
    const v = this.view;
    const vw = Math.max(1, v.vw), vh = Math.max(1, v.vh);
    const zt = clamp(Math.log(ts / ZOOMS[0]) / Math.log(ZOOMS[ZOOMS.length - 1] / ZOOMS[0]), 0, 1);
    // Looking down on the map when far, more over the shoulder when close; straight down while the
    // city screen is open (`top`).
    const t = this.top * this.top * (3 - 2 * this.top);
    const pitch = (lerp(this.pitchAt(zt), 90, t) * Math.PI) / 180;
    const fov = (this.cfg.fov * Math.PI) / 180;
    const dist = vh / (2 * ts * Math.tan(fov / 2));
    const target = [v.cam.cx, 0.08, -v.cam.cy];
    const eye = [target[0], target[1] + dist * Math.sin(pitch), target[2] + dist * Math.cos(pitch)];
    // The view's up is north tilted with the pitch: it stays defined looking straight down.
    const viewM = lookAt(eye, target, [0, Math.cos(pitch), -Math.sin(pitch)]);
    const proj = perspective(fov, vw / vh, Math.max(0.05, dist * 0.25), dist * 2.5 + 12);
    const viewProj = mul(proj, viewM);
    return { eye, target, view: viewM, proj, viewProj, inv: invert(viewProj), invView: invert(viewM), dist, pitch, fov, vw, vh, tan: [Math.tan(fov / 2) * (vw / vh), Math.tan(fov / 2)] };
  }

  /** How many rows from the map's edge nearest the viewer (the south edge, or the north facing
   *  south) the camera's centre stays at zoom `ts`: as many as put the edge NEAR_EDGE_AT down the view. */
  nearLimit(ts) {
    const { pitch, fov, dist } = this.camera(ts);
    const down = pitch + Math.atan((2 * NEAR_EDGE_AT - 1) * Math.tan(fov / 2));
    // (The eye's distance over the ground to the centre, less that to the row seen there.)
    return Math.max(0, dist * Math.cos(pitch) - (dist * Math.sin(pitch)) / Math.tan(down));
  }

  /** The ray (origin, direction) through CSS pixel (sx, sy). */
  ray(cam, sx, sy) {
    const nx = (sx / cam.vw) * 2 - 1;
    const ny = 1 - (sy / cam.vh) * 2;
    const a = xform4(cam.inv, nx, ny, -1, 1);
    const b = xform4(cam.inv, nx, ny, 1, 1);
    const p0 = [a[0] / a[3], a[1] / a[3], a[2] / a[3]];
    const p1 = [b[0] / b[3], b[1] / b[3], b[2] / b[3]];
    return [p0, vnorm([p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]])];
  }

  /** Where the ray through (sx, sy) meets the plane y = h: [X, Z]. */
  planeHit(cam, sx, sy, h = 0) {
    const [o, d] = this.ray(cam, sx, sy);
    const t = (h - o[1]) / (d[1] || -1e-6);
    return [o[0] + d[0] * t, o[2] + d[2] * t];
  }

  /** The ground point under CSS pixel (sx, sy) (marching the ray over the heightfield), as map
   *  coordinates [mx, my], or null. */
  groundAt(sx, sy) {
    const world = this.world;
    if (!world) return null;
    const cam = this.camera();
    const [o, d] = this.ray(cam, sx, sy);
    if (d[1] >= 0) return null;
    const ground = (p) => Math.max(SEA, world.heightAt(p[0], -p[2]));
    // From over the tallest peaks down to the sea floor. (Summits reach past 1.7, which the march
    // once started at: a click high on a tall peak went through it.)
    let t = (2.4 - o[1]) / d[1];
    const tEnd = (-0.5 - o[1]) / d[1];
    // Fine enough not to step over a sharp summit's tip, which a ray aimed at it crosses briefly
    // (0.04 did, under the HD-2D map's low camera; a pick costs about 0.1 ms).
    const step = 0.02;
    let prev = t;
    for (; t < tEnd; t += step) {
      const p = [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
      if (p[1] <= ground(p)) break;
      prev = t;
    }
    let lo = prev, hi = Math.min(t, tEnd);
    for (let k = 0; k < 8; k++) {
      const mid = (lo + hi) / 2;
      const p = [o[0] + d[0] * mid, o[1] + d[1] * mid, o[2] + d[2] * mid];
      if (p[1] <= ground(p)) hi = mid;
      else lo = mid;
    }
    const p = [o[0] + d[0] * hi, o[1] + d[1] * hi, o[2] + d[2] * hi];
    return [p[0], -p[2]];
  }

  screenToMap(sx, sy) {
    const map = this.view.map;
    if (!map) return null;
    const g = this.groundAt(sx, sy);
    if (!g) return null;
    const x = T.wrapCoord(Math.floor(g[0]), map.w, map.wrap_x);
    const y = T.wrapCoord(Math.floor(g[1]), map.h, map.wrap_y);
    if (x === null || y === null) return null;
    const [gx, gy] = plotFrom(x, y);
    return { x: gx, y: gy };
  }

  /** The CSS-pixel position of world point p under camera cam (null behind the eye). */
  project(cam, p) {
    const c = xform4(cam.viewProj, p[0], p[1], p[2], 1);
    if (c[3] <= 0) return null;
    return { x: ((c[0] / c[3]) * 0.5 + 0.5) * cam.vw, y: (1 - ((c[1] / c[3]) * 0.5 + 0.5)) * cam.vh, depth: c[3] };
  }

  /** Screen position above a stack for its shield, health and orders. */
  projectStack(cam, a, pad = 0) {
    return this.project(cam, [this.nearX(a.x), a.y + a.height + pad, a.z]);
  }

  /** The world x of plot column x nearest the camera (a wrapping map's copies). */
  nearX(mx) {
    const map = this.view.map;
    if (!map?.wrap_x) return mx;
    return mx + Math.round((this.view.cam.cx - mx) / map.w) * map.w;
  }

  /** The place of the game's plot (x, y) for a step by screen direction (MapView `stepOf`): the ground seen
   *  from straight above, in screen axes (the turned map's).
   *  Where a plot is drawn (`screenOf`) has its terrain's height and the perspective in it: a hill
   *  stands higher, and away from the view's middle the columns lean, so a neighbour in the same
   *  row or column is not straight along the screen's axes. */
  stepOf(x, y) {
    const [tx, ty] = plotTo(x, y);
    return { x: this.nearX(tx + 0.5), y: -(ty + 0.5) };
  }

  /** Where the game's plot (x, y) is on the screen. */
  screenOf(x, y) {
    return this.screenAt(...plotTo(x, y));
  }

  /** Where plot (x, y) of the turned map is on the screen. */
  screenAt(x, y) {
    const cam = this.camera();
    const h = this.world ? this.world.plotHeight(x, y) : 0;
    const p = this.project(cam, [this.nearX(x + 0.5), h, -(y + 0.5)]);
    return p ? { x: p.x, y: p.y, ts: this.ts } : { x: -1e4, y: -1e4, ts: this.ts };
  }

  /** The camera centre after a drag of (dx, dy) CSS pixels from (startCx, startCy): the ground
   *  under the pointer follows it. */
  panDelta(startCx, startCy, dx, dy) {
    const cam = this.camera();
    const [gx, gy] = stepFrom(-dx / this.ts, dy / (this.ts * Math.sin(cam.pitch)));
    return { cx: startCx + gx, cy: startCy + gy };
  }

  minimap() {
    return null;
  }

  // --- state ------------------------------------------------------------------------------------

  /** Brings the scene up to date with the game state (cheap when nothing changed). */
  sync() {
    this.syncCut();
    const map = this.view.map;
    if (!map) return false;
    let mapChanged = false;
    let mapDirty = null;
    const T0 = performance.now();
    if (map !== this.mapSeen) {
      const prev = this.mapSeen;
      let dirty = prev && prev.w === map.w && prev.h === map.h ? changedPlots(prev, map) : null;
      // For a large reveal, rebuild in plot order once. Otherwise each layer
      // collects the 5x5 neighbourhood of nearly every plot on the map.
      if (dirty && dirty.length > map.w * map.h / 2) dirty = null;
      mapDirty = dirty;
      if (!prev || !dirty || dirty.length) {
        const before = this.world;
        this.world = new World(map, this.worldOpts());
        // A lake is decided by its whole body (it touches no unrevealed plot): revealing one plot
        // can change the floor of water several plots away.
        if (dirty && before?.lake) for (let i = 0; i < map.w * map.h; i++) if (before.lake[i] !== this.world.lake[i]) dirty.push(i);
        const T1 = performance.now();
        this.scene.setWorld(this.world, map, dirty);
        mapChanged = true;
        this.syncMs.world = T1 - T0;
        this.syncMs.textures = performance.now() - T1;
        this.syncMeasure("world", T0, T1);
        this.syncMeasure("textures", T1);
      }
      this.mapSeen = map;
    }
    const viewChanged = S.view !== this.viewSeen;
    if (mapChanged || viewChanged) {
      const colors = [];
      for (const p of S.players.values()) colors[p.id] = teamColour(p.id);
      for (let i = 0; i < 64; i++) if (!colors[i]) colors[i] = T.playerColor(i);
      this.scene.setOwnerColors(colors);
      const T2 = performance.now();
      // The static dressing, redressed where something changed: a plot's dressing depends on the
      // plot and its neighbours (glades where units stand, a city's wood opening in front of it),
      // and the ground's height on the plots around (two plots after a map change). A unit's
      // move then rebuilds a few instance buckets instead of the whole map's.
      const env = this.dressEnv(this.world);
      const n = map.w * map.h;
      const cityKey = new Map();
      for (const [i, c] of env.cityAt) cityKey.set(i, `${c.id}|${c.owner}|${c.size}|${c.walls}|${c.capital}|${c.name}`);
      const civKey = [...S.players.values()].map((p) => `${p.id}:${p.civ}`).join(",");
      const seen = this.dressSeen;
      let plots = null;
      if (seen && seen.n === n && seen.civKey === civKey && this.byPlot && (!mapChanged || mapDirty)) {
        const changed = new Set(mapChanged ? mapDirty : []);
        for (const i of env.unitAt) if (!seen.unitAt.has(i)) changed.add(i);
        for (const i of seen.unitAt) if (!env.unitAt.has(i)) changed.add(i);
        for (const [i, k] of cityKey) if (seen.cityKey.get(i) !== k) changed.add(i);
        for (const i of seen.cityKey.keys()) if (!cityKey.has(i)) changed.add(i);
        plots = this.around(changed, mapChanged ? 2 : 1);
      }
      const st = dressStatic(this.world, map, plots, env);
      const T3 = performance.now();
      if (!plots) {
        this.byPlot = new Array(n);
        for (const [i, d] of st.byPlot) this.byPlot[i] = d;
        this.scene.setInstances("static", st.list);
      } else if (plots.length) {
        const chunks = new Set();
        for (const i of plots) for (const it of this.byPlot[i]?.list ?? []) chunks.add(bucketOf(it));
        for (const [i, d] of st.byPlot) {
          this.byPlot[i] = d;
          for (const it of d.list) chunks.add(bucketOf(it));
        }
        const items = [];
        for (const d of this.byPlot) if (d) for (const it of d.list) if (chunks.has(bucketOf(it))) items.push(it);
        this.scene.setInstances("static", items, chunks);
      }
      const emitters = [], cities = [];
      let count = 0;
      for (const d of this.byPlot) {
        if (!d) continue;
        for (const e of d.emitters) emitters.push(e);
        if (d.city) cities.push(d.city);
        count += d.list.length;
      }
      this.cities = cities;
      this.staticExtras(map, env, emitters);
      // The cities performing a ritual: their beam and storm, and violet motes round them.
      const rituals = ritualCities(cities, env.cityAt, this.world.w);
      this.ritual.set(rituals);
      for (const e of ritualEmitters(rituals)) emitters.push(e);
      this.emitters = emitters;
      this.scene.setParticles(emitters);
      const T4 = performance.now();
      // The paint layers (roads, fields, settlement ground, light pools) change with the map, the
      // cities and the light.
      // (A mode may light its towns' ground more: cityLight scales the pools round the cities.)
      const cityLight = this.cityLight();
      const paintKey = `${this.cfg.lighting};${cityLight};${[...cityKey].join(";")}`;
      if (mapChanged || paintKey !== this.paintSeen) {
        this.scene.setPaint(this.world, map, cities, 1, cityLight);
        this.paintSeen = paintKey;
      }
      this.dressSeen = { n, civKey, unitAt: env.unitAt, cityKey };
      this.syncMs.dress = T3 - T2;
      this.syncMs.instances = T4 - T3;
      this.syncMs.paint = performance.now() - T4;
      this.syncMeasure("dress", T2, T3);
      this.syncMeasure("instances", T3, T4);
      this.syncMeasure("paint", T4);
      this.syncMs.redressed = plots ? plots.length : n;
      this.staticCount = count;
      this.sea.sync(map, S.view, this.world);
      this.viewSeen = S.view;
      this.selSeen = null;
    }
    // (The Sea layer's buoys stand with the figures, hd2d/dress.js: redressed when it turns on or off.)
    const selKey = JSON.stringify(S.sel?.units ?? []) + JSON.stringify(this.view.overlay.units ?? []) + (this.view.layer === "sea" ? "|sea" : "");
    if (selKey !== this.selSeen || viewChanged || mapChanged) {
      const T5 = performance.now();
      const u = this.dressUnitsOf(this.world, map);
      this.stacks = u.stacks;
      this.startTweens(u.list);
      this.unitList = u.list;
      this.setUnits(this.tweened(performance.now()));
      this.syncMs.units = performance.now() - T5;
      this.syncMeasure("units", T5);
      this.unitCount = u.list.length;
      this.selSeen = selKey;
      this.overlaySeen = "";
    }
    // Overlays: hover, selection, targets, path, the selection's reach this turn (a new reach
    // object is a new reach: its serial goes in the key, not its plots, read every frame).
    const o = this.view.overlay;
    // (Only while the selection stands where the reach was asked for: units.js syncReach.)
    const reach = o.reach && S.sel && S.sel.x === o.reach.x && S.sel.y === o.reach.y ? o.reach : null;
    if (reach !== this.reachObj) {
      this.reachObj = reach;
      this.reachSerial = (this.reachSerial ?? 0) + 1;
    }
    const px = this.ringPx();
    const key = JSON.stringify([o.hover, o.sel, o.targets, o.path?.nodes?.length, o.path?.nodes?.[o.path.nodes.length - 1], o.waypoints, this.reachSerial, this.view.layer, px]);
    if (key !== this.overlaySeen) {
      this.overlaySeen = key;
      this.scene.hover = o.hover ? [o.hover.x, o.hover.y, 0, 1] : [0, 0, 0, 0];
      // A gold ring already marks the selected party in HD-2D. Keep the
      // plot frame for cities, empty tiles and the other renderers.
      const party = this.mode === "hd2d" && o.sel && this.stacks?.some((s) => s.picked && s.x === o.sel.x && s.y === o.sel.y);
      this.scene.sel = o.sel && !party ? [o.sel.x, o.sel.y, 0, 1] : [0, 0, 0, 0];
      const targets = Array.isArray(o.targets) ? o.targets : [];
      const nodes = o.path?.ok ? o.path.nodes ?? [] : [];
      this.scene.setMarks(targets, nodes.map((n) => [n.x, n.y]), reach);
      const rings = (this.stacks ?? []).map((s) => this.ringOf(s, px)).filter(Boolean);
      let path = null;
      if (nodes.length > 1) path = nodes.map((n) => [n.x + 0.5, n.y + 0.5]);
      const danger = o.path?.attack ? "#ff5a40" : o.path?.declare_war_team != null ? "#ffa040" : "#ffe9a0";
      this.scene.setMarkers(rings, unwrapPath(path, this.world), danger);
      this.scene.overlayOpts = {
        borders: this.cfg.borders,
        political: this.view.layer === "political" ? 1 : 0,
        borderTint: this.cfg.borderTint ?? 0,
        // (The grid's strength and kind follow the zoom: set each frame, gridOpts.)
        ...this.gridOpts(),
      };
    }
    return true;
  }

  /** A User Timing measure of sync stage `name` (`sync:name`, from `start` to `end` or now): the
   *  first SYNC_MEASURES only. */
  syncMeasure(name, start, end) {
    if (this.syncMeasures >= SYNC_MEASURES) return;
    this.syncMeasures++;
    performance.measure(`sync:${name}`, end === undefined ? { start } : { start, end });
  }

  nearXMap(mx) {
    return mx;
  }

  /** The plots within `r` (Chebyshev) of the plots in `set`, as an array of plot indices. */
  around(set, r) {
    const out = new Set();
    const w = this.world.w;
    for (const i of set) {
      const x = i % w, y = (i - x) / w;
      for (let dy = -r; dy <= r; dy++) {
        for (let dx = -r; dx <= r; dx++) {
          const j = this.world.index(x + dx, y + dy);
          if (j >= 0) out.add(j);
        }
      }
    }
    return [...out];
  }

  // --- unit movement --------------------------------------------------------------------------

  /** Units that changed plot since the last dressing walk there (a short glide with a step bob)
   *  and keep facing their heading -- turned at most 100 degrees from the camera, so a figure
   *  never shows only its back. A jump of more than three plots (a teleport, a load) is not
   *  animated; nor is anything under prefers-reduced-motion. */
  startTweens(list) {
    const now = performance.now();
    this.tweens ??= new Map();
    this.facing ??= new Map();
    this.lastPos ??= new Map();
    const motion = !this.view.reduceMotion();
    const w = this.world?.w ?? 1;
    for (const it of list) {
      if (it.uid === undefined) continue;
      const prev = this.lastPos.get(it.uid);
      if (prev) {
        let dx = it.x - prev.x;
        if (this.world?.wrapX) dx -= Math.round(dx / w) * w;
        const dz = it.z - prev.z;
        const d = Math.hypot(dx, dz);
        if (d > 0.3 && d < 3.2) {
          const heading = Math.atan2(dx, dz);
          const lim = (100 * Math.PI) / 180;
          this.facing.set(it.uid, Math.max(-lim, Math.min(lim, heading)));
          if (motion) this.tweens.set(it.uid, { fx: it.x - dx, fz: it.z - dz, prev, t0: now, dur: 380 + d * 120 });
        }
      }
      this.lastPos.set(it.uid, it);
    }
  }

  /** The unit instances at time `now`, the walking ones partway along. */
  tweened(now) {
    const out = [];
    for (const it of this.unitList ?? []) {
      const f = it.uid !== undefined ? this.facing?.get(it.uid) : undefined;
      let o = f !== undefined ? { ...it, yaw: f } : it;
      const tw = it.uid !== undefined ? this.tweens?.get(it.uid) : undefined;
      if (tw) {
        const t = Math.min(1, (now - tw.t0) / tw.dur);
        if (t >= 1) this.tweens.delete(it.uid);
        else {
          const e = t * t * (3 - 2 * t);
          const x = tw.fx + (it.x - tw.fx) * e;
          const z = tw.fz + (it.z - tw.fz) * e;
          // Change appearance at the shore. The boat glides at sea level while the
          // walker follows the relief on the land half of the step.
          if (tw.prev.embarked !== it.embarked && t < 0.5) o = { ...tw.prev, id: it.id, yaw: f };
          const y = o.embarked ? o.y : o.ground && this.world ? Math.max(SEA, standHeight(this.world, x, -z, o.foot)) : tw.prev.y + (it.y - tw.prev.y) * e;
          o = { ...o, x, z, y: y + (o.ground ? Math.abs(Math.sin(t * Math.PI * 3)) * 0.012 : 0) };
        }
      }
      out.push(o);
    }
    return out;
  }

  // --- frames -----------------------------------------------------------------------------------

  /** MapView's draw: the next frame will render (the loop below draws). */
  draw() {
    this.dirty = true;
  }

  /** Draws at once, not at the next frame (a turn of the view: map.js turnBy). */
  drawNow() {
    if (this.lost || !this.compiled) return;
    this.lastFrame = performance.now();
    this.dirty = false;
    this.render(this.cfg.animate && !this.view.reduceMotion() ? (this.lastFrame - this.t0) / 1000 : this.time);
    this.renderedAt = null;
    this.rebuilt = false;
  }

  loop() {
    if (!this.running) return;
    this.raf = requestAnimationFrame(() => this.loop());
    if (this.lost || !this.compiled) return;
    // Leave the last map frame behind the battle overlay. Rendering water and wind
    // underneath it can take longer than the hit-stop, especially on integrated GPUs.
    // Do not feed the time under the overlay to automatic quality when play resumes.
    if (document.body.classList.contains("battle-open")) {
      this.renderedAt = null;
      return;
    }
    if (this.hudDirty && !this.dirty && this.cam) drawHud(this, this.cam);
    // Software GL can still be drawing the previous frame when the browser
    // calls back. Poll without blocking, keeping changes for the next frame.
    if (this.frameFence) {
      const gl = this.gl;
      if (gl.clientWaitSync(this.frameFence, 0, 0) === gl.TIMEOUT_EXPIRED) return;
      gl.deleteSync(this.frameFence);
      this.frameFence = null;
    }
    const now = performance.now();
    if (this.renderedAt !== null) {
      const gap = now - this.renderedAt;
      this.renderedAt = null;
      // Long gaps stay out of the quality ladder. On software GL several
      // seconds per frame is normal, so still pace the wind and water.
      if (this.software && !document.hidden && gap >= 1000) this.costMs = Math.min(10000, gap);
      if (gap < 1000) {
        this.costMs = this.frameCost(gap);
        this.tuneQuality(this.costMs);
      }
    }
    const target = this.view.cam.ts;
    if (Math.abs(this.ts - target) > 0.05) {
      this.ts = this.view.reduceMotion() ? target : lerp(this.ts, target, 0.25);
      this.dirty = true;
    } else this.ts = target;
    const top = this.view.overlay?.city ? 1 : 0;
    if (Math.abs(this.top - top) > 0.002) {
      this.top = this.view.reduceMotion() ? top : lerp(this.top, top, 0.2);
      this.dirty = true;
    } else this.top = top;
    const animate = this.cfg.animate && !this.view.reduceMotion();
    if (this.tweens?.size) {
      this.setUnits(this.tweened(performance.now()));
      this.dirty = true;
    }
    if (!this.dirty && !animate) return;
    // Animation at ~30 frames per second is enough for wind and water. A GPU slower than that (a
    // laptop's integrated one: 30-100 ms a frame) animates at most every other frame's worth of
    // its time, so a map at rest leaves it half free and a pan or a click gets its frame at once.
    if (!this.dirty && now - (this.lastFrame ?? 0) < Math.max(32, 2 * this.costMs)) return;
    this.lastFrame = now;
    this.dirty = false;
    try {
      const frames = this.frames;
      this.render(animate ? (now - this.t0) / 1000 : this.time);
      // A full rebuild or a wait for sprites says nothing of what a frame costs.
      this.renderedAt = this.rebuilt || this.frames === frames ? null : now;
      this.rebuilt = false;
    } catch (e) {
      console.error("r3d frame:", e);
    }
  }

  /** What the frame drawn `gap` ms before this loop cost (ms): its CPU time or, larger on a slow
   *  GPU, the GPU's time for it (the pipeline's timer query; WebGL calls return before the GPU
   *  has done them, so the CPU time alone never sees a slow GPU). Without timer queries, the gap
   *  itself: a browser whose GPU is behind calls the loop back late. */
  frameCost(gap) {
    return Math.max(this.frameMs.at(-1) ?? 0, this.pipeline.gpuFrameMs ?? gap);
  }

  /** The frame's uniforms and light, for camera `cam`. */
  frameState(cam, time) {
    const cfg = this.cfg;
    const L = this.light();
    const sunDir = vnorm(L.sunDir);
    const sun = L.sun[0].map((c) => c * L.sun[1]);
    const sky = L.sky[0].map((c) => c * L.sky[1]);
    const ground = L.ground[0].map((c) => c * L.ground[1]);
    const plain = cfg.stylize <= 0;
    // The sun's shadow frustum: the ground in view (plus a margin for what casts into it),
    // seen along the sun, snapped to whole shadow texels so panning does not make it crawl.
    const r = this.visibleRect(cam);
    const cx = (r.x0 + r.x1) / 2, cy = (r.y0 + r.y1) / 2;
    const center = [cx, 0, -cy];
    const lv = lookAt([center[0] + sunDir[0] * 20, sunDir[1] * 20, center[2] + sunDir[2] * 20], center, [0, 1, 0]);
    let lx0 = Infinity, lx1 = -Infinity, ly0 = Infinity, ly1 = -Infinity, lz0 = Infinity, lz1 = -Infinity;
    for (const X of [r.x0 - 1.5, r.x1 + 1.5]) {
      for (const Y of [r.y0 - 1.5, r.y1 + 1.5]) {
        for (const h of [-0.5, 1.6]) {
          const p = xform4(lv, X, h, -Y, 1);
          lx0 = Math.min(lx0, p[0]);
          lx1 = Math.max(lx1, p[0]);
          ly0 = Math.min(ly0, p[1]);
          ly1 = Math.max(ly1, p[1]);
          lz0 = Math.min(lz0, p[2]);
          lz1 = Math.max(lz1, p[2]);
        }
      }
    }
    const size = Math.max(lx1 - lx0, ly1 - ly0);
    const texel = size / 2048;
    const sx = Math.floor((lx0 + lx1) / 2 / texel) * texel, sy = Math.floor((ly0 + ly1) / 2 / texel) * texel;
    const lp = ortho(sx - size / 2, sx + size / 2, sy - size / 2, sy + size / 2, -lz1 - 5, -lz0 + 5);
    const lightViewProj = mul(lp, lv);
    const U = {
      uViewProj: cam.viewProj,
      uView: cam.view,
      uEye: cam.eye,
      uTime: time,
      uSunDir: sunDir,
      uSunColor: plain ? [2.3, 2.25, 2.1] : sun,
      uSkyColor: plain ? [0.42, 0.45, 0.5] : sky,
      uGroundColor: plain ? [0.3, 0.3, 0.3] : ground,
      uHazeColor: L.haze,
      uShadowTint: L.shadowTint,
      uWrapLight: cfg.wrapLight,
      uRim: cfg.rim,
      uPaint: cfg.paint,
      uHaze: cfg.haze,
      uHazeRange: [cam.dist * 1.02, cam.dist * 1.9],
      uMist: cfg.mist,
      uFogWar: cfg.fogWar,
      uStylize: cfg.stylize,
      uClouds: cfg.clouds,
      uTerrainShadow: cfg.terrainShadow ?? 1,
      uDabs: cfg.dabs ?? 1,
      uBrush: cfg.brush ?? 1,
      uCaustics: cfg.caustics ?? 1,
      uShadowMat: lightViewProj,
      uShadowTexel: [1 / 2048, 1 / 2048],
      uWind: cfg.wind,
      uEmissive: cfg.emissive,
      uPx: this.ts,
      ...cloudUniforms(L.exposure),
    };
    return { uniforms: U, lightViewProj, tan: cam.tan, invView: cam.invView, exposure: L.exposure, background: U.uCloudMid, scale: cfg.renderScale };
  }

  /** The map rect the camera sees (map units; x unwrapped around the camera). */
  visibleRect(cam) {
    let x0 = Infinity, x1 = -Infinity, y0 = Infinity, y1 = -Infinity;
    for (const [sx, sy] of [[0, 0], [cam.vw, 0], [0, cam.vh], [cam.vw, cam.vh]]) {
      for (const h of [-0.2, 0.6]) {
        const [X, Z] = this.planeHit(cam, sx, sy, h);
        x0 = Math.min(x0, X);
        x1 = Math.max(x1, X);
        y0 = Math.min(y0, -Z);
        y1 = Math.max(y1, -Z);
      }
    }
    return { x0, x1, y0, y1 };
  }

  render(time) {
    const gl = this.gl;
    const v = this.view;
    if (!this.sync()) {
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.clearColor(0.05, 0.045, 0.04, 1);
      gl.clear(gl.COLOR_BUFFER_BIT);
      v.ctx.setTransform(1, 0, 0, 1, 0, 0);
      v.ctx.clearRect(0, 0, v.canvas.width, v.canvas.height);
      return;
    }
    const t0 = performance.now();
    if (this.frames && !this.rebuilt && this.waitForArt?.(t0)) {
      this.dirty = true;
      return;
    }
    this.time = time;
    const cw = Math.max(1, Math.round(v.vw * v.dpr)), ch = Math.max(1, Math.round(v.vh * v.dpr));
    if (this.canvas.width !== cw || this.canvas.height !== ch) {
      this.canvas.width = cw;
      this.canvas.height = ch;
    }
    // The quality ladder lowers the water's reflections and the render scale when frames are slow.
    const qc = this.qualityCfg();
    const scale = qc.renderScale;
    this.pipeline.resize(Math.max(1, Math.round(cw * scale)), Math.max(1, Math.round(ch * scale)));
    const cam = this.camera();
    const fr = this.frameState(cam, time);
    fr.scale = v.dpr * scale;
    const rect = this.visibleRect(cam);
    const map = v.map;
    const copies = [];
    if (map.wrap_x) {
      for (let k = Math.floor((rect.x0 - 2) / map.w); k <= Math.floor((rect.x1 + 2) / map.w); k++) copies.push(k * map.w);
    } else copies.push(0);
    this.scene.setView(rect, copies, this.ts < 48, this.ts, cam.viewProj);
    // (Turned or cut anew: every chunk of ground in view now, not a few a frame with holes between.)
    if (this.rebuilt) this.scene.budget.n = Infinity;
    // The Sea layer's frame: on or off, the zoom, the sea outlined (hovered, or its panel open).
    this.sea.frame = { layer: v.layer === "sea" && !v.overlay.city, ts: this.ts, focus: v.seaHover ?? v.seaPanel ?? null, pitch: cam.pitch, rect };
    Object.assign(this.scene.overlayOpts, this.gridOpts());
    this.beforeFrame(cam, fr);
    this.pipeline.measure = !!this.measuring;
    this.pipeline.render(fr, this.scene, qc, cw, ch);
    // Ground still to be built (after a zoom out or a jump): another frame, also with animation off.
    if (this.scene.budget.short) this.dirty = true;
    if (this.software) {
      if (this.frameFence) gl.deleteSync(this.frameFence);
      this.frameFence = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
    }
    if (!this.frames) {
      this.canvas.style.opacity = "1";
      performance.mark("r3d:first-frame");
    }
    this.cam = cam;
    drawHud(this, cam);
    const ms = performance.now() - t0;
    this.frameMs.push(ms);
    if (this.frameMs.length > 120) this.frameMs.shift();
    this.frames = (this.frames ?? 0) + 1;
    if (this.frames <= 3 || (this.frames <= 400 && this.frames % 20 === 0)) performance.measure(`frame:${this.frames}`, { start: t0, detail: { pending: this.sprites?.atlas.pending ?? 0, layers: this.sprites?.atlas.next ?? 0, chunks: this.scene.terrain.chunks.size, budget: this.scene.budget.n } });
  }

  /** The config with the quality ladder applied: at level 1 the water's screen-space reflections
   *  go (it keeps mirroring the sky and its clouds), at level 2 the render scale drops to 0.75 as well, at
   *  level 3 to 0.5 (a laptop's integrated GPU: the frame's cost is nearly all per pixel). */
  qualityCfg() {
    if (this.autoLevel <= 0) return this.cfg;
    return {
      ...this.cfg,
      renderScale: this.cfg.renderScale * [1, 1, 0.75, 0.5][Math.min(3, this.autoLevel)],
      reflections: 0,
    };
  }

  /** Steps the quality ladder from the measured frame time (hysteresis: several sustained slow or
   *  fast frames before a change, so a single hitch does not flip it; only the loop measures, so a
   *  lab render never changes it). A level that is slow again within seconds of a step up to it
   *  is not tried again (autoFloor): the map does not flicker between two resolutions. The first
   *  time the ladder reaches its last level, "ffh:r3d-slow" tells the page (main.js: the hint to
   *  pick a faster GPU). */
  tuneQuality(ms) {
    if (!(this.cfg.autoQuality ?? 1)) {
      this.autoLevel = 0;
      return;
    }
    if (ms > 42) {
      this.slowN++;
      this.fastN = 0;
    } else if (ms < 24) {
      this.fastN++;
      this.slowN = 0;
    } else {
      this.slowN = 0;
      this.fastN = 0;
    }
    if (this.slowN >= 6 && this.autoLevel < 3) {
      if (performance.now() - this.raisedAt < 5000) this.autoFloor = this.autoLevel + 1;
      this.autoLevel++;
      this.slowN = 0;
      if (this.autoLevel === 3 && !this.slowSaid) {
        this.slowSaid = true;
        window.dispatchEvent(new CustomEvent("ffh:r3d-slow", { detail: { gpu: this.glName, ms: Math.round(ms) } }));
      }
    } else if (this.fastN >= 24 && this.autoLevel > this.autoFloor) {
      this.autoLevel--;
      this.fastN = 0;
      this.raisedAt = performance.now();
    }
  }

  // --- the tuning panel -------------------------------------------------------------------------

  addPanelButton() {
    const b = document.createElement("button");
    b.textContent = this.panelLabel();
    b.title = "The 3D renderer's look: presets and every stage of the painterly pipeline";
    b.className = "r3d-btn";
    Object.assign(b.style, { position: "absolute", left: "10px", top: "10px", zIndex: 5, padding: "2px 8px" });
    b.addEventListener("click", () => this.togglePanel());
    this.view.wrap.append(b);
    this.panelBtn = b;
  }

  togglePanel() {
    if (this.panel) {
      this.panel.remove();
      this.panel = null;
      return;
    }
    const p = document.createElement("div");
    p.className = "r3d-panel";
    Object.assign(p.style, { position: "absolute", left: "10px", top: "40px", zIndex: 6, background: "rgba(14,16,24,0.92)", color: "#e8e0cc", padding: "8px 10px", font: "12px system-ui, sans-serif", maxHeight: "70%", overflowY: "auto", border: "1px solid #6a5a3a", borderRadius: "4px", width: "250px" });
    const row = (label, el) => {
      const r = document.createElement("label");
      Object.assign(r.style, { display: "flex", justifyContent: "space-between", alignItems: "center", gap: "6px", margin: "2px 0", whiteSpace: "pre" });
      r.append(label, el);
      p.append(r);
    };
    const presets = document.createElement("div");
    for (const name of this.presetNames()) {
      const b = document.createElement("button");
      b.textContent = name;
      b.style.marginRight = "4px";
      b.addEventListener("click", () => {
        this.setConfig(this.withPreset(name));
        this.togglePanel();
        this.togglePanel();
      });
      presets.append(b);
    }
    p.append(presets);
    const light = document.createElement("select");
    for (const k of Object.keys(LIGHTING)) light.append(new Option(k, k, false, this.cfg.lighting === k));
    light.addEventListener("change", () => this.setConfig({ ...this.cfg, lighting: light.value }));
    if (this.offersLight()) row("Light", light);
    for (const [key, label, kind, min, max, step] of this.panelRows()) {
      const el = document.createElement("input");
      if (kind === "bool") {
        el.type = "checkbox";
        el.checked = !!this.cfg[key];
        el.addEventListener("change", () => this.setConfig({ ...this.cfg, [key]: el.checked }));
      } else {
        el.type = "range";
        Object.assign(el, { min, max, step, value: this.cfg[key] });
        el.style.width = "90px";
        el.addEventListener("input", () => this.setConfig({ ...this.cfg, [key]: Number(el.value) }));
      }
      row(label, el);
    }
    const stats = document.createElement("pre");
    stats.style.margin = "6px 0 0";
    p.append(stats);
    const tick = () => {
      if (!this.panel) return;
      stats.textContent = this.statsText();
      setTimeout(tick, 1000);
    };
    this.view.wrap.append(p);
    this.panel = p;
    tick();
  }

  setConfig(cfg) {
    const relight = cfg.lighting !== this.cfg.lighting;
    this.cfg = cfg;
    this.saveCfg(cfg);
    if (relight) this.viewSeen = null;
    this.overlaySeen = "";
    this.dirty = true;
  }

  statsText() {
    const f = this.frameMs;
    const avg = f.length ? f.reduce((a, b) => a + b, 0) / f.length : 0;
    const gpu = Object.entries(this.pipeline.stats.ms).map(([k, s]) => `${k} ${(s.sum / Math.max(1, s.n)).toFixed(2)}`).join("\n");
    const q = this.autoLevel > 0 ? `  quality -${this.autoLevel}` : "";
    return `cpu ${avg.toFixed(1)} ms/frame${q}\nprops ${this.staticCount ?? 0} + units ${this.unitCount ?? 0}\n${gpu}`;
  }
}

/** The plots whose terrain-shaping layers differ between two maps of the same size. */
function changedPlots(a, b) {
  const out = [];
  for (let i = 0; i < a.vis.length; i++) {
    if (a.vis[i] !== b.vis[i] || a.plot_type[i] !== b.plot_type[i] || a.terrain[i] !== b.terrain[i] || a.feature[i] !== b.feature[i] || a.river[i] !== b.river[i] || a.improvement[i] !== b.improvement[i] || a.route[i] !== b.route[i] || a.owner[i] !== b.owner[i] || a.city[i] !== b.city[i] || a.bonus[i] !== b.bonus[i] || a.mana_on?.[i] !== b.mana_on?.[i]) out.push(i);
  }
  return out;
}

/** A path across a wrapping map's seam (or a cut map's edge), kept continuous (each node next to the one before). */
function unwrapPath(path, world) {
  const cut = world?.map?.cut_y;
  if (!path || (!world?.wrapX && !cut)) return path;
  const out = [path[0]];
  for (let k = 1; k < path.length; k++) {
    const prev = out[k - 1];
    let [x, y] = path[k];
    if (world.wrapX) x += Math.round((prev[0] - x) / world.w) * world.w;
    if (cut) y += Math.round((prev[1] - y) / world.h) * world.h;
    out.push([x, y]);
  }
  return out;
}

export { tname, me };
