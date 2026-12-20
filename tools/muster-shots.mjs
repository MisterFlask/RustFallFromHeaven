#!/usr/bin/env node
// Screenshots of the Muster order (docs/MUSTER.md, sections 3 and 10; CLAUDE.md, "Show UI changes
// in a screenshot"): a new game on the HD-2D map (`?renderer=hd2d&force3d=1`; SwiftShader here
// unless --gpu), its capital founded where the settler stands (the starting armies stand in it),
// one army mustering two units; crops at deviceScaleFactor 2.
//
//   node tools/muster-shots.mjs --bin <built>/ffh-play [--out docs/shots/muster]
//                               [--assets crates/ffh-play/assets] [--seed N] [--gpu]
//                               [--only a,b,..]   (parts: muster, commissions, civics)
//
// Part `muster` (a new game):
// - muster-dialog.png: the Muster dialog: the army's units by type, who pays, its orders with
//   their turns, what the city trains with its turns, three units picked.
// - muster-army-card.png: the army's card on the Armies screen: its muster line and End muster.
// - muster-city-queue.png: the capital's production queue: the labelled picks, then its own order.
//
// Part `commissions`, on the `muster` stage (crates/ffh-play/src/stage/muster.rs: Military State,
// three cities, a commissioned army mustering from the pool, two armies of Warriors past the
// allowance):
// - armies-commissions.png: the Armies screen's head (commissions, soldiers) and its first card
//   (an army that may be given a commission).
// - armies-commissioned-card.png: the commissioned army's card and roster.
// - armies-soldiers-calc.png, armies-commissions-calc.png: the head with each line's calculation.
// - muster-dialog-pool.png: its Muster dialog: `Paid by: the pool`, the places, the pool's turns.
// - finance-soldier-upkeep.png: the finance screen's gold lines, the curve's calculation open.
// Part `civics`, on the `muster-civic` stage (the same armies, the civic not adopted):
// - civics-military-state-preview.png: the civics preview of Military State (`3 armies will be
//   commissioned.`), under the columns.
// - civics-military-state.png: the civic's tooltip and the keyword's reminder.

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, stage, until, skipped, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", assets: "value", seed: "value", gpu: "flag", only: "value" });
const ONLY = args.only ? new Set(args.only.split(",")) : null;
const want = (part) => !ONLY || ONLY.has(part);
const OUT = path.resolve(args.out ?? path.join(ROOT, "docs", "shots", "muster"));
const ASSETS = path.resolve(args.assets ?? path.join(ROOT, "crates", "ffh-play", "assets"));
// A phone-sized page: the dialogs as a phone shows them.
const VIEW = { width: 430, height: 1200 };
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

/** Shows the tooltip of `sel` as a pointer over it, and waits for it. */
async function hover(page, sel) {
  await page.evaluate((sel) => {
    const e = document.querySelector(sel);
    const r = e.getBoundingClientRect();
    // (At its last line: the tooltip opens below the whole text.)
    const at = { clientX: r.left + 10, clientY: r.bottom - 3 };
    e.dispatchEvent(new MouseEvent("mouseenter", { ...at, bubbles: false }));
    e.dispatchEvent(new MouseEvent("mouseover", { ...at, bubbles: true }));
    e.dispatchEvent(new MouseEvent("mousemove", { ...at, bubbles: true }));
  }, sel);
  await until(() => page.evaluate(() => [...document.querySelectorAll(".richtip")].some((e) => !e.hidden)), `the tooltip of ${sel}`, 15000);
  await sleep(600);
}

/** The visible tooltip and its reminder boxes, as selectors for `boxOf`. */
const TIP = [".richtip:not([hidden])", ".tip-side:not([hidden])"];

/** Closes every dialog and toast. */
async function clear(page) {
  for (let i = 0; i < 6; i++) {
    await page.keyboard.press("Escape");
    await sleep(200);
  }
  await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
}

/** Serves staged game `kind` on the HD-2D map and runs `f(page, st)`. */
async function onStage(browser, bin, saves, kind, f) {
  const st = await stage(bin, kind, path.join(saves, `staged-${kind}`));
  console.log(`staged ${kind}`);
  const server = await startServer({ bin, saves, extra: ["--load", st.save, "--assets", ASSETS] });
  console.log(`serving ${kind}`);
  try {
    const page = await browser.newPage({ viewport: VIEW, deviceScaleFactor: 2, hasTouch: true, isMobile: true });
    page.on("pageerror", (e) => console.error(`page error: ${e.message}`));
    page.on("console", (m) => m.type() === "error" && console.error(`console: ${m.text()}`));
    await page.addInitScript(() => localStorage.setItem("ffh.music", JSON.stringify({ on: false })));
    try {
      await page.goto(`${server.url}/?renderer=hd2d&force3d=1`);
      await until(() => page.evaluate(() => !!(window.ffh?.ready && window.ffh.S.view && window.ffh.S.map && window.ffh.S.status?.phase === "human")), "the staged game", 240000, 250);
      console.log(`${kind} loaded`);
      await sleep(args.gpu ? 2500 : 8000);
      await clear(page);
      await f(page, st);
    } finally {
      await page.close();
    }
  } finally {
    await server.stop();
  }
}

/** Part `commissions` (the module comment). */
async function shotsCommissions(browser, bin, saves) {
  await onStage(browser, bin, saves, "muster", async (page, st) => {
    const press = (sel) => page.evaluate((s) => document.querySelector(s).click(), sel);
    await page.evaluate(() => void window.ffh.openScreen("armies"));
    const card = `.army-card[data-army="${st.army}"]`;
    await until(() => page.evaluate((s) => !!document.querySelector(`${s} .army-roster summary`) && !!document.querySelector(".army-head .soldier-line"), card), "the Armies screen's head and the commissioned card", 90000);
    await sleep(800);
    // The screen as it is: the head's lines, then the top (commissioned) army's card.
    await page.evaluate(() => {
      const body = document.querySelector('.modal[data-tag="armies"] .modal-body');
      if (body) body.scrollTop = 0;
    });
    await sleep(400);
    const top = await page.evaluate(() => document.querySelector(".army-list .army-card").dataset.army);
    await shoot(page, await boxOf(page, ['.modal[data-tag="armies"] .modal-head', ".army-head", `.army-card[data-army="${top}"]`], 6), "armies-commissions.png");
    // The commissioned army's card with the optional unit roster expanded.
    await press(`${card} .army-roster summary`);
    await page.evaluate((s) => document.querySelector(s).scrollIntoView({ block: "start" }), card);
    await sleep(400);
    await shoot(page, await boxOf(page, [card], 6), "armies-commissioned-card.png");
    await page.evaluate(() => {
      const body = document.querySelector('.modal[data-tag="armies"] .modal-body');
      if (body) body.scrollTop = 0;
    });
    await sleep(400);
    // Each head line's calculation (the tooltip opens below the line, over the card).
    await hover(page, ".army-head .soldier-line");
    await shoot(page, await boxOf(page, [".army-head", ...TIP], 6), "armies-soldiers-calc.png");
    await clear(page);
    await page.evaluate(() => void window.ffh.openScreen("armies"));
    await until(() => page.evaluate(() => !!document.querySelector(".army-head .commission-line")), "the Armies screen's head", 90000);
    await sleep(500);
    await page.evaluate(() => {
      const body = document.querySelector('.modal[data-tag="armies"] .modal-body');
      if (body) body.scrollTop = 0;
    });
    await sleep(300);
    await hover(page, ".army-head .commission-line");
    await shoot(page, await boxOf(page, [".army-head", ...TIP], 6), "armies-commissions-calc.png");
    await clear(page);
    // The Muster dialog of the commissioned army (with two picks staged to show live places/turns).
    await page.evaluate(() => void window.ffh.openScreen("armies"));
    await until(() => page.evaluate((s) => !!document.querySelector(`${s} button.muster-open`), card), "the card's Muster", 60000);
    await sleep(500);
    await press(`${card} button.muster-open`);
    await until(() => page.evaluate(() => !!document.querySelector('.modal[data-tag="muster"] .muster-places')), "the pool's Muster dialog", 60000);
    await sleep(400);
    await page.evaluate(() => {
      const plus = document.querySelector('.modal[data-tag="muster"] .muster-option button:not(:disabled)');
      if (plus) {
        plus.click();
        plus.click();
      }
    });
    await sleep(400);
    await shoot(page, await boxOf(page, ['.modal[data-tag="muster"]'], 4), "muster-dialog-pool.png");
    await clear(page);
    // The unit panel for the selected commissioned army (Next/Reserve gallery, Muster…, Remove commission)
    // and the top HUD bar (Muster pool levy & Soldier upkeep warning pills).
    await page.evaluate((armyId) => {
      const a = (window.ffh.S.view.armies ?? []).find((x) => x.id === armyId);
      if (a) window.ffh.units.select(a.units, { center: true });
    }, st.army);
    await until(() => page.evaluate(() => !!document.querySelector('#unit-panel button.action[data-type="muster"]') && !!document.querySelector("#muster-pool-button")), "the commissioned army unit panel and HUD pills", 60000);
    await page.evaluate(() => {
      if (document.body.classList.contains("pad-map")) document.querySelector("#side-toggle")?.click();
    });
    await sleep(600);
    await shoot(page, await boxOf(page, ["#side"], 4), "muster-unit-panel.png");
    await shoot(page, await boxOf(page, ["#top"], 2), "hud-military-state.png");
    await clear(page);
    // The finance screen's gold lines.
    await page.evaluate(() => void window.ffh.openScreen("finance"));
    await until(() => page.evaluate(() => !!document.querySelector('.modal[data-tag="finance"] td.finance-calc')), "the finance screen's curve line", 60000);
    await sleep(600);
    await page.evaluate(() => document.querySelector('.modal[data-tag="finance"] table.finance').scrollIntoView({ block: "start" }));
    await sleep(300);
    await hover(page, '.modal[data-tag="finance"] td.finance-calc');
    await shoot(page, await boxOf(page, ['.modal[data-tag="finance"] table.finance', ...TIP], 6), "finance-soldier-upkeep.png");
    await clear(page);
  });
}

/** Part `civics` (the module comment). */
async function shotsCivics(browser, bin, saves) {
  await onStage(browser, bin, saves, "muster-civic", async (page, st) => {
    await page.evaluate(() => void window.ffh.openScreen("civics"));
    const btn = `.modal[data-tag="civics"] button.civic[data-civic="${st.civic}"]`;
    await until(() => page.evaluate((s) => !!document.querySelector(s) && !document.querySelector(s).disabled, btn), "Military State on the civics screen", 60000);
    await sleep(500);
    await page.evaluate((s) => document.querySelector(s).click(), btn);
    await until(() => page.evaluate(() => !!document.querySelector('.modal[data-tag="civics"] .civic-rule-change.commissions')), "the preview's commission line", 60000);
    await sleep(600);
    // The preview, where the screen has it: under the columns.
    const summary = '.modal[data-tag="civics"] .civic-summary';
    await page.evaluate((s) => document.querySelector(s).scrollIntoView({ block: "end" }), summary);
    await sleep(400);
    const sum = await boxOf(page, [summary], 6);
    // (With the end of the columns above it.)
    await shoot(page, { x: sum.x, y: sum.y - 240, w: sum.w, h: sum.h + 240 }, "civics-military-state-preview.png");
    // The civic's tooltip and the keyword's reminder (they open below the button).
    await page.evaluate((s) => document.querySelector(s).scrollIntoView({ block: "start" }), btn);
    await sleep(400);
    await hover(page, btn);
    await shoot(page, await boxOf(page, [btn, ...TIP], 6), "civics-military-state.png");
    await clear(page);
  });
}

async function main() {
  const bin = findBin(args.bin);
  const pw = await loadPlaywright();
  if (!pw) return skipped("muster-shots", "no playwright package");
  fs.mkdirSync(OUT, { recursive: true });
  const saves = tempDir("muster-shots");
  const browser = await pw.chromium.launch(chromiumLaunch(!!args.gpu));
  try {
    if (want("muster")) await shotsMuster(browser, bin, saves);
    if (want("commissions")) await shotsCommissions(browser, bin, saves);
    if (want("civics")) await shotsCivics(browser, bin, saves);
  } finally {
    await browser.close();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  console.log(`muster-shots: written to ${path.relative(process.cwd(), OUT) || OUT}`);
  return 0;
}

/** Part `muster` (the module comment): a new game. */
async function shotsMuster(browser, bin, saves) {
  const seed = String(args.seed ?? 3);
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
  }
}

main().then(
  (code) => process.exit(code ?? 0),
  (e) => {
    console.error(`muster-shots: FAILED: ${e.stack ?? e}`);
    process.exit(1);
  },
);
