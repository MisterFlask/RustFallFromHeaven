#!/usr/bin/env node
// Screenshots of held cities (docs/VASSALS.md, 5.9; docs/HUMAN.md, "Held cities"; CLAUDE.md, "Show
// UI changes in a screenshot"): phone-readable crops at deviceScaleFactor 2 on the HD-2D map
// (`?renderer=hd2d&force3d=1`; SwiftShader here unless --gpu).
//
//   node tools/held-cities-shots.mjs --bin <built>/ffh-play [--out docs/shots/held-cities]
//                                    [--assets crates/ffh-play/assets] [--only a,b,..] [--gpu]
//
// On the `held-city*` stages (crates/ffh-play/src/stage/held.rs):
//   question.png          held-city: the capture's question (Keep, Raze, Hold, each effect)
//   question-give.png     held-city-give: with Give to a vassal of that civilization
//   question-refused.png  held-city-noleader: Hold disabled with its reason
//   held-map.png          held-city-held: the city's banner (`· Held`)
//   held-hover.png        held-city-held: its hover tooltip
//   held-panel.png        held-city-held: the selected city's panel line
//   held-city-screen.png  held-city-held: the city screen's column (the line, the keyword,
//                         production's reason, the orders disabled with theirs, the governor's)
//   held-city-keyword.png held-city-held: the line with the keyword's reminder shown
//   held-list.png         held-city-held: the Cities list's row
//   held-affairs.png      held-city-held: Foreign affairs' line
//   handed-over.png       held-city-peace: after one end of turn, the message
//   handed-over-affairs.png  held-city-peace: the new vassal in Foreign affairs

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, stage, until, skipped, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", assets: "value", only: "value", gpu: "flag" });
const ONLY = args.only ? new Set(args.only.split(",")) : null;
const want = (part) => !ONLY || ONLY.has(part);
const OUT = path.resolve(args.out ?? path.join(ROOT, "docs", "shots", "held-cities"));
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
const frame = () => (args.gpu ? 2500 : 25000);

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

/** Closes what the load opened and drops the toasts. */
async function settle(page) {
  for (let i = 0; i < 6; i++) {
    await page.keyboard.press("Escape");
    await sleep(250);
  }
  await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
}

/** Serves staged game `kind` on the HD-2D map and runs `f(page, st)`. */
async function onStage(browser, bin, saves, kind, f) {
  const st = await stage(bin, kind, path.join(saves, `staged-${kind}`));
  const server = await startServer({ bin, saves, extra: ["--load", st.save, "--assets", ASSETS] });
  try {
    const page = await browser.newPage({ viewport: VIEW, deviceScaleFactor: 2 });
    page.on("pageerror", (e) => console.error(`page error: ${e.message}`));
    page.on("console", (m) => m.type() === "error" && console.error(`console: ${m.text()}`));
    page.on("dialog", (dlg) => (console.error(`dialog: ${dlg.message()}`), dlg.dismiss()));
    // Music off: a click is a user gesture that starts it.
    await page.addInitScript(() => localStorage.setItem("ffh.music", JSON.stringify({ on: false })));
    try {
      await page.goto(`${server.url}/?renderer=hd2d&force3d=1`);
      await until(() => page.evaluate(() => !!(window.ffh?.ready && window.ffh.S.view && window.ffh.S.map && window.ffh.S.status?.phase === "human")), "the staged game", 240000, 250);
      await sleep(args.gpu ? 2500 : 15000);
      await settle(page);
      await f(page, st);
    } finally {
      await page.close();
    }
  } finally {
    await server.stop();
  }
}

/** The staged warrior walks into the target; the question's modal. */
async function question(page, st, name) {
  await page.evaluate(([u, x, y]) => void window.ffh.api.cmd("move", { units: [u], x, y }), [st.unit, st.x, st.y]);
  await until(() => page.evaluate(() => !!document.querySelector("#modals .modal.decision button.option")), "the question", 60000);
  await sleep(800);
  await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
  await crop(page, ["#modals .modal.decision"], name, { maxW: 760 });
}

/** The page position of plot (x, y), the map centred on it. */
async function plotPos(page, x, y) {
  await page.evaluate(([x, y]) => window.ffh.mapView.centerOn(x, y, { animate: false }), [x, y]);
  await sleep(frame());
  return page.evaluate(([x, y]) => {
    const m = window.ffh.mapView;
    const p = m.screenOf(x, y);
    const r = document.querySelector("canvas.map").getBoundingClientRect();
    return { x: p.x + r.left, y: p.y + r.top };
  }, [x, y]);
}

async function shotsHeld(browser, bin, saves) {
  await onStage(browser, bin, saves, "held-city-held", async (page, st) => {
    // The map: the banner (`Nubia · Held`), then the hover tooltip.
    const p = await plotPos(page, st.x, st.y);
    await page.mouse.move(4, 4);
    await sleep(1500);
    {
      const x0 = Math.max(0, Math.round(p.x - 230));
      const y0 = Math.max(0, Math.round(p.y - 150));
      await page.screenshot({ path: path.join(OUT, "held-map.png"), clip: { x: x0, y: y0, width: Math.min(460, VIEW.width - x0), height: Math.min(260, VIEW.height - y0) }, timeout: 300000 });
      console.log("held-map.png: 460 x 260 CSS px");
    }
    for (let i = 0; i < 20; i++) {
      await page.mouse.move(p.x - 2, p.y - 2);
      await page.mouse.move(p.x, p.y);
      await sleep(700);
      if (await page.evaluate(() => /Held for a/.test(document.querySelector("#mapwrap .tooltip")?.textContent ?? ""))) break;
    }
    await sleep(600);
    await crop(page, ["#mapwrap .tooltip"], "held-hover.png", { maxW: 700 });
    await page.mouse.move(4, 4);
    // The selected city's panel: a click on the city.
    await page.mouse.click(p.x, p.y);
    await until(() => page.evaluate(() => !!document.querySelector("#iso-city:not([hidden]) p.held-status")), "the city panel's line", 30000).catch(() => null);
    await sleep(1000);
    await settle(page);
    if (await page.evaluate(() => !!document.querySelector("#iso-city:not([hidden]) p.held-status"))) {
      await crop(page, ["#iso-city h3.iso-title", "#iso-city p.held-status", "#iso-city .iso-picture"], "held-panel.png", { maxW: 500 });
    } else console.log("held-panel.png: the panel did not show the held city");
    // The city screen.
    await page.evaluate((c) => window.ffh.emit("open-city", c), st.city);
    await until(() => page.evaluate(() => !!document.querySelector(".modal .held-line")), "the city screen's held line", 30000);
    await sleep(1500);
    await crop(page, [".modal .held-col > *"], "held-city-screen.png", { maxW: 700 });
    const chip = ".modal .held-line .kw-chip";
    await page.evaluate((sel) => {
      const e = document.querySelector(sel);
      e.scrollIntoView({ block: "center" });
      const r = e.getBoundingClientRect();
      const at = { clientX: r.left + 10, clientY: r.bottom - 4 };
      e.dispatchEvent(new MouseEvent("mouseenter", { ...at, bubbles: false }));
      e.dispatchEvent(new MouseEvent("mouseover", { ...at, bubbles: true }));
      e.dispatchEvent(new MouseEvent("mousemove", { ...at, bubbles: true }));
    }, chip);
    await until(() => page.evaluate(() => [...document.querySelectorAll(".tooltip, .tip-side")].some((e) => !e.hidden)), "the keyword's reminder", 15000);
    await sleep(600);
    await crop(page, [".modal .held-line", ...TIP], "held-city-keyword.png", { maxW: 700 });
    await page.mouse.move(4, 4);
    await page.keyboard.press("Escape");
    await sleep(800);
    // The Cities list.
    await page.evaluate(() => void window.ffh.openScreen("cities"));
    await until(() => page.evaluate(() => !!document.querySelector('.modal[data-tag="cities"] .held-mark')), "the Cities list's mark", 20000);
    await sleep(500);
    await crop(page, ['.modal[data-tag="cities"] table.scores tr:first-child', '.modal[data-tag="cities"] tr:has(.held-mark)'], "held-list.png", { maxW: 1100 });
    await page.keyboard.press("Escape");
    await sleep(600);
    // Foreign affairs.
    await page.evaluate(() => void window.ffh.openScreen("diplomacy"));
    await until(() => page.evaluate(() => !!document.querySelector('.modal[data-tag="diplomacy"] .held-line')), "Foreign affairs' line", 20000);
    await sleep(500);
    await crop(page, ['.modal[data-tag="diplomacy"] .held-lines'], "held-affairs.png", { maxW: 900 });
  });
}

async function shotsHandedOver(browser, bin, saves) {
  await onStage(browser, bin, saves, "held-city-peace", async (page, st) => {
    await page.evaluate(() => void window.ffh.api.cmd("end_turn", { force: true }));
    await until(() => page.evaluate(() => window.ffh.S.status?.phase === "human" && window.ffh.S.view?.turn > 4), "the next turn", 120000, 250);
    await sleep(2000);
    // A leader may greet you (the new vassal's first contact): close it.
    await settle(page);
    // The message, in the messages tab (with its jump to the city).
    await page.evaluate(() => {
      document.body.classList.remove("bottom-closed");
      document.querySelector('#bottom-tabs button[data-tab="messages"]')?.click();
    });
    await until(() => page.evaluate(() => [...document.querySelectorAll("#bottom-body li")].some((l) => /The war with the .* your vassal\./.test(l.textContent))), "the hand-over's message", 30000, 250);
    await sleep(600);
    await page.evaluate(() => {
      const li = [...document.querySelectorAll("#bottom-body li")].find((l) => /The war with the .* your vassal\./.test(l.textContent));
      li.classList.add("shot-msg");
      li.closest(".turn-group")?.classList.add("shot-group");
      li.scrollIntoView({ block: "center" });
    });
    await sleep(400);
    await crop(page, ["#bottom-body .shot-group"], "handed-over.png", { maxW: 900 });
    await page.evaluate(() => void window.ffh.openScreen("diplomacy"));
    await until(() => page.evaluate(() => !!document.querySelector('.modal[data-tag="diplomacy"] [data-permanent]')), "the new vassal's row", 30000);
    await sleep(500);
    await page.evaluate(() => document.querySelector('.modal[data-tag="diplomacy"] [data-permanent]').closest("tr").scrollIntoView({ block: "center" }));
    await sleep(300);
    await crop(page, ['.modal[data-tag="diplomacy"] tr:has([data-permanent])'], "handed-over-affairs.png", { maxW: 1000 });
  });
}

async function main() {
  const bin = findBin(args.bin);
  const pw = await loadPlaywright();
  if (!pw) return skipped("held-cities-shots", "no playwright package");
  fs.mkdirSync(OUT, { recursive: true });
  const saves = tempDir("held-cities-shots");
  const browser = await pw.chromium.launch(chromiumLaunch(!!args.gpu));
  try {
    if (want("question")) await onStage(browser, bin, saves, "held-city", (page, st) => question(page, st, "question.png"));
    if (want("give")) await onStage(browser, bin, saves, "held-city-give", (page, st) => question(page, st, "question-give.png"));
    if (want("refused")) await onStage(browser, bin, saves, "held-city-noleader", (page, st) => question(page, st, "question-refused.png"));
    if (want("held")) await shotsHeld(browser, bin, saves);
    if (want("handed")) await shotsHandedOver(browser, bin, saves);
  } finally {
    await browser.close();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  console.log(`held-cities-shots: written to ${path.relative(process.cwd(), OUT) || OUT}`);
  return 0;
}

main().then(
  (code) => process.exit(code ?? 0),
  (e) => {
    console.error(`held-cities-shots: FAILED: ${e.stack ?? e}`);
    process.exit(1);
  },
);
