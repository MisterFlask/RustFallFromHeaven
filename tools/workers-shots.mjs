#!/usr/bin/env node
// Screenshots of workers as the player sees them (docs/WORKS.md; docs/HUMAN.md, "Workers";
// CLAUDE.md, "Show UI changes in a screenshot"): phone-readable crops at deviceScaleFactor 2 on the
// HD-2D map (`?renderer=hd2d&force3d=1`; SwiftShader here unless --gpu), on `stage workers` (a
// worker of the human, City States one click away with no anarchy).
//
//   node tools/workers-shots.mjs --bin <built>/ffh-play [--out docs/shots/workers]
//                                [--assets crates/ffh-play/assets] [--gpu]
//
// - worker-actions.png: the selected worker's unit panel, its builds (one pointed at: its turns)
//   and its automations.
// - civics-city-states.png: the civics screen's City States with its tooltip (`Workers are
//   automated.`); civics-preview.png: the preview's lines with City States picked.
// - adopt-message.png: the message on adopting City States, in the Messages tab (`City States: workers are automated.`).
// - worker-locked.png: the same worker under City States, its orders disabled, one pointed at:
//   `City States: workers are automated.`; worker-locked-delete.png: its Delete, enabled.

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, stage, until, skipped, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", assets: "value", gpu: "flag" });
const OUT = path.resolve(args.out ?? path.join(ROOT, "docs", "shots", "workers"));
const ASSETS = path.resolve(args.assets ?? path.join(ROOT, "crates", "ffh-play", "assets"));
const VIEW = { width: 1100, height: 880 };
const TIP = [".tooltip:not([hidden])", ".tip-side:not([hidden])"];
const LOCKED = "City States: workers are automated.";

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
async function crop(page, sels, name, { pad = 8, maxW = 560 } = {}) {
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

/** Selects `units` (centred) and waits for the panel's actions. */
async function selectUnits(page, units) {
  await page.evaluate((ids) => window.ffh.units.select(ids, { center: true }), units);
  await until(() => page.evaluate(() => !!document.querySelector("#unit-panel button.action")), "the unit panel's actions", 30000);
  await sleep(1500);
}

/** A build of the panel that can be started now, else any. */
async function buildSel(page, { enabled }) {
  const sel = '#unit-panel button.action[data-kind="mission"][data-type="MISSION_BUILD"]';
  const n = await page.evaluate(([s, on]) => {
    const all = [...document.querySelectorAll(s)];
    const b = all.find((e) => e.disabled !== on) ?? all[0];
    if (!b) return 0;
    b.id = "shot-build";
    return all.length;
  }, [sel, enabled]);
  if (!n) throw new Error("no build in the unit panel");
  return "#shot-build";
}

/** Points at `sel` with the mouse; the card's description box (sticky at the foot of the orders'
 *  column) must show the order's whole description, unscrolled and unclipped. */
async function describeAt(page, sel) {
  await page.hover(sel);
  await sleep(600);
  const where = await page.evaluate(() => {
    const box = (e) => e && e.getBoundingClientRect();
    const col = box(document.querySelector("#unit-panel .iso-card-right"));
    const shown = [...document.querySelectorAll("#unit-panel .iso-desc-one.shown > *")].map(box);
    const last = shown[shown.length - 1];
    // The orders' area ends above the box (no order under it) and shows two full rows of tiles.
    const orders = box(document.querySelector("#unit-panel .iso-scroll"));
    const desc = box(document.querySelector("#unit-panel .iso-desc"));
    const tile = box(document.querySelector("#unit-panel .iso-orders button.action"));
    const o = document.querySelector("#unit-panel .iso-scroll");
    return {
      text: document.querySelector("#unit-panel .iso-desc-one.shown")?.textContent ?? null,
      fits: !!last && last.bottom <= col.bottom + 0.5 && last.top >= col.top,
      apart: orders.bottom <= desc.top + 0.5,
      rows: Math.round(((orders.height + 6) / (tile.height + 6)) * 10) / 10,
      scrolls: o.scrollHeight > o.clientHeight + 1,
    };
  });
  console.log(`  ${sel}: ${JSON.stringify(where)}`);
  if (!where.fits) throw new Error(`${sel}: the description box is clipped`);
  if (!where.apart) throw new Error(`${sel}: the tiles run under the description box`);
  if (where.rows < 2) throw new Error(`${sel}: the tiles' area shows fewer than two rows`);
}

async function shots(browser, bin, saves) {
  const st = await stage(bin, "workers", path.join(saves, "staged-workers"));
  const server = await startServer({ bin, saves, extra: ["--load", st.save, "--assets", ASSETS] });
  try {
    const page = await browser.newPage({ viewport: VIEW, deviceScaleFactor: 2 });
    page.on("pageerror", (e) => console.error(`page error: ${e.message}`));
    page.on("console", (m) => m.type() === "error" && console.error(`console: ${m.text()}`));
    try {
      await page.goto(`${server.url}/?renderer=hd2d&force3d=1`);
      await until(() => page.evaluate(() => !!(window.ffh?.ready && window.ffh.S.view && window.ffh.S.map && window.ffh.S.status?.phase === "human")), "the staged game", 240000, 250);
      await sleep(3000);
      await settle(page);

      // 1. The worker the player commands: its builds and automations.
      await selectUnits(page, [st.worker]);
      const auto = '#unit-panel button.action[data-kind="automate"][data-type="AUTOMATE_BUILD"]';
      await until(() => page.evaluate((s) => !!document.querySelector(s), auto), "the automate buttons", 20000);
      const build = await buildSel(page, { enabled: true });
      await describeAt(page, build);
      await crop(page, ["#unit-panel"], "worker-actions.png", { maxW: 1100 });
      await unhover(page, build);

      // 2. The civics screen: City States with its tooltip, picked: the preview.
      await page.keyboard.press("F3");
      const cs = `.modal[data-tag="civics"] button.civic[data-civic="${st.civic}"]`;
      await until(() => page.evaluate((s) => !!document.querySelector(s) && !document.querySelector(s).disabled, cs), "City States on the civics screen", 30000);
      await page.click(cs);
      await until(() => page.evaluate(() => !!document.querySelector('.modal[data-tag="civics"] .civic-rule-change.workers')), "the civics preview", 30000);
      await sleep(600);
      // (Wider, so that the tooltip of a civic in the middle columns stays on the screen.)
      await page.setViewportSize({ width: 1600, height: VIEW.height });
      await sleep(1500);
      await hover(page, cs);
      await crop(page, [cs, ...TIP], "civics-city-states.png", { maxW: 1100 });
      await unhover(page, cs);
      await page.evaluate(() => document.querySelector('.modal[data-tag="civics"] .civic-summary').scrollIntoView({ block: "center" }));
      await sleep(300);
      await crop(page, ['.modal[data-tag="civics"] .civic-summary'], "civics-preview.png", { maxW: 760 });
      await page.setViewportSize(VIEW);
      await sleep(1500);

      // 3. Revolution (no anarchy): the rule's message.
      await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
      const revolution = await page.evaluate(() => {
        const b = [...document.querySelectorAll('.modal[data-tag="civics"] button')].find((e) => /Revolution/.test(e.textContent) && !e.disabled);
        if (!b) return false;
        b.click();
        return true;
      });
      if (!revolution) throw new Error("no Revolution button");
      // The message, in the bottom panel's Messages tab.
      await until(() => page.evaluate(() => !document.querySelector('.modal[data-tag="civics"]')), "the civics screen closed", 30000).catch(() => page.keyboard.press("Escape"));
      await page.evaluate(() => document.querySelector('#bottom-tabs button[data-tab="messages"]')?.click());
      await until(
        () =>
          page.evaluate((text) => {
            const hit = [...document.querySelectorAll("#bottom-body .messages li")].find((e) => e.textContent.includes(text));
            if (!hit) return false;
            hit.scrollIntoView({ block: "center" });
            hit.closest(".turn-group").id = "shot-message";
            return true;
          }, LOCKED),
        "the rule's message",
        30000,
      );
      await sleep(400);
      await crop(page, ["#shot-message"], "adopt-message.png", { maxW: 620, pad: 10 });
      await settle(page);

      // 4. The worker under City States: its orders disabled with the rule.
      await until(() => page.evaluate((u) => { const S = window.ffh.S; const g = S.groups.get(S.units.get(u)?.group); return !!g?.automation_locked; }, st.worker), "the worker locked", 30000);
      await selectUnits(page, [st.worker]);
      const locked = await buildSel(page, { enabled: false });
      await describeAt(page, locked);
      await crop(page, ["#unit-panel"], "worker-locked.png", { maxW: 1100 });
      // Delete stays the player's.
      const del = '#unit-panel button.action[data-kind="command"][data-type="COMMAND_DELETE"]';
      if (await page.evaluate((s) => document.querySelector(s)?.disabled !== false, del)) throw new Error("Delete is not enabled for the locked worker");
      await describeAt(page, del);
      await crop(page, ["#unit-panel"], "worker-locked-delete.png", { maxW: 1100 });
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
  if (!pw) return skipped("workers-shots", "no playwright package");
  fs.mkdirSync(OUT, { recursive: true });
  const saves = tempDir("workers-shots");
  const browser = await pw.chromium.launch(chromiumLaunch(!!args.gpu));
  try {
    await shots(browser, bin, saves);
  } finally {
    await browser.close();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  console.log(`workers-shots: written to ${path.relative(process.cwd(), OUT) || OUT}`);
  return 0;
}

main().then(
  (code) => process.exit(code ?? 0),
  (e) => {
    console.error(`workers-shots: FAILED: ${e.stack ?? e}`);
    process.exit(1);
  },
);
