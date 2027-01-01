#!/usr/bin/env node
// Screenshot of the city screen's Planar Gate section (docs/entities/buildings.md, "Planar Gate"):
// a crop at deviceScaleFactor 2 over the HD-2D map (`?renderer=hd2d&force3d=1`; SwiftShader here
// unless --gpu), on the stage `planar-gate` (crates/ffh-play/src/stage/planar_gate.rs).
//
//   node tools/planar-gate-shots.mjs --bin <built>/ffh-play [--out docs/shots/planar-gate]
//                                    [--assets crates/ffh-play/assets] [--gpu]
//
//   gate.png    the section as staged; gate-calc.png its calculation; gate-2.png after another creature was chosen
//   wild.png    a wild gate on the map: its tag, and its tile's tooltip
//   break-seal.png   the Break seal order of a unit on a site, with what it gives the gates

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, stage, until, skipped, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", assets: "value", gpu: "flag" });
const OUT = path.resolve(args.out ?? path.join(ROOT, "docs", "shots", "planar-gate"));
const ASSETS = path.resolve(args.assets ?? path.join(ROOT, "crates", "ffh-play", "assets"));
// (Narrow: the city screen is a dialog, much faster to draw without a GPU than the map around it.)
const VIEW = { width: 900, height: 760 };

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

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** A crop around the union of what `sels` match (with `pad` CSS px), at most `maxW` wide. */
async function crop(page, sels, name, { pad = 8, maxW = 620 } = {}) {
  const r = await page.evaluate((sels) => {
    let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
    for (const s of sels) {
      for (const e of document.querySelectorAll(s)) {
        if (e.hidden) continue;
        const b = e.getBoundingClientRect();
        if (!b.width || !b.height) continue;
        x0 = Math.min(x0, b.left), y0 = Math.min(y0, b.top), x1 = Math.max(x1, b.right), y1 = Math.max(y1, b.bottom);
      }
    }
    return x0 === Infinity ? null : { x0, y0, x1, y1, w: innerWidth, h: innerHeight };
  }, sels);
  if (!r) throw new Error(`${name}: nothing matches ${sels.join(", ")}`);
  const x = Math.max(0, Math.floor(r.x0 - pad));
  const y = Math.max(0, Math.floor(r.y0 - pad));
  const w = Math.min(maxW, Math.ceil(r.x1 + pad) - x, r.w - x);
  const h = Math.min(Math.ceil(r.y1 + pad) - y, r.h - y);
  await page.screenshot({ path: path.join(OUT, name), clip: { x, y, width: w, height: h }, timeout: 300000 });
  console.log(`${name}: ${w} x ${h} CSS px`);
}

/** Closes what the load opened and drops the toasts. */
async function settle(page) {
  for (let i = 0; i < 6; i++) {
    await page.keyboard.press("Escape");
    await sleep(250);
  }
  await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
}

/** Serves staged game `kind` on the HD-2D map and runs `f(page, st)`; `keep`: the load's own
 *  modals are left open (the leader's declaration). */
async function onStage(browser, bin, saves, kind, f, { keep = false } = {}) {
  const st = await stage(bin, kind, path.join(saves, `staged-${kind}`));
  const server = await startServer({ bin, saves, extra: ["--load", st.save, "--assets", ASSETS] });
  try {
    const page = await browser.newPage({ viewport: VIEW, deviceScaleFactor: 2 });
    page.on("pageerror", (e) => console.error(`page error: ${e.message}`));
    page.on("console", (m) => m.type() === "error" && console.error(`console: ${m.text()}`));
    page.on("dialog", (dlg) => (console.error(`dialog: ${dlg.message()}`), dlg.dismiss()));
    await page.addInitScript(() => localStorage.setItem("ffh.music", JSON.stringify({ on: false })));
    try {
      await page.goto(`${server.url}/?renderer=hd2d&force3d=1`);
      await until(() => page.evaluate(() => !!(window.ffh?.ready && window.ffh.S.view && window.ffh.S.map && window.ffh.S.status?.phase === "human")), "the staged game", 240000, 250);
      await sleep(args.gpu ? 2500 : 6000);
      if (!keep) await settle(page);
      await f(page, st);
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
  if (!pw) return skipped("planar-gate-shots", "no playwright package");
  fs.mkdirSync(OUT, { recursive: true });
  const saves = tempDir("planar-gate-shots");
  const browser = await pw.chromium.launch(chromiumLaunch(!!args.gpu));
  try {
    await onStage(browser, bin, saves, "planar-gate", async (page, st) => {
      await page.evaluate(([x, y]) => window.ffh.mapView.centerOn(x, y, { animate: false }), st.wild);
      await page.mouse.move(5, 755);
      await sleep(args.gpu ? 2000 : 30000);
      const p = await page.evaluate(([x, y]) => {
        const mv = window.ffh.mapView;
        const r = mv.wrap.getBoundingClientRect();
        const q = mv.screenOf(x, y);
        return { x: r.left + q.x, y: r.top + q.y };
      }, st.wild);
      await page.mouse.move(p.x, p.y);
      const tip = () => page.evaluate(() => {
        const t = document.querySelector(".tooltip:not([hidden])") ?? window.ffh.mapView.tip;
        const b = t.getBoundingClientRect();
        return { text: t.textContent, x0: b.left, y0: b.top, x1: b.right, y1: b.bottom };
      });
      await until(async () => /Wild Gate/.test((await tip()).text), "the wild gate's tooltip", 180000, 500);
      const b = await tip();
      const x = Math.max(0, Math.floor(Math.min(p.x - 150, b.x0 - 8)));
      const y = Math.max(0, Math.floor(Math.min(p.y - 120, b.y0 - 8)));
      const clip = { x, y, width: Math.min(VIEW.width, Math.ceil(Math.max(p.x + 150, b.x1 + 8))) - x, height: Math.min(VIEW.height, Math.ceil(Math.max(p.y + 100, b.y1 + 8))) - y };
      await page.screenshot({ path: path.join(OUT, "wild.png"), clip, timeout: 300000 });
      console.log(`wild.png: ${b.text}`);
      // What breaking a seal gives: the order of the Champion on the third site.
      await page.evaluate((id) => window.ffh.units.select([id], { center: false }), st.champion);
      const order = '#unit-panel button.action[data-kind="doom"][data-type="defile"]';
      const box = (q) => page.evaluate((s) => {
        const e = document.querySelector(s)?.getBoundingClientRect();
        return e && { x0: e.left, y0: e.top, x1: e.right, y1: e.bottom };
      }, q);
      await until(() => box(order), "the Break seal order", 60000);
      await sleep(1500);
      const o = await box(order);
      await page.mouse.move((o.x0 + o.x1) / 2 - 3, (o.y0 + o.y1) / 2);
      await page.mouse.move((o.x0 + o.x1) / 2, (o.y0 + o.y1) / 2);
      await until(async () => /Planar Gates/.test((await box(".tooltip:not([hidden])")) ? (await tip()).text : ""), "the order's tooltip", 60000, 500);
      await sleep(600);
      const t = await box(".tooltip:not([hidden])");
      const [ox, oy] = [Math.max(0, Math.floor(Math.min(o.x0, t.x0) - 8)), Math.max(0, Math.floor(Math.min(o.y0, t.y0) - 8))];
      await page.screenshot({
        path: path.join(OUT, "break-seal.png"),
        clip: { x: ox, y: oy, width: Math.min(VIEW.width, Math.ceil(Math.max(o.x1, t.x1) + 8)) - ox, height: Math.min(VIEW.height, Math.ceil(Math.max(o.y1, t.y1) + 8)) - oy },
        timeout: 300000,
      });
      console.log(`break-seal.png: ${(await tip()).text}`);
      await page.mouse.move(5, 755);
      await page.evaluate(async (city) => void (await import("/app/city.js")).openCity(city), st.city);
      const sec = "section.planar-gate";
      await until(() => page.evaluate((s) => !!document.querySelector(s), sec), "the Planar Gate section", 60000);
      const show = async (name) => {
        await page.evaluate((s) => document.querySelector(s).scrollIntoView({ block: "center" }), sec);
        await sleep(600);
        await crop(page, [sec], name, { maxW: 900 });
      };
      await show("gate.png");
      const line = `${sec} .gate-calc`;
      const l = await box(line);
      await page.mouse.move(l.x0 + 40, (l.y0 + l.y1) / 2 - 2);
      await page.mouse.move(l.x0 + 42, (l.y0 + l.y1) / 2);
      await until(async () => !!(await box(".tooltip:not([hidden])")), "the calculation", 30000);
      await sleep(600);
      await crop(page, [line, ".tooltip:not([hidden])"], "gate-calc.png", { maxW: 900 });
      await page.mouse.move(5, 755);
      await page.evaluate((s) => document.querySelector(`${s} .gate-option:not(.on):not([disabled])`).click(), sec);
      await until(() => page.evaluate((s) => /Chaos Marauder/.test(document.querySelector(`${s} .gate-next`)?.textContent ?? ""), sec), "the new creature", 30000);
      await show("gate-2.png");
    });
  } finally {
    await browser.close();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  return 0;
}

main().then(
  (code) => process.exit(code ?? 0),
  (e) => {
    console.error(`planar-gate-shots: FAILED: ${e.stack ?? e}`);
    process.exit(1);
  },
);
