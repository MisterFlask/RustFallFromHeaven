#!/usr/bin/env node
// The smoke test of the static site (docs/WEB.md; what tools/web-site.sh builds): serves the site
// with a tiny static server below a path, as GitHub Pages does (`/RustFallFromHeaven/`), opens
// it in headless Chromium (Playwright) and plays: the engine loads (WebAssembly in a worker; by
// default the server sends no isolation headers, so the service worker coi-sw.js has to make the
// page cross-origin isolated, with one reload), a new game starts from the new-game screen (tiny
// map, fixed seed), the default map starts (the HD-2D one, or in software the flat map in its place), the
// classic interface draws on the flat map, a few turns end through the end-turn gate with
// the popups answered, the game is saved, the page is reloaded on the HD-2D map forced on software
// WebGL2 (`?renderer=hd2d&force3d=1`, its frame loop idle and its resolution halved; a fresh
// engine: the save comes back from IndexedDB, in the database the site's web/site.js names) and
// the save loaded, the HD-2D map draws it (its sprites load from relative URLs, a frame is not
// blank), and one more turn ends. Fails on any page error, console error, failed request or HTTP
// error; screenshots go to --out.
//
//   node tools/web-site-smoke.mjs --site DIR [--port N] [--base /path/] [--isolated] [--no-sw]
//        [--turns 3] [--seed 5] [--map Fractal|Erebus|ErebusTerra|Marches] [--out DIR] [--headed]
//
//   --map NAME    Fractal (default), Erebus, ErebusTerra or Marches; exercises generation, turns and save/reload
//   --site DIR    the site (tools/web-site.sh DIR)
//   --port N      the static server's port (default: a free one)
//   --base PATH   the path the site is served below (default /RustFallFromHeaven/)
//   --isolated    the server sends COOP/COEP itself (the page is isolated without the service worker)
//   --no-sw       a browser without service workers (navigator.serviceWorker removed): the page
//                 runs without isolation (the fallback: the advisor answers every blocking
//                 decision)
//   --serve       only serve the site (prints the URL) until interrupted; no browser
//
// The browser: the `playwright` package, resolved normally, then in node's global modules and
// $NODE_PATH (as tools/web-smoke.mjs does). Without it the test fails (exit 1): CI installs it.
// Exit 2 on bad arguments.

import http from "node:http";
import { createRequire } from "node:module";
import fs from "node:fs";
import path from "node:path";
import { ROOT, parseArgs, until, chromiumLaunch } from "./web-lib.mjs";

/** The Tiny map of each procedural map type other than Fractal (width, height, and whether it
 *  wraps east-west and north-south). */
const TINY_MAPS = {
  Erebus: { w: 36, h: 36, wrap_x: false, wrap_y: false },
  ErebusTerra: { w: 76, h: 36, wrap_x: false, wrap_y: false },
  Marches: { w: 48, h: 32, wrap_x: true, wrap_y: false },
};

let args;
try {
  args = parseArgs(process.argv.slice(2), { site: "v", port: "v", base: "v", isolated: "flag", "no-sw": "flag", turns: "v", seed: "v", map: "v", out: "v", headed: "flag", serve: "flag" });
  if (args.map && !Object.keys(TINY_MAPS).concat("Fractal").includes(args.map)) throw new Error("--map must be Fractal, Erebus, ErebusTerra or Marches");
  if (!args.site) throw new Error("--site DIR is required");
  for (const k of ["port", "turns", "seed"]) if (args[k] !== undefined && !/^\d+$/.test(args[k])) throw new Error(`--${k} needs a number, not ${args[k]}`);
  if (args.base !== undefined && !/^\/([^?#]*\/)?$/.test(args.base)) throw new Error(`--base needs a path that starts and ends with "/", not ${args.base}`);
} catch (e) {
  console.error(`web-site-smoke: ${e.message}`);
  console.error("usage: node tools/web-site-smoke.mjs --site DIR [--port N] [--base /path/] [--isolated] [--no-sw] [--turns 3] [--seed 5] [--map Fractal|Erebus|ErebusTerra|Marches] [--out DIR] [--headed] [--serve]");
  process.exit(2);
}
const SITE = path.resolve(args.site);
const BASE = args.base ?? "/RustFallFromHeaven/";
const PORT = Number(args.port ?? 0);
/** The site's saves database (web/site.js `SAVES_DB`, tools/web-site.sh --saves), or null when
 *  the site has no web/site.js (reported as a problem in main). */
function sitesSavesDb() {
  try {
    return /^export const SAVES_DB = "([^"]+)";$/m.exec(fs.readFileSync(path.join(SITE, "web", "site.js"), "utf8"))?.[1] ?? null;
  } catch {
    return null;
  }
}
const SAVES_DB = sitesSavesDb();
const TURNS = Number(args.turns ?? 3);
const SEED = Number(args.seed ?? 5);
const OUT = path.resolve(args.out ?? path.join(ROOT, "target", "web-site-smoke"));
const VIEW = { width: 1280, height: 800 };
/** The page should end up cross-origin isolated: by the server's headers or by the service worker. */
const WANT_ISOLATED = !!args.isolated || !args["no-sw"];

// ------------------------------------------------------------------------------------------
// The static server: GitHub Pages' behaviour that matters here (files below a path, a directory
// is its index.html, `/base` redirects to `/base/`, .gz files as application/gzip with no
// Content-Encoding, no isolation headers).

const TYPES = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json; charset=utf-8",
  ".txt": "text/plain; charset=utf-8",
  ".wasm": "application/wasm",
  ".gz": "application/gzip",
  ".png": "image/png",
  ".webp": "image/webp",
  ".jpg": "image/jpeg",
  ".woff2": "font/woff2",
  ".svg": "image/svg+xml",
  ".ico": "image/x-icon",
};

/** Serves `dir` below `base` on 127.0.0.1:`port`; resolves with `{url, close(), served}`. */
function serveSite({ dir, base = "/", port = 0, isolated = false }) {
  const served = { files: 0, missing: [] };
  const server = http.createServer((req, res) => {
    const head = (status, headers = {}) => {
      if (isolated) {
        headers["Cross-Origin-Opener-Policy"] = "same-origin";
        headers["Cross-Origin-Embedder-Policy"] = "require-corp";
        headers["Cross-Origin-Resource-Policy"] = "same-origin";
      }
      res.writeHead(status, headers);
    };
    const notFound = (what) => {
      served.missing.push(what);
      head(404, { "Content-Type": "text/plain; charset=utf-8" });
      res.end(req.method === "HEAD" ? undefined : `404: ${what}\n`);
    };
    if (req.method !== "GET" && req.method !== "HEAD") {
      head(405, { Allow: "GET, HEAD", "Content-Type": "text/plain; charset=utf-8" });
      return res.end("405\n");
    }
    let pathname;
    try {
      pathname = decodeURIComponent(new URL(req.url, "http://localhost").pathname);
    } catch {
      head(400, { "Content-Type": "text/plain; charset=utf-8" });
      return res.end("400\n");
    }
    if (pathname === base.slice(0, -1) && base !== "/") {
      head(301, { Location: base });
      return res.end();
    }
    if (!pathname.startsWith(base)) return notFound(pathname);
    let rel = pathname.slice(base.length);
    if (rel === "" || rel.endsWith("/")) rel += "index.html";
    const file = path.resolve(dir, rel);
    const inside = path.relative(dir, file);
    if (inside.startsWith("..") || path.isAbsolute(inside) || rel.includes("\0")) return notFound(pathname);
    let st;
    try {
      st = fs.statSync(file);
    } catch {
      return notFound(pathname);
    }
    if (st.isDirectory()) {
      head(301, { Location: `${pathname}/` });
      return res.end();
    }
    if (!st.isFile()) return notFound(pathname);
    served.files++;
    head(200, { "Content-Type": TYPES[path.extname(file).toLowerCase()] ?? "application/octet-stream", "Content-Length": st.size, "Cache-Control": "no-cache" });
    if (req.method === "HEAD") return res.end();
    fs.createReadStream(file).pipe(res);
  });
  return new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(port, "127.0.0.1", () => {
      const { port: p } = server.address();
      resolve({
        url: `http://127.0.0.1:${p}${base}`,
        served,
        close: () =>
          new Promise((r) => {
            server.closeAllConnections?.();
            server.close(() => r());
          }),
      });
    });
  });
}

// ------------------------------------------------------------------------------------------
// The browser.

async function loadPlaywright() {
  try {
    return await import("playwright");
  } catch {
    /* not installed locally */
  }
  const require = createRequire(import.meta.url);
  const roots = [path.join(path.dirname(process.execPath), "..", "lib", "node_modules"), ...(process.env.NODE_PATH ?? "").split(path.delimiter).filter(Boolean)];
  for (const r of roots) {
    try {
      return require(require.resolve("playwright", { paths: [r] }));
    } catch {
      /* next */
    }
  }
  return null;
}

const problems = [];
const steps = [];
let page = null;
let shotN = 0;

async function shot(name) {
  const file = path.join(OUT, `${String(++shotN).padStart(2, "0")}-${name}.png`);
  await page.screenshot({ path: file });
  steps.push(`screenshot ${path.relative(process.cwd(), file)}`);
}

/** Evaluates `expr` in the page; null while the page navigates (the isolation reload). */
async function ev(expr) {
  try {
    return await page.evaluate(expr);
  } catch (e) {
    if (/Execution context was destroyed|Cannot find context|navigat|Target page, context or browser has been closed/i.test(String(e?.message))) return null;
    throw e;
  }
}
const until2 = (expr, what, ms = 30000) => until(() => (pageError(), ev(expr)), what, ms, 100);
const S = (expr) => ev(`(() => { const S = window.ffh && window.ffh.S; return ${expr}; })()`);
const modalTitles = async () => (await ev(`[...document.querySelectorAll("#modals .backdrop:not(.under) .modal h2")].map((e) => e.textContent)`)) ?? [];
const dialog = (title, ms = 30000) => until(async () => (await modalTitles()).includes(title), `the dialog ${title}`, ms);

/** Clicks the element `sel` (its centre) with the mouse. */
async function click(sel) {
  const r = await ev(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); if (!e) return null; e.scrollIntoView({block: "nearest"}); const r = e.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2, disabled: !!e.disabled }; })()`);
  if (!r) throw new Error(`no element ${sel}`);
  if (r.disabled) throw new Error(`${sel} is disabled`);
  await page.mouse.click(r.x, r.y);
}

/** Clicks the button of the top dialog whose text is `text`. */
async function clickButton(text) {
  const ok = await ev(`(() => {
    const b = [...document.querySelectorAll("#modals .backdrop:not(.under) .modal-buttons button")].find((b) => b.textContent.trim() === ${JSON.stringify(text)});
    if (!b) return false;
    b.dataset.smoke = "target";
    return true;
  })()`);
  if (!ok) throw new Error(`no button "${text}" in the top dialog`);
  await click(`button[data-smoke="target"]`);
  await ev(`document.querySelector('button[data-smoke="target"]')?.removeAttribute("data-smoke")`);
}

/** The engine's crash, as the status reports it, or null. */
async function crashed() {
  const st = await S(`S && S.status && S.status.phase === "crashed" ? JSON.stringify(S.status.crash ?? S.status) : null`);
  return st ? `the engine crashed: ${st}` : null;
}

/** A page error so far (the waits stop at one instead of timing out). */
function pageError() {
  const e = problems.find((p) => p.startsWith("page error:"));
  if (e) throw new Error(e);
}

/** Loads the page at `url` and waits for the engine and the client (through the isolation reload). */
async function boot(url, what) {
  await page.goto(url);
  const state = await until(async () => {
    pageError();
    const s = await ev(`window.ffhWeb ? window.ffhWeb.state : null`);
    return s === "ready" || s === "failed" ? s : null;
  }, `the engine to load (${what})`, 180000, 200);
  if (state === "failed") {
    const text = await ev(`document.body.innerText.slice(-2000)`);
    throw new Error(`the engine failed to load (${what}): ${text}`);
  }
  await until2("!!(window.ffh && window.ffh.ready)", `the client to boot (${what})`, 60000);
  return ev(`({ isolated: globalThis.crossOriginIsolated === true, web: window.ffhWeb.isolated, sw: !!(navigator.serviceWorker && navigator.serviceWorker.controller), build: window.ffhWeb.build })`);
}

async function waitHuman(what, ms = 120000) {
  await until(async () => {
    pageError();
    const c = await crashed();
    if (c) throw new Error(c);
    return S(`!!S && !!S.status && S.status.phase === "human" && !!S.view && S.view.turn === S.status.turn`);
  }, what, ms, 100);
  await new Promise((r) => setTimeout(r, 250));
}

/** Answers what the turn start shows: the deferred popups (first enabled choice) and the
 *  blocking decision (keep / first option); done once no dialog shows twice in a row. */
async function answerPopups() {
  let calm = 0;
  for (let k = 0; k < 40; k++) {
    await new Promise((r) => setTimeout(r, 300));
    // A battle fought at the turn's start opens the battle screens (engagement combat): watched,
    // then its report, each closed with Escape; the popups wait for them.
    if (await ev(`!!document.getElementById("battle") || !!window.ffh?.battlesPending?.()`)) {
      calm = 0;
      if (await ev(`!!document.getElementById("battle") && !!window.ffh?.battle?.screen && window.ffh.battle.screen !== "plan"`)) {
        await page.keyboard.press("Escape");
        if (true && !(await ev(`!!document.getElementById("battle")`))) steps.push("closed a battle's screens");
      }
      continue;
    }
    const titles = await modalTitles();
    if (!titles.length) {
      if (++calm >= 2) return;
      continue;
    }
    calm = 0;
    const top = "#modals .backdrop:not(.under)";
    const has = (sel) => ev(`!!document.querySelector(${JSON.stringify(`${top} ${sel}`)})`);
    if (await has(".modal.decision")) await click(`${top} .modal.decision button.option:not([disabled])`);
    else if (await has("button.tech.can-now[data-tech]")) await click(`${top} button.tech.can-now[data-tech]`);
    else if (await has("button.build[data-order]:not([disabled])")) await click(`${top} button.build[data-order]:not([disabled])`);
    else if (await has("button.option:not([disabled])")) await click(`${top} button.option:not([disabled])`);
    else await page.keyboard.press("Escape");
    steps.push(`answered "${titles.at(-1)}"`);
  }
}

/** Ends `n` turns with the End turn button (the gate when units wait: end anyway). */
async function endTurns(n) {
  for (let k = 0; k < n; k++) {
    const turn = await S("S.status.turn");
    const t0 = Date.now();
    await click("#end-turn");
    await new Promise((r) => setTimeout(r, 400));
    if ((await modalTitles()).includes("End the turn?")) await click("#modals .modal-buttons button:not(.primary):last-child");
    await until(async () => {
      const c = await crashed();
      if (c) throw new Error(c);
      return S(`!!S.status && (S.status.turn > ${turn} || S.status.phase === "decision")`);
    }, `turn ${turn + 1}`, 180000, 100);
    await waitHuman(`turn ${turn + 1}`);
    await answerPopups();
    steps.push(`ended turn ${turn} (${((Date.now() - t0) / 1000).toFixed(1)} s)`);
  }
}

/** The title screen (no game): its menu, then `id`'s button. */
async function fromTitle(id, ms = 60000) {
  await until(() => ev(`!document.getElementById("title-screen").hidden && !!document.getElementById(${JSON.stringify(id)})`), "the title screen", ms);
  await click(`#${id}`);
}

async function newGame() {
  await fromTitle("title-new");
  await dialog("New game", 60000);
  await shot("new-game");
  await ev(`(() => {
    const set = (id, v) => { const e = document.getElementById(id); e.value = v; e.dispatchEvent(new Event("change")); };
    set("ng-map_script", "${args.map ?? "Fractal"}"); set("ng-world", "WORLDSIZE_TINY"); set("ng-seed", "${SEED}"); set("ng-opponents", "2");
  })()`);
  const t0 = Date.now();
  await clickButton("Start");
  await waitHuman("the first turn", 180000);
  const want = TINY_MAPS[args.map];
  if (want) {
    const map = await S("S.map");
    if (map.w !== want.w || map.h !== want.h || !!map.wrap_x !== want.wrap_x || !!map.wrap_y !== want.wrap_y) throw new Error(`expected a ${want.w}x${want.h} ${args.map} map with wrap ${want.wrap_x}/${want.wrap_y}, got ${map.w}x${map.h}, wrap ${map.wrap_x}/${map.wrap_y}`);
  }
  steps.push(`new game (${args.map ?? "Fractal"}, tiny, seed ${SEED}, 2 opponents): turn ${await S("S.status.turn")} in ${((Date.now() - t0) / 1000).toFixed(1)} s`);
  await answerPopups();
}

/** The classic interface on the flat map (the sprite-less debug renderer that wears it): the art
 *  loaded (its bundle, relative to the page), the interface uses its bitmap type and frames, the
 *  map around the player's units is not blank. */
async function classicInterface() {
  await until2("!!(window.ffh.look.art || window.ffh.look.error)", "the art to load", 60000);
  const err = await ev("window.ffh.look.error ? String(window.ffh.look.error.message || window.ffh.look.error) : null");
  if (err) throw new Error(`the art did not load: ${err}`);
  if ((await ev("window.ffh.mapView.renderer()")) !== "flat") throw new Error("the map is not the flat one");
  if (!(await ev(`document.documentElement.classList.contains("art") && !!document.querySelector("#btn-techs .ui-ptext")`))) throw new Error("the interface has no bitmap type");
  // The view on the player's units first: after the in-page switch of renderer the camera is where
  // the other map left it, and a start on the coast leaves only sea and unexplored plots mid-view.
  await ev(`(() => {
    const { S, mapView: mv } = window.ffh;
    const u = S.view?.units.find((x) => x.owner === S.status?.player) ?? S.view?.units[0];
    if (u) mv.centerOn(u.x, u.y, { animate: false });
    mv.draw();
  })()`);
  const colours = await ev(`(() => {
    const c = window.ffh.mapView.canvas;
    const g = c.getContext("2d", { willReadFrequently: true });
    const w = Math.min(240, c.width >> 1), h = Math.min(240, c.height >> 1);
    const d = g.getImageData((c.width - w) >> 1, (c.height - h) >> 1, w, h).data;
    const seen = new Set();
    for (let i = 0; i < d.length; i += 4) seen.add((d[i] << 16) | (d[i + 1] << 8) | d[i + 2]);
    return seen.size;
  })()`);
  if (colours < 8) throw new Error(`the flat map is nearly blank (${colours} colours in the middle of the view)`);
  await shot("flat-map");
  steps.push(`flat map, classic interface: ${colours} colours mid-view`);
}

/** Saves the game as `smoke` and waits until the engine has written it to IndexedDB. */
async function save() {
  await click("#btn-save");
  await dialog("Save the game");
  await ev(`document.getElementById("save-name").select()`);
  await page.keyboard.type("smoke");
  await page.keyboard.press("Enter");
  await until2(`[...document.querySelectorAll("#toasts .toast")].some((t) => t.textContent.startsWith("Saved"))`, "the saved toast");
  const turn = await S("S.status.turn");
  await ev("window.ffhWeb.flush()");
  // The engine's IndexedDB (the site's saves database, store saves, keys: paths under /saves).
  const keys = await ev(`new Promise((resolve, reject) => {
    const open = indexedDB.open(${JSON.stringify(SAVES_DB)});
    open.onerror = () => reject(open.error);
    open.onsuccess = () => {
      const db = open.result;
      if (!db.objectStoreNames.contains("saves")) return (db.close(), resolve([]));
      const rq = db.transaction("saves", "readonly").objectStore("saves").getAllKeys();
      rq.onerror = () => reject(rq.error);
      rq.onsuccess = () => (db.close(), resolve(rq.result.map(String)));
    };
  })`);
  if (!keys.some((k) => /(^|\/)smoke(\.[^/]*)?$/.test(k))) throw new Error(`the save is not in IndexedDB ${SAVES_DB}: ${JSON.stringify(keys)}`);
  steps.push(`saved as smoke at turn ${turn} (${keys.length} files in IndexedDB ${SAVES_DB})`);
  return turn;
}

/** After a reload (a fresh engine, no game): loads `smoke` from the title screen's Load game. */
async function loadSmoke(turn) {
  await fromTitle("title-load");
  const sel = `#modals button.save[data-save$="/smoke"]`;
  await until2(`!!document.querySelector(${JSON.stringify(sel)})`, "the save in the load screen (from IndexedDB)", 30000);
  await shot("load-screen");
  await click(sel);
  await waitHuman("the loaded game");
  const now = await S("S.status.turn");
  if (now !== turn) throw new Error(`the loaded game is at turn ${now}, saved at ${turn}`);
  await answerPopups();
  steps.push(`loaded smoke after a reload: turn ${now}`);
}

/** The HD-2D map's address forced on a software WebGL2 (`force3d=1`: SwiftShader is refused by
 *  default), its frame loop idle and its internal resolution halved, as tools/web-smoke.mjs runs it,
 *  and the quality ladder off (its notice of a slow GPU would cover the page). */
const HD2D_QUERY = `?renderer=hd2d&force3d=1&r3d=${encodeURIComponent(JSON.stringify({ animate: false, renderScale: 0.5, autoQuality: 0 }))}`;

/** The HD-2D map draws the game: its sprites (app/iso/*.png, app/r3d/hd2d/art/*.png, relative URLs
 *  below the site's path) load and a frame is not blank. `t0`: when the page was reloaded. */
async function hd2dRenderer(t0) {
  // (Each look at the page is given 10 s: a page whose main thread is busy does not answer, and
  // the wait would never end.)
  const asked = (expr) => Promise.race([ev(expr), new Promise((r) => setTimeout(() => r(undefined), 10000))]);
  let state;
  try {
    state = await until(async () => {
      pageError();
      return asked(`(() => { const mv = window.ffh.mapView; if (mv.r3dError) return "error"; return !mv.r3dLoading && mv.renderer() === "hd2d" && !!mv.r3d?.cam ? "ok" : null; })()`);
    }, "the HD-2D map (forced on software WebGL2)", 180000, 100);
  } catch (e) {
    // Why: where its start stands (the renderer's performance marks) and what draws WebGL2.
    const where = await asked(`(() => {
      const mv = window.ffh.mapView;
      const gl = document.createElement("canvas").getContext("webgl2");
      const x = gl?.getExtension("WEBGL_debug_renderer_info");
      return JSON.stringify({
        renderer: mv.renderer(), loading: !!mv.r3dLoading, error: mv.r3dError ? String(mv.r3dError.message || mv.r3dError) : null,
        webgl2: gl ? String(x ? gl.getParameter(x.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER)) : "none",
        marks: performance.getEntriesByType("mark").filter((m) => m.name.startsWith("r3d:")).map((m) => m.name.slice(4) + "@" + Math.round(m.startTime)).join(" "),
      });
    })()`).catch((x) => `no answer: ${x.message}`);
    throw new Error(`${e.message}; the page: ${where ?? "does not answer (its main thread is busy)"}`);
  }
  if (state === "error") throw new Error(`the HD-2D map did not start: ${await ev("String(window.ffh.mapView.r3dError.message || window.ffh.mapView.r3dError)")}`);
  const started = (Date.now() - t0) / 1000;
  await until2("window.ffh.mapView.r3d.sprites.atlas.pending === 0", "the HD-2D sprites to load", 60000);
  // The view on the player's units first (a start on the coast leaves sea and clouds mid-view).
  const frame = await ev(`(() => {
    const { S, mapView: mv } = window.ffh;
    const u = S.view?.units.find((x) => x.owner === S.status?.player) ?? S.view?.units[0];
    if (u) mv.centerOn(u.x, u.y, { animate: false });
    const r = mv.r3d;
    r.render(1);
    const gl = r.gl;
    const w = 48, h = 48, x = (r.canvas.width - w) >> 1, y = (r.canvas.height - h) >> 1;
    const px = new Uint8Array(w * h * 4);
    gl.readPixels(x, y, w, h, gl.RGBA, gl.UNSIGNED_BYTE, px);
    const colours = new Set();
    for (let i = 0; i < px.length; i += 4) colours.add((px[i] << 16) | (px[i + 1] << 8) | px[i + 2]);
    const all = [...r.sprites.atlas.entries.values()];
    return { soft: /SwiftShader|software|llvmpipe/i.test(r.glName ?? ""), colours: colours.size, sprites: all.filter((e) => e.ready).length, failed: all.filter((e) => e.failed).length, cards: r.sprites.bufs.units?.n ?? 0 };
  })()`);
  if (frame.failed) throw new Error(`${frame.failed} HD-2D sprites did not load`);
  if (frame.sprites < 4) throw new Error(`the HD-2D map loaded ${frame.sprites} sprites`);
  if (frame.colours < 16) throw new Error(`the HD-2D frame is nearly blank (${frame.colours} colours mid-view)`);
  await shot("renderer-hd2d");
  steps.push(`the HD-2D map (force3d=1, ${frame.soft ? "software" : "GPU"} WebGL2): ready ${started.toFixed(1)} s after the reload, ${frame.sprites} sprites, ${frame.cards} unit cards, a frame of ${frame.colours} colours mid-view`);
}

function describe(info) {
  return `isolated ${info.isolated ? "yes" : "no"}${info.sw ? " (service worker)" : ""}, build ${info.build ?? "?"}`;
}

async function main() {
  if (!fs.existsSync(path.join(SITE, "index.html"))) {
    console.error(`web-site-smoke: no site at ${SITE} (no index.html): build it with tools/web-site.sh ${args.site}`);
    return 1;
  }
  for (const f of ["web/boot.js", "web/engine.js", "web/memfs.js", "web/site.js", "web/ffh.wasm.gz", "web/data.pak.gz", "coi-sw.js"]) {
    if (!fs.existsSync(path.join(SITE, f))) problems.push(`the site has no ${f}`);
  }
  if (fs.existsSync(path.join(SITE, "web", "site.js")) && !SAVES_DB) problems.push("web/site.js does not name the saves database (export const SAVES_DB)");
  const server = await serveSite({ dir: SITE, base: BASE, port: PORT, isolated: !!args.isolated });
  if (args.serve) {
    console.log(`web-site-smoke: serving ${SITE} at ${server.url}${args.isolated ? " (with COOP/COEP)" : ""}; Ctrl-C stops`);
    await new Promise((r) => process.once("SIGINT", r));
    await server.close();
    return 0;
  }
  if (problems.length) {
    for (const p of problems) console.error(`FAIL: ${p}`);
    await server.close();
    return 1;
  }
  const pw = await loadPlaywright();
  if (!pw) {
    console.error("web-site-smoke: the playwright package was not found (npm i playwright, or put its node_modules in NODE_PATH; then npx playwright install chromium)");
    await server.close();
    return 1;
  }
  fs.mkdirSync(OUT, { recursive: true });
  for (const f of fs.readdirSync(OUT)) if (f.endsWith(".png")) fs.rmSync(path.join(OUT, f));
  let browser = null;
  try {
    // Software WebGL by explicit flags (web-lib chromiumLaunch: SwiftShader, the same on every
    // machine). Launched without them on the CI runner (no GPU), the browser did not start the
    // forced HD-2D map below within its 180 s.
    browser = await pw.chromium.launch({ ...chromiumLaunch(false), headless: !args.headed });
    const context = await browser.newContext({ viewport: VIEW });
    // No service workers, as in a browser without them (Playwright's `serviceWorkers: "block"`
    // instead makes register() resolve with undefined, which no browser does).
    if (args["no-sw"]) await context.addInitScript(() => delete Navigator.prototype.serviceWorker);
    page = await context.newPage();
    page.on("console", (m) => m.type() === "error" && problems.push(`console: ${m.text()}`));
    page.on("pageerror", (e) => problems.push(`page error: ${e.message}`));
    // A navigation (the isolation reload, the HD-2D reload) aborts the page's requests: not a failure.
    page.on("requestfailed", (r) => r.failure()?.errorText !== "net::ERR_ABORTED" && problems.push(`request failed: ${r.url()} ${r.failure()?.errorText ?? ""}`));
    page.on("response", (r) => r.status() >= 400 && problems.push(`HTTP ${r.status()}: ${r.url()}`));
    const mode = `${args.isolated ? "COOP/COEP from the server" : "no isolation headers"}, ${args["no-sw"] ? "no service workers" : "service workers allowed"}`;
    console.log(`web-site-smoke: Chromium ${browser.version()}; ${server.url} (${mode}); screenshots in ${OUT}`);
    const t0 = Date.now();

    const info = await boot(server.url, "first visit");
    steps.push(`engine and client ready in ${((Date.now() - t0) / 1000).toFixed(1)} s: ${describe(info)}`);
    if (WANT_ISOLATED && !info.isolated) throw new Error(`the page is not cross-origin isolated (${args.isolated ? "the server sends COOP/COEP" : "the service worker should have made it so"}): ${describe(info)}`);
    if (!WANT_ISOLATED && info.isolated) throw new Error("the page is isolated without service workers or isolation headers");
    if (info.web !== info.isolated) throw new Error(`ffhWeb.isolated is ${info.web}, crossOriginIsolated ${info.isolated}`);
    if (!args.isolated && !args["no-sw"] && !info.sw) throw new Error("no service worker controls the page");
    await until2("!!window.ffhWeb.build", "web/version.txt", 10000);

    await newGame();
    // The plain URL opens the default renderer, the HD-2D map (docs/HD2D.md, look.js) -- or, where
    // WebGL2 renders in software (this headless browser), the flat map standing in for it
    // (`mapView.standIn`: why). Then the flat map chosen in-page (the in-browser engine keeps the
    // game), no longer a stand-in: the classic interface, which the turns below drive.
    await until2(`!window.ffh.mapView.r3dLoading && (window.ffh.mapView.renderer() === "hd2d" || !!window.ffh.mapView.standIn)`, "the default renderer (the HD-2D map, or the flat map standing in for it)", 180000);
    const [dflt, why] = await ev("[window.ffh.mapView.renderer(), window.ffh.mapView.standIn ?? null]");
    if (dflt !== "hd2d" && (dflt !== "flat" || why !== "software-webgl")) throw new Error(`the default map is ${dflt} (standing in: ${why ?? "no"}), not the HD-2D map or, in software, the flat one in its place`);
    steps.push(dflt === "hd2d" ? "the default renderer is the HD-2D map" : "the default renderer is the HD-2D map, here (software WebGL2) the flat map in its place");
    await ev(`window.ffh.setRenderer("flat")`);
    await until2(`window.ffh.mapView.renderer() === "flat" && !window.ffh.mapView.standIn`, "the flat map (chosen, after the default)");
    await classicInterface();
    // Engagement combat's queries reach the in-browser engine as every query does (docs/WEB.md):
    // the battle reports (a list), and a battle log that does not exist is gone.
    const br = await ev(`window.ffh.api.query("battle_reports")`);
    if (!br || !Array.isArray(br.reports)) throw new Error(`battle_reports: ${JSON.stringify(br)}`);
    const gone = await ev(`window.ffh.api.query("battle_log", { report: 1000000 }).then(() => "answered", (e) => e.code)`);
    if (gone !== "gone") throw new Error(`battle_log of no battle: ${gone}`);
    steps.push("the engine answers the engagement queries (battle_reports, battle_log)");
    await endTurns(TURNS);
    const turn = await save();

    const reloaded = Date.now();
    const again = await boot(`${server.url}${HD2D_QUERY}`, "reload on the forced HD-2D map");
    if (WANT_ISOLATED && !again.isolated) throw new Error(`the reloaded page is not cross-origin isolated: ${describe(again)}`);
    steps.push(`reloaded with ?renderer=hd2d&force3d=1: ${describe(again)}`);
    await loadSmoke(turn);
    await hd2dRenderer(reloaded);
    await endTurns(1);
    console.log(`web-site-smoke: ${steps.length} steps in ${((Date.now() - t0) / 1000).toFixed(1)} s; ${server.served.files} files served`);
  } catch (e) {
    problems.push(`step failed: ${e.message}`);
    try {
      await page?.screenshot({ path: path.join(OUT, "failure.png") });
      problems.push(`see ${path.join(OUT, "failure.png")}`);
    } catch {
      /* the browser is gone */
    }
  } finally {
    await browser?.close().catch(() => {});
    await server.close();
  }
  for (const s of steps) console.log(`  ${s}`);
  if (server.served.missing.length) console.log(`  not found: ${[...new Set(server.served.missing)].join(" ")}`);
  if (problems.length) {
    for (const p of problems) console.error(`FAIL: ${p}`);
    // On GitHub Actions the failure is an annotation of the job too, readable without its log.
    if (process.env.GITHUB_ACTIONS) for (const p of problems) console.log(`::error title=web-site-smoke::${p.replace(/%/g, "%25").replace(/\r?\n/g, "%0A")}`);
    return 1;
  }
  console.log("web-site-smoke: ok");
  return 0;
}

process.exit(await main());
