#!/usr/bin/env node
// Screenshots of a stronghold and of the Wonder it holds (docs/CARDS.md, section 1;
// keywords.jsonc KEYWORD_STRONGHOLD; CLAUDE.md, "Show UI changes in a screenshot"): the HD-2D
// map (`?renderer=hd2d&force3d=1`; SwiftShader here unless --gpu), crops at deviceScaleFactor 2.
//
//   node tools/stronghold-shots.mjs --bin <built>/ffh-play [--out docs/shots/strongholds]
//                                   [--assets crates/ffh-play/assets] [--view 844x390] [--gpu]
//                                   [--stage stronghold-building]
//
// `stage stronghold` (a barbarian city of tier II holding a Wonder, Rantine of the Clan of Embers
// standing in it):
// - stronghold-tooltip.png: the city's plot tooltip, its Wonder line, the Stronghold keyword and
//   tier, and the reminder beside it;
// - stronghold-plate.png: the tooltip of the HD-2D city plate's Wonder mark, with its Stronghold
//   line and the reminder;
// - rantine-convert.png: Rantine selected, the Convert City action's tooltip (its help's two
//   bullets) with the reminder beside it;
// then Rantine casts it (he is consumed, the city is the player's):
// - wonder-city.png: the city screen's Wonder section and its tooltip;
// - wonder-research.png: the research screen's line of the Wonders the player's cities hold.
// `--stage stronghold-building`: the same of a Wonder that is a World Wonder building standing
// in the city, the files' names prefixed `building-`, plus building-city-screen.png (the whole
// city screen, where the building is listed).

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, stage, until, skipped, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", assets: "value", view: "value", stage: "value", gpu: "flag" });
const STAGE = args.stage ?? "stronghold";
// The files of the stage with a wonder building are named apart.
const PRE = STAGE === "stronghold" ? "" : "building-";
const OUT = path.resolve(args.out ?? path.join(ROOT, "docs", "shots", "strongholds"));
const ASSETS = path.resolve(args.assets ?? path.join(ROOT, "crates", "ffh-play", "assets"));
// The window: 1100 x 1000, or --view WxH (844x390: a phone held sideways).
const VIEW = (() => {
  const m = /^(\d+)x(\d+)$/.exec(args.view ?? "");
  return m ? { width: Number(m[1]), height: Number(m[2]) } : { width: 1100, height: 1000 };
})();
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

/** A crop of the CSS-px rectangle {x, y, w, h}, clamped to the viewport. */
async function shoot(page, r, name) {
  const x = Math.max(0, Math.floor(r.x));
  const y = Math.max(0, Math.floor(r.y));
  const w = Math.min(Math.ceil(r.w), VIEW.width - x);
  const h = Math.min(Math.ceil(r.h), VIEW.height - y);
  fs.mkdirSync(OUT, { recursive: true });
  await page.screenshot({ path: path.join(OUT, name), clip: { x, y, width: w, height: h }, timeout: 300000 });
  console.log(`${name}: ${w} x ${h} CSS px`);
}

/** The union of the boxes `sels` match (shown ones), with `pad`. */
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

/** Plot (x, y) on the screen, in page CSS px (null off screen). */
async function screenOf(page, x, y) {
  return page.evaluate(([x, y]) => {
    const mv = window.ffh.mapView;
    const r = mv.wrap.getBoundingClientRect();
    const p = mv.screenOf(x, y);
    return p ? { x: r.left + p.x, y: r.top + p.y } : null;
  }, [x, y]);
}

/** The text of the tooltip shown now. */
async function tipText(page) {
  return page.evaluate(() => [...document.querySelectorAll(".tooltip:not([hidden]), .tip-side:not([hidden])")].map((t) => t.innerText.replace(/\s*\n\s*/g, " / ")).join(" | "));
}

/** Fails unless the reminder box of each of `keys` is shown (not hidden, not `no-room`). */
async function reminderShown(page, keys = ["KEYWORD_STRONGHOLD"]) {
  for (const key of keys) {
    const ok = await page.evaluate(
      (key) => [...document.querySelectorAll(`.tip-side:not([hidden]):not(.no-room) .reminder[data-keyword='${key}']`)].some((e) => e.getClientRects().length && e.getBoundingClientRect().width > 0),
      key,
    );
    if (!ok) throw new Error(`the ${key} reminder box is not shown`);
  }
}

async function hideTips(page) {
  await page.mouse.move(2, 2);
  await page.evaluate(() => document.querySelectorAll(".tooltip, .tip-side").forEach((t) => (t.hidden = true)));
  await sleep(300);
}

/** Loads staged game `kind` on the HD-2D map and runs `fn(page, st)`. */
async function onStage(browser, bin, saves, kind, fn) {
  const st = await stage(bin, kind, path.join(saves, `staged-${kind}`));
  const server = await startServer({ bin, saves, extra: ["--load", st.save, "--assets", ASSETS] });
  try {
    const page = await browser.newPage({ viewport: VIEW, deviceScaleFactor: 2 });
    page.on("pageerror", (e) => {
      errors++;
      console.error(`page error: ${e.message}`);
    });
    page.on("console", (m) => {
      if (m.type() !== "error") return;
      errors++;
      console.error(`console: ${m.text()}`);
    });
    try {
      await page.goto(`${server.url}/?renderer=hd2d&force3d=1`);
      await until(() => page.evaluate(() => !!(window.ffh?.ready && window.ffh.S.view && window.ffh.S.map && window.ffh.S.status?.phase === "human")), "the staged game", 240000, 250);
      for (let i = 0; i < 6; i++) {
        await page.keyboard.press("Escape");
        await sleep(250);
      }
      await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
      await fn(page, st);
    } finally {
      await page.close();
    }
  } finally {
    await server.stop();
  }
}

/** The stronghold near the top of the view (a tooltip opens below the pointer), nothing
 *  selected; its screen point. */
async function cityOnScreen(page, st) {
  await page.evaluate(() => window.ffh.units.clearSelection?.());
  for (let i = 0; i < 2; i++) {
    await page.evaluate(([x, y, up]) => window.ffh.mapView.centerOn(x, y - up, { animate: false }), [st.x, st.y, VIEW.height < 600 ? 1 : 3]);
    await sleep(frame());
  }
  const p = await screenOf(page, st.x, st.y);
  if (!p) throw new Error("the stronghold is off screen");
  return p;
}

/** Hovers the points `pts` in turn until the map's tooltip shows `sel`, then crops the tooltip
 *  with its reminder boxes. */
async function mapTip(page, pts, sel, name) {
  let found = false;
  for (const q of pts) {
    await page.mouse.move(q.x - 3, q.y);
    await page.mouse.move(q.x, q.y);
    try {
      await until(() => page.evaluate((s) => !!document.querySelector(`#mapwrap .tooltip:not([hidden]) ${s}`), sel), `the tooltip's ${sel}`, 20000, 250);
      found = true;
      break;
    } catch {
      console.log(`  at (${Math.round(q.x)}, ${Math.round(q.y)}): ${await tipText(page)}`);
    }
  }
  if (!found) throw new Error(`no tooltip with ${sel}`);
  await sleep(1500);
  await reminderShown(page);
  await shoot(page, await boxOf(page, ["#mapwrap .tooltip:not([hidden])", "#mapwrap .tip-side:not([hidden])"], 8), name);
  console.log(`  ${await tipText(page)}`);
  await hideTips(page);
}

/** The stronghold's plot tooltip (away from its plate) and its plate's wonder mark tooltip. */
async function plotTips(page, st) {
  const p = await cityOnScreen(page, st);
  const below = [14, 20, 26, 8].map((dy) => ({ x: p.x + 10, y: p.y + dy }));
  await mapTip(page, below, ".tip-stronghold", `${PRE}stronghold-tooltip.png`);
  // The wonder mark's box, as the renderer recorded it (canvas px; map.js plateAt).
  const mark = await page.evaluate((id) => {
    const mv = window.ffh.mapView;
    const hit = (mv.r3d?.plateHits ?? mv.iso?.plateHits ?? mv.plateHits ?? []).find((h) => h.kind === "wonder" && h.city === id);
    if (!hit) return null;
    const rc = mv.canvas.getBoundingClientRect();
    return { x: rc.left + (hit.x0 + hit.x1) / 2, y: rc.top + (hit.y0 + hit.y1) / 2 };
  }, st.city);
  if (!mark) throw new Error("the stronghold's plate has no wonder mark");
  const at = [mark];
  await mapTip(page, at, ".tip-plate", `${PRE}stronghold-plate.png`);
}

/** Rantine selected; his Convert City action's tooltip. */
async function convertTip(page, st, name) {
  await page.evaluate((id) => window.ffh.units.select([id], { center: true }), st.rantine);
  const sel = '.action[data-type="SPELL_CONVERT_CITY_RANTINE"]';
  await until(() => page.evaluate((s) => !!document.querySelector(s), sel), "the Convert City action", 60000, 250);
  await sleep(frame());
  const r = await page.evaluate((s) => {
    const e = document.querySelector(s);
    e.scrollIntoView({ block: "center" });
    const b = e.getBoundingClientRect();
    return { x: b.left + b.width / 2, y: b.top + b.height / 2 };
  }, sel);
  await page.mouse.move(r.x - 3, r.y);
  await page.mouse.move(r.x, r.y);
  await until(() => page.evaluate(() => /consumed/.test([...document.querySelectorAll(".tooltip:not([hidden])")].map((t) => t.textContent).join(" "))), "the Convert City tooltip", 30000, 250);
  await sleep(800);
  await reminderShown(page);
  await shoot(page, await boxOf(page, [sel, ".tooltip:not([hidden])", ".tip-side:not([hidden])"], 8), name);
  console.log(`  ${await tipText(page)}`);
  await hideTips(page);
}

/** Rantine (selected, his actions shown) casts Convert City: the city on the stronghold's plot is
 *  the player's. Returns its id (a converted city is a new city). */
async function convert(page, st) {
  await page.click('.action[data-type="SPELL_CONVERT_CITY_RANTINE"]');
  let id = null;
  await until(
    async () => {
      // A confirmation, if the action asks for one.
      await page.evaluate(() => document.querySelector(".modal .buttons button.primary, .modal button.primary")?.click());
      id = await page.evaluate(([x, y]) => {
        const S = window.ffh.S;
        const c = S.view.cities.find((c) => c.x === x && c.y === y);
        return c && c.owner === S.view.me.player ? c.id : null;
      }, [st.x, st.y]);
      return id !== null;
    },
    "the converted city",
    60000,
    500,
  );
  await sleep(frame());
  await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
  return id;
}

/** The player's city `id` that holds the Wonder: its screen's section with its tooltip; then the
 *  research screen's line of the Wonders the player's cities hold. */
async function heldShots(page, id) {
  await page.evaluate((id) => window.ffh.emit("open-city", id), id);
  const sel = ".modal.city-screen .section.city-wonder";
  await until(() => page.evaluate((s) => !!document.querySelector(s), sel), "the city screen's Wonder section", 60000, 250);
  await sleep(1500);
  const r = await page.evaluate((s) => {
    const e = document.querySelector(s);
    e.scrollIntoView({ block: "center" });
    const b = e.getBoundingClientRect();
    return { x: b.left + b.width / 2, y: b.top + Math.min(b.height / 2, 14) };
  }, sel);
  await page.mouse.move(r.x - 3, r.y);
  await page.mouse.move(r.x, r.y);
  await until(() => page.evaluate(() => /Starts the game in a/i.test([...document.querySelectorAll(".tooltip:not([hidden])")].map((t) => t.textContent).join(" "))), "the Wonder's tooltip", 30000, 250);
  await sleep(800);
  await reminderShown(page);
  await shoot(page, await boxOf(page, [sel, ".tooltip:not([hidden])", ".tip-side:not([hidden])"], 8), `${PRE}wonder-city.png`);
  console.log(`  ${await page.evaluate((s) => document.querySelector(s).innerText.replace(/\s*\n\s*/g, " / "), sel)}`);
  console.log(`  ${await tipText(page)}`);
  await hideTips(page);
  // The whole city screen of a Wonder with a building: where the building is listed, and the
  // building's own tooltip.
  if (PRE) {
    await shoot(page, { x: 0, y: 0, w: VIEW.width, h: VIEW.height }, `${PRE}city-screen.png`);
    const chip = await page.evaluate(() => {
      const sec = [...document.querySelectorAll(".modal.city-screen .section")].find((s) => /^Buildings \(/i.test(s.querySelector("h4")?.textContent ?? ""));
      const e = sec?.querySelector(".chips .chip");
      if (!e) return null;
      e.scrollIntoView({ block: "center" });
      const b = e.getBoundingClientRect();
      return { x: b.left + b.width / 2, y: b.top + b.height / 2 };
    });
    if (!chip) throw new Error("the city screen lists no building");
    await page.mouse.move(chip.x - 3, chip.y);
    await page.mouse.move(chip.x, chip.y);
    await until(() => page.evaluate(() => !!document.querySelector(".tooltip:not([hidden])")), "the building's tooltip", 30000, 250);
    await sleep(800);
    await shoot(page, await boxOf(page, [".tooltip:not([hidden])", ".tip-side:not([hidden])"], 8), `${PRE}building-entry.png`);
    console.log(`  ${await tipText(page)}`);
    await hideTips(page);
  }
  for (let i = 0; i < 3; i++) {
    await page.keyboard.press("Escape");
    await sleep(300);
  }
  await page.evaluate(() => void window.ffh.openScreen("research"));
  await until(() => page.evaluate(() => !!document.querySelector(".cards-known")), "the research screen's line", 60000, 250);
  await sleep(1500);
  await shoot(page, await boxOf(page, [".cards-known"], 8), `${PRE}wonder-research.png`);
  console.log(`  ${await page.evaluate(() => document.querySelector(".cards-known").innerText.replace(/\s*\n\s*/g, " / "))}`);
}

async function shots(browser, bin, saves) {
  await onStage(browser, bin, saves, STAGE, async (page, st) => {
    const c = await page.evaluate((id) => window.ffh.S.view.cities.find((c) => c.id === id), st.city);
    if (!c?.stronghold) throw new Error(`the staged city is not a stronghold: ${JSON.stringify(c)}`);
    await plotTips(page, st);
    await convertTip(page, st, `${PRE}rantine-convert.png`);
    await heldShots(page, await convert(page, st));
  });
}

async function main() {
  const bin = findBin(args.bin);
  const pw = await loadPlaywright();
  if (!pw) return skipped("stronghold-shots", "no playwright package");
  const saves = tempDir("stronghold-shots");
  const browser = await pw.chromium.launch(chromiumLaunch(!!args.gpu));
  try {
    await shots(browser, bin, saves);
  } finally {
    await browser.close();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  console.log(`stronghold-shots: written to ${path.relative(process.cwd(), OUT) || OUT}${errors ? ` (${errors} console errors)` : ""}`);
  return errors ? 1 : 0;
}

main().then(
  (code) => process.exit(code ?? 0),
  (e) => {
    console.error(e);
    process.exit(1);
  },
);
