#!/usr/bin/env node
// Screenshots of bound summons (docs/ENGAGEMENTS.md, "Summons"; CLAUDE.md, "Show UI changes in a
// screenshot"): phone-readable crops at deviceScaleFactor 2 on the HD-2D map
// (`?renderer=hd2d&force3d=1`).
//
//   node tools/summons-shots.mjs --bin <built>/ffh-play [--out target/summons-shots] [--assets DIR]
//
// `stage summons`: an Archmage of Fire and Air with two Axemen, one army, beside the capital.
// - map.png: the stack on the map, its bound Fire Elemental glowing in its squad.
// - panel.png: the unit panel (the "summon:" badge, Release and Bind).
// - badge.png: the badge's tooltip (the spell and the Bound summon keyword).
// - bind.png: the Bind button's tooltip.
// - squads.png: the squad board, the summon's dashed token in its cell.

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, stage, until, skipped, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", assets: "value" });
const OUT = path.resolve(args.out ?? path.join(ROOT, "target", "summons-shots"));
const ASSETS = path.resolve(args.assets ?? path.join(ROOT, "crates", "ffh-play", "assets"));
const VIEW = { width: 1280, height: 800 };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function crop(page, sels, name, { pad = 8, maxW = 1000 } = {}) {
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
  await page.screenshot({ path: path.join(OUT, name), clip: { x, y, width: w, height: h }, timeout: 120000 });
  console.log(`${name}: ${w} x ${h} CSS px`);
}

async function hover(page, sel) {
  await page.evaluate((sel) => {
    const e = document.querySelector(sel);
    const r = e.getBoundingClientRect();
    const at = { clientX: r.left + 8, clientY: r.top > innerHeight / 2 ? r.top + 4 : r.bottom - 6 };
    e.dispatchEvent(new MouseEvent("mouseenter", { ...at, bubbles: false }));
    e.dispatchEvent(new MouseEvent("mouseover", { ...at, bubbles: true }));
    e.dispatchEvent(new FocusEvent("focus"));
  }, sel);
  await until(() => page.evaluate(() => !!document.querySelector(".tooltip:not([hidden])")), `the tooltip of ${sel}`, 10000);
  await sleep(600);
}

async function unhover(page, sel) {
  await page.evaluate((sel) => {
    const e = document.querySelector(sel);
    e?.dispatchEvent(new MouseEvent("mouseleave", { bubbles: false }));
    e?.dispatchEvent(new MouseEvent("mouseout", { bubbles: true }));
    e?.dispatchEvent(new FocusEvent("blur"));
  }, sel);
  await page.mouse.move(640, 790);
  await sleep(300);
}

async function selectUnit(page, id) {
  await page.evaluate((id) => window.ffh.units.select([id], { center: true }), id);
  await until(() => page.evaluate(() => !!document.querySelector("#unit-panel button.action")), "the unit panel's actions", 30000);
  await sleep(1500);
}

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

const TIP = [".tooltip:not([hidden])", ".tip-side:not([hidden])"];

async function main() {
  const pw = await loadPlaywright();
  if (!pw) return skipped("summons-shots", "playwright not found");
  const bin = findBin(args.bin);
  if (!bin) return skipped("summons-shots", "no ffh-play binary");
  fs.mkdirSync(OUT, { recursive: true });
  const saves = tempDir("summons-shots");
  const st = await stage(bin, "summons", path.join(saves, "staged-summons"));
  const server = await startServer({ bin, saves, extra: ["--load", st.save, "--assets", ASSETS] });
  const browser = await pw.chromium.launch(chromiumLaunch(false));
  try {
    const page = await browser.newPage({ viewport: VIEW, deviceScaleFactor: 2 });
    page.on("pageerror", (e) => console.error(`page error: ${e.message}`));
    page.on("console", (m) => m.type() === "error" && console.error(`console: ${m.text()}`));
    await page.goto(`${server.url}/?renderer=hd2d&force3d=1`);
    await until(() => page.evaluate(() => !!(window.ffh?.ready && window.ffh.S.view && window.ffh.S.status?.phase === "human")), "the staged game", 240000);
    await sleep(4000);
    for (let i = 0; i < 4 && (await page.evaluate(() => !!document.querySelector(".modal"))); i++) {
      await page.keyboard.press("Escape");
      await sleep(300);
    }
    await selectUnit(page, st.caster);
    await sleep(3000);
    // (The stack's plot on the screen: the map canvas's offset plus where the plot is drawn.)
    const c = await page.evaluate(({ x, y }) => {
      const r = document.querySelector("canvas.map").getBoundingClientRect();
      const p = window.ffh.mapView.screenOf(x, y);
      return { x: r.left + p.x, y: r.top + p.y };
    }, st);
    await page.screenshot({ path: path.join(OUT, "map.png"), clip: { x: Math.max(0, c.x - 210), y: Math.max(0, c.y - 200), width: 420, height: 300 }, timeout: 120000 });
    console.log("map.png: 420 x 300 CSS px");
    // (The Spells section scrolled into view: Release and Bind.)
    await page.evaluate(() => document.querySelector('#unit-panel button.action[data-type^="SPELL_SUMMON"]')?.scrollIntoView({ block: "nearest" }));
    await sleep(300);
    await crop(page, ["#unit-panel"], "panel.png", { pad: 4, maxW: 1000 });
    await hover(page, "#unit-panel .badge.summon");
    await crop(page, ["#unit-panel .badge.summon", ...TIP], "badge.png", { pad: 6, maxW: 900 });
    await unhover(page, "#unit-panel .badge.summon");
    const bind = '#unit-panel button.action[data-type="SPELL_SUMMON_AIR_ELEMENTAL"]';
    if (await page.evaluate((s) => !!document.querySelector(s), bind)) {
      await hover(page, bind);
      await crop(page, [bind, ...TIP], "bind.png", { pad: 6, maxW: 900 });
      await unhover(page, bind);
    } else console.error("no Bind button for the Air Elemental");
    await page.evaluate(() => window.ffh.units.openSquads());
    await until(() => page.evaluate(() => !!document.querySelector(".modal .sq-summon")), "the squad board's summon", 30000);
    await sleep(800);
    await crop(page, [".modal .sq-card"], "squads.png", { pad: 8, maxW: 700 });
    await page.close();
  } finally {
    await browser.close();
    await server.stop();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  console.log(`summons-shots: written to ${OUT}`);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
