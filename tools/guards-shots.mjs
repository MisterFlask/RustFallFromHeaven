#!/usr/bin/env node
// Screenshots of the city guards (docs/SIEGES.md; CLAUDE.md, "Show UI changes in a screenshot"):
// the HD-2D map (`?renderer=hd2d&force3d=1`; SwiftShader here unless --gpu), crops at
// deviceScaleFactor 2.
//
//   node tools/guards-shots.mjs --bin <built>/ffh-play [--out docs/shots/guards]
//                               [--assets crates/ffh-play/assets] [--gpu]
//
// `stage guards` (a second human city with Walls: four Wall Guards, one hurt, one fallen):
// - guards-map.png: the walled city on the map, its plate's pips and its guards' figures;
// - guards-tooltip.png: the city's plot tooltip (`, Guards 4/5`);
// - guards-city.png: the city screen's Guards chip with its tooltip (the count, the calculation,
//   the muster) and the Guard reminder beside it;
// - guards-squads.png: the Squads dialog of the city's plot, the guard body read-only;
// - walls-help.png: the Walls' help (its Guards line) with the Guard reminder beside it.
// `stage siege-hunger` (the human's capital with a Palisade, invested by three Warriors):
// - siege-map.png: the besieged city's plate, its red ring and its pips;
// - siege-city.png: the city screen's Besieged and Guards chips, the Besieged tooltip open;
// - siege-guards-tip.png: the Guards chip's tooltip while besieged (`No muster while besieged.`);
// - siege-guard-row.png: the unit panel with the city's guards selected (each row's `guard`);
// - palisade-help.png: the Palisade's help with the Guard reminder beside it.

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, stage, until, skipped, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", assets: "value", gpu: "flag" });
const OUT = path.resolve(args.out ?? path.join(ROOT, "docs", "shots", "guards"));
const ASSETS = path.resolve(args.assets ?? path.join(ROOT, "crates", "ffh-play", "assets"));
const VIEW = { width: 1100, height: 1000 };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const frame = () => (args.gpu ? 2500 : 30000);
const TIP = [".tooltip:not([hidden])", ".tip-side:not([hidden])"];
let errors = 0;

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
  fs.mkdirSync(OUT, { recursive: true });
  await page.screenshot({ path: path.join(OUT, name), clip: { x, y, width: w, height: h }, timeout: 300000 });
  console.log(`${name}: ${w} x ${h} CSS px`);
}

/** The union of the boxes `sels` match (shown ones), with `pad`. */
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
  if (!r) throw new Error(`nothing shown for ${sels.join(", ")}`);
  return { x: r.x - pad, y: r.y - pad, w: r.w + pad * 2, h: r.h + pad * 2 };
}

/** Plot (x, y) on the screen, in page CSS px (null off screen). */
async function screenOf(page, x, y) {
  return page.evaluate(([x, y]) => {
    const mv = window.ffh.mapView;
    const r = mv.wrap.getBoundingClientRect();
    const p = mv.screenOf(x, y);
    return p ? { x: r.left + p.x, y: r.top + p.y } : null;
  }, [x, y]);
}

/** The text of the tooltip shown now. */
async function tipText(page) {
  return page.evaluate(() => [...document.querySelectorAll(".tooltip:not([hidden]), .tip-side:not([hidden])")].map((t) => t.textContent).join(" | "));
}

async function hideTips(page) {
  await page.mouse.move(2, 2);
  await page.evaluate(() => document.querySelectorAll(".tooltip, .tip-side").forEach((t) => (t.hidden = true)));
  await sleep(300);
}

/** Loads staged game `kind` on the HD-2D map and runs `fn(page, st)`. */
async function onStage(browser, bin, saves, kind, fn) {
  const st = await stage(bin, kind, path.join(saves, `staged-${kind}`));
  const server = await startServer({ bin, saves, extra: ["--load", st.save, "--assets", ASSETS] });
  try {
    const page = await browser.newPage({ viewport: VIEW, deviceScaleFactor: 2 });
    page.on("pageerror", (e) => {
      errors++;
      console.error(`page error: ${e.message}`);
    });
    page.on("console", (m) => {
      if (m.type() !== "error") return;
      errors++;
      console.error(`console: ${m.text()}`);
    });
    try {
      await page.goto(`${server.url}/?renderer=hd2d&force3d=1`);
      await until(() => page.evaluate(() => !!(window.ffh?.ready && window.ffh.S.view && window.ffh.S.map && window.ffh.S.status?.phase === "human")), "the staged game", 240000, 250);
      for (let i = 0; i < 6; i++) {
        await page.keyboard.press("Escape");
        await sleep(250);
      }
      await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
      await fn(page, st);
    } finally {
      await page.close();
    }
  } finally {
    await server.stop();
  }
}

/** The map around city (x, y): its plate (with the pips) and its figures. */
async function mapShot(page, x, y, name) {
  await page.evaluate(() => window.ffh.units.clearSelection?.());
  for (let i = 0; i < 2; i++) {
    await page.evaluate(([x, y]) => window.ffh.mapView.centerOn(x, y, { animate: false }), [x, y]);
    await sleep(frame());
  }
  const p = await screenOf(page, x, y);
  if (!p) throw new Error(`the city (${x}, ${y}) is off screen`);
  await shoot(page, { x: p.x - 170, y: p.y - 150, w: 340, h: 230 }, name);
  return p;
}

/** The plot tooltip of the city at screen point `p`. */
async function plotTip(page, p, name) {
  await page.mouse.move(p.x, p.y);
  await until(() => page.evaluate(() => /Guards \d\/\d/.test(document.querySelector(".tooltip:not([hidden])")?.textContent ?? window.ffh.mapView.tip?.textContent ?? "")), "the city's tooltip", 180000, 500);
  await sleep(frame());
  // The tooltip's box: the positioned element holding the city line, and its reminder boxes.
  await page.evaluate(() => {
    const line = [...document.querySelectorAll("body *")].filter((e) => e.getClientRects().length && /Guards \d\/\d/.test(e.textContent)).pop();
    let e = line;
    while (e && e !== document.body && !/^(fixed|absolute)$/.test(getComputedStyle(e).position)) e = e.parentElement;
    if (e && e !== document.body) e.setAttribute("data-shot", "plot-tip");
  });
  const tip = await boxOf(page, ['[data-shot="plot-tip"]', ".tip-side:not([hidden])"], 8);
  const x0 = Math.min(p.x - 60, tip.x), y0 = Math.min(p.y - 60, tip.y);
  await shoot(page, { x: x0, y: y0, w: Math.max(p.x + 60, tip.x + tip.w) - x0, h: Math.max(p.y + 40, tip.y + tip.h) - y0 }, name);
  console.log(`  ${await tipText(page)}`);
  await hideTips(page);
}

/** Opens city `id`'s screen. */
async function openCity(page, id) {
  await page.evaluate((id) => window.ffh.emit("open-city", id), id);
  await until(() => page.evaluate(() => !!document.querySelector(".modal.city-screen .chip.guards")), "the city screen's Guards chip", 60000);
  await sleep(1500);
}

async function closeCity(page) {
  for (let i = 0; i < 3; i++) {
    await page.keyboard.press("Escape");
    await sleep(300);
  }
}

/** Hovers `sel` (scrolled into view) and crops it with its tooltip and reminder boxes. */
async function hoverShot(page, sel, name, re, also = []) {
  await page.evaluate((s) => document.querySelector(s).scrollIntoView({ block: "center" }), sel);
  await sleep(600);
  const r = await page.evaluate((s) => {
    const e = document.querySelector(s);
    const b = e.getBoundingClientRect();
    const top = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2);
    return { x: b.left + b.width / 2, y: b.top + b.height / 2, w: b.width, h: b.height, top: top ? `${top.tagName}.${top.className}` : null };
  }, sel);
  console.log(`  hover ${sel}: ${JSON.stringify(r)}`);
  await page.mouse.move(r.x - 3, r.y);
  await page.mouse.move(r.x, r.y);
  await until(() => page.evaluate((src) => new RegExp(src).test([...document.querySelectorAll(".tooltip:not([hidden])")].map((t) => t.textContent).join(" ")), re.source), `the tooltip of ${sel}`, 30000, 250);
  await sleep(800);
  await shoot(page, await boxOf(page, [sel, ...also, ...TIP], 8), name);
  console.log(`  ${await tipText(page)}`);
  await hideTips(page);
}

/** The building chip `name` of the open city screen, marked for a selector. */
async function buildingChip(page, name) {
  const ok = await page.evaluate((n) => {
    const chip = [...document.querySelectorAll(".modal.city-screen .chip")].find((c) => c.textContent.replace(/\s+/g, " ").trim().replace(/^\W+/, "") === n);
    if (chip) chip.setAttribute("data-shot", "building");
    return !!chip;
  }, name);
  if (!ok) throw new Error(`no ${name} chip in the city screen`);
  return '.modal.city-screen .chip[data-shot="building"]';
}

async function shots(browser, bin, saves) {
  await onStage(browser, bin, saves, "guards", async (page, st) => {
    await mapShot(page, st.x, st.y, "guards-map.png");
    // The tooltip opens below the pointer: the city in the upper part of the view first.
    await page.evaluate(([x, y]) => window.ffh.mapView.centerOn(x, y - 3, { animate: false }), [st.x, st.y]);
    await sleep(frame());
    const p = await screenOf(page, st.x, st.y);
    if (!p) throw new Error("the city is off screen");
    await plotTip(page, p, "guards-tooltip.png");
    await openCity(page, st.city);
    await hoverShot(page, ".modal.city-screen .chip.guards", "guards-city.png", /Next guard/);
    await hoverShot(page, await buildingChip(page, "Walls"), "walls-help.png", /Guards/);
    await closeCity(page);
    // The Squads dialog of the city's plot: its guards selected.
    await page.evaluate((ids) => window.ffh.units.select(ids, { center: true }), st.guards);
    await sleep(1500);
    console.log(`  selection: ${await page.evaluate(() => JSON.stringify(window.ffh.S.sel))}; open dialogs: ${await page.evaluate(() => document.querySelectorAll(".modal").length)}`);
    await page.evaluate(() => window.ffh.units.openSquads());
    try {
      await until(() => page.evaluate(() => !!document.querySelector('.modal[data-tag="squads"] .sq-card.guard')), "the Squads dialog's guard squad", 60000);
    } catch (e) {
      console.error(`  the Squads dialog: ${await page.evaluate(() => document.querySelector('.modal[data-tag="squads"]')?.textContent ?? "none")}`);
      throw e;
    }
    await sleep(1500);
    await shoot(page, await boxOf(page, ['.modal[data-tag="squads"] .sq-card.guard'], 48), "guards-squads.png");
    await page.keyboard.press("Escape");
  });
  await onStage(browser, bin, saves, "siege-hunger", async (page, st) => {
    const c = await page.evaluate((id) => window.ffh.S.view.cities.find((c) => c.id === id), st.city);
    if (!c?.guards) throw new Error(`no guards in the besieged city: ${JSON.stringify(c)}`);
    console.log(`besieged city: ${c.guards.name} ${c.guards.alive}/${c.guards.of}, besieged ${c.besieged}`);
    await mapShot(page, c.x, c.y, "siege-map.png");
    await openCity(page, st.city);
    await hoverShot(page, ".modal.city-screen .chip.besieged", "siege-city.png", /Besieged by/, [".modal.city-screen .chip.guards"]);
    await hoverShot(page, ".modal.city-screen .chip.guards", "siege-guards-tip.png", /No muster while besieged/);
    await hoverShot(page, await buildingChip(page, "Palisade"), "palisade-help.png", /Guards/);
    await closeCity(page);
    // The unit panel with the city's guards selected: each row says `guard`.
    const guards = await page.evaluate(([x, y]) => [...window.ffh.S.units.values()].filter((u) => u.guard && u.x === x && u.y === y).map((u) => u.id), [c.x, c.y]);
    await page.evaluate((ids) => window.ffh.units.select(ids, { center: true }), guards);
    await until(() => page.evaluate(() => /guard/.test(document.querySelector("#unit-panel")?.textContent ?? "")), "the unit panel with the guards", 60000);
    await sleep(frame());
    await shoot(page, await boxOf(page, ["#unit-panel"], 4), "siege-guard-row.png");
  });
}

async function main() {
  const bin = findBin(args.bin);
  const pw = await loadPlaywright();
  if (!pw) return skipped("guards-shots", "no playwright package");
  const saves = tempDir("guards-shots");
  const browser = await pw.chromium.launch(chromiumLaunch(!!args.gpu));
  try {
    await shots(browser, bin, saves);
  } finally {
    await browser.close();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  console.log(`guards-shots: written to ${path.relative(process.cwd(), OUT) || OUT}${errors ? ` (${errors} console errors)` : ""}`);
  return errors ? 1 : 0;
}

main().then(
  (code) => process.exit(code ?? 0),
  (e) => {
    console.error(e);
    process.exit(1);
  },
);
