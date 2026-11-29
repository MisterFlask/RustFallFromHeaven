#!/usr/bin/env node
// Screenshots of the Marches map type (docs/MAPGEN.md, "Marches"; CLAUDE.md, "Show UI changes in a
// screenshot"): phone-readable PNGs at deviceScaleFactor 2 on the HD-2D map
// (`?renderer=hd2d&force3d=1`; SwiftShader here unless --gpu, 10-30 s a frame).
//
//   node tools/marches-shots.mjs --bin <built>/ffh-play --out DIR [--seed 5]
//        [--world WORLDSIZE_STANDARD] [--opponents 6] [--assets crates/ffh-play/assets] [--gpu]
//
// Writes, from one `ffh-play serve` with no game:
//   new-game-map-type.png  the New game dialog's World block with Marches selected and its help
//                          (the map-type selector's tooltip, "The map wraps east–west.") shown
//   map-overview.png       the game started from it, debug reveal on, zoomed out to fit the map's width
//   map-homeland.png       zoomed in on the human's start (where its units stand)
//   map-seas.png           the Sea layer (the named seas) on the sea nearest the start, tile 40 px+
//   map-seam.png           centred on the east-west seam (x = 0): the ocean across it and the
//                          nearest land on both sides

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, until, skipped, chromiumLaunch, webglRenderer } from "./web-lib.mjs";

const NAME = "marches-shots";
const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", seed: "value", world: "value", opponents: "value", assets: "value", gpu: "flag" });
if (!args.out) {
  console.error(`usage: node tools/${NAME}.mjs --bin FFH_PLAY --out DIR [--seed N] [--world WORLDSIZE_STANDARD] [--opponents 6] [--gpu]`);
  process.exit(2);
}
const OUT = path.resolve(args.out);
const ASSETS = path.resolve(args.assets ?? path.join(ROOT, "crates", "ffh-play", "assets"));
const SEED = args.seed ?? "5";
const WORLD = args.world ?? "WORLDSIZE_STANDARD";
const OPPONENTS = args.opponents ?? "6";
const VIEW = { width: 1000, height: 640 };

async function loadPlaywright() {
  try {
    return await import("playwright");
  } catch {
    /* not installed locally */
  }
  const require = createRequire(import.meta.url);
  const roots = ["/opt/node22/lib/node_modules", path.join(path.dirname(process.execPath), "..", "lib", "node_modules"), ...(process.env.NODE_PATH ?? "").split(path.delimiter).filter(Boolean)];
  for (const r of roots) {
    try {
      return require(require.resolve("playwright", { paths: [r] }));
    } catch {
      /* next */
    }
  }
  return null;
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** A screenshot of the union of the boxes of the elements `sels` match (the last match of each,
 *  `pad` CSS px around it), inside the window. */
async function crop(page, sels, name, { pad = 8 } = {}) {
  const r = await page.evaluate((sels) => {
    const boxes = sels
      .map((s) => [...document.querySelectorAll(s)].filter((e) => !e.hidden && e.getClientRects().length).pop())
      .filter(Boolean)
      .map((e) => e.getBoundingClientRect());
    if (!boxes.length) return null;
    return {
      x0: Math.min(...boxes.map((b) => b.left)),
      y0: Math.min(...boxes.map((b) => b.top)),
      x1: Math.max(...boxes.map((b) => b.right)),
      y1: Math.max(...boxes.map((b) => b.bottom)),
      w: innerWidth,
      h: innerHeight,
    };
  }, sels);
  if (!r) throw new Error(`${name}: nothing matches ${sels.join(", ")}`);
  const x = Math.max(0, Math.floor(r.x0 - pad));
  const y = Math.max(0, Math.floor(r.y0 - pad));
  const w = Math.min(Math.ceil(r.x1 + pad) - x, r.w - x);
  const h = Math.min(Math.ceil(r.y1 + pad) - y, r.h - y);
  await page.screenshot({ path: path.join(OUT, name), clip: { x, y, width: w, height: h }, timeout: 300000 });
  console.log(`${name}: ${w} x ${h} CSS px`);
}

/** The map at tile size `ts` centred on (x, y), drawn completely (synced, rendered, finished). */
async function frame(page, { ts, x, y, layer }) {
  await page.evaluate(
    async ({ ts, x, y, layer }) => {
      const { mapView: mv } = window.ffh;
      if (layer !== undefined && mv.layer !== layer) {
        const b = document.querySelector(`#mapwrap .layers button[data-layer="${layer}"]`);
        if (b) b.click();
        else window.ffh.setLayer(layer);
      }
      mv.cam = { ...mv.cam, ts };
      mv.r3d.ts = ts;
      mv.centerOn(x, y, { animate: false });
      const r3d = mv.r3d;
      r3d.sync();
      r3d.render(1);
      await r3d.whenReady?.();
      r3d.render(1);
      r3d.gl.readPixels(0, 0, 1, 1, r3d.gl.RGBA, r3d.gl.UNSIGNED_BYTE, new Uint8Array(4));
    },
    { ts, x, y, layer },
  );
  // A few of the page's own frames (labels, cards, the scene's late passes).
  await sleep(args.gpu ? 1500 : 8000);
  console.log(`  frame: layer ${await page.evaluate(() => window.ffh.mapView.layer)}, tile ${ts} px, centre ${x},${y}`);
}

/** Closes popups and toasts over the map. */
async function clearScreen(page) {
  for (let i = 0; i < 6; i++) {
    await page.keyboard.press("Escape");
    await sleep(250);
  }
  await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
}

async function main() {
  const bin = findBin(args.bin);
  const pw = await loadPlaywright();
  if (!pw) return skipped(NAME, "no playwright package");
  fs.mkdirSync(OUT, { recursive: true });
  const saves = tempDir(NAME);
  const browser = await pw.chromium.launch(chromiumLaunch(!!args.gpu));
  const server = await startServer({ bin, saves, extra: ["--assets", ASSETS] });
  try {
    const page = await browser.newPage({ viewport: VIEW, deviceScaleFactor: 2 });
    page.on("pageerror", (e) => console.error(`page error: ${e.message}`));
    page.on("console", (m) => m.type() === "error" && console.error(`console: ${m.text()}`));
    page.on("dialog", (dlg) => (console.error(`dialog: ${dlg.message()}`), dlg.dismiss()));
    // Music off: a click is a user gesture that starts it, and headless Chrome's failing audio
    // device then stalls the page.
    await page.addInitScript(() => localStorage.setItem("ffh.music", JSON.stringify({ on: false })));
    await page.goto(`${server.url}/?renderer=hd2d&force3d=1`);
    await until(() => page.evaluate(() => !!(window.ffh?.ready && document.getElementById("title-new") && !document.getElementById("title-screen").hidden)), "the title screen", 240000, 250);
    console.log(`WebGL renderer: ${await webglRenderer(page)}`);

    // 1. The New game dialog: Marches selected, its help shown (the selector's tooltip).
    await page.click("#title-new");
    await until(() => page.evaluate(() => !!document.getElementById("ng-map_script")), "the map-type selector", 60000);
    await page.evaluate(
      ({ seed, world, opponents }) => {
        for (const [id, value] of [["ng-map_script", "Marches"], ["ng-world", world], ["ng-seed", seed], ["ng-opponents", opponents]]) {
          const el = document.getElementById(id);
          el.value = value;
          el.dispatchEvent(new Event("change"));
        }
      },
      { seed: SEED, world: WORLD, opponents: OPPONENTS },
    );
    if ((await page.evaluate(() => document.getElementById("ng-map_script").value)) !== "Marches") throw new Error("Marches is not offered");
    await page.evaluate(() => document.getElementById("ng-map_script").closest(".fields").previousElementSibling.scrollIntoView({ block: "start" }));
    await sleep(300);
    const sel = await page.evaluate(() => {
      const b = document.getElementById("ng-map_script").getBoundingClientRect();
      return { x: b.left + b.width / 2, y: b.top + b.height / 2 };
    });
    await page.mouse.move(sel.x - 5, sel.y);
    await page.mouse.move(sel.x, sel.y);
    await until(() => page.evaluate(() => /Marches/.test(document.querySelector(".richtip:not([hidden])")?.textContent ?? "")), "the map type's help", 10000);
    await sleep(300);
    await crop(page, [".newgame > h4:nth-of-type(1)", ".newgame > .fields", ".richtip"], "new-game-map-type.png");
    await page.mouse.move(5, 5);

    // The game: started from the dialog.
    await page.click("#modals .modal-buttons button.primary");
    await until(() => page.evaluate(() => !!(window.ffh.S.view && window.ffh.S.map && window.ffh.S.status?.phase === "human" && window.ffh.mapView.r3d?.cam)), "the first turn", 600000, 500);
    await clearScreen(page);
    const map = await page.evaluate(() => ({ w: window.ffh.S.map.w, h: window.ffh.S.map.h, script: window.ffh.S.status?.map_script ?? null }));
    console.log(`map ${map.w}x${map.h}, seed ${SEED}, ${WORLD}`);
    // The human's start: where its units stand (turn 0: no city yet; they all start there).
    const start = await page.evaluate(() => {
      const { S } = window.ffh;
      const own = [...S.units.values()].filter((u) => u.owner === S.view.me?.player);
      return own.length ? { x: own[0].x, y: own[0].y } : null;
    });
    if (!start) throw new Error("no unit of the human's to find the start");
    console.log(`start at ${start.x},${start.y}`);

    // Debug reveal: the whole map, every sea.
    await page.evaluate(async () => (await import("/app/api.js")).session("debug", { reveal: true }));
    await until(
      () =>
        page.evaluate(() => {
          const { S } = window.ffh;
          return !!S.status?.reveal && !!S.map?.reveal && !Array.prototype.some.call(S.map.vis, (v) => v === 0);
        }),
      "the revealed map",
      120000,
      250,
    );
    await clearScreen(page);
    console.log(`revealed: ${await page.evaluate(() => window.ffh.S.view?.seas?.length ?? 0)} seas in the view`);
    const mid = { x: Math.floor(map.w / 2), y: Math.floor(map.h / 2) };

    // 2. The overview: zoomed out past the player's steps until the map's width fits the frame
    //    (at most the most zoomed-out step, 28), on the middle of the map. The perspective widens
    //    the near rows: 80% of the tile size that fits the width.
    const fit = Math.max(10, Math.min(28, Math.floor((VIEW.width * 0.8) / map.w), Math.floor((VIEW.height * 1.1) / map.h)));
    await frame(page, { ts: fit, ...mid, layer: "terrain" });
    await crop(page, ["#mapwrap"], "map-overview.png", { pad: 0 });
    // 4. The Sea layer: at the overview's zoom the names are a few pixels high, so at least the
    //    40 px step (the names' full strength, sea.js SEA_LOOK), centred on the sea of 20+ plots
    //    whose middle is nearest the human's start (the seas around it in frame too).
    const seaMid = await page.evaluate(({ start }) => {
      const m = window.ffh.S.map;
      const acc = new Map();
      for (let i = 0; i < m.w * m.h; i++) {
        const s = m.sea_id?.[i];
        if (s === undefined || s === null || s < 0) continue;
        const a = acc.get(s) ?? { x: 0, y: 0, n: 0 };
        a.x += i % m.w;
        a.y += Math.floor(i / m.w);
        a.n++;
        acc.set(s, a);
      }
      let best = null;
      for (const a of acc.values()) {
        if (a.n < 20) continue;
        const c = { x: Math.round(a.x / a.n), y: Math.round(a.y / a.n) };
        const d = (c.x - start.x) ** 2 + (c.y - start.y) ** 2;
        if (!best || d < best.d) best = { ...c, d };
      }
      return best ? { x: best.x, y: best.y } : null;
    }, { start });
    await frame(page, { ts: Math.max(fit, 40), ...(seaMid ?? mid), layer: "sea" });
    await crop(page, ["#mapwrap"], "map-seas.png", { pad: 0 });
    // 3. The homeland: zoomed in on the start.
    await frame(page, { ts: 72, ...start, layer: "terrain" });
    await crop(page, ["#mapwrap"], "map-homeland.png", { pad: 0 });
    // 5. The seam: centred on x = 0, on the row where land comes nearest the seam from both sides
    //    together, zoomed so that the nearer land on each side is in frame (at least 4 columns
    //    of it past the farther side's nearest land).
    const seam = await page.evaluate(async () => {
      const { tname } = await import("/app/state.js");
      const m = window.ffh.S.map;
      const land = (x, y) => tname("PlotType", m.plot_type?.[y * m.w + x]) !== "PLOT_OCEAN";
      // Per row: columns of water from the seam to the first land, west (x = w-1 down) and east
      // (x = 0 up).
      let best = null;
      for (let y = 0; y < m.h; y++) {
        let e = 0;
        while (e < m.w && !land(e, y)) e++;
        let wst = 0;
        while (wst < m.w && !land(m.w - 1 - wst, y)) wst++;
        if (e >= m.w) continue;
        const span = Math.max(e, wst);
        if (!best || span < best.span) best = { y, span, e, w: wst };
      }
      return best ?? { y: Math.floor(m.h / 2), span: Math.floor(m.w / 4), e: 0, w: 0 };
    });
    const seamTs = Math.max(fit, Math.min(48, Math.floor(VIEW.width / (2 * (seam.span + 5)))));
    console.log(`seam: row ${seam.y}, land ${seam.w} columns west and ${seam.e} east of it`);
    await frame(page, { ts: seamTs, x: 0, y: seam.y, layer: "terrain" });
    await crop(page, ["#mapwrap"], "map-seam.png", { pad: 0 });
    await page.close();
  } finally {
    await server.stop();
    await browser.close();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  console.log(`${NAME}: written to ${path.relative(process.cwd(), OUT) || OUT}`);
  return 0;
}

main().then(
  (code) => process.exit(code ?? 0),
  (e) => {
    console.error(`${NAME}: FAILED: ${e.stack ?? e}`);
    process.exit(1);
  },
);
