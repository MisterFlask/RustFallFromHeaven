#!/usr/bin/env node
// The HD-2D map turned to its four headings (docs/HD2D.md section 9): a screenshot of each, and
// checks at each that a click finds the plot drawn there, that a drag carries the ground with the
// pointer, and that a quarter turn's cut stays out of the view past the map's seam.
//
//   node tools/turn-shots.mjs --bin <built>/ffh-play [--out DIR] [--stage corrupt] [--at X,Y]
//                             [--ts 96] [--w 1280 --h 800] [--scale 2] [--headings 0,1,2,3] [--gpu]

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, stage, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "v", out: "v", stage: "v", at: "v", ts: "v", w: "v", h: "v", scale: "v", headings: "v", gpu: "flag" });
const OUT = path.resolve(args.out ?? path.join(ROOT, "target", "turn-shots"));
fs.mkdirSync(OUT, { recursive: true });
const pw = createRequire(import.meta.url)("playwright");
const bin = findBin(args.bin);
const dir = tempDir("turn-shots");
const save = await stage(bin, args.stage ?? "corrupt", dir);
const file = save.save ?? save.path ?? save.file;
const server = await startServer({ bin, saves: tempDir("turn-saves"), extra: ["--load", path.resolve(dir, file), "--assets", path.join(ROOT, "crates", "ffh-play", "assets")] });
const browser = await pw.chromium.launch(chromiumLaunch(!!args.gpu));
const errors = [];
let bad = 0;
try {
  const page = await browser.newPage({ viewport: { width: Number(args.w ?? 1280), height: Number(args.h ?? 800) }, deviceScaleFactor: Number(args.scale ?? 2), reducedMotion: "reduce" });
  page.on("pageerror", (e) => errors.push(`page error: ${e.message}`));
  page.on("console", (m) => m.type() === "error" && errors.push(`console error: ${m.text().slice(0, 300)}`));
  await page.goto(`${server.url}/?renderer=hd2d&force3d=1`);
  await page.waitForFunction(() => window.ffh?.ready && window.ffh.S.map && window.ffh.mapView.r3d?.compiled, null, { timeout: 120000 });
  await page.evaluate(async () => (await import("/app/api.js")).session("debug", { reveal: true }));
  await page.waitForFunction(() => window.ffh.S.map.reveal, null, { timeout: 30000 });
  const at = args.at?.split(",").map(Number) ?? (await page.evaluate(() => {
    const c = [...window.ffh.S.cities.values()].sort((a, b) => (b.size ?? 0) - (a.size ?? 0))[0];
    return [c.x, c.y];
  }));
  for (const heading of (args.headings ?? "0,1,2,3").split(",").map(Number)) {
    const r = await page.evaluate(async ({ heading, at, ts }) => {
      const mv = window.ffh.mapView, r3d = mv.r3d;
      mv.cam = { ...mv.cam, ts };
      r3d.ts = ts;
      const draw = () => (r3d.sync(), r3d.render(1));
      mv.face(heading);
      mv.centerOn(at[0], at[1], { animate: false });
      const t = performance.now();
      draw();
      const ms = Math.round(performance.now() - t);
      // Every plot whose middle shows, asked for by the pixel it is drawn at. (A hill in front may
      // cover one: the renderer facing north misses some too.)
      const miss = (x0, y0) => {
        let n = 0, wrong = 0;
        const map = mv.map;
        for (let dy = -3; dy <= 3; dy++) for (let dx = -4; dx <= 4; dx++) {
          const x = (x0 + dx + map.w) % map.w, y = y0 + dy;
          if (y < 0 || y >= map.h) continue;
          const s = mv.screenOf(x, y);
          if (s.x < 0 || s.y < 0 || s.x >= mv.vw || s.y >= mv.vh) continue;
          n++;
          const p = r3d.screenToMap(s.x, s.y);
          if (p?.x !== x || p?.y !== y) wrong++;
        }
        return { n, wrong };
      };
      const pick = miss(...at);
      // A drag of (60, 40) px carries the ground at the middle with it.
      const before = r3d.planeHit(r3d.camera(), mv.vw / 2, mv.vh / 2, 0.08);
      const cam = mv.cam;
      mv.cam = { ...cam, ...mv.panDelta(cam.cx, cam.cy, 60, 40) };
      const p = r3d.project(r3d.camera(), [before[0], 0.08, before[1]]);
      const drag = [Math.round(p.x - mv.vw / 2), Math.round(p.y - mv.vh / 2)];
      mv.cam = cam;
      // Over the seam of a wrapping map.
      let seam = null;
      if (mv.map.wrap_x) {
        mv.cam = { ...cam, cx: 0.5 };
        draw();
        const edge = () => {
          const { y0, y1 } = r3d.visibleRect(r3d.camera());
          return heading % 2 === 1 && (y0 < 0 || y1 > mv.map.w);
        };
        seam = { ...miss(0, at[1]), edge: edge() };
        // At no zoom, wherever the camera stands, does the edge the map is cut at show.
        for (const z of mv.zooms()) for (let cx = 0.5; cx < mv.map.w; cx += 7) {
          mv.cam = { ...cam, cx, ts: z };
          r3d.ts = z;
          r3d.syncCut();
          if (edge()) seam.edge = true;
        }
        seam.zooms = mv.zooms().length;
        r3d.ts = ts;
        mv.cam = cam;
        draw();
      }
      // The woods, plants and stones that stand where they do facing north. (Not all: what stood
      // before a town, a force or a site makes way, and another plot stands before it now.)
      const spots = new Set();
      for (const it of r3d.spriteStatic.list) {
        if (!it.landscape) continue;
        const [gx, gy] = r3d.world.gamePoint(it.x, -it.z), w = mv.map.w;
        spots.add(`${it.key} ${Math.round((((gx % w) + w) % w) * 50)} ${Math.round(gy * 50)}`);
      }
      window.spots0 ??= spots;
      const same = Math.round((100 * [...spots].filter((k) => window.spots0.has(k)).length) / spots.size);
      return { ms, same, pick, drag, seam, size: [mv.map.w, mv.map.h], sprites: r3d.spriteStatic.list.length };
    }, { heading, at, ts: Number(args.ts ?? 96) });
    // (Up to a dip in the ground's height at the middle: 3 px of the drag.)
    const ok = r.pick.wrong <= r.pick.n * 0.1 && Math.abs(r.drag[0] - 60) <= 3 && Math.abs(r.drag[1] - 40) <= 6 && !(r.seam?.edge || r.seam?.wrong > r.seam?.n * 0.1);
    if (!ok) bad++;
    console.log(`${ok ? "ok" : "BAD"} heading ${heading}: ${JSON.stringify(r)}`);
    await page.waitForTimeout(400);
    await page.screenshot({ path: path.join(OUT, `heading-${heading}.png`), timeout: 90000 });
  }
} finally {
  await browser.close();
  await server.stop();
}
for (const e of errors) console.log(e);
console.log(`screenshots in ${OUT}`);
process.exit(bad || errors.length ? 1 : 0);
