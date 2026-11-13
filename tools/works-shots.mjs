#!/usr/bin/env node
// Screenshots of the work crews' interface and of places named in words (docs/WORKS.md,
// "Interface"; CLAUDE.md, "No tile coordinates in the player's interface" and "Show UI changes in a
// screenshot"): phone-readable crops at deviceScaleFactor 2, on the HD-2D map. Regenerate them
// after a change to any of these:
//
//   node tools/works-shots.mjs [--bin <built>/ffh-play] [--out docs/shots/works]
//                              [--assets crates/ffh-play/assets] [--gpu]
//                              [--only map,city,plot,log,armies]
//
// It stages `ffh-play stage works` (two cities, the capital's crews on a resource, the second
// city's on the road between them) and `stage armies`, serves each with `ffh-play serve --load`,
// and drives the page with Playwright's Chromium (as tools/world-rituals-shots.mjs):
//   map     works-map.png           the two work sites' tags on the map
//           works-map-tooltip.png   a site's plot tooltip
//   city    works-city-row.png      the city screen's Orders section with the crews row
//           works-city-overlay.png  the city's plots with its work site's tag
//   plot    works-plot-panel.png    the plot panel, headed by the nearest city, not coordinates
//   log     works-log.png           the turn log's line when a build is finished
//   armies  works-armies.png        the Armies screen, an army's place in words
// The map is drawn in software by default (SwiftShader, `?renderer=hd2d&force3d=1`: minutes, not
// seconds); `--gpu` draws with the machine's GPU.

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, stage, until, skipped, chromiumLaunch, webglRenderer } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", assets: "value", only: "value", gpu: "flag" });
const ONLY = args.only ? new Set(args.only.split(",")) : null;
const want = (part) => !ONLY || ONLY.has(part);
const OUT = path.resolve(args.out ?? path.join(ROOT, "docs", "shots", "works"));
const ASSETS = path.resolve(args.assets ?? path.join(ROOT, "crates", "ffh-play", "assets"));
const VIEW = { width: 1000, height: 720 };
/** How long a changed map needs before it is drawn in full. */
const SETTLE = args.gpu ? 2500 : 30000;
const QUERY = "?renderer=hd2d&force3d=1";

async function loadPlaywright() {
  try {
    return await import("playwright");
  } catch {
    /* not installed locally */
  }
  const require = createRequire(import.meta.url);
  const roots = [path.join(ROOT, "node_modules"), path.join(path.dirname(process.execPath), "..", "lib", "node_modules"), ...(process.env.NODE_PATH ?? "").split(path.delimiter).filter(Boolean)];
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

function dropToasts(page) {
  return page.evaluate(() => {
    for (const t of document.querySelectorAll("#toasts .toast")) t.remove();
  });
}

/** A page on a served staged save, on the HD-2D map, at the player's turn, with no dialog. */
async function open(browser, url) {
  const page = await browser.newPage({ viewport: VIEW, deviceScaleFactor: 2 });
  page.on("pageerror", (e) => console.error(`page error: ${e.message}`));
  await page.goto(url);
  await until(() => page.evaluate(() => !!(window.ffh?.ready && window.ffh.S.view && window.ffh.S.map && window.ffh.S.status?.phase === "human")), "the staged game", 180000, 250);
  for (let i = 0; i < 5; i++) {
    await page.keyboard.press("Escape");
    await sleep(200);
  }
  await dropToasts(page);
  return page;
}

/** Serves staged game `kind` and runs `f(page, st)` on a page on it. */
async function onStage(browser, bin, saves, kind, f) {
  const st = await stage(bin, kind, path.join(saves, `staged-${kind}`));
  const server = await startServer({ bin, saves, extra: ["--load", st.save, "--assets", ASSETS] });
  try {
    const page = await open(browser, `${server.url}/${QUERY}`);
    try {
      await f(page, st);
    } finally {
      await page.close();
    }
  } finally {
    await server.stop();
  }
}

/** A screenshot of the page box (x, y, w, h), kept inside the viewport. */
async function clipShot(page, name, x, y, w, h) {
  const cx = Math.max(0, Math.floor(x));
  const cy = Math.max(0, Math.floor(y));
  const cw = Math.min(Math.ceil(w), VIEW.width - cx);
  const ch = Math.min(Math.ceil(h), VIEW.height - cy);
  await page.screenshot({ path: path.join(OUT, name), clip: { x: cx, y: cy, width: cw, height: ch }, timeout: 300000 });
  console.log(`${name}: ${cw} x ${ch} CSS px`);
}

/** A crop around the union of the elements `sels` match, with `pad` CSS px. */
async function crop(page, sels, name, pad = 8) {
  const r = await page.evaluate((sels) => {
    let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
    for (const s of sels) {
      for (const e of document.querySelectorAll(s)) {
        const b = e.getBoundingClientRect();
        if (!b.width || !b.height) continue;
        x0 = Math.min(x0, b.left);
        y0 = Math.min(y0, b.top);
        x1 = Math.max(x1, b.right);
        y1 = Math.max(y1, b.bottom);
      }
    }
    return x0 === Infinity ? null : { x0, y0, x1, y1 };
  }, sels);
  if (!r) throw new Error(`${name}: nothing matches ${sels.join(", ")}`);
  await clipShot(page, name, r.x0 - pad, r.y0 - pad, r.x1 - r.x0 + 2 * pad, r.y1 - r.y0 + 2 * pad);
}

/** Where plot (x, y) is on the page, or null off screen. */
const screenOf = (page, x, y) => page.evaluate(([x, y]) => window.ffh.mapView.screenOf(x, y), [x, y]);

/** Centres the map on (x, y) and waits for it to be drawn. */
async function centre(page, x, y) {
  for (let i = 0; i < 2; i++) {
    await page.evaluate(([x, y]) => window.ffh.mapView.centerOn(x, y, { animate: false }), [x, y]);
    await sleep(SETTLE);
  }
}

/** Ends the turn (past the end-turn checks) and waits for the next one. */
async function endTurn(page) {
  const turn = await page.evaluate(() => window.ffh.S.view.turn);
  await page.evaluate(() => document.getElementById("end-turn").click());
  await sleep(800);
  const force = '.modal[data-tag="gate"] button[data-value="force"]';
  if (await page.evaluate((s) => !!document.querySelector(s), force)) await page.evaluate((s) => document.querySelector(s).click(), force);
  await until(() => page.evaluate((t) => window.ffh.S.view?.turn > t && window.ffh.S.status?.phase === "human", turn), "the next turn", 120000, 250);
  await sleep(1500);
  for (let i = 0; i < 6 && (await page.evaluate(() => !!document.querySelector(".modal"))); i++) {
    await page.keyboard.press("Escape");
    await sleep(300);
  }
  await dropToasts(page);
}

// ---- `stage works`: the map's tags, the tooltip, the city screen, the plot panel, the log ----
async function shotsWorks(browser, bin, saves) {
  await onStage(browser, bin, saves, "works", async (page, st) => {
    console.log(`works-shots: WebGL renderer: ${await webglRenderer(page)}`);
    const a = st.capital_site;
    const b = st.road_site;
    const sites = await page.evaluate(() => window.ffh.S.view.work_sites ?? []);
    if (sites.length < 2) throw new Error(`the view lists ${sites.length} work sites, 2 expected`);
    const mid = [Math.round((a.x + b.x) / 2), Math.round((a.y + b.y) / 2)];

    if (want("map")) {
      await centre(page, mid[0], mid[1]);
      const pa = await screenOf(page, a.x, a.y);
      const pb = await screenOf(page, b.x, b.y);
      if (!pa || !pb) throw new Error("a work site is off screen");
      // Both tags, the pointer away.
      await page.mouse.move(VIEW.width - 5, 5);
      await sleep(Math.min(SETTLE, 1500));
      const cx = (pa.x + pb.x) / 2;
      const cy = (pa.y + pb.y) / 2;
      await clipShot(page, "works-map.png", cx - 230, cy - 170, 460, 340);
      // The pointer on the capital's site: its plot tooltip, whole, with the tag.
      await page.mouse.move(pa.x, pa.y);
      await until(() => page.evaluate(() => /Work crews of /.test(document.querySelector(".tooltip:not([hidden])")?.textContent ?? "")), "the work site's tooltip", 120000, 500);
      await sleep(Math.min(SETTLE, 4000));
      const t = await page.evaluate(() => {
        const r = document.querySelector(".tooltip:not([hidden])").getBoundingClientRect();
        return { x0: r.left, y0: r.top, x1: r.right, y1: r.bottom };
      });
      const x0 = Math.min(t.x0, pa.x - 70) - 8;
      const y0 = Math.min(t.y0, pa.y - 60) - 8;
      await clipShot(page, "works-map-tooltip.png", x0, y0, Math.max(t.x1, pa.x + 70) + 8 - x0, Math.max(t.y1, pa.y + 40) + 8 - y0);
      await page.mouse.move(VIEW.width - 5, 5);
      await sleep(300);
    }

    if (want("plot")) {
      // A click on the road's plot (no unit stands there): the plot panel.
      await centre(page, mid[0], mid[1]);
      const pb = await screenOf(page, b.x, b.y);
      await page.mouse.click(pb.x, pb.y);
      await until(() => page.evaluate(() => /^Plot/.test(document.querySelector("#unit-panel h3")?.textContent ?? "")), "the plot panel", 60000, 250);
      await until(() => page.evaluate(() => !!document.querySelector("#unit-panel table.kv")), "the plot panel's rows", 60000, 250);
      await sleep(500);
      const head = await page.evaluate(() => document.querySelector("#unit-panel .panel-head")?.textContent ?? "");
      if (/\(\s*\d+\s*,\s*\d+\s*\)/.test(head)) throw new Error(`the plot panel's heading shows coordinates: ${head}`);
      await crop(page, ["#unit-panel .panel-head", "#unit-panel table.kv"], "works-plot-panel.png");
      await page.keyboard.press("Escape");
      await sleep(300);
    }

    if (want("city")) {
      await page.evaluate((id) => window.ffh.emit("open-city", id), st.capital);
      await until(() => page.evaluate(() => !!document.querySelector("#city-crews")), "the city screen's crews row", 30000);
      await page.evaluate(() => document.querySelector("#city-crews").scrollIntoView({ block: "center" }));
      await sleep(SETTLE);
      const text = await page.evaluate(() => document.querySelector("#city-crews").textContent);
      if (/\(\s*\d+\s*,\s*\d+\s*\)/.test(text)) throw new Error(`the crews row shows coordinates: ${text}`);
      // The row with the section it stands in.
      await page.evaluate(() => document.querySelector("#city-crews").closest(".section")?.setAttribute("data-shot", "crews"));
      await crop(page, ['.section[data-shot="crews"]', "#city-crews"], "works-city-row.png");
      // The city's plots under the screen: its work site's tag.
      const pa = await screenOf(page, a.x, a.y);
      if (pa) await clipShot(page, "works-city-overlay.png", pa.x - 230, pa.y - 170, 460, 340);
      else console.log("works-city-overlay.png: SKIPPED (the work site is behind the screen)");
      await page.keyboard.press("Escape");
      await until(() => page.evaluate(() => !document.querySelector("#city-crews")), "the city screen closed", 10000);
    }

    if (want("log")) {
      // Turns until a build is finished: its line in the messages.
      // (The capital's build, named by its resource: "Thariss: Mine on Copper finished.")
      const done = () => page.evaluate(() => (window.ffh.S.messages ?? []).some((m) => / on .* finished\.$/.test(m.text)));
      for (let i = 0; i < 8 && !(await done()); i++) await endTurn(page);
      if (!(await done())) throw new Error("the capital's build was not finished in 8 turns");
      await page.evaluate(() => document.querySelector('#bottom-tabs button[data-tab="messages"]').click());
      await until(() => page.evaluate(() => [...document.querySelectorAll("#bottom-body li")].some((li) => / finished\./.test(li.textContent))), "the finished line in the messages", 20000);
      const lines = await page.evaluate(() => {
        const lis = [...document.querySelectorAll("#bottom-body li")].filter((li) => / finished\./.test(li.textContent));
        for (const li of lis) li.setAttribute("data-shot", "finished");
        lis[0].scrollIntoView({ block: "center" });
        return lis.map((li) => li.textContent);
      });
      for (const l of lines) if (/\(\s*\d+\s*,\s*\d+\s*\)/.test(l)) throw new Error(`a message shows coordinates: ${l}`);
      await sleep(Math.min(SETTLE, 3000));
      await crop(page, ['#bottom-body li[data-shot="finished"]'], "works-log.png", 14);
    }
  });
}

// ---- `stage armies`: an army's place in words ----
async function shotsArmies(browser, bin, saves) {
  await onStage(browser, bin, saves, "armies", async (page, st) => {
    // (Not awaited: the call answers when the screen is closed.)
    await page.evaluate(() => void window.ffh.openScreen("armies"));
    const card = `.army-card[data-army="${st.army}"]`;
    await until(() => page.evaluate((s) => !!document.querySelector(s), card), "the Armies screen's army", 30000);
    await sleep(Math.min(SETTLE, 3000));
    const text = await page.evaluate((s) => document.querySelector(s).textContent, card);
    if (/\(\s*\d+\s*,\s*\d+\s*\)/.test(text)) throw new Error(`the army's card shows coordinates: ${text}`);
    // The title's left part (the name, the units, the place): narrow enough for a phone.
    const r = await page.evaluate((s) => {
      const b = document.querySelector(`${s} .army-title`).getBoundingClientRect();
      return { x: b.left, y: b.top, h: b.height };
    }, card);
    await clipShot(page, "works-armies.png", r.x - 12, r.y - 12, 500, r.h + 24);
  });
}

async function main() {
  const bin = findBin(args.bin);
  const pw = await loadPlaywright();
  if (!pw) return skipped("works-shots", "no playwright package");
  fs.mkdirSync(OUT, { recursive: true });
  const saves = tempDir("works-shots");
  const browser = await pw.chromium.launch(chromiumLaunch(!!args.gpu));
  try {
    if (want("map") || want("city") || want("plot") || want("log")) await shotsWorks(browser, bin, saves);
    if (want("armies")) await shotsArmies(browser, bin, saves);
  } finally {
    await browser.close();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  console.log(`works-shots: written to ${path.relative(process.cwd(), OUT) || OUT}`);
  return 0;
}

main().then(
  (code) => process.exit(code ?? 0),
  (e) => {
    console.error(`works-shots: FAILED: ${e.stack ?? e}`);
    process.exit(1);
  },
);
