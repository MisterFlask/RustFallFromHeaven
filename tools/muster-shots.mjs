#!/usr/bin/env node
// Screenshots of the Muster order (docs/MUSTER.md, sections 3 and 10; CLAUDE.md, "Show UI changes
// in a screenshot"): a new game on the HD-2D map (`?renderer=hd2d&force3d=1`; SwiftShader here
// unless --gpu), its capital founded where the settler stands (the starting armies stand in it),
// one army mustering two units; crops at deviceScaleFactor 2.
//
//   node tools/muster-shots.mjs --bin <built>/ffh-play [--out docs/shots/muster]
//                               [--assets crates/ffh-play/assets] [--seed N] [--gpu]
//
// - muster-dialog.png: the Muster dialog: the army's units by type, who pays, its orders with
//   their turns, what the city trains with its turns, three units picked.
// - muster-army-card.png: the army's card on the Armies screen: its muster line and End muster.
// - muster-city-queue.png: the capital's production queue: the labelled picks, then its own order.

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, until, skipped, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", assets: "value", seed: "value", gpu: "flag" });
const OUT = path.resolve(args.out ?? path.join(ROOT, "docs", "shots", "muster"));
const ASSETS = path.resolve(args.assets ?? path.join(ROOT, "crates", "ffh-play", "assets"));
// A phone-sized page: the dialogs as a phone shows them.
const VIEW = { width: 430, height: 900 };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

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

/** Closes every dialog and toast. */
async function clear(page) {
  for (let i = 0; i < 6; i++) {
    await page.keyboard.press("Escape");
    await sleep(200);
  }
  await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
}

async function main() {
  const bin = findBin(args.bin);
  const pw = await loadPlaywright();
  if (!pw) return skipped("muster-shots", "no playwright package");
  fs.mkdirSync(OUT, { recursive: true });
  const saves = tempDir("muster-shots");
  const seed = String(args.seed ?? 3);
  const browser = await pw.chromium.launch(chromiumLaunch(!!args.gpu));
  const server = await startServer({ bin, saves, extra: ["--new", "--seed", seed, "--world", "WORLDSIZE_SMALL", "--assets", ASSETS] });
  try {
    const page = await browser.newPage({ viewport: VIEW, deviceScaleFactor: 2, hasTouch: true, isMobile: true });
    page.on("pageerror", (e) => console.error(`page error: ${e.message}`));
    page.on("console", (m) => m.type() === "error" && console.error(`console: ${m.text()}`));
    await page.goto(`${server.url}/?renderer=hd2d&force3d=1`);
    await until(() => page.evaluate(() => !!(window.ffh?.ready && window.ffh.S.view && window.ffh.S.map && window.ffh.S.status?.phase === "human")), "the new game", 240000, 250);
    console.log("game loaded");
    await sleep(3000);
    await clear(page);
    // The capital, where the settler stands.
    const found = await page.evaluate(async () => {
      const { S, api } = window.ffh;
      const me = S.view.me.player;
      const settler = [...S.units.values()].find((u) => u.owner === me && S.data.tables.UnitType[u.type]?.type === "UNIT_SETTLER");
      if (!settler) throw new Error("no settler");
      const c = { c: "mission", units: [settler.id], mission: "MISSION_FOUND", data1: -1, data2: -1, flags: 0, append: false };
      const { c: _, ...fields } = c;
      window.ffh.emit("applied", c, await api.cmd("mission", fields));
      return { x: settler.x, y: settler.y };
    });
    await until(() => page.evaluate(([x, y]) => [...window.ffh.S.cities.values()].some((c) => c.x === x && c.y === y), [found.x, found.y]), "the capital", 60000, 250);
    console.log("capital founded");
    await sleep(1500);
    await clear(page);
    const st = await page.evaluate(async ([x, y]) => {
      const { S, api } = window.ffh;
      const city = [...S.cities.values()].find((c) => c.x === x && c.y === y);
      const armies = (await api.query("armies")).armies.filter((a) => a.x === x && a.y === y);
      if (!armies.length) throw new Error("no army in the capital");
      const army = armies[0];
      const d = await api.query("muster", { army: army.id });
      const ok = d.options.filter((o) => !o.refusal);
      if (!ok.length) throw new Error(`nothing to muster: ${JSON.stringify(d)}`);
      // Two orders placed: the first option twice (the city's turns for each).
      const t = S.data.tables.UnitType[ok[0].type].type;
      window.ffh.emit("applied", { c: "army_muster", army: army.id, units: [t, t] }, await api.cmd("army_muster", { army: army.id, units: [t, t] }));
      // The city's own order, behind the picks.
      const own = S.data.tables.UnitType[ok[ok.length - 1].type].type;
      await api.cmd("push_order", { city: city.id, order: "ORDER_TRAIN", data: own, alt: false, shift: true, ctrl: false });
      return { city: city.id, army: army.id, options: ok.map((o) => o.type) };
    }, [found.x, found.y]);
    console.log(`capital ${st.city}, army ${st.army}, options ${st.options.length}`);
    await sleep(1000);
    // The Armies screen: the army's card.
    await page.evaluate(() => {
      window.ffh.openScreen("armies");
    });
    const card = `.army-card[data-army="${st.army}"]`;
    await until(() => page.evaluate((s) => !!document.querySelector(`${s} .muster-station`), card), "the mustering army's card", 90000);
    await sleep(800);
    await page.evaluate((s) => document.querySelector(s).scrollIntoView({ block: "center" }), card);
    await sleep(400);
    await shoot(page, await boxOf(page, [card], 6), "muster-army-card.png");
    console.log("card shot");
    // The Muster dialog, three units picked.
    // (A click in the page: Playwright's tap waits for frames SwiftShader draws slowly.)
    const press = (sel) => page.evaluate((s) => document.querySelector(s).click(), sel);
    await press(`${card} button.muster-open`);
    await until(() => page.evaluate(() => !!document.querySelector('.modal[data-tag="muster"] .muster-options')), "the Muster dialog", 60000);
    await sleep(600);
    const picks = [st.options[0], st.options[1] ?? st.options[0], st.options[0]];
    for (const t of picks) {
      await press(`.modal[data-tag="muster"] .muster-option[data-type="${t}"] button.muster-add`);
      await sleep(250);
    }
    await sleep(500);
    await shoot(page, await boxOf(page, ['.modal[data-tag="muster"]'], 4), "muster-dialog.png");
    await clear(page);
    // The capital's queue.
    await page.evaluate((id) => {
      window.ffh.emit("open-city", id);
    }, st.city);
    await until(() => page.evaluate(() => !!document.querySelector(".modal ol.queue .muster-tag")), "the city's queue", 60000);
    await sleep(800);
    await page.evaluate(() => document.querySelector(".modal ol.queue").scrollIntoView({ block: "center" }));
    await sleep(400);
    await shoot(page, await boxOf(page, [".modal ol.queue"], 4), "muster-city-queue.png");
    await page.close();
  } finally {
    await server.stop();
    await browser.close();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  console.log(`muster-shots: written to ${path.relative(process.cwd(), OUT) || OUT}`);
  return 0;
}

main().then(
  (code) => process.exit(code ?? 0),
  (e) => {
    console.error(`muster-shots: FAILED: ${e.stack ?? e}`);
    process.exit(1);
  },
);
