#!/usr/bin/env node
// Screenshots of casus belli (docs/RAIDS.md, 14.8; docs/HUMAN.md, "Casus belli"; CLAUDE.md, "Show
// UI changes in a screenshot"): phone-readable crops at deviceScaleFactor 2 on the HD-2D map
// (`?renderer=hd2d&force3d=1`; SwiftShader here unless --gpu).
//
//   node tools/casus-belli-shots.mjs --bin <built>/ffh-play [--out docs/shots/casus-belli]
//                                    [--assets crates/ffh-play/assets] [--only a,b,..] [--gpu]
//
// On the `casus-belli-*` stages (crates/ffh-play/src/stage/casus_belli.rs):
//   row-raided.png      casus-belli-raided: the raided human's row, its casus belli and the chip
//   keyword.png         casus-belli-raided: the `Casus belli` reminder, open
//   ask-justified.png   casus-belli-raided: the war question with a casus belli
//   row-raider.png      casus-belli-raider: the raider's row, `Their casus belli`
//   ask-unprovoked.png  casus-belli-raider: the war question without one, a pact held
//   war-row.png         casus-belli-war: a war of conquest's row with its standing
//   declared-on-you.png casus-belli-defending: the leader's declaration with its line
//   row-lent.png        casus-belli-lent: the row of a civilization the human's lent units fought
//   lent-sight.png      casus-belli-lent: the map around the lent unit, seen by its lender
//   lend.png            crusade: the lend dialog, with what lending means

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, stage, until, skipped, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", assets: "value", only: "value", gpu: "flag" });
const ONLY = args.only ? new Set(args.only.split(",")) : null;
const want = (part) => !ONLY || ONLY.has(part);
const OUT = path.resolve(args.out ?? path.join(ROOT, "docs", "shots", "casus-belli"));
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

async function shotsRaided(browser, bin, saves) {
  await onStage(
    browser,
    bin,
    saves,
    "casus-belli-raided",
    async (page, st) => {
      await settle(page);
      await affairsRow(page, st.rival, "raided");
      if (want("row-raided")) await crop(page, [HEAD, "#shot-row"], "row-raided.png", { maxW: 1100 });
      if (want("keyword")) {
        const chip = "#shot-row .casus-belli-line .kw-chip";
        await page.click(chip);
        await until(() => page.evaluate(() => [...document.querySelectorAll(".tooltip, .tip-side")].some((e) => !e.hidden)), "the keyword's reminder", 15000);
        await sleep(600);
        await crop(page, ["#shot-row .casus-belli-line", ...TIP], "keyword.png", { maxW: 760 });
        await page.keyboard.press("Escape");
        await page.mouse.move(4, 4);
        await sleep(400);
      }
      if (want("ask-justified")) {
        // (Escape may have closed Foreign affairs with the reminder.)
        if (!(await page.evaluate(() => !!document.querySelector("#shot-row")))) await affairsRow(page, st.rival, "raided");
        await warQuestion(page);
        await crop(page, ["#shot-modal"], "ask-justified.png", { maxW: 760 });
      }
    },
    { keep: true },
  );
}

async function shotsRaider(browser, bin, saves) {
  await onStage(browser, bin, saves, "casus-belli-raider", async (page, st) => {
    await affairsRow(page, st.rival, "raider");
    if (want("row-raider")) await crop(page, [HEAD, "#shot-row"], "row-raider.png", { maxW: 1100 });
    if (want("ask-unprovoked")) {
      await warQuestion(page);
      await crop(page, ["#shot-modal"], "ask-unprovoked.png", { maxW: 760 });
    }
  });
}

async function shotsWar(browser, bin, saves) {
  await onStage(browser, bin, saves, "casus-belli-war", async (page, st) => {
    await affairsRow(page, st.rival, "at war");
    await crop(page, [HEAD, "#shot-row"], "war-row.png", { maxW: 1100 });
  });
}

async function shotsDefending(browser, bin, saves) {
  await onStage(
    browser,
    bin,
    saves,
    "casus-belli-defending",
    async (page) => {
      await until(() => page.evaluate(() => !!document.querySelector("#modals .modal.leader .casus-belli-note")), "the leader's declaration", 60000);
      await sleep(800);
      await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
      await crop(page, ["#modals .modal.leader"], "declared-on-you.png", { maxW: 760 });
    },
    { keep: true },
  );
}

async function shotsLent(browser, bin, saves) {
  await onStage(browser, bin, saves, "casus-belli-lent", async (page, st) => {
    if (want("lent-sight")) {
      await page.evaluate(([x, y]) => window.ffh.mapView.centerOn(x, y, { animate: false }), st.at);
      await sleep(args.gpu ? 2500 : 20000);
      await page.screenshot({ path: path.join(OUT, "lent-sight.png"), clip: { x: VIEW.width / 2 - 310, y: VIEW.height / 2 - 230, width: 620, height: 460 }, timeout: 300000 });
    }
    if (want("row-lent")) {
      await affairsRow(page, st.rival, "lent");
      await crop(page, [HEAD, "#shot-row"], "row-lent.png", { maxW: 1100 });
    }
  });
}

async function shotsLend(browser, bin, saves) {
  await onStage(browser, bin, saves, "crusade", async (page, st) => {
    await page.evaluate(() => document.querySelector("#btn-crusades").click());
    const lend = `#modals button[data-lend="${st.crusade}"]`;
    await until(() => page.evaluate((q) => !!document.querySelector(q), lend), "the crusade's Lend button", 30000);
    await page.evaluate((q) => document.querySelector(q).click(), lend);
    await until(() => page.evaluate(() => !!document.querySelector("#modals .lending-note .kw-chip")), "the lend dialog", 30000);
    await page.evaluate(() => (document.querySelector("#modals .lending-note").closest(".modal").id = "shot-modal"));
    await sleep(600);
    await crop(page, ["#shot-modal"], "lend.png", { maxW: 1100 });
  });
}

async function main() {
  const bin = findBin(args.bin);
  const pw = await loadPlaywright();
  if (!pw) return skipped("casus-belli-shots", "no playwright package");
  fs.mkdirSync(OUT, { recursive: true });
  const saves = tempDir("casus-belli-shots");
  const browser = await pw.chromium.launch(chromiumLaunch(!!args.gpu));
  try {
    if (want("row-raided") || want("keyword") || want("ask-justified")) await shotsRaided(browser, bin, saves);
    if (want("row-raider") || want("ask-unprovoked")) await shotsRaider(browser, bin, saves);
    if (want("war-row")) await shotsWar(browser, bin, saves);
    if (want("declared-on-you")) await shotsDefending(browser, bin, saves);
    if (want("row-lent") || want("lent-sight")) await shotsLent(browser, bin, saves);
    if (want("lend")) await shotsLend(browser, bin, saves);
  } finally {
    await browser.close();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  console.log(`casus-belli-shots: written to ${path.relative(process.cwd(), OUT) || OUT}`);
  return 0;
}

main().then(
  (code) => process.exit(code ?? 0),
  (e) => {
    console.error(`casus-belli-shots: FAILED: ${e.stack ?? e}`);
    process.exit(1);
  },
);
