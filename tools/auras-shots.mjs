#!/usr/bin/env node
// Screenshots of spells without micromanagement (docs/PORTING.md; CLAUDE.md, "Show UI changes in
// a screenshot"): phone-readable crops at deviceScaleFactor 2 on the HD-2D map
// (`?renderer=hd2d&force3d=1`).
//
//   node tools/auras-shots.mjs --bin <built>/ffh-play [--out target/auras-shots] [--assets DIR]
//
// `stage auras`: an Adept with Body I, Spirit I and Enchantment I and two Axemen in the capital.
// - promotion-aura.png: the Adept's Body I (its aura Haste, the Aura keyword's box).
// - promotion-charm.png: its Enchantment I (no map buff: its battle charm).
// - axeman-seals.png: the Axeman's promotions (Hasted and Courage from the auras).

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, stage, until, skipped, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", assets: "value" });
const OUT = path.resolve(args.out ?? path.join(ROOT, "target", "auras-shots"));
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
  if (!pw) return skipped("auras-shots", "playwright not found");
  const bin = findBin(args.bin);
  if (!bin) return skipped("auras-shots", "no ffh-play binary");
  fs.mkdirSync(OUT, { recursive: true });
  const saves = tempDir("auras-shots");
  const st = await stage(bin, "auras", path.join(saves, "staged-auras"));
  const server = await startServer({ bin, saves, extra: ["--load", st.save, "--assets", ASSETS] });
  const browser = await pw.chromium.launch(chromiumLaunch(false));
  try {
    const page = await browser.newPage({ viewport: VIEW, deviceScaleFactor: 2 });
    page.on("pageerror", (e) => console.error(`page error: ${e.message}`));
    await page.goto(`${server.url}/?renderer=hd2d&force3d=1`);
    await until(() => page.evaluate(() => !!(window.ffh?.ready && window.ffh.S.view && window.ffh.S.status?.phase === "human")), "the staged game", 240000);
    await sleep(4000);
    for (let i = 0; i < 4 && (await page.evaluate(() => !!document.querySelector(".modal"))); i++) {
      await page.keyboard.press("Escape");
      await sleep(300);
    }
    await selectUnit(page, st.caster);
    const ids = await page.evaluate(() => {
      const T = window.ffh.S.data.tables.PromotionType;
      return { body: T.findIndex((e) => e.type === "PROMOTION_BODY1"), ench: T.findIndex((e) => e.type === "PROMOTION_ENCHANTMENT1") };
    });
    for (const [name, i] of [["promotion-aura.png", ids.body], ["promotion-charm.png", ids.ench]]) {
      const sel = `#unit-panel .seal[data-promotion="${i}"]`;
      await hover(page, sel);
      await crop(page, [sel, ...TIP], name, { pad: 6, maxW: 900 });
      await unhover(page, sel);
    }
    await selectUnit(page, st.axeman);
    await crop(page, ["#unit-panel .seals"], "axeman-seals.png", { pad: 6, maxW: 600 });
    const hasted = await page.evaluate(() => window.ffh.S.data.tables.PromotionType.findIndex((e) => e.type === "PROMOTION_HASTED"));
    const seal = `#unit-panel .seal[data-promotion="${hasted}"]`;
    if (await page.evaluate((s) => !!document.querySelector(s), seal)) {
      await hover(page, seal);
      await crop(page, [seal, ...TIP], "axeman-hasted.png", { pad: 6, maxW: 700 });
    }
    await page.close();
  } finally {
    await browser.close();
    await server.stop();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  console.log(`auras-shots: written to ${OUT}`);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
