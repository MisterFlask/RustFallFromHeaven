#!/usr/bin/env node
// Screenshots of captured cities and puppets (docs/VASSALS.md, 5.9; docs/HUMAN.md, "Captured
// cities"; CLAUDE.md, "Show UI changes in a screenshot"): phone-readable crops at
// deviceScaleFactor 2 on the HD-2D map (`?renderer=hd2d&force3d=1`; SwiftShader here unless --gpu).
//
//   node tools/capture-vassal-shots.mjs --bin <built>/ffh-play [--out docs/shots/capture-vassal]
//                                       [--assets crates/ffh-play/assets] [--only a,b,..] [--gpu]
//
// On the stages of crates/ffh-play/src/stage/capture.rs:
//   question.png          capture-vassal: the question (Keep, Raze, Form a vassal, each effect)
//   formed-map.png        capture-vassal, Form taken: the city under its new owner
//   formed.png            the same: the message, with its jump to the city
//   question-give.png     capture-vassal-give: Give to a vassal of that civilization
//   question-refused.png  capture-vassal-noleader: Form disabled with its reason
//   question-carcosa.png  capture-vassal-carcosa: Form refused, no Raze and no Give
//   capitulate.png        capitulate-puppet: the capitulation item with its text, before agreeing
//   absorbed.png          the same, agreed: the message
//   absorbed-affairs.png  the same: Foreign affairs with the puppet and without the old civilization
//   capital-held.png      capital-held: Foreign affairs' row of an enemy whose capital you hold, not
//                         long enough yet (`--only capital`: this and the rest)
//   capital-due.png       capital-due: the same, long enough: Demand capitulation
//   demand.png            the same: its question
//   hold-map.png          capital-held: the city's ribbon on the map, three turns held
//   hold-paused.png       the same, paused (set on the page)
//   capital-crown.png     capital-target: the crown of an enemy's capital and its tooltip
//   hold-due.png          capital-due: the ribbon, the demand due
//   prompt.png            the same: the prompt that opens by itself

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, stage, until, skipped, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", assets: "value", only: "value", gpu: "flag" });
const ONLY = args.only ? new Set(args.only.split(",")) : null;
const want = (part) => !ONLY || ONLY.has(part);
const OUT = path.resolve(args.out ?? path.join(ROOT, "docs", "shots", "capture-vassal"));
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

/** Serves staged game `kind` on the HD-2D map and runs `f(page, st)`; `opened(page)` first, before the
 *  dialogs the load opened are closed. */
async function onStage(browser, bin, saves, kind, f, opened = null) {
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
      if (opened) await opened(page);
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

/** Opens the messages tab and marks the turn's group holding a line that matches `re`. */
async function messages(page, re) {
  await page.evaluate(() => {
    document.body.classList.remove("bottom-closed");
    document.querySelector('#bottom-tabs button[data-tab="messages"]')?.click();
  });
  await until(() => page.evaluate((src) => [...document.querySelectorAll("#bottom-body li")].some((l) => new RegExp(src).test(l.textContent)), re.source), `the message ${re}`, 30000, 250);
  await sleep(600);
  await page.evaluate((src) => {
    const li = [...document.querySelectorAll("#bottom-body li")].find((l) => new RegExp(src).test(l.textContent));
    li.classList.add("shot-msg");
    li.closest(".turn-group")?.classList.add("shot-group");
    li.scrollIntoView({ block: "center" });
  }, re.source);
  await sleep(400);
}

/** The page clip around the boxes of `sels` (each at most `max` per page's union), as one PNG. */
async function cropUnion(page, sels, name) {
  await crop(page, sels, name, { maxW: 1100 });
}

// ---- `capture-vassal`: Form taken; the map and the message ----
async function shotsFormed(browser, bin, saves) {
  await onStage(browser, bin, saves, "capture-vassal", async (page, st) => {
    await question(page, st, "question.png");
    await page.click('#modals .modal.decision button.option[data-option="2"]');
    await until(() => page.evaluate(([x, y]) => {
      const S = window.ffh.S;
      const c = S.view && S.view.cities.find((c) => c.x === x && c.y === y);
      return !!c && c.owner !== S.view.me.player;
    }, [st.x, st.y]), "the city under its new owner", 60000);
    await sleep(2000);
    await settle(page);
    const p = await plotPos(page, st.x, st.y);
    await page.mouse.move(4, 4);
    await messages(page, /your new vassal\./);
    // The map around the city (its plate in its new owner's colour) above the message.
    const x0 = Math.max(0, Math.round(p.x - 230));
    const y0 = Math.max(0, Math.round(p.y - 150));
    await page.screenshot({ path: path.join(OUT, "formed-map.png"), clip: { x: x0, y: y0, width: Math.min(460, VIEW.width - x0), height: Math.min(260, VIEW.height - y0) }, timeout: 300000 });
    await cropUnion(page, ["#bottom-body .shot-group"], "formed.png");
  });
}

// ---- `capitulate-puppet`: the item's text before agreeing, then the absorption ----
async function shotsCapitulate(browser, bin, saves) {
  await onStage(browser, bin, saves, "capitulate-puppet", async (page, st) => {
    await page.evaluate(() => void window.ffh.openScreen("diplomacy"));
    const trade = `.modal[data-tag="diplomacy"] button[data-trade="${st.enemy}"]`;
    await until(() => page.evaluate((s) => !!document.querySelector(s), trade), "the Trade button", 30000);
    await page.click(trade);
    const item = '.trade-side:last-child .trade-item[data-item="TRADE_SURRENDER"]';
    await until(() => page.evaluate((s) => !!document.querySelector(s), item), "the capitulation item", 30000);
    await sleep(800);
    await page.click(`${item} button`);
    await sleep(1500);
    await cropUnion(page, [item, ".modal .trade-summary, .modal .trade + *"], "capitulate.png");
    await page.evaluate(() => [...document.querySelectorAll(".modal .modal-buttons button")].find((b) => b.textContent === "Propose").click());
    await until(() => page.evaluate((e) => window.ffh.S.players?.get?.(e)?.alive === false || !(window.ffh.S.view?.players ?? []).some((p) => p.id === e && p.alive), st.enemy), "the capitulation", 60000).catch(() => null);
    await sleep(2500);
    await settle(page);
    await messages(page, /capitulate: their cities pass to/);
    await cropUnion(page, ["#bottom-body .shot-group"], "absorbed.png");
    await page.evaluate(() => void window.ffh.openScreen("diplomacy"));
    await until(() => page.evaluate(() => !!document.querySelector('.modal[data-tag="diplomacy"] table.diplo')), "Foreign affairs", 30000);
    await sleep(800);
    await cropUnion(page, ['.modal[data-tag="diplomacy"] table.diplo'], "absorbed-affairs.png");
  });
}

// ---- `capital-held`, `capital-due`: the row of an enemy whose capital you hold (section 7) ----
/** The ribbon of the held capital on the map, centred; its box in the page. */
async function holdRibbon(page, name, kind = "hold") {
  const at = await page.evaluate(() => {
    const c = [...window.ffh.S.cities.values()].find((c) => c.hold);
    return [c.x, c.y];
  });
  await page.mouse.move(4, 4);
  await plotPos(page, ...at);
  const b = await page.evaluate((kind) => {
    const m = window.ffh.mapView;
    const b = m.r3d.plateHits.find((b) => b.kind === kind && window.ffh.S.cities.get(b.city).hold);
    const r = document.querySelector("canvas.map").getBoundingClientRect();
    return { x: (b.x0 + b.x1) / 2 + r.left, y: (b.y0 + b.y1) / 2 + r.top };
  }, kind);
  const x = Math.max(0, Math.round(b.x - 190));
  const y = Math.max(0, Math.round(b.y - 70));
  await page.screenshot({ path: path.join(OUT, name), clip: { x, y, width: 380, height: 230 }, timeout: 300000 });
  console.log(name);
  return b;
}

const PROMPT = '#modals .modal[data-tag="capitulation"]';

async function shotsHold(browser, bin, saves) {
  await onStage(browser, bin, saves, "capital-held", async (page) => {
    await holdRibbon(page, "hold-map.png");
    await page.evaluate(() => {
      for (const c of window.ffh.S.cities.values()) if (c.hold) c.hold.state = "paused";
      window.ffh.mapView.request();
    });
    await holdRibbon(page, "hold-paused.png");
  });
  await onStage(browser, bin, saves, "capital-target", async (page) => {
    const b = await holdRibbon(page, "capital-crown.png", "star");
    await page.mouse.move(b.x, b.y);
    await until(() => page.evaluate((s) => !!document.querySelector(s), TIP[0]), "the crown's tooltip", 30000);
    await sleep(frame());
    await page.screenshot({ path: path.join(OUT, "capital-crown.png"), clip: { x: Math.max(0, b.x - 150), y: Math.max(0, b.y - 100), width: 600, height: 270 }, timeout: 300000 });
  });
  await onStage(
    browser,
    bin,
    saves,
    "capital-due",
    async (page) => {
      const b = await holdRibbon(page, "hold-due.png");
      // The ribbon opens the same prompt; `Fight on` closes it for good, and the demand is made from it.
      const open = (want) => until(() => page.evaluate(([s, w]) => !!document.querySelector(s) === w, [PROMPT, want]), `the prompt ${want ? "open" : "closed"}`, 60000);
      await page.mouse.click(b.x, b.y);
      await open(true);
      await page.evaluate((s) => [...document.querySelectorAll(`${s} button`)].find((x) => x.textContent === "Fight on").click(), PROMPT);
      await open(false);
      await page.evaluate(() => window.ffh.S.fightOn.size === 1 || Promise.reject(new Error("Fight on was not kept")));
      await page.mouse.click(b.x, b.y);
      await open(true);
      await page.evaluate((s) => [...document.querySelectorAll(`${s} button`)].find((x) => x.textContent === "Demand capitulation").click(), PROMPT);
      await until(() => page.evaluate(() => window.ffh.S.view.pending.capitulations.length === 0 && ![...window.ffh.S.cities.values()].some((c) => c.hold)), "the capitulation", 60000);
      console.log("the ribbon's prompt: Fight on and the demand work");
    },
    async (page) => {
      await until(() => page.evaluate((s) => !!document.querySelector(s), PROMPT), "the prompt that opens by itself", 60000);
      await sleep(600);
      await crop(page, [PROMPT], "prompt.png", { maxW: 760 });
    },
  );
}

async function shotsCapital(browser, bin, saves) {
  for (const kind of ["capital-held", "capital-due"]) {
    await onStage(browser, bin, saves, kind, async (page) => {
      await page.evaluate(() => void window.ffh.openScreen("diplomacy"));
      const button = '.modal[data-tag="diplomacy"] button[data-demand]';
      await until(() => page.evaluate((s) => !!document.querySelector(s), button), "Demand capitulation", 30000);
      await sleep(800);
      await cropUnion(page, ['.modal[data-tag="diplomacy"] table.diplo'], `${kind}.png`);
      if (kind === "capital-held") return;
      await page.click(button);
      await until(() => page.evaluate(() => [...document.querySelectorAll("#modals .modal")].some((m) => /Demand capitulation\?/.test(m.textContent))), "the question", 30000);
      await page.evaluate(() => ([...document.querySelectorAll("#modals .modal")].find((m) => /Demand capitulation\?/.test(m.textContent)).id = "shot-modal"));
      await sleep(600);
      await crop(page, ["#shot-modal"], "demand.png", { maxW: 760 });
    });
  }
}

async function main() {
  const bin = findBin(args.bin);
  const pw = await loadPlaywright();
  if (!pw) return skipped("capture-vassal-shots", "no playwright package");
  fs.mkdirSync(OUT, { recursive: true });
  const saves = tempDir("capture-vassal-shots");
  const browser = await pw.chromium.launch(chromiumLaunch(!!args.gpu));
  try {
    if (want("formed")) await shotsFormed(browser, bin, saves);
    if (want("give")) await onStage(browser, bin, saves, "capture-vassal-give", (page, st) => question(page, st, "question-give.png"));
    if (want("refused")) await onStage(browser, bin, saves, "capture-vassal-noleader", (page, st) => question(page, st, "question-refused.png"));
    if (want("carcosa")) await onStage(browser, bin, saves, "capture-vassal-carcosa", (page, st) => question(page, st, "question-carcosa.png"));
    if (want("capitulate")) await shotsCapitulate(browser, bin, saves);
    if (want("capital") || want("hold")) await shotsHold(browser, bin, saves);
    if (want("capital")) await shotsCapital(browser, bin, saves);
  } finally {
    await browser.close();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  console.log(`capture-vassal-shots: written to ${path.relative(process.cwd(), OUT) || OUT}`);
  return 0;
}

main().then(
  (code) => process.exit(code ?? 0),
  (e) => {
    console.error(`capture-vassal-shots: FAILED: ${e.stack ?? e}`);
    process.exit(1);
  },
);
