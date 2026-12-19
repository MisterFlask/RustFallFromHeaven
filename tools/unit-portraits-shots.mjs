#!/usr/bin/env node
// Screenshots of the selection's card with its portraits (docs/HUMAN.md, "Units"; CLAUDE.md,
// "Show UI changes in a screenshot"): a new game at turn 0 on the HD-2D map
// (`?renderer=hd2d&force3d=1`; SwiftShader here unless --gpu), crops at deviceScaleFactor 2.
//
//   node tools/unit-portraits-shots.mjs --bin <built>/ffh-play [--out target/unit-portraits-shots]
//                                       [--assets crates/ffh-play/assets] [--seed N] [--gpu]
//
// - all.png: every unit of the start plot selected: the card's gallery of portraits, grouped by
//   squad, the strip of the plot's units over the card (all lit), with a little of the map above.
// - one-squad.png: one army's group selected: its portraits in the card, every unit of the plot
//   in the strip over it, the group's lit.
// - one-unit.png: one unit selected: its big portrait, its numbers, the strip with it lit.
// - modal.png: a tile clicked: that unit's card in its dialog, the reminders beside it.
// - tip.png: a tile hovered: the short tooltip.
// - dense.png: the gallery of more than 12 (the start's tiles cloned in the page to 26: the dense
//   size and the gallery's own scroll; the plot holds 6: the Settler and the field squad).
// - phone-all.png, phone-squad.png, phone-one.png, phone-modal.png: every unit, one army (the
//   others in the card's strip, labelled: the strip is under the gallery there and leaves its
//   units out), one unit (the name line's `details`) and the dialog at
//   844 x 390 (a phone on its side), whole frames.
// - phone-upright.png: every unit selected at 390 x 844, whole frame.

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, until, skipped, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", assets: "value", seed: "value", gpu: "flag" });
const OUT = path.resolve(args.out ?? path.join(ROOT, "target", "unit-portraits-shots"));
const ASSETS = path.resolve(args.assets ?? path.join(ROOT, "crates", "ffh-play", "assets"));
const WIDE = { width: 1366, height: 768 };
const PHONE = { width: 844, height: 390 };
const UPRIGHT = { width: 390, height: 844 };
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

/** The union of the boxes `sels` match (CSS px), with `pad`; null when nothing shows. */
async function boxOf(page, sels, pad = 8) {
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
    return x0 === Infinity ? null : { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
  }, sels);
  if (!r) throw new Error(`nothing matches ${sels.join(", ")}`);
  return { x: r.x - pad, y: r.y - pad, w: r.w + 2 * pad, h: r.h + 2 * pad };
}

/** A crop of the CSS-px rectangle {x, y, w, h}, clamped to the viewport; null: the whole frame. */
async function shoot(page, r, name) {
  const vp = page.viewportSize();
  if (!r) {
    await page.screenshot({ path: path.join(OUT, name), timeout: 300000 });
    console.log(`${name}: ${vp.width} x ${vp.height} CSS px (whole frame)`);
    return;
  }
  const x = Math.max(0, Math.floor(r.x));
  const y = Math.max(0, Math.floor(r.y));
  const w = Math.min(Math.ceil(r.w + Math.min(0, r.x)), vp.width - x);
  const h = Math.min(Math.ceil(r.h + Math.min(0, r.y)), vp.height - y);
  await page.screenshot({ path: path.join(OUT, name), clip: { x, y, width: w, height: h }, timeout: 300000 });
  console.log(`${name}: ${w} x ${h} CSS px`);
}

/** The pointer off the card and no tooltip left (a tooltip of a node that was redrawn stays). */
async function calm(page) {
  // (Over the top bar's turn label: no tooltip there, and not over the map, whose hover draws a path.)
  const at = await page.evaluate(() => { const r = document.querySelector("#top")?.getBoundingClientRect(); return r ? { x: r.left + 60, y: r.top + 20 } : { x: 4, y: 4 }; });
  await page.mouse.move(at.x, at.y);
  await page.evaluate(() => document.querySelectorAll(".tooltip, .tip-side").forEach((e) => (e.hidden = true)));
}

async function settle(page) {
  for (let i = 0; i < 6; i++) {
    await page.keyboard.press("Escape");
    await sleep(250);
  }
  await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
}

/** A page on the served game, the HD-2D map, at `viewport`; the start plot's units. */
async function openGame(browser, url, viewport) {
  const page = await browser.newPage({ viewport, deviceScaleFactor: 2 });
  page.on("pageerror", (e) => console.error(`page error: ${e.message}`));
  page.on("console", (m) => m.type() === "error" && console.error(`console: ${m.text()}`));
  await page.goto(`${url}/?renderer=hd2d&force3d=1`);
  await until(() => page.evaluate(() => !!(window.ffh?.ready && window.ffh.S.view && window.ffh.S.map && window.ffh.S.status?.phase === "human")), "the new game", 240000, 250);
  await sleep(3000);
  await settle(page);
  const at = await page.evaluate(() => {
    const S = window.ffh.S;
    const me = S.view.me.player;
    const mine = [...S.units.values()].filter((u) => u.owner === me);
    const settler = mine.find((u) => /SETTLER/.test(S.data.tables.UnitType[u.type]?.type ?? "")) ?? mine[0];
    const here = mine.filter((u) => u.x === settler.x && u.y === settler.y);
    return { x: settler.x, y: settler.y, ids: here.map((u) => u.id), settler: settler.id, n: here.length };
  });
  return { page, at };
}

/** Selects `ids` (or group `group`) and waits for the card with the `group` reply drawn. */
async function selectAndWait(page, { ids = null, group = null }, what) {
  await calm(page);
  await page.evaluate(([ids, group]) => (ids ? window.ffh.units.select(ids, { center: true }) : window.ffh.units.selectGroup(group)), [ids, group]);
  await until(() => page.evaluate(() => !!document.querySelector("#unit-panel .iso-card") && !!document.querySelector("#unit-panel button.action")), what, 60000);
  await sleep(800);
  await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
}

/** The map around the plot over the card: the view centred a little south of (x, y). */
async function mapOver(page, x, y) {
  await page.evaluate(([x, y]) => window.ffh.mapView.centerOn(x, y + 2, { animate: false }), [x, y]);
  await sleep(frame());
}

/** A unit of the selection's gallery to open: one with promotions or keywords if any. */
function pickShown(page) {
  return page.evaluate(() => {
    const tiles = [...document.querySelectorAll("#unit-panel .iso-gallery .unit-chip.portrait")].map((e) => Number(e.dataset.unit));
    const S = window.ffh.S;
    return tiles.find((id) => (S.units.get(id)?.promotions ?? []).length) ?? tiles[0];
  });
}

async function wide(browser, url) {
  const { page, at } = await openGame(browser, url, WIDE);
  try {
    console.log(`start plot (${at.x}, ${at.y}): ${at.n} units`);
    // (1) Every unit selected.
    await selectAndWait(page, { ids: at.ids }, "the card with every unit");
    await until(() => page.evaluate((n) => document.querySelectorAll("#unit-panel .iso-gallery .unit-chip.portrait").length === n, at.n), "a portrait per unit", 30000);
    await mapOver(page, at.x, at.y);
    const card = await boxOf(page, ["#side"], 6);
    await shoot(page, { x: card.x, y: card.y - 160, w: Math.min(card.w, 900), h: card.h + 160 }, "all.png");
    // (5) The short tip of a tile.
    const tile = "#unit-panel .iso-gallery .unit-chip.portrait";
    await page.hover(tile);
    await until(() => page.evaluate(() => !document.querySelector(".tooltip.richtip")?.hidden), "the tile's tooltip", 15000);
    await sleep(400);
    await shoot(page, await boxOf(page, [tile, ".tooltip.richtip:not([hidden])"], 8), "tip.png");
    await page.mouse.move(5, 5);
    // (4) A tile clicked: the dialog.
    const id = await pickShown(page);
    await page.click(`#unit-panel .iso-gallery .unit-chip.portrait[data-unit="${id}"]`);
    await until(() => page.evaluate(() => !!document.querySelector('.modal[data-tag="unit-card"] .unit-card')), "the unit's dialog", 30000);
    await sleep(800);
    await shoot(page, await boxOf(page, ['.modal[data-tag="unit-card"]'], 4), "modal.png");
    await page.keyboard.press("Escape");
    await until(() => page.evaluate(() => !document.querySelector('.modal[data-tag="unit-card"]')), "the dialog closed by Escape", 10000);
    // (Dense) The gallery of 26: the start's tiles cloned in the page.
    await page.evaluate(() => {
      const g = document.querySelector("#unit-panel .iso-gallery");
      g.classList.add("dense");
      const units = [...g.querySelectorAll(".strip-units")].pop() ?? g;
      const tiles = [...g.querySelectorAll(".unit-chip.portrait")];
      for (let i = tiles.length; i < 26; i++) units.append(tiles[i % tiles.length].cloneNode(true));
      // (The page draws a dense gallery's figures at 34 px; these were drawn at 48.)
      g.querySelectorAll(".unit-chip.portrait .figure").forEach((f) => (f.style.zoom = "0.71"));
    });
    await sleep(500);
    await calm(page);
    const dense = await page.evaluate(() => {
      const g = document.querySelector("#unit-panel .iso-gallery");
      return { scrolls: g.scrollHeight > g.clientHeight + 1, h: g.clientHeight, sh: g.scrollHeight };
    });
    console.log(`dense gallery: ${dense.scrolls ? "scrolls" : "does not scroll"} (${dense.h} of ${dense.sh} px)`);
    await shoot(page, await boxOf(page, ["#side"], 6), "dense.png");
    // (2) One army's group: its portraits in the card, the plot's units in the strip, the group's lit.
    const group = await page.evaluate((settler) => {
      const S = window.ffh.S;
      const u = [...S.units.values()].find((u) => u.owner === S.view.me.player && u.id !== settler && u.x === S.units.get(settler).x && u.y === S.units.get(settler).y && u.army !== null && u.army !== undefined);
      return u?.group ?? null;
    }, at.settler);
    if (group === null) throw new Error("no army on the start plot");
    await selectAndWait(page, { group }, "the card with one army");
    await until(() => page.evaluate(() => !!document.querySelector("#unit-panel .iso-strip .unit-chip")), "the strip of the plot's units", 30000);
    await sleep(frame());
    await calm(page);
    const side = await boxOf(page, ["#side", "#unit-panel .iso-strip"], 6);
    await shoot(page, { x: side.x, y: side.y, w: Math.min(side.w, 900), h: side.h }, "one-squad.png");
    // (3) One unit.
    await selectAndWait(page, { ids: [at.settler] }, "the card with one unit");
    await sleep(frame());
    await calm(page);
    const one = await boxOf(page, ["#side", "#unit-panel .iso-strip"], 6);
    await shoot(page, { x: one.x, y: one.y, w: Math.min(one.w, 900), h: one.h }, "one-unit.png");
  } finally {
    await page.close();
  }
}

async function phone(browser, url, viewport, names) {
  const { page, at } = await openGame(browser, url, viewport);
  try {
    await selectAndWait(page, { ids: at.ids }, "the card with every unit (phone)");
    await sleep(frame());
    await calm(page);
    await shoot(page, null, names.all);
    if (names.squad) {
      // One army: the others in the card's strip, under the gallery.
      const group = await page.evaluate((settler) => {
        const S = window.ffh.S;
        const s = S.units.get(settler);
        return [...S.units.values()].find((u) => u.owner === S.view.me.player && u.id !== settler && u.x === s.x && u.y === s.y && u.army !== null && u.army !== undefined)?.group ?? null;
      }, at.settler);
      await selectAndWait(page, { group }, "the card with one army (phone)");
      await sleep(frame());
      await calm(page);
      await shoot(page, null, names.squad);
      await selectAndWait(page, { ids: at.ids }, "the card with every unit again (phone)");
    }
    if (names.one) {
      // One unit: no portrait on a phone, the name line's link opens its card.
      await selectAndWait(page, { ids: [at.settler] }, "the card with one unit (phone)");
      await until(() => page.evaluate(() => !!document.querySelector("#unit-panel .iso-name .unit-details")?.getClientRects().length), "the name line's details link (phone)", 30000);
      await sleep(frame());
      await calm(page);
      await shoot(page, null, names.one);
      await selectAndWait(page, { ids: at.ids }, "the card with every unit again (phone)");
    }
    if (!names.modal) return;
    const id = await pickShown(page);
    await page.evaluate((id) => window.ffh.units.openUnitCard(id), id);
    await until(() => page.evaluate(() => !!document.querySelector('.modal[data-tag="unit-card"] .unit-card')), "the unit's dialog (phone)", 30000);
    await sleep(800);
    await shoot(page, null, names.modal);
    const fit = await page.evaluate(() => {
      const m = document.querySelector('.modal[data-tag="unit-card"]');
      const b = m.querySelector(".modal-buttons button").getBoundingClientRect();
      const body = m.querySelector(".modal-body");
      return { closeIn: b.bottom <= innerHeight && b.top >= 0, scrolls: body.scrollHeight > body.clientHeight + 1 };
    });
    console.log(`phone dialog: Close ${fit.closeIn ? "in view" : "OUT OF VIEW"}, body ${fit.scrolls ? "scrolls" : "fits"}`);
  } finally {
    await page.close();
  }
}

async function main() {
  const bin = findBin(args.bin);
  const pw = await loadPlaywright();
  if (!pw) return skipped("unit-portraits-shots", "no playwright package");
  fs.mkdirSync(OUT, { recursive: true });
  const saves = tempDir("unit-portraits-shots");
  const seed = String(args.seed ?? 3);
  const browser = await pw.chromium.launch(chromiumLaunch(!!args.gpu));
  const server = await startServer({ bin, saves, extra: ["--new", "--seed", seed, "--world", "WORLDSIZE_SMALL", "--assets", ASSETS] });
  try {
    await wide(browser, server.url);
    await phone(browser, server.url, PHONE, { all: "phone-all.png", squad: "phone-squad.png", one: "phone-one.png", modal: "phone-modal.png" });
    await phone(browser, server.url, UPRIGHT, { all: "phone-upright.png" });
  } finally {
    await server.stop();
    await browser.close();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  console.log(`unit-portraits-shots: written to ${path.relative(process.cwd(), OUT) || OUT}`);
  return 0;
}

main().then(
  (code) => process.exit(code ?? 0),
  (e) => {
    console.error(`unit-portraits-shots: FAILED: ${e.stack ?? e}`);
    process.exit(1);
  },
);
