#!/usr/bin/env node
// Screenshots of the achievements (docs/HUMAN.md, "Achievements"; CLAUDE.md, "Show UI changes in a
// screenshot"), crops at deviceScaleFactor 2 on the HD-2D map in software: a new game whose first
// city is founded.
//
//   node tools/achievements-shots.mjs --bin <built>/ffh-play --out DIR
//
// - popup.png: the popup of the first city; popup-flavor.png: one with a flavor line;
//   popup-many.png: that of several at once.
// - screen.png, screen-off.png: the screen, then in a game a debug tool was used in.
// - menu.png: the top bar's buttons; phone.png: the screen and popup on a phone; title.png.

import path from "node:path";
import fs from "node:fs";
import { createRequire } from "node:module";
import { ROOT, parseArgs, tempDir, startServer, until, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value" });
const OUT = path.resolve(args.out ?? path.join(ROOT, "docs", "shots", "achievements"));
const { chromium } = createRequire(import.meta.url)("playwright");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function crop(page, sel, name, pad = 10) {
  const b = await page.locator(sel).first().boundingBox();
  const v = page.viewportSize();
  const x = Math.max(0, b.x - pad), y = Math.max(0, b.y - pad);
  await page.screenshot({ path: path.join(OUT, name), clip: { x, y, width: Math.min(b.width + 2 * pad, v.width - x), height: Math.min(b.height + 2 * pad, v.height - y) }, timeout: 120000 });
  console.log(name);
}

const ready = (page) => until(() => page.evaluate(() => !!(window.ffh?.ready && window.ffh.S.view && window.ffh.S.map && window.ffh.S.status?.phase === "human")), "the game", 120000, 250);

fs.mkdirSync(OUT, { recursive: true });
const server = await startServer({ bin: path.resolve(args.bin), saves: tempDir("ffh-achievements-"), extra: ["--assets", path.join(ROOT, "crates/ffh-play/assets")] });
const browser = await chromium.launch(chromiumLaunch(false));
try {
  const url = `${server.url}/?force3d=1`;
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 });
  const page = await context.newPage();
  page.on("pageerror", (e) => console.error(`page error: ${e.message}`));
  page.on("console", (m) => m.type() === "error" && console.error(`console: ${m.text()}`));
  // Software drawing is slower than a popup's 7 s: hold each until it is clicked.
  await page.addInitScript(() => {
    const real = window.setTimeout;
    window.setTimeout = (f, ms, ...a) => real(f, ms === 7000 ? 600000 : ms, ...a);
  });
  await page.goto(url);
  await until(() => page.evaluate(() => !!document.querySelector("#title-achievements")), "the title menu", 60000);
  await page.evaluate(async () => {
    const api = await import("./app/api.js");
    await api.session("new", { setup: { seed: 7, opponents: 2, world: "WORLDSIZE_DUEL" } });
  });
  await ready(page);
  await sleep(4000);
  // Found the city where the settler stands.
  await page.evaluate(async () => {
    const { S } = window.ffh;
    const api = await import("./app/api.js");
    const { tname, tidx } = await import("./app/state.js");
    const u = S.view.units.find((x) => x.owner === S.view.me.player && tname("UnitType", x.type) === "UNIT_SETTLER");
    const { run } = await import("./app/commands.js");
    await run({ c: "mission", units: [u.id], mission: tidx("MissionType", "MISSION_FOUND"), data1: -1, data2: -1 });
  });
  await page.waitForSelector(".ach-popup", { timeout: 60000 });
  await sleep(700);
  await crop(page, ".ach-popup", "popup.png", 60);
  await page.evaluate(() => document.querySelector(".ach-popup").click());
  await page.waitForSelector(".modal.achievements");
  await until(() => page.evaluate(() => !document.querySelector(".ach-popup")), "the popup gone");
  await page.evaluate(() => document.querySelector(".modal.achievements .close").click());
  // A profile further on, and several at once.
  await page.evaluate(() => {
    const at = Date.now() - 86400000;
    localStorage.setItem("ffh.achievements", JSON.stringify({ v: 1, earned: { first_city: at, capture_city: at, hero_lost: at, cities_5: at, win: at, win_prince: at } }));
  });
  await sleep(500);
  await page.evaluate(() => document.getElementById("btn-achievements").click());
  await sleep(500);
  await crop(page, ".modal.achievements", "screen.png");
  await page.keyboard.press("Escape");
  const earn = (some) => page.evaluate(async (some) => {
    const { achievementsChanged } = await import("./app/achievements.js");
    const { S } = window.ffh;
    const list = S.data.achievements;
    const real = S.view.achievements;
    S.view.achievements = list.map((a, i) => (some.includes(a.id) ? a.goal : real[i]));
    achievementsChanged();
    S.view.achievements = real;
  }, some);
  await earn(["stronghold"]);
  await page.waitForSelector(".ach-popup:not(.leaving)");
  await sleep(700);
  await crop(page, ".ach-popup", "popup-flavor.png", 60);
  await page.evaluate(() => document.querySelector(".ach-popup").click());
  await until(() => page.evaluate(() => !document.querySelector(".ach-popup")), "the popup gone");
  await page.keyboard.press("Escape");
  await earn(["wonder", "vassal", "holy_city", "baboon", "routes_3"]);
  await page.waitForSelector(".ach-popup:not(.leaving)");
  await sleep(700);
  await crop(page, ".ach-popup", "popup-many.png", 60);
  // The dialogs the first city opened (research, its build) cover the bar.
  const clear = () => page.evaluate(async () => (await import("./app/modals.js")).closeAll());
  for (let i = 0; i < 4; i++) (await clear(), await sleep(400));
  await crop(page, "#menu", "menu.png", 6);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.evaluate(() => document.getElementById("btn-achievements").click());
  await sleep(1200);
  await page.screenshot({ path: path.join(OUT, "phone.png"), timeout: 120000 });
  await page.keyboard.press("Escape");
  await page.setViewportSize({ width: 1280, height: 800 });
  // A debug tool ends the game's achievements.
  await page.evaluate(async () => (await import("./app/tools.js")).setReveal(true));
  await until(() => page.evaluate(() => window.ffh.S.view.achievements === null), "achievements off", 30000);
  await page.evaluate(() => document.getElementById("btn-achievements").click());
  await sleep(500);
  await crop(page, ".ach-total, .ach-off", "screen-off.png", 40);
  await clear();
  await page.evaluate(() => document.getElementById("ach-popups").replaceChildren());
  await page.evaluate(() => document.getElementById("btn-title").click());
  await sleep(1500);
  await crop(page, ".title-menu", "title.png");
} finally {
  await browser.close();
  await server.stop();
}
