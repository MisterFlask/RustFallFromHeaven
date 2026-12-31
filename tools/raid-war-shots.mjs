#!/usr/bin/env node
// Screenshots of the raid war (docs/RAIDS.md, 13.14; docs/HUMAN.md, "Raid wars"; CLAUDE.md, "Show
// UI changes in a screenshot"): phone-readable crops at deviceScaleFactor 2 on the HD-2D map
// (`?renderer=hd2d&force3d=1`; SwiftShader here unless --gpu).
//
//   node tools/raid-war-shots.mjs --bin <built>/ffh-play [--out docs/shots/raid-war]
//                                 [--assets crates/ffh-play/assets] [--only a,b,..] [--gpu]
//
// On the `raid-war*` stages (crates/ffh-play/src/stage/raid_war.rs):
//   declare-button.png  raid-war: Foreign affairs' row, `Declare war` and `Declare a raid`
//   declare.png         raid-war: the raid's question
//   relation.png        raid-war-on: the row with the relation and its counts
//   trade.png           raid-war-on: the trade screen's line and its peace
//   city-attack.png     raid-war-on: the question of a move onto the city
//   pillage-button.png  raid-war-on: Pillage offered, its line `Declares war on the ...`
//   pillage-ask.png     raid-war-on: the Pillage's question
//   bombard-ask.png     raid-war-on: the Bombard's question
//   over-cap.png        raid-war-over: the end-turn question
//   raided.png          raid-war-raided: the leader's declaration with its line
//   raided-row.png      raid-war-raided: the row from the raided side
//   ended.png           raid-war-quiet: the quiet end's message with the truce

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, stage, until, skipped, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", assets: "value", only: "value", gpu: "flag" });
const ONLY = args.only ? new Set(args.only.split(",")) : null;
const want = (part) => !ONLY || ONLY.has(part);
const OUT = path.resolve(args.out ?? path.join(ROOT, "docs", "shots", "raid-war"));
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

/** Selects `units` (centred) and waits for the panel's actions. */
async function selectUnits(page, units) {
  await page.evaluate((ids) => window.ffh.units.select(ids, { center: true }), units);
  await until(() => page.evaluate(() => !!document.querySelector("#unit-panel button.action")), "the unit panel's actions", 30000);
  await sleep(1500);
}

async function shotsDeclare(browser, bin, saves) {
  await onStage(browser, bin, saves, "raid-war", async (page, st) => {
    await affairsRow(page, st.rival, "at peace");
    await crop(page, ['.modal[data-tag="diplomacy"] table.diplo tr:first-child', "#shot-row"], "declare-button.png", { maxW: 1100 });
    await page.click('#shot-row button[data-raid]');
    await until(() => page.evaluate(() => [...document.querySelectorAll("#modals .modal")].some((m) => /Declare a raid on/.test(m.textContent))), "the raid's question", 20000);
    await sleep(600);
    await page.evaluate(() => {
      const m = [...document.querySelectorAll("#modals .modal")].find((m) => /Declare a raid on/.test(m.textContent));
      m.id = "shot-modal";
    });
    await crop(page, ["#shot-modal"], "declare.png", { maxW: 760 });
  });
}

async function shotsOn(browser, bin, saves) {
  await onStage(browser, bin, saves, "raid-war-on", async (page, st) => {
    if (want("relation")) {
      await affairsRow(page, st.rival, "in the raid war");
      await crop(page, ['.modal[data-tag="diplomacy"] table.diplo tr:first-child', "#shot-row"], "relation.png", { maxW: 1100 });
      await page.keyboard.press("Escape");
      await sleep(600);
    }
    if (want("pillage")) {
      // (The second army stands on a Trading Post.)
      await selectUnits(page, st.units.slice(3, 6));
      const pillage = '#unit-panel button.action[data-kind="mission"][data-type="MISSION_PILLAGE"]:not([disabled])';
      await until(() => page.evaluate((s) => !!document.querySelector(s), pillage), "the pillage order, enabled", 20000);
      await hover(page, pillage, { tip: false });
      await crop(page, [pillage, "#unit-panel .iso-desc-one.shown"], "pillage-button.png", { maxW: 700 });
      await unhover(page, pillage);
      // Each order's question (the order is not given: Cancel).
      const ask = async (sel, re, name) => {
        await page.click(sel);
        await until(() => page.evaluate((src) => [...document.querySelectorAll("#modals .modal")].some((m) => new RegExp(src).test(m.textContent)), re.source), `the question of ${name}`, 30000);
        await sleep(600);
        await page.evaluate((src) => {
          const m = [...document.querySelectorAll("#modals .modal")].find((m) => new RegExp(src).test(m.textContent));
          m.id = "shot-modal";
        }, re.source);
        await crop(page, ["#shot-modal"], name, { maxW: 760 });
        await page.keyboard.press("Escape");
        await sleep(600);
        await page.evaluate(() => document.getElementById("shot-modal")?.removeAttribute("id"));
      };
      await ask(pillage, /Pillaging .* turns it into a full war/, "pillage-ask.png");
      await selectUnits(page, st.units.slice(0, 3));
      const bombard = '#unit-panel button.action[data-kind="mission"][data-type="MISSION_BOMBARD"]:not([disabled])';
      await until(() => page.evaluate((s) => !!document.querySelector(s), bombard), "the bombard order, enabled", 20000);
      await ask(bombard, /Bombarding .* turns it into a full war/, "bombard-ask.png");
    }
    if (want("city")) {
      await selectUnits(page, st.units.slice(3, 6));
      await page.evaluate(([x, y]) => void window.ffh.units.moveTo(x, y), [st.cx, st.cy]);
      await until(() => page.evaluate(() => [...document.querySelectorAll("#modals .modal")].some((m) => /Attacking .* turns it into a full war/.test(m.textContent))), "the city's question", 30000);
      await sleep(600);
      await page.evaluate(() => {
        const m = [...document.querySelectorAll("#modals .modal")].find((m) => /Attacking .* turns it into a full war/.test(m.textContent));
        m.id = "shot-modal";
      });
      await crop(page, ["#shot-modal"], "city-attack.png", { maxW: 760 });
      await page.keyboard.press("Escape");
      await sleep(600);
    }
    if (want("trade")) {
      await affairsRow(page, st.rival, "to trade");
      await page.click("#shot-row button[data-trade]");
      await until(() => page.evaluate(() => !!document.querySelector('.modal[data-tag="trade"] p.raid-war')), "the trade screen's raid war line", 30000);
      await sleep(800);
      await crop(page, ['.modal[data-tag="trade"] p.raid-war', '.modal[data-tag="trade"] .trade-item[data-item="TRADE_PEACE_TREATY"]'], "trade.png", { maxW: 900 });
    }
  });
}

async function shotsOver(browser, bin, saves) {
  await onStage(browser, bin, saves, "raid-war-over", async (page) => {
    await page.click("#end-turn");
    // The gate first (units wait for orders): end the turn anyway; then the raid war's question.
    for (let i = 0; i < 40; i++) {
      const which = await page.evaluate(() => {
        const ms = [...document.querySelectorAll("#modals .modal")];
        if (ms.some((m) => /Ending the turn declares war on/.test(m.textContent))) return "cap";
        const anyway = [...document.querySelectorAll("#modals .modal button")].find((b) => /End turn anyway/.test(b.textContent));
        if (anyway) {
          anyway.click();
          return "gate";
        }
        return null;
      });
      if (which === "cap") break;
      await sleep(500);
    }
    await until(() => page.evaluate(() => [...document.querySelectorAll("#modals .modal")].some((m) => /Ending the turn declares war on/.test(m.textContent))), "the end-turn question", 30000);
    await sleep(600);
    await page.evaluate(() => {
      const m = [...document.querySelectorAll("#modals .modal")].find((m) => /Ending the turn declares war on/.test(m.textContent));
      m.id = "shot-modal";
    });
    await crop(page, ["#shot-modal"], "over-cap.png", { maxW: 760 });
  });
}

async function shotsRaided(browser, bin, saves) {
  await onStage(
    browser,
    bin,
    saves,
    "raid-war-raided",
    async (page, st) => {
      await until(() => page.evaluate(() => !!document.querySelector('#modals .modal.leader .raid-note')), "the leader's declaration", 60000);
      await sleep(800);
      await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
      await crop(page, ["#modals .modal.leader"], "raided.png", { maxW: 760 });
      await settle(page);
      await affairsRow(page, st.rival, "raided");
      await crop(page, ['.modal[data-tag="diplomacy"] table.diplo tr:first-child', "#shot-row"], "raided-row.png", { maxW: 1100 });
    },
    { keep: true },
  );
}

async function shotsEnded(browser, bin, saves) {
  await onStage(browser, bin, saves, "raid-war-quiet", async (page) => {
    await page.evaluate(() => {
      document.body.classList.remove("bottom-closed");
      document.querySelector('#bottom-tabs button[data-tab="messages"]')?.click();
    });
    const re = /The raid war between the .* ends: no squad on the other.s land for \d+ turns\. Truce for \d+ turns\./;
    await until(() => page.evaluate((src) => [...document.querySelectorAll("#bottom-body li")].some((l) => new RegExp(src).test(l.textContent)), re.source), "the quiet end's message", 30000, 250);
    await sleep(600);
    await page.evaluate((src) => {
      const li = [...document.querySelectorAll("#bottom-body li")].find((l) => new RegExp(src).test(l.textContent));
      li.closest(".turn-group")?.classList.add("shot-group");
      li.scrollIntoView({ block: "center" });
    }, re.source);
    await sleep(400);
    await crop(page, ["#bottom-body .shot-group"], "ended.png", { maxW: 900 });
  });
}

async function main() {
  const bin = findBin(args.bin);
  const pw = await loadPlaywright();
  if (!pw) return skipped("raid-war-shots", "no playwright package");
  fs.mkdirSync(OUT, { recursive: true });
  const saves = tempDir("raid-war-shots");
  const browser = await pw.chromium.launch(chromiumLaunch(!!args.gpu));
  try {
    if (want("declare")) await shotsDeclare(browser, bin, saves);
    if (want("relation") || want("pillage") || want("city") || want("trade")) await shotsOn(browser, bin, saves);
    if (want("over")) await shotsOver(browser, bin, saves);
    if (want("raided")) await shotsRaided(browser, bin, saves);
    if (want("ended")) await shotsEnded(browser, bin, saves);
  } finally {
    await browser.close();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  console.log(`raid-war-shots: written to ${path.relative(process.cwd(), OUT) || OUT}`);
  return 0;
}

main().then(
  (code) => process.exit(code ?? 0),
  (e) => {
    console.error(`raid-war-shots: FAILED: ${e.stack ?? e}`);
    process.exit(1);
  },
);
