#!/usr/bin/env node
// Screenshots of the Form a Dominion picker (docs/VASSALS.md, section 4; docs/HUMAN.md, "Vassals";
// CLAUDE.md, "Show UI changes in a screenshot"): phone-readable crops at deviceScaleFactor 2 on the
// HD-2D map (`?renderer=hd2d&force3d=1`; SwiftShader here unless --gpu).
//
//   node tools/vassals-shots.mjs --bin <built>/ffh-play [--out docs/shots/vassals]
//                                [--assets crates/ffh-play/assets] [--gpu]
//
// On `stage vassals` (the human with five cities), opened from the Cities list's Form a Dominion…:
// vassal-too-few.png (two cities chosen: the limit, the refusal in red, the button disabled),
// vassal-enough.png (three chosen: the count, the ruler, the effect, the button enabled) and
// vassal-confirm.png (the question asked before it is done); then formed, vassal-deal-row.png
// (Foreign affairs: the new civilization, `your vassal`, its deal `A vassal agreement is permanent.`).

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, stage, until, skipped, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", assets: "value", gpu: "flag", "control-only": "flag" });
const OUT = path.resolve(args.out ?? path.join(ROOT, "docs", "shots", "vassals"));
const ASSETS = path.resolve(args.assets ?? path.join(ROOT, "crates", "ffh-play", "assets"));
const VIEW = { width: 1100, height: 880 };

async function loadPlaywright() {
  try {
    return await import("playwright");
  } catch {
    /* not installed locally */
  }
  const require = createRequire(import.meta.url);
  if (process.env.PLAYWRIGHT_PACKAGE) {
    try {
      return require(process.env.PLAYWRIGHT_PACKAGE);
    } catch {
      /* next */
    }
  }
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

/** A crop of the element `sel` matches (with `pad` CSS px). */
async function crop(page, sel, name, { pad = 6 } = {}) {
  await page.evaluate(() => document.fonts.ready);
  const r = await page.evaluate((sel) => {
    const e = [...document.querySelectorAll(sel)].pop();
    if (!e) return null;
    const b = e.getBoundingClientRect();
    return { x0: b.left, y0: b.top, x1: b.right, y1: b.bottom, w: innerWidth, h: innerHeight };
  }, sel);
  if (!r) throw new Error(`${name}: nothing matches ${sel}`);
  const x = Math.max(0, Math.floor(r.x0 - pad));
  const y = Math.max(0, Math.floor(r.y0 - pad));
  const w = Math.min(Math.ceil(r.x1 + pad) - x, r.w - x);
  const h = Math.min(Math.ceil(r.y1 + pad) - y, r.h - y);
  const { data } = await page._cdp.send("Page.captureScreenshot", {
    format: "png",
    clip: { x, y, width: w, height: h, scale: 1 },
  });
  fs.writeFileSync(path.join(OUT, name), Buffer.from(data, "base64"));
  console.log(`${name}: ${w} x ${h} CSS px`);
}

/** Ticks the picker's checkbox of city `id` and waits for the query's answer to be drawn. */
async function tick(page, id, chosenLine) {
  await page.click(`.modal[data-tag="form-vassal"] label.vassal-city[data-city="${id}"] input`);
  await until(() => page.evaluate((t) => document.querySelector('.modal[data-tag="form-vassal"] .vassal-chosen')?.textContent === t, chosenLine), `the line ${chosenLine}`, 20000);
  await sleep(300);
}

async function openStagedPage(browser, server) {
  const page = await browser.newPage({ viewport: VIEW, deviceScaleFactor: 2 });
  page._cdp = await page.context().newCDPSession(page);
  page.on("pageerror", (e) => console.error(`page error: ${e.message}`));
  page.on("console", (m) => m.type() === "error" && console.error(`console: ${m.text()}`));
  page.on("dialog", (dlg) => (console.error(`dialog: ${dlg.message()}`), dlg.dismiss()));
  // Music off: a click is a user gesture that starts it, and headless Chrome's failing audio
  // device then stalls the page. Under SwiftShader, pause rAF once the initial HD-2D map has
  // painted so software WebGL doesn't saturate the compositor during modal crops.
  await page.addInitScript((useGpu) => {
    localStorage.setItem("ffh.music", JSON.stringify({ on: false }));
    if (!useGpu) {
      const orig = window.requestAnimationFrame.bind(window);
      const q = [];
      window.__pauseRAF = false;
      window.__resumeRAF = () => {
        window.__pauseRAF = false;
        while (q.length) orig(q.shift());
      };
      window.requestAnimationFrame = (cb) => {
        if (window.__pauseRAF) {
          q.push(cb);
          return 0;
        }
        return orig(cb);
      };
    }
  }, !!args.gpu);
  await page.goto(`${server.url}/?renderer=hd2d&force3d=1`);
  await until(() => page.evaluate(() => !!(window.ffh?.ready && window.ffh.S.view && window.ffh.S.map && window.ffh.S.status?.phase === "human")), "the staged game", 240000, 250);
  await sleep(args.gpu ? 2500 : 8000);
  if (!args.gpu) await page.evaluate(() => { window.__pauseRAF = true; });
  for (let i = 0; i < 6; i++) {
    await page.keyboard.press("Escape");
    await sleep(200);
  }
  await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
  await page.addStyleTag({ content: ".ach-popup, #ach-popups { display: none !important; }" });
  return page;
}

async function main() {
  const bin = findBin(args.bin);
  const pw = await loadPlaywright();
  if (!pw) return skipped("vassals-shots", "no playwright package");
  fs.mkdirSync(OUT, { recursive: true });
  const saves = tempDir("vassals-shots");
  const browser = await pw.chromium.launch(chromiumLaunch(!!args.gpu));
  try {
    if (!args["control-only"]) {
      const st = await stage(bin, "vassals", path.join(saves, "staged-vassals"));
      const server = await startServer({ bin, saves, extra: ["--load", st.save, "--assets", ASSETS] });
      try {
        const page = await openStagedPage(browser, server);
        await page.evaluate(() => void window.ffh.openScreen("cities"));
        await until(() => page.evaluate(() => [...document.querySelectorAll('.modal[data-tag="cities"] button')].some((b) => b.textContent === "Form a Dominion…")), "the Cities list's button", 20000);
        await page.evaluate(() => [...document.querySelectorAll('.modal[data-tag="cities"] button')].find((b) => b.textContent === "Form a Dominion…").click());
        await until(() => page.evaluate(() => !!document.querySelector('.modal[data-tag="form-vassal"] .vassal-chosen')), "the picker", 20000);
        const others = st.cities.filter((c) => c !== st.capital);
        await tick(page, others[0], "Cities chosen: 1. Needs at least 3.");
        await tick(page, others[1], "Cities chosen: 2. Needs at least 3.");
        await crop(page, '.modal[data-tag="form-vassal"]', "vassal-too-few.png");
        await tick(page, others[2], "Cities chosen: 3.");
        await crop(page, '.modal[data-tag="form-vassal"]', "vassal-enough.png");
        await page.evaluate(() => document.querySelector('.modal[data-tag="form-vassal"] .modal-buttons button.primary').click());
        await until(() => page.evaluate(() => !!document.querySelector('.modal[data-tag="form-vassal-confirm"]')), "the confirmation", 20000);
        await sleep(300);
        await crop(page, '.modal[data-tag="form-vassal-confirm"]', "vassal-confirm.png");
        // Formed: Foreign affairs lists the new civilization as your vassal, its deal permanent.
        await page.click('.modal[data-tag="form-vassal-confirm"] .modal-buttons button.primary');
        await until(() => page.evaluate(() => !document.querySelector('.modal[data-tag="form-vassal"]')), "the picker closed", 30000);
        // The new leader greets you (first contact): close it.
        await sleep(3000);
        for (let i = 0; i < 4; i++) {
          await page.keyboard.press("Escape");
          await sleep(300);
        }
        await page.evaluate(() => void window.ffh.openScreen("diplomacy"));
        await until(() => page.evaluate(() => !!document.querySelector('.modal[data-tag="diplomacy"] [data-permanent]')), "the permanent deal's row", 30000);
        await sleep(500);
        await page.evaluate(() => document.querySelector('.modal[data-tag="diplomacy"] [data-permanent]').closest("tr").scrollIntoView({ block: "center" }));
        await sleep(300);
        await crop(page, '.modal[data-tag="diplomacy"] tr:has([data-permanent])', "vassal-deal-row.png");
        await page.close();
      } finally {
        await server.stop();
      }
    }

    // Section 6: Vassals control screen, Finance tribute, Foreign Affairs diplomatic blob, map pin.
    {
      const st = await stage(bin, "vassals-control", path.join(saves, "staged-vassals-control"));
      const server = await startServer({ bin, saves, extra: ["--load", st.save, "--assets", ASSETS] });
      try {
        const page = await openStagedPage(browser, server);
        // 1. Vassals screen (F8)
        await page.evaluate(() => void window.ffh.openScreen("vassals"));
        await until(() => page.evaluate(() => document.querySelectorAll('.modal[data-tag="vassals"] .vassal-card').length === 3), "three vassal cards", 20000);
        await sleep(500);
        await crop(page, '.modal[data-tag="vassals"]', "vassals-screen.png");
        await page.evaluate((v) => document.querySelector(`.vassal-card[data-vassal="${v}"]`).scrollIntoView({ block: "end" }), st.vassals[2]);
        await sleep(300);
        await crop(page, `.vassal-card[data-vassal="${st.vassals[2]}"]`, "vassals-dominion.png");
        await page.keyboard.press("Escape");
        await sleep(300);

        // 2. Finance screen showing vassal tribute income line
        await page.evaluate(() => void window.ffh.openScreen("finance"));
        await until(() => page.evaluate(() => !!document.querySelector('.modal[data-tag="finance"]')), "finance screen", 20000);
        await sleep(400);
        await crop(page, '.modal[data-tag="finance"]', "vassals-finance.png");
        await page.keyboard.press("Escape");
        await sleep(300);

        // 3. Foreign Affairs showing rival vassal diplomatic blob ("vassal of X" / "via X")
        await page.evaluate(() => void window.ffh.openScreen("diplomacy"));
        await until(() => page.evaluate(() => !!document.querySelector('.modal[data-tag="diplomacy"] table.diplo')), "diplomacy table", 20000);
        await sleep(300);
        await page.evaluate((rv) => {
          document.querySelector(`.modal[data-tag="diplomacy"] tr[data-player="${rv}"]`)?.scrollIntoView({ block: "end" });
        }, st.rival_vassal);
        await sleep(300);
        await crop(page, '.modal[data-tag="diplomacy"]', "vassals-diplo-blob.png");
        await page.keyboard.press("Escape");
        await sleep(300);

        // 4. Map tile panel on rival city showing direct-on-map Vassals waypoint quick pin buttons
        await page.evaluate(({ x, y }) => {
          window.ffh.units.clearSelection();
          window.ffh.units.click(x, y, {});
        }, { x: st.rival_x, y: st.rival_y });
        await until(() => page.evaluate(() => !!document.querySelector("#unit-panel .plot-vassal-pin")), "plot vassal waypoint pin", 20000);
        await sleep(400);
        await crop(page, "#unit-panel", "vassals-map-pin.png");
        await page.close();
      } finally {
        await server.stop();
      }
    }
  } finally {
    await browser.close();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  console.log(`vassals-shots: written to ${path.relative(process.cwd(), OUT) || OUT}`);
  return 0;
}

main().then(
  (code) => process.exit(code ?? 0),
  (e) => {
    console.error(`vassals-shots: FAILED: ${e.stack ?? e}`);
    process.exit(1);
  },
);
