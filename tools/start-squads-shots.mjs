#!/usr/bin/env node
// Screenshots of the starting squads (docs/START.md; CLAUDE.md, "Show UI changes in a
// screenshot"): a new game at turn 0 on the HD-2D map (`?renderer=hd2d&force3d=1`; SwiftShader
// here unless --gpu), crops at deviceScaleFactor 2.
//
//   node tools/start-squads-shots.mjs --bin <built>/ffh-play [--out docs/shots/start-squads]
//                                     [--assets crates/ffh-play/assets] [--seed N] [--gpu]
//
// - start-plot.png: the starting plot with the Settler and the 1st Group selected (the map and the
//   unit panel).
// - unit-panel.png: the unit panel: the 6 units' portraits in its gallery (the Settler and the
//   five of the field squad; the Scout stands where it starts), grouped by squad.
// - squads.png: the Squads dialog of that plot (the group one squad, its 3 by 3 grid).
// - armies.png: the Military screen listing the 1st Group.

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, until, skipped, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", assets: "value", seed: "value", gpu: "flag" });
const OUT = path.resolve(args.out ?? path.join(ROOT, "docs", "shots", "start-squads"));
const ASSETS = path.resolve(args.assets ?? path.join(ROOT, "crates", "ffh-play", "assets"));
const VIEW = { width: 1100, height: 820 };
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

/** A crop of the CSS-px rectangle {x, y, w, h}, clamped to the viewport. */
async function shoot(page, r, name) {
  const x = Math.max(0, Math.floor(r.x));
  const y = Math.max(0, Math.floor(r.y));
  const w = Math.min(Math.ceil(r.w), VIEW.width - x);
  const h = Math.min(Math.ceil(r.h), VIEW.height - y);
  await page.screenshot({ path: path.join(OUT, name), clip: { x, y, width: w, height: h }, timeout: 300000 });
  console.log(`${name}: ${w} x ${h} CSS px`);
}

/** The union of the boxes `sels` match, with `pad`. */
async function boxOf(page, sels, pad = 8) {
  const r = await page.evaluate((sels) => {
    let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
    for (const s of sels) {
      for (const e of document.querySelectorAll(s)) {
        const b = e.getBoundingClientRect();
        if (!b.width || !b.height) continue;
        x0 = Math.min(x0, b.left), y0 = Math.min(y0, b.top), x1 = Math.max(x1, b.right), y1 = Math.max(y1, b.bottom);
      }
    }
    return x0 === Infinity ? null : { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
  }, sels);
  if (!r) throw new Error(`nothing matches ${sels.join(", ")}`);
  return { x: r.x - pad, y: r.y - pad, w: r.w + 2 * pad, h: r.h + 2 * pad };
}

async function main() {
  const bin = findBin(args.bin);
  const pw = await loadPlaywright();
  if (!pw) return skipped("start-squads-shots", "no playwright package");
  fs.mkdirSync(OUT, { recursive: true });
  const saves = tempDir("start-squads-shots");
  const seed = String(args.seed ?? 3);
  const browser = await pw.chromium.launch(chromiumLaunch(!!args.gpu));
  const server = await startServer({ bin, saves, extra: ["--new", "--seed", seed, "--world", "WORLDSIZE_SMALL", "--assets", ASSETS] });
  try {
    const page = await browser.newPage({ viewport: VIEW, deviceScaleFactor: 2 });
    page.on("pageerror", (e) => console.error(`page error: ${e.message}`));
    page.on("console", (m) => m.type() === "error" && console.error(`console: ${m.text()}`));
    await page.goto(`${server.url}/?renderer=hd2d&force3d=1`);
    await until(() => page.evaluate(() => !!(window.ffh?.ready && window.ffh.S.view && window.ffh.S.map && window.ffh.S.status?.phase === "human")), "the new game", 240000, 250);
    await sleep(3000);
    for (let i = 0; i < 6; i++) {
      await page.keyboard.press("Escape");
      await sleep(250);
    }
    await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
    // The settler's plot: every unit of ours there, selected.
    const at = await page.evaluate(() => {
      const S = window.ffh.S;
      const me = S.view.me.player;
      const mine = [...S.units.values()].filter((u) => u.owner === me);
      const settler = mine.find((u) => /SETTLER/.test(JSON.stringify(u))) ?? mine[0];
      if (!settler) throw new Error(`no units of ${me}: ${JSON.stringify([...S.units.values()][0])}`);
      const here = mine.filter((u) => u.x === settler.x && u.y === settler.y);
      return { x: settler.x, y: settler.y, ids: here.map((u) => u.id), n: here.length };
    });
    console.log(`start plot (${at.x}, ${at.y}): ${at.n} units`);
    await page.evaluate((ids) => window.ffh.units.select(ids, { center: true }), at.ids);
    try {
      await until(() => page.evaluate(() => !!document.querySelector("#unit-panel .squads-open")), "the unit panel", 60000);
    } catch (e) {
      await page.screenshot({ path: path.join(OUT, "failure.png") });
      console.error(`the unit panel: ${await page.evaluate(() => (document.querySelector("#unit-panel")?.textContent ?? "none").slice(0, 400))}; dialogs: ${await page.evaluate(() => [...document.querySelectorAll(".modal")].map((m) => m.dataset.tag ?? m.className).join(", "))}`);
      throw e;
    }
    await sleep(frame());
    await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
    // The map around the start, above the unit panel (the view centred a few plots south).
    await page.evaluate(([x, y]) => window.ffh.mapView.centerOn(x, y + 2, { animate: false }), [at.x, at.y]);
    await sleep(frame());
    const panel = await boxOf(page, ["#unit-panel"]);
    const pt = await page.evaluate(([x, y]) => {
      const mv = window.ffh.mapView;
      const r = mv.wrap.getBoundingClientRect();
      const p = mv.screenOf(x, y);
      return p ? { x: r.left + p.x, y: r.top + p.y } : null;
    }, [at.x, at.y]);
    if (!pt) throw new Error("the start is off screen");
    const top = Math.max(0, pt.y - 190);
    await shoot(page, { x: pt.x - 230, y: top, w: 460, h: Math.min(panel.y + 120, VIEW.height) - top }, "start-plot.png");
    await shoot(page, { x: panel.x, y: panel.y - 40, w: Math.min(panel.w, 700), h: Math.min(panel.h + 40, 340) }, "unit-panel.png");
    // The Squads dialog of the plot.
    await page.evaluate(() => {
      window.ffh.units.openSquads();
    });
    await until(() => page.evaluate(() => !!document.querySelector('.modal[data-tag="squads"] .sq-board')), "the Squads dialog", 60000);
    await sleep(1500);
    await shoot(page, await boxOf(page, ['.modal[data-tag="squads"]'], 4), "squads.png");
    await page.keyboard.press("Escape");
    await sleep(500);
    // The Military screen.
    await page.evaluate(() => {
      window.ffh.openScreen("armies");
    });
    await until(() => page.evaluate(() => document.querySelectorAll(".army-card").length >= 1), "the Military screen", 90000);
    await sleep(800);
    await shoot(page, await boxOf(page, [".army-card"], 6), "armies.png");
    await page.close();
  } finally {
    await server.stop();
    await browser.close();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  console.log(`start-squads-shots: written to ${path.relative(process.cwd(), OUT) || OUT}`);
  return 0;
}

main().then(
  (code) => process.exit(code ?? 0),
  (e) => {
    console.error(`start-squads-shots: FAILED: ${e.stack ?? e}`);
    process.exit(1);
  },
);
