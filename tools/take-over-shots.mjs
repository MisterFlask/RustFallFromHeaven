#!/usr/bin/env node
// Screenshots of the offers to play another civilization (docs/PORTING.md, "Taking over a civilization"):
// crops at deviceScaleFactor 2 over the HD-2D map (`?renderer=hd2d&force3d=1`), on the stages `offer-seal`
// and `offer-contract` (crates/ffh-play/src/stage/take_over.rs).
//
//   node tools/take-over-shots.mjs --bin <built>/ffh-play [--out docs/shots/take-over] [--gpu]
//
//   corrupt-seal.png    the Corrupt seal order's tooltip; offer-seal.png the offer after it
//   corrupted-trait.png the traits of the civilization taken over
//   prophecy.png, prophecy-trait.png: Prophesied Heroes (docs/ARMAGEDDON_EVENTS.md), on the
//                       stage `prophecy`: the Restore seal order, and the trait
//   contract.png        the Contract's tooltip; offer-contract.png the offer when it is complete

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, stage, until, skipped, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", gpu: "flag" });
const OUT = path.resolve(args.out ?? path.join(ROOT, "docs", "shots", "take-over"));
const ASSETS = path.join(ROOT, "crates", "ffh-play", "assets");
const VIEW = { width: 1280, height: 800 };
const TIP = ".tooltip:not([hidden])";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function loadPlaywright() {
  try {
    return await import("playwright");
  } catch {
    /* not installed locally */
  }
  const require = createRequire(import.meta.url);
  for (const r of (process.env.NODE_PATH ?? "").split(path.delimiter).filter(Boolean)) {
    try {
      return require(require.resolve("playwright", { paths: [r] }));
    } catch {
      /* next */
    }
  }
  return null;
}

/** A crop around what `sels` match, and its text. */
async function crop(page, sels, name) {
  const r = await page.evaluate((sels) => {
    const bs = sels.flatMap((s) => [...document.querySelectorAll(s)]).filter((e) => !e.hidden).map((e) => e.getBoundingClientRect()).filter((b) => b.width && b.height);
    return { x0: Math.min(...bs.map((b) => b.left)), y0: Math.min(...bs.map((b) => b.top)), x1: Math.max(...bs.map((b) => b.right)), y1: Math.max(...bs.map((b) => b.bottom)) };
  }, sels);
  const [x, y] = [Math.max(0, Math.floor(r.x0 - 8)), Math.max(0, Math.floor(r.y0 - 8))];
  const clip = { x, y, width: Math.min(VIEW.width, Math.ceil(r.x1 + 8)) - x, height: Math.min(VIEW.height, Math.ceil(r.y1 + 8)) - y };
  await page.screenshot({ path: path.join(OUT, name), clip, timeout: 300000 });
  console.log(`== ${name}\n${await page.evaluate((s) => document.querySelector(s)?.innerText, sels.at(-1))}`);
}

async function onStage(browser, bin, saves, kind, f) {
  const st = await stage(bin, kind, path.join(saves, kind));
  const server = await startServer({ bin, saves, extra: ["--load", st.save, "--assets", ASSETS] });
  const page = await browser.newPage({ viewport: VIEW, deviceScaleFactor: 2 });
  try {
    page.on("pageerror", (e) => console.error(`page error: ${e.message}`));
    await page.addInitScript(() => localStorage.setItem("ffh.music", JSON.stringify({ on: false })));
    await page.goto(`${server.url}/?renderer=hd2d&force3d=1`);
    await until(() => page.evaluate(() => !!(window.ffh?.ready && window.ffh.S.view && window.ffh.S.map && window.ffh.S.status?.phase === "human")), "the staged game", 240000, 250);
    await sleep(3000);
    for (let i = 0; i < 6; i++) {
      await page.keyboard.press("Escape");
      await sleep(250);
    }
    await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
    await f(page, st);
  } catch (e) {
    await page.screenshot({ path: path.join(OUT, `failed-${kind}.png`) }).catch(() => {});
    throw e;
  } finally {
    await page.close();
    await server.stop();
  }
}

/** Waits for the offer, past whatever dialogs come before it, and takes its picture. */
async function offer(page, name) {
  const at = () => page.evaluate(() => [...document.querySelectorAll(".modal")].some((m) => /instead/i.test(m.innerText) && /land combat|technolog/i.test(m.innerText)));
  const end = Date.now() + 60000;
  while (!(await at())) {
    if (Date.now() > end) throw new Error(`${name}: no offer`);
    await page.keyboard.press("Escape");
    await sleep(300);
    // (Corrupting takes some turns.)
    await page.evaluate(async () => void (window.ffh.S.status?.phase === "human" && (await import("/app/commands.js")).run({ c: "end_turn", force: true }, { quiet: true })));
    await sleep(1200);
  }
  await sleep(800);
  await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
  await page.mouse.move(5, 755);
  // (Alone: no achievement or tooltip over it, nor a dialog under it.)
  const style = await page.addStyleTag({ content: ".tooltip { visibility: hidden !important; } .ach-popup { display: none !important; }" });
  await sleep(300);
  await crop(page, [".modal.decision"], name);
  await style.evaluate((e) => e.remove());
}

async function main() {
  const bin = findBin(args.bin);
  const pw = await loadPlaywright();
  if (!pw) return skipped("take-over-shots", "no playwright package");
  fs.mkdirSync(OUT, { recursive: true });
  const saves = tempDir("take-over-shots");
  const browser = await pw.chromium.launch(chromiumLaunch(!!args.gpu));
  try {
    const jobs = [onStage(browser, bin, saves, "offer-seal", async (page, st) => {
      await page.evaluate((id) => window.ffh.units.select([id], { center: true }), st.champion);
      const order = '#unit-panel button.action[data-kind="doom"][data-type="defile"]';
      await page.waitForSelector(order, { timeout: 60000 });
      await sleep(1500);
      await page.hover(order);
      await page.waitForSelector(TIP, { timeout: 30000 });
      await sleep(700);
      await crop(page, [".tip-side", TIP], "corrupt-seal.png");
      await page.click(order);
      await offer(page, "offer-seal.png");
      await page.locator('.modal.decision [data-option="0"]').click();
      await sleep(3000);
      for (let i = 0; i < 5; i++) {
        await page.keyboard.press("Escape");
        await sleep(300);
      }
      await page.evaluate(async () => void (await import("/app/diplo.js")).openDiplomacy());
      await page.hover(".my-traits");
      await page.waitForSelector(TIP, { timeout: 30000 });
      await sleep(700);
      await crop(page, [".my-traits", ".tip-side", TIP], "corrupted-trait.png");
    }), onStage(browser, bin, saves, "prophecy", async (page, st) => {
      await page.evaluate((id) => window.ffh.units.select([id], { center: true }), st.champion);
      const order = '#unit-panel button.action[data-kind="doom"][data-type="cleanse"]';
      await page.waitForSelector(order, { timeout: 60000 });
      await sleep(1500);
      await page.hover(order);
      await page.waitForSelector(TIP, { timeout: 30000 });
      await sleep(700);
      await crop(page, [".tip-side .reminder", TIP], "prophecy.png");
      await page.mouse.move(5, 755);
      await page.evaluate(async () => void (await import("/app/diplo.js")).openDiplomacy());
      await page.hover(".my-traits");
      await page.waitForSelector(TIP, { timeout: 30000 });
      await sleep(700);
      await crop(page, [".my-traits", ".tip-side", TIP], "prophecy-trait.png");
    }), onStage(browser, bin, saves, "offer-contract", async (page, st) => {
      await page.evaluate(async (c) => void (await import("/app/city.js")).openCity(c), st.city);
      await sleep(2500);
      // (A narrow city screen has tabs.)
      const tab = page.getByRole("button", { name: "Production", exact: true }).first();
      if (await tab.isVisible()) await tab.click();
      await sleep(800);
      const row = page.getByText("Hyborem's Contract").filter({ visible: true }).last();
      await row.hover();
      await page.waitForSelector(TIP, { timeout: 30000 });
      await sleep(700);
      await crop(page, [TIP], "contract.png");
      await page.mouse.move(5, 755);
      await page.keyboard.press("Escape");
      await sleep(500);
      await offer(page, "offer-contract.png");
    })];
    for (const r of await Promise.allSettled(jobs)) if (r.reason) throw r.reason;
  } finally {
    await browser.close();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  return 0;
}

main().then(
  (code) => process.exit(code ?? 0),
  (e) => {
    console.error(`take-over-shots: FAILED: ${e.stack ?? e}`);
    process.exit(1);
  },
);
