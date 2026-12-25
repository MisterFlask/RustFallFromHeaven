#!/usr/bin/env node
// Screenshots of the Council of Esus and Ambush (docs/ENGAGEMENTS.md, "Ambush"; docs/SIEGES.md,
// "Deserters"; docs/RAIDS.md, 14.10): crops at deviceScaleFactor 2 on the HD-2D map
// (`?renderer=hd2d&force3d=1`; SwiftShader here unless --gpu).
//
//   node tools/council-shots.mjs --bin <built>/ffh-play [--out docs/shots/council]
//                                [--assets crates/ffh-play/assets] [--only a,b,..] [--gpu]
//
// On the `council` stages (crates/ffh-play/src/stage/council.rs):
//   city.png      council: the plan of an attack on a city two of whose guards desert
//   plan.png      council-field: the plan of an ambush in the open
//   ambush-1.png  council-field: that ambush watched: the ambusher named
//   ambush-2.png  the two units it hits marked
//   ambush-3.png  the two crossing
//   ambush-4.png  after it, its line in the battle log
//   keyword.png   council-field: the Ambush reminder, open from the plan
//   religion.png  council-peace: the Council's rules in the Religion screen
//   raid.png      council-peace: the question of a deniable raid war

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, stage, until, skipped, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", assets: "value", only: "value", gpu: "flag" });
const ONLY = args.only ? new Set(args.only.split(",")) : null;
const want = (part) => !ONLY || ONLY.has(part);
const OUT = path.resolve(args.out ?? path.join(ROOT, "docs", "shots", "council"));
const ASSETS = path.resolve(args.assets ?? path.join(ROOT, "crates", "ffh-play", "assets"));
const VIEW = { width: 1100, height: 880 };
const TIP = [".tooltip:not([hidden])", ".tip-side:not([hidden])"];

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

/** Shows the tooltip (or the card's description) of `sel` as a pointer over it. */
async function hover(page, sel, { tip = true } = {}) {
  await page.evaluate((sel) => {
    const e = document.querySelector(sel);
    e.scrollIntoView({ block: "center" });
    const r = e.getBoundingClientRect();
    const at = { clientX: r.left + 10, clientY: r.top > innerHeight / 2 ? r.top + 4 : r.bottom - 6 };
    e.dispatchEvent(new MouseEvent("mouseenter", { ...at, bubbles: false }));
    e.dispatchEvent(new MouseEvent("mouseover", { ...at, bubbles: true }));
    e.dispatchEvent(new MouseEvent("mousemove", { ...at, bubbles: true }));
  }, sel);
  if (tip) await until(() => page.evaluate(() => [...document.querySelectorAll(".tooltip, .tip-side")].some((e) => !e.hidden)), `the tooltip of ${sel}`, 15000);
  await sleep(600);
}

async function unhover(page, sel) {
  await page.evaluate((sel) => {
    const e = document.querySelector(sel);
    e?.dispatchEvent(new MouseEvent("mouseleave", { bubbles: false }));
    e?.dispatchEvent(new MouseEvent("mouseout", { bubbles: true }));
  }, sel);
  await page.mouse.move(4, 4);
  await sleep(300);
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
      await sleep(args.gpu ? 2500 : 15000);
      if (!keep) await settle(page);
      await f(page, st);
    } finally {
      await page.close();
    }
  } finally {
    await server.stop();
  }
}

/** Opens Foreign affairs and marks the rival's row (`#shot-row`). */
async function affairsRow(page, rival, what) {
  await page.evaluate(() => void window.ffh.openScreen("diplomacy"));
  await until(() => page.evaluate((p) => !!document.querySelector(`.modal[data-tag="diplomacy"] tr[data-player="${p}"]`), rival), `Foreign affairs' row (${what})`, 30000);
  await sleep(600);
  await page.evaluate((p) => {
    const r = document.querySelector(`.modal[data-tag="diplomacy"] tr[data-player="${p}"]`);
    r.id = "shot-row";
    r.scrollIntoView({ block: "center" });
  }, rival);
  await sleep(300);
}


/** Opens the war question of the marked row (`Declare war`) and marks it (`#shot-modal`). */
async function warQuestion(page) {
  await page.click("#shot-row button[data-war]");
  await until(() => page.evaluate(() => [...document.querySelectorAll("#modals .modal")].some((m) => /Declare war on/.test(m.textContent))), "the war question", 20000);
  await sleep(600);
  await page.evaluate(() => {
    const m = [...document.querySelectorAll("#modals .modal")].find((m) => /Declare war on/.test(m.textContent));
    m.id = "shot-modal";
  });
}

const HEAD = '.modal[data-tag="diplomacy"] table.diplo tr:first-child';

/** Opens the plan of the staged army's attack on `(x, y)`, once `sel` is on it. */
async function planOn(page, st, x, y, sel) {
  await page.evaluate(async ({ army, x, y }) => {
    const m = await import("/app/engagements.js");
    void m.openPlan({ army }, { x, y });
  }, { army: st.army, x, y });
  await until(() => page.evaluate((sel) => !!document.querySelector(sel), sel), `the plan's ${sel}`, 60000);
  await sleep(1500);
}

async function shotsPlan(browser, bin, saves) {
  await onStage(browser, bin, saves, "council", async (page, st) => {
    await planOn(page, st, st.x, st.y, "#battle .bt-deserters");
    if (await page.evaluate(() => !!document.querySelector("#battle .bt-ambush .kw-chip"))) throw new Error("an ambush on a city");
    await crop(page, ["#battle .bt-sidepnl.right"], "city.png", { maxW: 760 });
  });
}

async function shotsField(browser, bin, saves) {
  await onStage(browser, bin, saves, "council-field", async (page, st) => {
    await planOn(page, st, st.fx, st.fy, "#battle .bt-ambush .kw-chip");
    if (want("plan")) await crop(page, ["#battle"], "plan.png", { maxW: 1100 });
    if (want("keyword")) {
      await page.hover("#battle .bt-ambush .kw-chip");
      await until(() => page.evaluate(() => [...document.querySelectorAll(".tooltip, .tip-side")].some((e) => !e.hidden)), "the keyword's reminder", 15000);
      await sleep(600);
      await crop(page, ["#battle .bt-sidepnl.right", ...TIP], "keyword.png", { maxW: 760 });
    }
  });
}

async function shotsAmbush(browser, bin, saves) {
  await onStage(browser, bin, saves, "council-field", async (page, st) => {
    await planOn(page, st, st.fx, st.fy, "#battle .bt-ambush .kw-chip");
    await page.click('#battle [data-key="watch-watch"], #battle button[title="Attack, then watch the battle"]');
    await page.click('#battle button[title^="Attack [Enter]"]');
    await until(() => page.evaluate(() => !!window.ffh.battle?.watch?.state().ready), "the replay", 60000);
    // (The snaps' own clock: nothing moves between the moments.)
    const at = await page.evaluate(() => {
      const w = window.ffh.battle.watch;
      w.manual(true);
      const i = w.find((e) => e.kind === "Ambush");
      const e = w.log.events[i];
      return { i, by: w.name(e.actor), units: e.units.map((b) => w.name(b)) };
    });
    console.log(`ambush: event ${at.i}, ${at.by}: ${at.units.join(", ")}`);
    // (ms past the swap: battle_ambush.js `AMBUSH`.)
    for (const [n, ms] of [[1, -750], [2, -100], [3, 260], [4, 850]]) {
      await page.evaluate(([i, ms]) => (window.ffh.battle.watch.freeze(i, ms), window.ffh.battle.watch.advance(0)), [at.i, ms]);
      await sleep(300);
      await crop(page, ["#battle"], `ambush-${n}.png`, { maxW: 1100 });
    }
  });
}

async function shotsPeace(browser, bin, saves) {
  await onStage(browser, bin, saves, "council-peace", async (page, st) => {
    if (want("raid")) {
      await affairsRow(page, st.rival, "at peace");
      await page.evaluate(() => [...document.querySelectorAll("#shot-row button")].find((b) => /raid/i.test(b.textContent)).click());
      await until(() => page.evaluate(() => [...document.querySelectorAll("#modals .modal")].some((m) => /raid war on/i.test(m.textContent) && !m.querySelector("#shot-row"))), "the raid war question", 20000);
      await sleep(600);
      await page.evaluate(() => {
        [...document.querySelectorAll("#modals .modal")].find((m) => /raid war on/i.test(m.textContent) && !m.querySelector("#shot-row")).id = "shot-modal";
      });
      await crop(page, ["#shot-modal"], "raid.png", { maxW: 760 });
      await settle(page);
    }
    if (want("religion")) {
      await page.evaluate(() => void window.ffh.openScreen("religion"));
      await until(() => page.evaluate(() => [...document.querySelectorAll('.modal[data-tag="religion"] td')].some((t) => /Council of Esus/.test(t.textContent))), "the Religion screen", 30000);
      await page.evaluate(() => ([...document.querySelectorAll('.modal[data-tag="religion"] td')].find((t) => /Council of Esus/.test(t.textContent)).id = "shot-religion"));
      await hover(page, "#shot-religion");
      await crop(page, TIP, "religion.png", { maxW: 900 });
    }
  });
}

async function main() {
  const bin = findBin(args.bin);
  const pw = await loadPlaywright();
  if (!pw) return skipped("council-shots", "no playwright package");
  fs.mkdirSync(OUT, { recursive: true });
  const saves = tempDir("council-shots");
  const browser = await pw.chromium.launch(chromiumLaunch(!!args.gpu));
  try {
    // (Its servers and pages at once.)
    const jobs = [];
    if (want("city")) jobs.push(shotsPlan(browser, bin, saves));
    if (want("plan") || want("keyword")) jobs.push(shotsField(browser, bin, saves));
    if (want("ambush")) jobs.push(shotsAmbush(browser, bin, saves));
    if (want("raid") || want("religion")) jobs.push(shotsPeace(browser, bin, saves));
    await Promise.all(jobs);
  } finally {
    await browser.close();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  console.log(`council-shots: written to ${path.relative(process.cwd(), OUT) || OUT}`);
  return 0;
}

main().then(
  (code) => process.exit(code ?? 0),
  (e) => {
    console.error(`council-shots: FAILED: ${e.stack ?? e}`);
    process.exit(1);
  },
);
