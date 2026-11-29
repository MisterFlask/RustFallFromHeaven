#!/usr/bin/env node
// Screenshots of a barbarian band (docs/BARBARIANS.md; CLAUDE.md, "Show UI changes in a
// screenshot"): a band of four in view of the human's capital on the HD-2D map
// (`?renderer=hd2d&force3d=1`; SwiftShader here unless --gpu), crops at deviceScaleFactor 2.
//
//   node tools/barbarian-bands-shots.mjs --bin <built>/ffh-play [--out docs/shots/barbarian-bands]
//                                        [--assets crates/ffh-play/assets] [--gpu]
//
// `stage barbarian-band`: band-map.png (the capital and the band two plots from it, one stack
// with its force tag), band-tooltip.png (the band's plot tooltip: its unit list) and
// lair-tooltip.png (a Barrow's tooltip: "Spawns a Band of ..." and the Band reminder box).

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, stage, until, skipped, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", assets: "value", gpu: "flag" });
const OUT = path.resolve(args.out ?? path.join(ROOT, "docs", "shots", "barbarian-bands"));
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
  const st = await stage(bin, "barbarian-band", path.join(saves, "staged-barbarian-band"));
  const server = await startServer({ bin, saves, extra: ["--load", st.save, "--assets", ASSETS] });
  try {
    const page = await browser.newPage({ viewport: VIEW, deviceScaleFactor: 2 });
    page.on("pageerror", (e) => console.error(`page error: ${e.message}`));
    page.on("console", (m) => m.type() === "error" && console.error(`console: ${m.text()}`));
    try {
      await page.goto(`${server.url}/?renderer=hd2d&force3d=1`);
      await until(() => page.evaluate(() => !!(window.ffh?.ready && window.ffh.S.view && window.ffh.S.map && window.ffh.S.status?.phase === "human")), "the staged game", 240000, 250);
      for (let i = 0; i < 6; i++) {
        await page.keyboard.press("Escape");
        await sleep(250);
      }
      await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
      const capital = await page.evaluate(() => {
        const me = window.ffh.S.view.me?.player;
        const c = (window.ffh.S.view.cities ?? []).find((c) => c.owner === me);
        return c ? [c.x, c.y] : null;
      });
      if (!capital) throw new Error("no capital of the human's in the view");
      const band = [st.x, st.y];
      console.log(`capital ${capital}, band ${band}`);
      const mid = [Math.round((band[0] + capital[0]) / 2), Math.round((band[1] + capital[1]) / 2)];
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
      }, [capital, band]);
      if (!box) throw new Error("the capital or the band is off screen");
      const x0 = Math.max(0, Math.round(Math.min(box.ax, box.bx) - 150));
      const y0 = Math.max(0, Math.round(Math.min(box.ay, box.by) - 130));
      const x1 = Math.min(VIEW.width, Math.round(Math.max(box.ax, box.bx) + 150));
      const y1 = Math.min(VIEW.height, Math.round(Math.max(box.ay, box.by) + 100));
      fs.mkdirSync(OUT, { recursive: true });
      await page.screenshot({ path: path.join(OUT, "band-map.png"), clip: { x: x0, y: y0, width: x1 - x0, height: y1 - y0 }, timeout: 300000 });
      console.log(`band-map.png: ${x1 - x0} x ${y1 - y0} CSS px`);
      // The band's plot tooltip.
      await page.mouse.move(box.bx, box.by);
      await until(() => page.evaluate(() => /Barbarian|Warrior|Archer/.test(document.querySelector(".tooltip:not([hidden])")?.textContent ?? window.ffh.mapView.tip?.textContent ?? "")), "the band's tooltip", 180000, 500);
      await sleep(frame());
      const tip = await page.evaluate(() => {
        const t = document.querySelector(".tooltip:not([hidden])") ?? window.ffh.mapView.tip;
        return t.getBoundingClientRect().toJSON();
      });
      const tx0 = Math.max(0, Math.round(Math.min(box.bx - 70, tip.left - 8)));
      const ty0 = Math.max(0, Math.round(Math.min(box.by - 70, tip.top - 8)));
      const tx1 = Math.min(VIEW.width, Math.round(Math.max(box.bx + 70, tip.right + 8)));
      const ty1 = Math.min(VIEW.height, Math.round(Math.max(box.by + 40, tip.bottom + 8)));
      await page.screenshot({ path: path.join(OUT, "band-tooltip.png"), clip: { x: tx0, y: ty0, width: tx1 - tx0, height: ty1 - ty0 }, timeout: 300000 });
      console.log(`band-tooltip.png: ${tx1 - tx0} x ${ty1 - ty0} CSS px`);
      console.log(`tooltip text: ${await page.evaluate(() => (document.querySelector(".tooltip:not([hidden])") ?? window.ffh.mapView.tip).textContent)}`);
      // The lair's tooltip: its Band line and the Band reminder box.
      await page.mouse.move(5, 5);
      await sleep(500);
      await page.evaluate(([x, y]) => window.ffh.mapView.centerOn(x, y, { animate: false }), [st.lx, st.ly]);
      await sleep(frame());
      const lp = await page.evaluate(([x, y]) => {
        const mv = window.ffh.mapView;
        const r = mv.wrap.getBoundingClientRect();
        const p = mv.screenOf(x, y);
        return p ? { x: r.left + p.x, y: r.top + p.y } : null;
      }, [st.lx, st.ly]);
      if (!lp) throw new Error("the lair is off screen");
      await page.mouse.move(lp.x, lp.y);
      await until(() => page.evaluate(() => /Band/.test(document.querySelector(".tooltip:not([hidden])")?.textContent ?? window.ffh.mapView.tip?.textContent ?? "")), "the lair's tooltip", 180000, 500);
      await sleep(frame());
      const box2 = await page.evaluate(() => {
        const t = document.querySelector(".tooltip:not([hidden])") ?? window.ffh.mapView.tip;
        let r = t.getBoundingClientRect();
        let x0 = r.left, y0 = r.top, x1 = r.right, y1 = r.bottom;
        for (const e of document.querySelectorAll(".tip-side, .tip-reminders")) {
          const b = e.getBoundingClientRect();
          if (!b.width) continue;
          x0 = Math.min(x0, b.left), y0 = Math.min(y0, b.top), x1 = Math.max(x1, b.right), y1 = Math.max(y1, b.bottom);
        }
        return { x0, y0, x1, y1 };
      });
      const lx0 = Math.max(0, Math.round(Math.min(lp.x - 60, box2.x0 - 8)));
      const ly0 = Math.max(0, Math.round(Math.min(lp.y - 60, box2.y0 - 8)));
      const lx1 = Math.min(VIEW.width, Math.round(Math.max(lp.x + 60, box2.x1 + 8)));
      const ly1 = Math.min(VIEW.height, Math.round(Math.max(lp.y + 40, box2.y1 + 8)));
      await page.screenshot({ path: path.join(OUT, "lair-tooltip.png"), clip: { x: lx0, y: ly0, width: lx1 - lx0, height: ly1 - ly0 }, timeout: 300000 });
      console.log(`lair-tooltip.png: ${lx1 - lx0} x ${ly1 - ly0} CSS px`);
      console.log(`lair tooltip text: ${await page.evaluate(() => (document.querySelector(".tooltip:not([hidden])") ?? window.ffh.mapView.tip).textContent)}`);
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
  if (!pw) return skipped("barbarian-bands-shots", "no playwright package");
  const saves = tempDir("barbarian-bands-shots");
  const browser = await pw.chromium.launch(chromiumLaunch(!!args.gpu));
  try {
    await shots(browser, bin, saves);
  } finally {
    await browser.close();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  console.log(`barbarian-bands-shots: written to ${path.relative(process.cwd(), OUT) || OUT}`);
  return 0;
}

main().then(
  (code) => process.exit(code ?? 0),
  (e) => {
    console.error(e);
    process.exit(1);
  },
);
