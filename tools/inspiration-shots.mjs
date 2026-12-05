#!/usr/bin/env node
// Screenshots of Inspiration as the player sees it (docs/PORTING.md, "Inspiration"; CLAUDE.md,
// "Show UI changes in a screenshot"): phone-readable crops at deviceScaleFactor 2 on the HD-2D map
// (`?renderer=hd2d&force3d=1`), on `stage inspiration` (a duel whose human has drawn its Inspired
// techs).
//
//   node tools/inspiration-shots.mjs --bin <built>/ffh-play [--out docs/shots/inspiration]
//                                    [--assets crates/ffh-play/assets]
//
// - topbar.png: the top bar's Inspired stat with its tooltip.
// - tree-line.png: the tech tree's head: the Inspiration line and the legend.
// - tree-reminder.png: the line's "Inspired" pointed at: the keyword's reminder.
// - tree-target.png: an Inspired tech in the tree with the techs on its way.
// - sidebar-target.png / sidebar-chain.png: the details sidebar of an Inspired tech and of a tech
//   on the way to one.

import path from "node:path";
import fs from "node:fs";
import { createRequire } from "node:module";
import { ROOT, parseArgs, tempDir, startServer, stage, until, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", assets: "value" });
const OUT = path.resolve(args.out ?? path.join(ROOT, "docs", "shots", "inspiration"));
const ASSETS = path.resolve(args.assets ?? path.join(ROOT, "crates", "ffh-play", "assets"));
const VIEW = { width: 1280, height: 860 };
const TIP = [".tooltip:not([hidden])", ".tip-side:not([hidden])"];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function loadPlaywright() {
  try {
    return await import("playwright");
  } catch {}
  const require = createRequire(import.meta.url);
  for (const r of (process.env.NODE_PATH ?? "").split(path.delimiter).filter(Boolean)) {
    try {
      return require(require.resolve("playwright", { paths: [r] }));
    } catch {}
  }
  return null;
}

async function crop(page, sels, name, { pad = 8, maxW = 900 } = {}) {
  const r = await page.evaluate((sels) => {
    let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
    for (const s of sels) {
      for (const e of document.querySelectorAll(s)) {
        if (e.hidden) continue;
        const b = e.getBoundingClientRect();
        if (!b.width || !b.height) continue;
        (x0 = Math.min(x0, b.left)), (y0 = Math.min(y0, b.top)), (x1 = Math.max(x1, b.right)), (y1 = Math.max(y1, b.bottom));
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

async function hover(page, sel) {
  await page.evaluate((sel) => {
    const e = document.querySelector(sel);
    const r = e.getBoundingClientRect();
    const at = { clientX: r.left + 10, clientY: r.top + r.height / 2 };
    e.dispatchEvent(new MouseEvent("mouseenter", { ...at, bubbles: false }));
    e.dispatchEvent(new MouseEvent("mouseover", { ...at, bubbles: true }));
    e.dispatchEvent(new MouseEvent("mousemove", { ...at, bubbles: true }));
  }, sel);
  await until(() => page.evaluate(() => [...document.querySelectorAll(".tooltip, .tip-side")].some((e) => !e.hidden)), `the tooltip of ${sel}`, 15000);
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

const pw = await loadPlaywright();
if (!pw) throw new Error("the playwright package was not found");
fs.mkdirSync(OUT, { recursive: true });
const saves = tempDir("ffh-inspiration-shots-");
const bin = path.resolve(args.bin);
const st = await stage(bin, "inspiration", path.join(saves, "staged-inspiration"));
console.log(`staged: ${JSON.stringify(st)}`);
const browser = await pw.chromium.launch(chromiumLaunch(true));
const server = await startServer({ bin, saves, extra: ["--load", st.save, "--assets", ASSETS] });
try {
  const page = await browser.newPage({ viewport: VIEW, deviceScaleFactor: 2 });
  page.on("pageerror", (e) => console.error(`page error: ${e.message}`));
  page.on("console", (m) => m.type() === "error" && console.error(`console: ${m.text()}`));
  await page.goto(`${server.url}/?renderer=hd2d&force3d=1`);
  await until(() => page.evaluate(() => !!(window.ffh?.ready && window.ffh.S.view && window.ffh.S.map && window.ffh.S.status?.phase === "human")), "the staged game", 240000, 250);
  await sleep(3000);
  for (let i = 0; i < 6; i++) (await page.keyboard.press("Escape"), await sleep(250));
  await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));

  // 1. The top bar's Inspired stat and its tooltip.
  await until(() => page.evaluate(() => !!document.querySelector("#inspired-button")), "the Inspired stat", 30000);
  await hover(page, "#inspired-button");
  await crop(page, ["#inspired-button", "#research-button", ...TIP], "topbar.png");
  await unhover(page, "#inspired-button");

  // 2. The tech tree: the line, the legend, the keyword's reminder.
  await page.keyboard.press("F6");
  await until(() => page.evaluate(() => document.querySelectorAll("button.tech").length > 10 && !!document.querySelector(".inspiration-line")), "the tech tree", 60000);
  await sleep(1500);
  await crop(page, [".inspiration-line", ".tree-legend"], "tree-line.png", { maxW: 1280 });
  const label = await page.evaluate(() => {
    const line = document.querySelector(".inspiration-line");
    const e = [...line.querySelectorAll("*")].find((x) => x.title || x.dataset.tip || x.getAttribute("aria-describedby")) ?? line.firstElementChild;
    e.id = "shot-inspired-label";
    return e.outerHTML.slice(0, 200);
  });
  console.log(`label: ${label}`);
  try {
    await hover(page, "#shot-inspired-label");
    await crop(page, [".inspiration-line", ...TIP], "tree-reminder.png", { maxW: 1280 });
  } catch (e) {
    console.error(`reminder: ${e.message}`);
  }
  await unhover(page, "#shot-inspired-label");

  // 3. An Inspired tech in the tree with its chain; the sidebar of each.
  const target = await page.evaluate(() => {
    const e = document.querySelector("button.tech.inspired-target");
    e.scrollIntoView({ block: "center", inline: "center" });
    return Number(e.dataset.tech);
  });
  await sleep(800);
  const chainSel = await page.evaluate((target) => {
    const t = document.querySelector(`button.tech[data-tech="${target}"]`).getBoundingClientRect();
    // The chain techs within a box's reach of the target, to frame them together.
    const near = [...document.querySelectorAll("button.tech.inspired")].filter((e) => {
      const b = e.getBoundingClientRect();
      return Math.abs(b.top - t.top) < 260 && t.left - b.left < 700 && b.left <= t.left;
    });
    near.forEach((e, i) => (e.id = `shot-chain-${i}`));
    return near.map((e) => `#${e.id}`);
  }, target);
  await page.mouse.move(4, 4);
  await crop(page, [`button.tech[data-tech="${target}"]`, ...chainSel], "tree-target.png", { pad: 16, maxW: 1100 });
  await page.click(`button.tech[data-tech="${target}"]`);
  await sleep(1200);
  await crop(page, [".ti-sidebar"], "sidebar-target.png", { maxW: 520 });
  if (chainSel.length) {
    await page.click(chainSel[0]);
    await sleep(1200);
    await crop(page, [".ti-sidebar"], "sidebar-chain.png", { maxW: 520 });
  }
} finally {
  await server.stop();
  await browser.close();
}
