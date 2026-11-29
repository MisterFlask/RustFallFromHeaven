#!/usr/bin/env node
// Screenshots of a start den (docs/MAPGEN.md, "Start dens"; CLAUDE.md, "Show UI changes in a
// screenshot"): a new game at turn 0 on the HD-2D map (`?renderer=hd2d&force3d=1`; SwiftShader
// here unless --gpu), crops at deviceScaleFactor 2.
//
//   node tools/start-dens-shots.mjs --bin <built>/ffh-play [--out docs/shots/start-dens]
//                                   [--assets crates/ffh-play/assets] [--seed N] [--gpu]
//
// - den-map.png: the start and the den near it, the den drawn from turn 0.
// - den-tooltip.png: the den's plot tooltip: its name, what it spawns, `Clearing it: +40 ¤`.

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, until, skipped, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", assets: "value", seed: "value", gpu: "flag" });
const OUT = path.resolve(args.out ?? path.join(ROOT, "docs", "shots", "start-dens"));
const ASSETS = path.resolve(args.assets ?? path.join(ROOT, "crates", "ffh-play", "assets"));
const VIEW = { width: 1000, height: 720 };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const frame = () => (args.gpu ? 2500 : 30000);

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

async function shots(browser, bin, saves) {
  const seed = args.seed ?? "3";
  const server = await startServer({ bin, saves, extra: ["--new", "--seed", seed, "--world", "WORLDSIZE_SMALL", "--assets", ASSETS] });
  try {
    const page = await browser.newPage({ viewport: VIEW, deviceScaleFactor: 2 });
    page.on("pageerror", (e) => console.error(`page error: ${e.message}`));
    page.on("console", (m) => m.type() === "error" && console.error(`console: ${m.text()}`));
    try {
      await page.goto(`${server.url}/?renderer=hd2d&force3d=1`);
      await until(() => page.evaluate(() => !!(window.ffh?.ready && window.ffh.S.view && window.ffh.S.map && window.ffh.S.status?.phase === "human")), "the new game", 240000, 250);
      for (let i = 0; i < 6; i++) {
        await page.keyboard.press("Escape");
        await sleep(250);
      }
      await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
      // The den on the human's map, and the human's units (its start).
      const where = await page.evaluate(() => {
        const S = window.ffh.S;
        const m = S.map;
        const names = S.data?.tables?.ImprovementType ?? [];
        const me = S.view.me?.player;
        const mine = (S.view.units ?? []).filter((u) => u.owner === me);
        const start = mine.length ? [mine[0].x, mine[0].y] : null;
        let den = null;
        for (let i = 0; i < m.w * m.h; i++) {
          const imp = m.improvement[i];
          if (imp < 0) continue;
          const t = names[imp]?.type ?? "";
          if (t === "IMPROVEMENT_LION_DEN" || t === "IMPROVEMENT_BEAR_DEN") {
            const p = [i % m.w, Math.floor(i / m.w)];
            if (!den || (start && Math.hypot(p[0] - start[0], p[1] - start[1]) < Math.hypot(den[0] - start[0], den[1] - start[1]))) den = p;
          }
        }
        return { start, den };
      });
      console.log(`start ${where.start}, den ${where.den}`);
      if (!where.den || !where.start) throw new Error("no den on the human's map");
      const mid = [Math.round((where.den[0] + where.start[0]) / 2), Math.round((where.den[1] + where.start[1]) / 2)];
      for (let i = 0; i < 2; i++) {
        await page.evaluate(([x, y]) => window.ffh.mapView.centerOn(x, y, { animate: false }), mid);
        await sleep(frame());
      }
      const box = await page.evaluate(([a, b]) => {
        const mv = window.ffh.mapView;
        const r = mv.wrap.getBoundingClientRect();
        const pa = mv.screenOf(a[0], a[1]);
        const pb = mv.screenOf(b[0], b[1]);
        return pa && pb ? { ax: r.left + pa.x, ay: r.top + pa.y, bx: r.left + pb.x, by: r.top + pb.y } : null;
      }, [where.start, where.den]);
      if (!box) throw new Error("the start or the den is off screen");
      const x0 = Math.max(0, Math.round(Math.min(box.ax, box.bx) - 140));
      const y0 = Math.max(0, Math.round(Math.min(box.ay, box.by) - 120));
      const x1 = Math.min(VIEW.width, Math.round(Math.max(box.ax, box.bx) + 140));
      const y1 = Math.min(VIEW.height, Math.round(Math.max(box.ay, box.by) + 100));
      fs.mkdirSync(OUT, { recursive: true });
      await page.screenshot({ path: path.join(OUT, "den-map.png"), clip: { x: x0, y: y0, width: x1 - x0, height: y1 - y0 }, timeout: 300000 });
      console.log(`den-map.png: ${x1 - x0} x ${y1 - y0} CSS px`);
      // The den's tooltip.
      await page.mouse.move(box.bx, box.by);
      await until(() => page.evaluate(() => /Clearing it/.test(document.querySelector(".tooltip:not([hidden])")?.textContent ?? window.ffh.mapView.tip?.textContent ?? "")), "the den's tooltip", 180000, 500);
      await sleep(frame());
      const tip = await page.evaluate(() => {
        const t = document.querySelector(".tooltip:not([hidden])") ?? window.ffh.mapView.tip;
        return t.getBoundingClientRect().toJSON();
      });
      const tx0 = Math.max(0, Math.round(Math.min(box.bx - 60, tip.left - 8)));
      const ty0 = Math.max(0, Math.round(Math.min(box.by - 60, tip.top - 8)));
      const tx1 = Math.min(VIEW.width, Math.round(Math.max(box.bx + 60, tip.right + 8)));
      const ty1 = Math.min(VIEW.height, Math.round(Math.max(box.by + 40, tip.bottom + 8)));
      await page.screenshot({ path: path.join(OUT, "den-tooltip.png"), clip: { x: tx0, y: ty0, width: tx1 - tx0, height: ty1 - ty0 }, timeout: 300000 });
      console.log(`den-tooltip.png: ${tx1 - tx0} x ${ty1 - ty0} CSS px`);
      console.log(`tooltip text: ${await page.evaluate(() => (document.querySelector(".tooltip:not([hidden])") ?? window.ffh.mapView.tip).textContent)}`);
    } finally {
      await page.close();
    }
  } finally {
    await server.stop();
  }
}

async function main() {
  const bin = findBin(args.bin);
  const pw = await loadPlaywright();
  if (!pw) return skipped("start-dens-shots", "no playwright package");
  const saves = tempDir("start-dens-shots");
  const browser = await pw.chromium.launch(chromiumLaunch(!!args.gpu));
  try {
    await shots(browser, bin, saves);
  } finally {
    await browser.close();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  console.log(`start-dens-shots: written to ${path.relative(process.cwd(), OUT) || OUT}`);
  return 0;
}

main().then(
  (code) => process.exit(code ?? 0),
  (e) => {
    console.error(e);
    process.exit(1);
  },
);
