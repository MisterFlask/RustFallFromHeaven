#!/usr/bin/env node
// Screenshots of the Armageddon ending (docs/ARMAGEDDON_ENDING.md; CLAUDE.md, "Show UI changes in
// a screenshot"): the HD-2D map (`?renderer=hd2d&force3d=1`; SwiftShader here unless --gpu),
// crops at deviceScaleFactor 2.
//
//   node tools/armageddon-shots.mjs --bin <built>/ffh-play [--out docs/shots/armageddon]
//                                   [--assets crates/ffh-play/assets] [--gpu]
//
// `stage cards` (an event cleansed, one failed, the Volcanic Spring under way with the human's
// Champion on its site):
// - deck-tip.png: the top bar's counter and its tooltip (the change a turn, the tally, the events
//   under way, the next one); events-bar.png: the events under way in the top bar;
// - deck.png: the Armageddon screen a click on the counter opens; deck-narrow.png: the same screen in
//   a small window (700 x 560), its body scrolled to the end: the screen stays inside the window;
// - event-orders.png, event-cleanse.png, event-defile.png: the Champion's unit panel with Cleanse and
//   Defile, and their tooltips; event-map.png: the site and the named hills on the map;
// - event-acting.png: the panel and the top bar once it cleanses; event-alert.png: the alert.
// `--only cards` shoots these alone.
// `stage doom:DOOM_X[:STAGE]` for each event (`--only events`, or `--only DOOM_X[:STAGE],...`):
// - event-<name>.png: the dialog the event opens when it starts;
// - event-<name>-map.png: its site and what it has named on the map, the top bar over it.
// `stage armageddon` (the Sheaim, the counter just at 100, the final Altar in the capital):
// - counter.png: the top bar's counter with the turns left, and its tooltip (the timer, the
//   lifeboats standing, the next card);
// - screen.png: the Armageddon screen (the timer, the lifeboats and their holders, the lifeboat
//   progress with the rival's locked most cultured city and Tower of Mastery, every card played);
// - city.png: the capital's Armageddon section (its lifeboat line, Raze city);
// - tower-lesser.png, tower-divination.png, tower-elements.png: the production entries (the Tower of
//   Mastery has none: the demonic side can never build it) of a lesser tower whose mana
//   the city lacks (two of its four), of the Tower of Divination (three of its four) and of the
//   Tower of the Elements (its four guardians), each with its tooltip;
// - raze.png: the Raze city question;
// - carcosa.png: Carcosa on the map with its bridges.
// `stage winter` (the Illians, whose capital completed the Ascension, the counter just at 100):
// - winter-map.png, winter-tip.png: the capital's plate with the Endless Winter's ribbon, and its tooltip;
// - winter-screen.png: the Armageddon screen with the Endless Winter;
// - winter-city.png: the capital's Armageddon section.
// `--only winter` shoots these alone.
// `stage beacon` (12 turns left; a rival builds the Tower of Mastery, the human the final Altar):
// - beacon-map.png: the rival's city with its ritual's beam; beacon-row.png: the top bar's rituals;
// - beacon-list.png: the rituals' full list.
// `--only beacon` shoots these alone.
// `stage corruption` and `corruption-raised` (`--only corruption`; the human follows the Octopus Overlords):
// - corrupt-order.png: the Champion's Corrupt seal order and its tooltip;
// - corrupt-screen.png: the Armageddon screen with a corrupted seal and the Raising of Carcosa's count;
// - corrupt-ritual-tip.png: the ritual in the capital's production, one seal short;
// - corrupt-carcosa.png: Carcosa, the human's, on the map.

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, stage, until, skipped, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", assets: "value", only: "value", gpu: "flag" });
const OUT = path.resolve(args.out ?? path.join(ROOT, "docs", "shots", "armageddon"));
const ASSETS = path.resolve(args.assets ?? path.join(ROOT, "crates", "ffh-play", "assets"));
const VIEW = { width: 1100, height: 1000 };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const frame = () => (args.gpu ? 2500 : 30000);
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

async function shoot(page, r, name) {
  const x = Math.max(0, Math.floor(r.x));
  const y = Math.max(0, Math.floor(r.y));
  const w = Math.min(Math.ceil(r.w), VIEW.width - x);
  const h = Math.min(Math.ceil(r.h), VIEW.height - y);
  fs.mkdirSync(OUT, { recursive: true });
  await page.screenshot({ path: path.join(OUT, name), clip: { x, y, width: w, height: h }, timeout: 300000 });
  console.log(`${name}: ${w} x ${h} CSS px`);
}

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

const tipText = (page) => page.evaluate(() => [...document.querySelectorAll(".tooltip:not([hidden]), .tip-side:not([hidden])")].map((t) => t.innerText).join("\n | "));

/** A page on staged game `st`, ready for the human's turn, its popups and toasts gone. */
async function openGame(browser, bin, saves, st) {
  const server = await startServer({ bin, saves, extra: ["--load", st.save, "--assets", ASSETS] });
  const page = await browser.newPage({ viewport: VIEW, deviceScaleFactor: 2 });
  page.on("pageerror", (e) => (errors++, console.error(`page error: ${e.message}`)));
  page.on("console", (m) => m.type() === "error" && (errors++, console.error(`console: ${m.text()}`)));
  await page.goto(`${server.url}/?renderer=hd2d&force3d=1`);
  await until(() => page.evaluate(() => !!(window.ffh?.ready && window.ffh.S.view && window.ffh.S.map && window.ffh.S.status?.phase === "human")), "the staged game", 240000, 250);
  for (let i = 0; i < 6; i++) {
    await page.keyboard.press("Escape");
    await sleep(250);
  }
  await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
  return { page, server };
}

/** The counter's tooltip, once its text matches `re`, shot with the counter as `name`. */
async function counterTip(page, re, name) {
  const chip = await boxOf(page, [".stat.armageddon"], 0);
  await page.mouse.move(chip.x + chip.w / 2 - 3, chip.y + chip.h / 2);
  await page.mouse.move(chip.x + chip.w / 2, chip.y + chip.h / 2);
  await until(() => page.evaluate((src) => new RegExp(src).test(document.querySelector(".tooltip:not([hidden])")?.textContent ?? ""), re.source), "the counter's tooltip", 30000, 250);
  await sleep(800);
  await shoot(page, await boxOf(page, [".stat.armageddon", ".tooltip:not([hidden])", ".tip-side:not([hidden])"], 8), name);
  console.log(await tipText(page));
  await page.mouse.move(2, 500);
  await sleep(400);
}

/** The production entry named `label` in the open city screen and its tooltip, shot as `name`. */
async function buildTip(page, label, name) {
  const found = await page.evaluate((label) => {
    document.querySelectorAll("[data-shot-build]").forEach((e) => e.removeAttribute("data-shot-build"));
    const b = [...document.querySelectorAll(".modal.city-screen .builds button.build")].find((e) => [...e.querySelectorAll(":scope > span")].some((s) => s.textContent === label));
    if (!b) return false;
    b.setAttribute("data-shot-build", "");
    b.scrollIntoView({ block: "center" });
    return true;
  }, label);
  if (!found) throw new Error(`no production entry for ${label}`);
  await sleep(600);
  const at = () => page.evaluate(() => {
    const e = document.querySelector("[data-shot-build]");
    const r = e.getBoundingClientRect();
    const p = { clientX: r.left + 8, clientY: r.top > innerHeight / 2 ? r.top + 4 : r.bottom - 6 };
    return p;
  });
  await page.evaluate((p) => {
    const e = document.querySelector("[data-shot-build]");
    e.dispatchEvent(new MouseEvent("mouseenter", { ...p, bubbles: false }));
    e.dispatchEvent(new MouseEvent("mouseover", { ...p, bubbles: true }));
  }, await at());
  await until(() => page.evaluate(() => !!document.querySelector(".tooltip.richtip:not([hidden])")), `the tooltip of ${label}`, 15000);
  await sleep(400);
  // Placed again once its text is laid out (it flips above the pointer when it does not fit under).
  await page.evaluate((p) => document.querySelector("[data-shot-build]").dispatchEvent(new MouseEvent("mousemove", { ...p, bubbles: true })), await at());
  await sleep(600);
  await shoot(page, await boxOf(page, ["[data-shot-build]", ".tooltip.richtip:not([hidden])", ".tip-side:not([hidden])"], 8), name);
  console.log(await tipText(page));
  await page.evaluate(() => {
    const e = document.querySelector("[data-shot-build]");
    e.dispatchEvent(new MouseEvent("mouseleave", { bubbles: false }));
    e.dispatchEvent(new MouseEvent("mouseout", { bubbles: true }));
  });
  await page.mouse.move(2, 500);
  await sleep(400);
}

/** The Armageddon screen, opened by a click on the counter, shot as `name`. */
async function openScreen(page, name) {
  await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
  // A DOM click: Playwright's waits for a quiet frame, which a software-rendered map may not give in time.
  await page.evaluate(() => document.querySelector("#empire button.stat.armageddon").click());
  await until(() => page.evaluate(() => !!document.querySelector(".modal.armageddon-screen .doom-cols")), "the Armageddon screen", 30000, 250);
  await page.mouse.move(2, 2);
  await sleep(800);
  await shoot(page, await boxOf(page, [".modal.armageddon-screen"], 2), name);
  console.log(await page.evaluate(() => document.querySelector(".modal.armageddon-screen").innerText));
}

const EVENTS = [
  "DOOM_WILD_AWAKENS", "DOOM_BLIGHT", "DOOM_SEA_RECEDES", "DOOM_SCALED_KINGDOM", "DOOM_BROOD", "DOOM_VOLCANIC_SPRING", "DOOM_WEREWOLF_MOON",
  "DOOM_FOUR_HORSEMEN:0", "DOOM_FOUR_HORSEMEN:1", "DOOM_FOUR_HORSEMEN:2", "DOOM_FOUR_HORSEMEN:3", "DOOM_BLADE_RETURNS", "DOOM_SCORCHED_HOST",
  "DOOM_LONG_NIGHT", "DOOM_HELLFIRE", "DOOM_SKY_FALLS", "DOOM_WRATH", "DOOM_SUNDERING", "DOOM_APOCALYPSE",
];

/** Centres the map on (x, y) and lets it draw. */
async function center(page, x, y) {
  await page.evaluate(([x, y]) => window.ffh.mapView.centerOn(x, y, { animate: false }), [x, y]);
  await sleep(args.gpu ? 2500 : 12000);
}

/** One event's start: the turn ended, its dialog, then its site on the map. */
async function eventShots(browser, bin, saves, key) {
  const name = `event-${key.replace(/^DOOM_/, "").replace(":", "-").toLowerCase().replaceAll("_", "-")}`;
  const st = await stage(bin, `doom:${key}`, path.join(saves, name));
  const { page, server } = await openGame(browser, bin, saves, st);
  try {
    await page.evaluate(() => window.ffh.api.cmd("end_turn", { force: true }));
    const dialog = '.modal[data-tag="doom-event"]';
    await until(() => page.evaluate((q) => !!document.querySelector(`${q} .doom-results`), dialog), `${key}'s dialog`, 120000, 250);
    await sleep(1000);
    await shoot(page, await boxOf(page, [dialog], 2), `${name}.png`);
    console.log(await page.evaluate((q) => document.querySelector(q).innerText, dialog));
    await page.evaluate((q) => [...document.querySelectorAll(`${q} .modal-buttons button`)].find((b) => b.textContent === "Continue").click(), dialog);
    for (let i = 0; i < 6; i++) {
      await page.keyboard.press("Escape");
      await sleep(250);
    }
    await center(page, ...st.site);
    await shoot(page, { x: 0, y: 0, w: VIEW.width, h: 620 }, `${name}-map.png`);
    await page.close();
  } finally {
    await server.stop();
  }
}

/** An event under way with a unit of ours on its site: its orders and what they show. */
async function orderShots(page, st) {
  await shoot(page, await boxOf(page, ["#doom-events"], 6), "events-bar.png");
  await center(page, ...st.site);
  await page.evaluate((id) => window.ffh.units.select([id], { center: false }), st.champion);
  const button = (kind) => `#unit-panel button.action[data-kind="doom"][data-type="${kind}"]`;
  await until(() => page.evaluate((q) => !!document.querySelector(q), button("cleanse")), "the Cleanse order", 60000);
  await sleep(1500);
  await shoot(page, { x: 0, y: 60, w: VIEW.width, h: VIEW.height - 60 }, "event-map.png");
  await shoot(page, await boxOf(page, ["#unit-panel"], 4), "event-orders.png");
  for (const kind of ["cleanse", "defile"]) {
    const b = await boxOf(page, [button(kind)], 0);
    await page.mouse.move(b.x + b.w / 2 - 3, b.y + b.h / 2);
    await page.mouse.move(b.x + b.w / 2, b.y + b.h / 2);
    await until(() => page.evaluate(() => !!document.querySelector(".tooltip:not([hidden])")), `the ${kind} tooltip`, 30000, 250);
    await sleep(800);
    await shoot(page, await boxOf(page, [button(kind), ".tooltip:not([hidden])", ".tip-side:not([hidden])"], 8), `event-${kind}.png`);
    console.log(await tipText(page));
    await page.mouse.move(2, 500);
    await sleep(400);
  }
  await page.evaluate((q) => document.querySelector(q).click(), button("cleanse"));
  await until(() => page.evaluate(() => !!document.querySelector(".toast.doom-alert")), "the alert", 60000, 100);
  await sleep(500);
  await shoot(page, await boxOf(page, [".toast.doom-alert"], 8), "event-alert.png");
  await page.evaluate((id) => window.ffh.units.select([id], { center: false }), st.champion);
  await until(() => page.evaluate(() => !document.querySelector(".toast")), "the alert to go", 60000);
  await sleep(500);
  await shoot(page, await boxOf(page, ["#doom-events"], 6), "event-acting-bar.png");
  await shoot(page, await boxOf(page, ["#unit-panel"], 4), "event-acting.png");
}

/** The Endless Winter: the map's mark and its tooltip, the screen, the city's section. */
async function winterShots(browser, bin, saves) {
  const st = await stage(bin, "winter", path.join(saves, "winter"));
  const { page, server } = await openGame(browser, bin, saves, st);
  try {
    const [x, y] = st.at;
    for (let i = 0; i < 2; i++) {
      await page.evaluate(([x, y]) => window.ffh.mapView.centerOn(x, y, { animate: false }), [x, y]);
      await sleep(frame());
    }
    const hit = await page.evaluate(() => {
      const mv = window.ffh.mapView;
      const r = mv.wrap.getBoundingClientRect();
      const b = (mv.r3d?.plateHits ?? []).find((q) => q.kind === "winter");
      return b ? { x: r.left + (b.x0 + b.x1) / 2, y: r.top + (b.y0 + b.y1) / 2 } : null;
    });
    if (!hit) throw new Error("no Endless Winter ribbon on the map");
    await shoot(page, { x: hit.x - 210, y: hit.y - 110, w: 420, h: 280 }, "winter-map.png");
    await page.mouse.move(hit.x - 3, hit.y);
    await page.mouse.move(hit.x, hit.y);
    await until(() => page.evaluate(() => /Endless Winter/.test(document.querySelector(".tooltip:not([hidden]), .map-tip:not([hidden])")?.textContent ?? "")), "the ribbon's tooltip", 60000, 250);
    await sleep(800);
    await shoot(page, await boxOf(page, [".tooltip:not([hidden])", ".tip-side:not([hidden])"], 24), "winter-tip.png");
    console.log(await tipText(page));
    await page.mouse.move(2, 500);
    await openScreen(page, "winter-screen.png");
    await page.keyboard.press("Escape");
    await sleep(400);
    await page.evaluate((id) => window.ffh.emit("open-city", id), st.capital);
    await until(() => page.evaluate(() => !!document.querySelector(".section.ending")), "the city's Armageddon section", 60000);
    await page.evaluate(() => document.querySelector(".section.ending").scrollIntoView({ block: "center" }));
    await sleep(1200);
    await shoot(page, await boxOf(page, [".section.ending"], 10), "winter-city.png");
    await page.close();
  } finally {
    await server.stop();
  }
}

/** The lifeboat wonders under way: the map's beam, the top bar's row, the list. */
async function beaconShots(browser, bin, saves) {
  const st = await stage(bin, "beacon", path.join(saves, "beacon"));
  const { page, server } = await openGame(browser, bin, saves, st);
  try {
    await shoot(page, await boxOf(page, ["#rituals"], 6), "beacon-row.png");
    const [x, y] = st.at;
    for (let i = 0; i < 2; i++) {
      await page.evaluate(([x, y]) => window.ffh.mapView.centerOn(x, y, { animate: false }), [x, y]);
      await sleep(frame());
    }
    await shoot(page, { x: VIEW.width / 2 - 260, y: VIEW.height / 2 - 330, w: 520, h: 480 }, "beacon-map.png");
    await page.evaluate(() => document.getElementById("btn-rituals").click());
    await until(() => page.evaluate(() => !!document.querySelector('.modal[data-tag="rituals"] .rituals-list')), "the rituals list", 30000);
    await page.mouse.move(2, 2);
    await sleep(800);
    await shoot(page, await boxOf(page, ['.modal[data-tag="rituals"]'], 2), "beacon-list.png");
    console.log(await page.evaluate(() => document.querySelector('.modal[data-tag="rituals"]').innerText));
    await page.close();
  } finally {
    await server.stop();
  }
}

/** Corrupting a seal and the Raising of Carcosa. */
async function corruptionShots(browser, bin, saves) {
  const st = await stage(bin, "corruption", path.join(saves, "corruption"));
  const { page, server } = await openGame(browser, bin, saves, st);
  try {
    await page.addStyleTag({ content: ".ach-popup { display: none !important; }" });
    await page.evaluate((id) => window.ffh.units.select([id], { center: false }), st.champion);
    const order = '#unit-panel button.action[data-kind="doom"][data-type="defile"]';
    await until(() => page.evaluate((q) => !!document.querySelector(q), order), "the Corrupt seal order", 60000);
    await sleep(1000);
    const b = await boxOf(page, [order], 0);
    await page.mouse.move(b.x + b.w / 2 - 3, b.y + b.h / 2);
    await page.mouse.move(b.x + b.w / 2, b.y + b.h / 2);
    await until(() => page.evaluate(() => !!document.querySelector(".tooltip:not([hidden])")), "the order's tooltip", 30000, 250);
    await sleep(800);
    await shoot(page, await boxOf(page, [order, ".tooltip:not([hidden])", ".tip-side:not([hidden])"], 8), "corrupt-order.png");
    console.log(await tipText(page));
    await page.mouse.move(2, 500);
    await openScreen(page, "corrupt-screen.png");
    await page.keyboard.press("Escape");
    await sleep(400);
    await page.evaluate((id) => window.ffh.emit("open-city", id), st.capital);
    await until(() => page.evaluate(() => !!document.querySelector(".modal.city-screen .builds button.build")), "the city screen", 60000);
    await buildTip(page, "The Raising of Carcosa", "corrupt-ritual-tip.png");
    await page.close();
  } finally {
    await server.stop();
  }
  const raised = await stage(bin, "corruption-raised", path.join(saves, "corruption-raised"));
  const game = await openGame(browser, bin, saves, raised);
  try {
    for (let i = 0; i < 2; i++) await center(game.page, ...raised.carcosa);
    await shoot(game.page, { x: VIEW.width / 2 - 300, y: VIEW.height / 2 - 260, w: 600, h: 480 }, "corrupt-carcosa.png");
    await game.page.close();
  } finally {
    await game.server.stop();
  }
}

async function main() {
  const pw = await loadPlaywright();
  if (!pw) return skipped("playwright is not installed");
  const bin = findBin(args.bin);
  const saves = tempDir("ffh-armageddon-shots-");
  const browser = await pw.chromium.launch(chromiumLaunch(!!args.gpu));
  const only = args.only ?? null;
  if (!only || only === "winter") await winterShots(browser, bin, saves);
  if (!only || only === "corruption") await corruptionShots(browser, bin, saves);
  if (!only || only === "beacon") await beaconShots(browser, bin, saves);
  const events = !only || only === "events" ? EVENTS : only.startsWith("DOOM_") ? only.split(",") : [];
  for (const key of events) await eventShots(browser, bin, saves, key);
  if (only && only !== "cards") {
    await browser.close();
    if (errors) process.exit(1);
    return;
  }
  // Events mid-game: the tooltip, the screen, the screen in a small window, the orders at a site.
  {
    const st = await stage(bin, "cards", path.join(saves, "cards"));
    const { page, server } = await openGame(browser, bin, saves, st);
    try {
      await counterTip(page, /Next seal fails at /, "deck-tip.png");
      await openScreen(page, "deck.png");
      await page.setViewportSize({ width: 700, height: 560 });
      await sleep(600);
      const fit = await page.evaluate(() => {
        const m = document.querySelector(".modal.armageddon-screen");
        const r = m.getBoundingClientRect();
        const body = m.querySelector(".modal-body");
        body.scrollTop = body.scrollHeight;
        return { inside: r.top >= 0 && r.left >= 0 && r.bottom <= innerHeight && r.right <= innerWidth, scrolls: body.scrollHeight > body.clientHeight, w: r.width, h: r.height };
      });
      console.log(`small window: the screen ${fit.w} x ${fit.h}, inside: ${fit.inside}, its body scrolls: ${fit.scrolls}`);
      if (!fit.inside) (errors++, console.error("the Armageddon screen runs past a 700 x 560 window"));
      await sleep(400);
      await shoot(page, { x: 0, y: 0, w: 700, h: 560 }, "deck-narrow.png");
      await page.keyboard.press("Escape");
      await page.setViewportSize(VIEW);
      await sleep(600);
      await orderShots(page, st);
      await page.close();
    } finally {
      await server.stop();
    }
  }
  if (only) {
    await browser.close();
    if (errors) process.exit(1);
    return;
  }
  const st = await stage(bin, "armageddon", path.join(saves, "staged"));
  const { page, server } = await openGame(browser, bin, saves, st);
  try {
    // The counter and its tooltip, then the screen.
    await counterTip(page, /Lifeboats standing/, "counter.png");
    await openScreen(page, "screen.png");
    await page.keyboard.press("Escape");
    await sleep(400);

    // Carcosa on the map.
    const [cx, cy] = st.carcosa;
    for (let i = 0; i < 2; i++) {
      await page.evaluate(([x, y]) => window.ffh.mapView.centerOn(x, y, { animate: false }), [cx, cy]);
      await sleep(frame());
    }
    const p = await page.evaluate(([x, y]) => {
      const mv = window.ffh.mapView;
      const r = mv.wrap.getBoundingClientRect();
      const q = mv.screenOf(x, y);
      return q ? { x: r.left + q.x, y: r.top + q.y } : null;
    }, [cx, cy]);
    if (p) await shoot(page, { x: p.x - 330, y: p.y - 260, w: 660, h: 480 }, "carcosa.png");

    // The capital's Armageddon section, then the question.
    await page.evaluate((id) => window.ffh.emit("open-city", id), st.capital);
    await until(() => page.evaluate(() => !!document.querySelector(".section.ending")), "the city's Armageddon section", 60000);
    await page.evaluate(() => document.querySelector(".section.ending").scrollIntoView({ block: "center" }));
    await sleep(1200);
    await shoot(page, await boxOf(page, [".section.ending"], 10), "city.png");
    console.log(await page.evaluate(() => document.querySelector(".section.ending").innerText));
    // The towers in the production list (docs/ARMAGEDDON_ENDING.md, "The lifeboats within reach").
    const lesser = await page.evaluate(() => {
      const names = ["Tower of Alteration", "Tower of Divination", "Tower of Necromancy", "Tower of the Elements"];
      const off = [...document.querySelectorAll(".modal.city-screen .builds button.build:disabled")].flatMap((e) => [...e.querySelectorAll(":scope > span")].map((s) => s.textContent));
      return names.find((n) => off.includes(n)) ?? null;
    });
    if (!lesser) throw new Error("every lesser tower can be built: none to show refused");
    await buildTip(page, lesser, "tower-lesser.png");
    if (lesser !== "Tower of Divination") await buildTip(page, "Tower of Divination", "tower-divination.png");
    if (lesser !== "Tower of the Elements") await buildTip(page, "Tower of the Elements", "tower-elements.png");
    await page.evaluate(() => document.querySelector(".section.ending button.raze-city").click());
    await until(() => page.evaluate(() => [...document.querySelectorAll(".modal")].some((m) => /Raze .*\? The city is destroyed/.test(m.textContent))), "the Raze question", 15000);
    await sleep(600);
    await page.evaluate(() => [...document.querySelectorAll(".modal")].filter((m) => /The city is destroyed/.test(m.textContent)).pop().setAttribute("data-shot", "raze"));
    await shoot(page, await boxOf(page, ['[data-shot="raze"]'], 8), "raze.png");
    await page.close();
  } finally {
    await server.stop();
    await browser.close();
  }
  if (errors) {
    console.error(`${errors} console/page errors`);
    process.exit(1);
  }
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
