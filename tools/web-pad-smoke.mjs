#!/usr/bin/env node
// The controller smoke test of the browser client (docs/HUMAN.md, "A controller on a phone"):
// starts `ffh-play serve` with a new game and drives it with an emulated standard gamepad (the
// page's `navigator.getGamepads` answers a pad the test presses). On a computer (a fine pointer)
// the pad changes nothing. On an emulated phone (touch, a coarse pointer, the isometric map): the
// pad's first press starts the controller's mode and does nothing else; B leaves nothing selected,
// and the empire's bar, the minimap and End turn show; turn 0 is played with
// presses only: RB to the settler's stack (on the map the card is folded, the plot's tooltip is
// docked and neither covers the cursor, the bar, the minimap and the layer buttons are gone, each
// unit type is named once, the prompts offer Y Orders), Y unfolds the card with the
// focus on its first order, the D-pad reaches Build City below the card's fold and A founds the
// city; the research chooser's focus starts on a tech that can be researched and the build
// prompt's on a build, A answering each; then RB selects a unit; the
// D-pad moves the map's cursor (the plot's hover: its tooltip starts with the move, the prompts offer A Go), A moves the unit
// there; Y gives the focus to the selection's card and B gives it back to the map; Back opens the
// menu with the focus on its buttons, the D-pad moves it and B closes the menu; on a plot holding
// other units of ours the prompts still offer A Go, and A sends the selection's move there
// instead of selecting them; A on a city of ours that holds units selects them, and again (the
// prompts saying A Next group, then A City) opens the city; a selection that cannot move (the
// city's guards) is offered A Select on other units of ours, and A selects them; where the path
// preview finds no path to units of ours, A selects them too; on a plot with a battle's marker the
// prompts offer RS Battle and a stick's click opens the battle; Start ends the
// turn, the end-turn check's dialog taking the focus and A on "End turn anyway" answering it; a
// finger on the screen ends the mode. It fails on any console error, page error, failed request or
// HTTP error, and saves screenshots for review.
//
//   node tools/web-pad-smoke.mjs [--bin PATH] [--out DIR] [--seed 3] [--assets DIR] [--headed]
//
// The browser: the `playwright` package and its Chromium, found as tools/web-touch-smoke.mjs finds
// them; without it the test is SKIPPED (exit 0, or 1 when $CI is set). Screenshots go to --out
// (default target/web-pad-smoke, not committed). Exit 1 on a failure, 2 on bad arguments.

import { createRequire } from "node:module";
import fs from "node:fs";
import path from "node:path";
import { ROOT, parseArgs, findBin, tempDir, startServer, until, skipped, withNoPath } from "./web-lib.mjs";

let args;
try {
  args = parseArgs(process.argv.slice(2), { bin: "v", out: "v", seed: "v", assets: "v", headed: "flag" });
  if (args.seed !== undefined && !/^\d+$/.test(args.seed)) throw new Error(`--seed needs a number, not ${args.seed}`);
} catch (e) {
  console.error(`web-pad-smoke: ${e.message}`);
  console.error("usage: node tools/web-pad-smoke.mjs [--bin PATH] [--out DIR] [--seed 3] [--assets DIR] [--headed]");
  process.exit(2);
}
const OUT = path.resolve(args.out ?? path.join(ROOT, "target", "web-pad-smoke"));
const SEED = Number(args.seed ?? 3);
const ASSETS = args.assets ? ["--assets", path.resolve(args.assets)] : [];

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

/** The emulated pad, installed before the page's scripts: `window.__pad` is the pad (standard
 *  mapping), `__padConnect()` plugs it in (the browser's `gamepadconnected`),
 *  `__padDisconnect()` unplugs it. */
function installPad() {
  const pad = {
    id: "Test controller (STANDARD GAMEPAD)",
    index: 0,
    connected: true,
    mapping: "standard",
    timestamp: 0,
    axes: [0, 0, 0, 0],
    buttons: Array.from({ length: 17 }, () => ({ pressed: false, touched: false, value: 0 })),
  };
  let plugged = false;
  window.__pad = pad;
  Navigator.prototype.getGamepads = function () {
    return plugged ? [pad, null, null, null] : [null, null, null, null];
  };
  window.__padConnect = () => {
    plugged = true;
    window.dispatchEvent(new Event("gamepadconnected"));
  };
  window.__padDisconnect = () => {
    plugged = false;
  };
}

const B = { a: 0, b: 1, x: 2, y: 3, lb: 4, rb: 5, lt: 6, rt: 7, back: 8, start: 9, ls: 10, rs: 11, up: 12, down: 13, left: 14, right: 15 };

async function run(pw, bin) {
  const problems = [];
  const saves = tempDir("pad-saves");
  const server = await startServer({ bin, saves, extra: ["--new", "--seed", String(SEED), ...ASSETS] });
  const browser = await pw.chromium.launch({ headless: !args.headed, args: ["--mute-audio"] });
  try {
    const check = (ok, what) => {
      if (!ok) throw new Error(what);
    };
    const open = async (name, opts) => {
      const ctx = await browser.newContext(opts);
      await ctx.addInitScript(installPad);
      const page = await ctx.newPage();
      page.on("console", (m) => m.type() === "error" && problems.push(`${name} console: ${m.text()}`));
      page.on("pageerror", (e) => problems.push(`${name} page error: ${e.message}`));
      page.on("requestfailed", (r) => r.failure()?.errorText !== "net::ERR_ABORTED" && problems.push(`${name} request failed: ${r.url()} ${r.failure()?.errorText ?? ""}`));
      page.on("response", (r) => r.status() >= 400 && problems.push(`${name} HTTP ${r.status()}: ${r.url()}`));
      // The commands the page sends (`POST /api`, `{k: "cmd", c, ...}`), in order.
      const cmds = [];
      page.on("request", (r) => {
        if (r.method() !== "POST") return;
        try {
          const j = JSON.parse(r.postData() ?? "");
          if (j?.k === "cmd") cmds.push(j);
        } catch {
          /* not a command */
        }
      });
      const ev = (f, a) => page.evaluate(f, a);
      const wait = (f, a, what, ms = 15000) => until(() => ev(f, a), what, ms);
      /** A press of button `b`: down for a few frames, then up. */
      const press = async (b) => {
        await ev((i) => Object.assign(window.__pad.buttons[i], { pressed: true, value: 1 }), b);
        await page.waitForTimeout(90);
        await ev((i) => Object.assign(window.__pad.buttons[i], { pressed: false, value: 0 }), b);
        await page.waitForTimeout(90);
      };
      await page.goto(`${server.url}/?renderer=iso`);
      await wait(() => window.ffh?.ready && window.ffh.S.view && window.ffh.mapView.iso, null, "the game and the isometric map", 30000);
      await page.waitForTimeout(600);
      return { ctx, page, ev, wait, press, cmds, step: (m) => console.log(`web-pad-smoke [${name}]: ${m}`), shot: (n) => page.screenshot({ path: path.join(OUT, `${name}-${n}.png`) }) };
    };

    // A computer: the pad changes nothing.
    {
      const t = await open("computer", { viewport: { width: 1280, height: 800 } });
      check(!(await t.ev(() => matchMedia("(pointer: coarse)").matches)), "the computer has a coarse pointer");
      const sel0 = await t.ev(() => JSON.stringify(window.ffh.S.sel));
      await t.ev(() => window.__padConnect());
      for (const b of [B.a, B.rb, B.y, B.right, B.start]) await t.press(b);
      check(!(await t.ev(() => document.body.classList.contains("pad-mode"))), "a pad on a computer started the controller's mode");
      check(sel0 === (await t.ev(() => JSON.stringify(window.ffh.S.sel))), "a pad on a computer changed the selection");
      check(!(await t.ev(() => !!document.querySelector(".pad-cursor:not([hidden]), .pad-focus"))), "a pad on a computer shows a cursor or a focus");
      t.step("the pad does nothing");
      await t.ctx.close();
    }

    // A phone held upright: the controller turns the page to landscape, and a tap ending the
    // controller's mode leaves it turned (orient.js, `setControllerLandscape`).
    {
      const t = await open("upright", { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true });
      check(await t.ev(() => window.ffh.orient().rot === 0 && innerHeight > innerWidth), "the upright phone is turned before a pad");
      await t.ev(() => window.__padConnect());
      await t.press(B.a);
      await t.wait(() => document.body.classList.contains("pad-mode"), null, "the controller's mode on the upright phone");
      await t.wait(() => window.ffh.orient().rot !== 0 && innerWidth > innerHeight, null, "the controller turns the upright phone to landscape");
      await t.page.waitForTimeout(800);
      await t.shot("00-upright-turned");
      // Turned, the selection's card is on the page (the hidden bar's place must not push it off).
      check(await t.ev(() => { const s = document.getElementById("side"); if (!s.getClientRects().length) return false; const r = s.getBoundingClientRect(); return r.top >= 0 && r.bottom <= innerHeight && r.left >= 0 && r.right <= innerWidth; }), "the turned page does not show the selection's card");
      await t.page.touchscreen.tap(195, 420);
      await t.wait(() => !document.body.classList.contains("pad-mode"), null, "a tap ends the controller's mode (upright)");
      check(await t.ev(() => window.ffh.orient().rot !== 0), "a tap turned the page back while the pad is connected");
      // The pad goes: the page follows the phone again.
      await t.ev(() => window.__padDisconnect());
      await t.wait(() => window.ffh.orient().rot === 0 && innerHeight > innerWidth, null, "the page upright again once the pad is gone");
      t.step("the controller turns the page to landscape");
      // A Portrait lock chosen in Options gives way to the controller as well.
      await t.ev(() => { localStorage.setItem("ffh-orientation", "portrait"); window.__padConnect(); });
      await t.press(B.a);
      await t.wait(() => window.ffh.orient().rot !== 0 && innerWidth > innerHeight, null, "the controller turns a Portrait-locked phone to landscape");
      await t.ev(() => window.__padDisconnect());
      await t.wait(() => window.ffh.orient().rot === 0 && innerHeight > innerWidth, null, "the Portrait lock back once the pad is gone");
      await t.ev(() => localStorage.removeItem("ffh-orientation"));
      await t.ctx.close();
    }

    // A phone with a controller.
    const t = await open("phone", { viewport: { width: 844, height: 390 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true });
    const { ev, wait, press, step, shot, page, cmds } = t;
    check(await ev(() => matchMedia("(pointer: coarse)").matches), "the emulated phone has no coarse pointer");
    check(!(await ev(() => document.body.classList.contains("pad-mode"))), "the controller's mode is on before a pad");
    const sel0 = await ev(() => JSON.stringify(window.ffh.S.sel));
    await ev(() => window.__padConnect());
    await press(B.a);
    await wait(() => document.body.classList.contains("pad-mode"), null, "the controller's mode after the first press");
    check(sel0 === (await ev(() => JSON.stringify(window.ffh.S.sel))), "the press that started the mode acted");
    await wait(() => { const c = document.querySelector(".pad-cursor"); return c && !c.hidden; }, null, "the map's cursor");
    step("the first press starts the mode");

    /** What lies over the centre of the map's cursor: the plot's tooltip, its reminder boxes, the
     *  selection's card (each false when it does not, or is not shown). */
    const overCursor = () =>
      ev(() => {
        const c = document.querySelector(".pad-cursor").getBoundingClientRect();
        const cx = c.left + c.width / 2;
        const cy = c.top + c.height / 2;
        const over = (el) => {
          if (!el || el.hidden || !el.getClientRects().length) return false;
          const r = el.getBoundingClientRect();
          return cx >= r.left && cx <= r.right && cy >= r.top && cy <= r.bottom;
        };
        return { tip: over(document.querySelector("#mapwrap .tooltip")), reminders: over(document.querySelector("#mapwrap .tip-side")), card: over(document.getElementById("side")) };
      });
    const tipShown = () => { const tip = document.querySelector("#mapwrap .tooltip"); return !!tip && !tip.hidden; };
    /** Whether the page shows element `#id` (it has a box). */
    const showing = (id) => ev((i) => document.getElementById(i).getClientRects().length > 0, id);

    // The screen follows what the player does. B: nothing is selected, and the empire's bar, the
    // minimap and End turn show; the prompts offer no Orders.
    await press(B.b);
    await wait(() => !window.ffh.S.sel && document.getElementById("top").getClientRects().length > 0, null, "B: nothing selected, the empire's bar showing");
    check(await showing("end-turn"), "End turn does not show with nothing selected");
    check(await ev(() => document.querySelector("#iso-corner canvas.minimap").getClientRects().length > 0), "the minimap does not show with nothing selected");
    check(await ev(() => { const l = document.querySelector(".pad-legend"); return !!l && !l.hidden && /Select/.test(l.textContent) && !/Orders/.test(l.textContent); }), "the prompts with nothing selected");
    await shot("01-survey");
    step("B: nothing selected, the empire's bar and End turn show");

    // Turn 0 with presses only. RB: the settler's stack.
    let settler = false;
    for (let i = 0; i < 12 && !settler; i++) {
      await press(B.rb);
      settler = await ev(() => {
        const S = window.ffh.S;
        return (S.sel?.units ?? []).some((id) => /SETTLER/.test(S.data.tables.UnitType[S.units.get(id)?.type]?.type ?? ""));
      });
    }
    check(settler, "RB does not reach the settler");
    // On the map the card is folded and the plot's tooltip is docked: neither covers the cursor.
    await wait(tipShown, null, "the tooltip of the cursor's plot");
    await page.waitForTimeout(400);
    const over0 = await overCursor();
    check(!over0.tip && !over0.reminders, "the plot's tooltip covers the cursor");
    check(!over0.card, "the selection's card covers the cursor");
    const folded = await ev(() => document.getElementById("side").getBoundingClientRect().height);
    check(folded <= 110, `the card is not folded while the cursor is on the map (${Math.round(folded)} px high)`);
    check(await ev(() => { const l = document.querySelector(".pad-legend"); return !!l && !l.hidden && /Orders/.test(l.textContent); }), "the prompts do not offer Y Orders");
    // Units selected: the empire's bar, the minimap and the layer buttons leave the screen.
    check(!(await showing("top")), "the empire's bar shows while units are selected");
    check(await ev(() => !document.querySelector("#iso-corner canvas.minimap").getClientRects().length && !document.querySelector("#iso-corner .layers").getClientRects().length), "the minimap or the layer buttons show while units are selected");
    // Each unit type is named once, with no owner (the units are ours) and no level 1.
    const stack = await ev(() => document.querySelector("#mapwrap .tooltip").textContent);
    check(/Settler/.test(stack) && !/level 1\b/.test(stack) && !/ each\./.test(stack), `the stack's tooltip repeats itself: ${stack}`);
    await shot("02-settler");
    step("RB to the settler: the card folded, the tooltip docked, the bar gone, the prompts");

    // Y: the card unfolds, the focus on its first order; the D-pad reaches Build City, below the
    // card's fold; A founds the city.
    await press(B.y);
    await wait(() => !!document.querySelector("#unit-panel button.action.pad-focus"), null, "Y: the focus on the card's first order");
    check(await ev(() => document.getElementById("side").getBoundingClientRect().height > 100), "Y does not unfold the card");
    let there = false;
    for (let i = 0; i < 16 && !there; i++) {
      const dir = await ev(() => {
        const f = document.querySelector(".pad-focus");
        if (f && /Build City/.test(f.textContent)) return "there";
        const to = [...document.querySelectorAll("#unit-panel button.action")].find((b) => /Build City/.test(b.textContent));
        if (!f || !to) return null;
        const a = f.getBoundingClientRect();
        const b = to.getBoundingClientRect();
        const dx = b.left + b.width / 2 - (a.left + a.width / 2);
        const dy = b.top + b.height / 2 - (a.top + a.height / 2);
        // Its row first, then along the row.
        return Math.abs(dy) > 16 ? (dy > 0 ? "down" : "up") : dx > 0 ? "right" : "left";
      });
      check(dir, "the settler's card has no Build City order");
      if (dir === "there") there = true;
      else await press(B[dir]);
    }
    check(there, "the D-pad does not reach Build City");
    check(await ev(() => { const f = document.querySelector(".pad-focus").getBoundingClientRect(); const s = document.getElementById("side").getBoundingClientRect(); return f.top >= s.top - 1 && f.bottom <= s.bottom + 1; }), "the focused order is not scrolled into the card's view");
    await shot("03-build-city");
    const cities0 = await ev(() => window.ffh.S.cities.size);
    await press(B.a);
    await wait((n) => window.ffh.S.cities.size > n, cities0, "the city after A on Build City", 15000);
    step("Y, the D-pad to Build City, A: the city is founded");

    // The prompts that follow take the focus on their first choice (not on a button that
    // dismisses): a tech that can be researched, a build. A answers each.
    const topKind = () => {
      const m = [...document.querySelectorAll("#modals > .backdrop:not(.under) > .modal")].at(-1);
      window.__padPrompt = m ?? null;
      return !m ? null : m.classList.contains("techtree") ? "research" : m.classList.contains("build-prompt") ? "build" : "other";
    };
    const answered = [];
    // (Each opens some time after the last closed: waited for, not looked at once.)
    for (let i = 0; i < 6 && !(answered.includes("research") && answered.includes("build")); i++) {
      const kind = await wait(topKind, null, `a prompt after the first city (answered so far: ${answered.join(", ") || "none"})`, 20000);
      if (kind === "research") await wait(() => !!document.querySelector("#modals button.tech.can-now.pad-focus"), null, "the research chooser's focus on a tech that can be researched");
      if (kind === "build") await wait(() => !!document.querySelector("#modals .build-prompt button.build.pad-focus"), null, "the build prompt's focus on a build");
      if (!answered.includes(kind)) await shot(`04-${kind}`);
      answered.push(kind);
      await press(kind === "other" ? B.b : B.a);
      // This dialog closed (another may open in its place: it is not the same element).
      await wait(() => { const m = [...document.querySelectorAll("#modals > .backdrop:not(.under) > .modal")].at(-1); if (m === window.__padPrompt) return false; window.__padPrompt = null; return true; }, null, `the ${kind} prompt answered`);
    }
    await page.waitForTimeout(800);
    check(answered.includes("research"), "no research chooser after the first city");
    check(answered.includes("build"), "no build prompt after the first city");
    check(!(await ev(topKind)), "a dialog is left open after the prompts");
    check(!/choose research/.test(await ev(() => document.getElementById("empire")?.textContent ?? "")), "A on a tech chose no research");
    step("the research chooser and the build prompt, answered with A");

    // RB: a unit that can move (the cycle's next); its plot gets the cursor.
    let unit = null;
    for (let i = 0; i < 6 && !unit; i++) {
      await press(B.rb);
      unit = await ev(() => {
        const S = window.ffh.S;
        const id = S.sel?.units?.[0];
        const u = id !== undefined ? S.units.get(id) : null;
        const type = u ? (S.data.tables.UnitType[u.type]?.type ?? "") : "";
        return u && !/SETTLER|WORKER/.test(type) ? { id: u.id, x: u.x, y: u.y, type } : null;
      });
    }
    check(unit, "RB selects no unit that can move (besides the settler)");
    await wait((u) => { const h = window.ffh.mapView.overlay.hover; return h?.x === u.x && h?.y === u.y; }, unit, "the cursor on the selected unit");
    step(`RB selects the ${unit.type}`);

    // A free land plot two steps away, on screen; the D-pad walks the cursor there.
    const target = await ev(([x0, y0]) => {
      const S = window.ffh.S;
      const m = S.map;
      const kinds = S.data.tables.PlotType.map((k) => k.type);
      const mv = window.ffh.mapView;
      const r = mv.canvas.getBoundingClientRect();
      for (const [dx, dy] of [[2, 0], [0, 2], [-2, 0], [0, -2], [1, 1], [-1, -1], [1, -1], [-1, 1]]) {
        const x = x0 + dx;
        const y = y0 + dy;
        if (y < 0 || y >= m.h || (!m.wrap_x && (x < 0 || x >= m.w))) continue;
        const i = y * m.w + (((x % m.w) + m.w) % m.w);
        if (m.vis[i] !== 2 || !["PLOT_LAND", "PLOT_HILLS"].includes(kinds[m.plot_type[i]])) continue;
        if (S.view.units.some((u) => u.x === x && u.y === y)) continue;
        const s = mv.screenOf(x, y);
        if (!document.elementFromPoint(r.left + s.x, r.top + s.y)?.matches("canvas.map")) continue;
        return { x, y };
      }
      return null;
    }, [unit.x, unit.y]);
    check(target, "no free land plot near the unit on screen");
    /** The D-pad walks the map's cursor to plot `tg`. */
    const walk = async (tg) => {
      for (let i = 0; i < 16; i++) {
        const d = await ev((tg) => {
          const mv = window.ffh.mapView;
          const h = mv.overlay.hover;
          if (!h || (h.x === tg.x && h.y === tg.y)) return null;
          const a = mv.stepOf(h.x, h.y);
          const b = mv.stepOf(tg.x, tg.y);
          const dx = b.x - a.x;
          const dy = b.y - a.y;
          // The screen axis with more to go.
          return Math.abs(dx) >= Math.abs(dy) ? (dx > 0 ? "right" : "left") : dy > 0 ? "down" : "up";
        }, tg);
        if (!d) break;
        await press(B[d]);
      }
      check(await ev((tg) => { const h = window.ffh.mapView.overlay.hover; return h?.x === tg.x && h?.y === tg.y; }, tg), "the D-pad does not bring the cursor to the plot");
    };
    await walk(target);
    await wait(() => { const tip = document.querySelector("#mapwrap .tooltip"); return !tip.hidden && /^Move: /.test(tip.querySelector(".tip-path:not(.pending)")?.textContent ?? ""); }, null, "the move's preview at the cursor");
    const over1 = await overCursor();
    check(!over1.tip && !over1.reminders && !over1.card, "the move's preview covers the cursor");
    check(await ev(() => /Go/.test(document.querySelector(".pad-legend")?.textContent ?? "")), "the prompts do not offer A Go");
    // What happens if the unit goes there is the tooltip's first line.
    check(await ev(() => document.querySelector("#mapwrap .tooltip").firstElementChild?.matches(".tip-path")), "the move's line is not the tooltip's first");
    await shot("05-preview");
    await press(B.a);
    await wait(([id, x, y]) => { const u = window.ffh.S.units.get(id); return u && (u.x !== x || u.y !== y); }, [unit.id, unit.x, unit.y], "the move after A");
    step("D-pad to the plot, A: moved");

    // Y: the card's orders take the focus; B: the map again.
    await wait(() => !!window.ffh.S.sel, null, "a selection after the move", 10000);
    await press(B.y);
    await wait(() => { const f = document.querySelector(".pad-focus"); return !!f && !f.closest("#modals, #title-screen"); }, null, "Y: the interface's focus");
    check(await ev(() => document.querySelector(".pad-cursor")?.hidden), "the cursor shows while the interface has the focus");
    await shot("06-interface");
    await press(B.b);
    await wait(() => !document.querySelector(".pad-focus") && !document.querySelector(".pad-cursor").hidden, null, "B: the map's cursor again");
    step("Y, B");

    // Back: the menu with the focus on its buttons; the D-pad moves it; B closes the menu.
    await press(B.back);
    await wait(() => document.body.classList.contains("menu-open") && !!document.querySelector("#menu .pad-focus"), null, "Back: the menu with the focus");
    const f0 = await ev(() => document.querySelector(".pad-focus").id);
    for (const d of [B.right, B.down]) {
      await press(d);
      if ((await ev(() => document.querySelector(".pad-focus")?.id)) !== f0) break;
    }
    check((await ev(() => document.querySelector(".pad-focus")?.id)) !== f0, "the D-pad does not move the menu's focus");
    await shot("07-menu");
    await press(B.b);
    await wait(() => !document.body.classList.contains("menu-open"), null, "B closes the menu");
    step("Back, D-pad, B");

    // A plot holding other units of ours (the city's, or the unit that left): with units selected A
    // there is still the move, not their selection (B, or LB and RB, change the selection).
    const sel = await ev(() => { const s = window.ffh.S.sel; return s ? { units: [...s.units], x: s.x, y: s.y } : null; });
    check(sel, "no selection before the move onto units of ours");
    /** The nearest plot on screen, besides selection `sel`'s, that holds units of ours. */
    const oursNear = (sel) => ev((sel) => {
      const S = window.ffh.S;
      const mv = window.ffh.mapView;
      const r = mv.canvas.getBoundingClientRect();
      const me = S.view.me?.player;
      let best = null;
      for (const u of S.view.units) {
        if (u.owner !== me || sel.units.includes(u.id) || (u.x === sel.x && u.y === sel.y)) continue;
        const s = mv.screenOf(u.x, u.y);
        if (!s || !document.elementFromPoint(r.left + s.x, r.top + s.y)?.matches("canvas.map")) continue;
        const d = Math.max(Math.abs(u.x - sel.x), Math.abs(u.y - sel.y));
        if (!best || d < best.d) best = { x: u.x, y: u.y, d };
      }
      return best;
    }, sel);
    const ours = await oursNear(sel);
    check(ours, "no other plot with units of ours on screen");
    await walk(ours);
    await wait(() => /Go/.test(document.querySelector(".pad-legend")?.textContent ?? ""), null, "the prompts offer A Go on a plot with units of ours");
    await wait(() => { const tip = document.querySelector("#mapwrap .tooltip"); return !tip.hidden && !!tip.querySelector(".tip-path:not(.pending), .tip-held"); }, null, "the move's preview on a plot with units of ours");
    await shot("07b-go-onto-ours");
    const sent = cmds.length;
    await press(B.a);
    await until(() => cmds.slice(sent).some((c) => c.c === "move" && c.x === ours.x && c.y === ours.y && JSON.stringify(c.units) === JSON.stringify(sel.units)), "A on a plot with units of ours moves the selection there", 10000);
    step("A onto a plot with units of ours: the move");

    // A city of ours that holds units: A selects them, then (the cursor on the selection's own
    // plot) goes through the plot's groups and opens the city; the prompts say which.
    const town = await ev(() => { const S = window.ffh.S; const c = S.view.cities.find((c) => c.owner === S.view.me.player); return c ? { x: c.x, y: c.y } : null; });
    check(town, "no city of ours");
    const groups = await ev(([x, y]) => { const S = window.ffh.S; return [...new Set(S.view.units.filter((u) => u.owner === S.view.me.player && u.x === x && u.y === y).map((u) => u.group))].length; }, [town.x, town.y]);
    check(groups > 0, "the city holds no units of ours");
    await press(B.b);
    await wait(() => !window.ffh.S.sel, null, "B: nothing selected");
    await walk(town);
    const legend = () => ev(() => document.querySelector(".pad-legend")?.textContent ?? "");
    await wait(() => /Select/.test(document.querySelector(".pad-legend")?.textContent ?? ""), null, "the prompts offer A Select on the city");
    await press(B.a);
    await wait(([x, y]) => { const s = window.ffh.S.sel; return !!s && s.x === x && s.y === y; }, [town.x, town.y], "A selects the city's units");
    check(!(await ev(() => !!document.querySelector(".modal.city-screen"))), "the A that selects the city's units opens the city");
    let cityAt = 0;
    for (let i = 1; i <= groups && !cityAt; i++) {
      await wait(() => /A\s*(City|Next group)/.test(document.querySelector(".pad-legend")?.textContent ?? ""), null, "the prompts offer A City or A Next group on the selection's plot");
      const says = await legend();
      if (/A\s*City/.test(says)) await shot("07c-city-prompt");
      await press(B.a);
      if (/A\s*City/.test(says)) {
        await wait(() => !!document.querySelector(".modal.city-screen"), null, "A City opens the city screen");
        cityAt = i;
      } else {
        await page.waitForTimeout(250);
        check(!(await ev(() => !!document.querySelector(".modal.city-screen"))), "A Next group opened the city");
      }
    }
    check(cityAt, `${groups} presses of A on the city's plot do not open it`);
    await press(B.b);
    await wait(() => !document.querySelector(".modal.city-screen"), null, "B closes the city screen");
    await wait(() => { const c = document.querySelector(".pad-cursor"); return c && !c.hidden; }, null, "the map's cursor after the city screen");
    step(`A on a city holding units: selected, then the city (press ${cityAt + 1})`);

    // A selection that cannot move (the city's guards) has no move: on other units of ours the
    // prompts offer A Select, the tooltip previews no move, and A selects them.
    const moves = (from) => cmds.slice(from).filter((c) => c.c === "move");
    const selNow = () => ev(() => { const s = window.ffh.S.sel; return s ? { units: [...s.units], x: s.x, y: s.y } : null; });
    const selAt = (p) => wait(([x, y]) => { const s = window.ffh.S.sel; return !!s && s.x === x && s.y === y; }, [p.x, p.y], `the selection on (${p.x}, ${p.y})`);
    const legendSays = (re, what) => wait((src) => new RegExp(src).test(document.querySelector(".pad-legend")?.textContent ?? ""), re.source, what);
    check(await ev(() => { const S = window.ffh.S; const u = S.view.units.find((u) => u.owner === S.view.me.player && u.guard); if (u) window.ffh.units.select([u.id]); return !!u; }), "no city guard of ours");
    await selAt(town);
    const guards = await selNow();
    const other = await oursNear(guards);
    check(other, "no plot with units of ours besides the city on screen");
    await walk(other);
    await legendSays(/A\s*Select/, "the prompts offer A Select to a selection that cannot move");
    await page.waitForTimeout(400);
    check(await ev(() => !document.querySelector("#mapwrap .tooltip .tip-path, #mapwrap .tooltip .tip-held")), "a selection that cannot move is shown a move's preview");
    let before = cmds.length;
    await press(B.a);
    await selAt(other);
    check(!moves(before).length, "a selection that cannot move sent a move");
    step("a selection that cannot move: A on other units of ours selects them");

    // No path to units of ours (the `path` query's reply, changed on its way): the tooltip says
    // so, the prompts offer A Select, and A selects them instead of sending a move.
    before = cmds.length;
    await withNoPath(page, async () => {
      await walk(town);
      await wait(() => /No path/.test(document.querySelector("#mapwrap .tooltip .tip-held")?.textContent ?? ""), null, "No path in the tooltip");
      await legendSays(/A\s*Select/, "the prompts offer A Select where there is no path to units of ours");
      await press(B.a);
      await selAt(town);
    });
    check(!moves(before).length, "a move with no path was sent");
    step("no path to units of ours: A selects them");

    // A battle's marker on the cursor's plot (one put there, opening nothing): the prompts offer
    // RS Battle and a stick's click opens it; without one the click centres on the selection.
    await ev(() => {
      const mv = window.ffh.mapView;
      const h = mv.overlay.hover;
      window.__battles = { orig: mv.h.battleClick, before: mv.overlay.battles ?? null, opened: [] };
      mv.h.battleClick = (b) => window.__battles.opened.push(b.id);
      mv.setOverlay({ battles: [{ x: h.x, y: h.y, id: 77, kind: "won", title: "Battle #77", has_log: true }] });
    });
    await legendSays(/RS\s*Battle/, "the prompts offer RS Battle on a plot with a battle's marker");
    await shot("07d-battle-prompt");
    await press(B.rs);
    await wait(() => window.__battles.opened.length === 1 && window.__battles.opened[0] === 77, null, "RS opens the battle of the cursor's plot");
    await press(B.ls);
    await wait(() => window.__battles.opened.length === 2, null, "LS opens the battle of the cursor's plot");
    await ev(() => window.ffh.mapView.setOverlay({ battles: window.__battles.before }));
    await wait(() => !/Battle/.test(document.querySelector(".pad-legend")?.textContent ?? ""), null, "no RS Battle without a marker");
    await press(B.rs);
    await page.waitForTimeout(250);
    check(await ev(() => { const b = window.__battles; window.ffh.mapView.h.battleClick = b.orig; return b.opened.length === 2; }), "RS opened a battle on a plot without a marker");
    step("RS on a battle's marker: the battle");

    // Start: End turn; its check's dialog takes the focus, A on "End turn anyway" answers it.
    const turn = await ev(() => window.ffh.S.status.turn);
    await press(B.start);
    await page.waitForTimeout(500);
    if (await ev(() => !!document.querySelector('#modals .modal-buttons button[data-value="force"]'))) {
      await wait(() => !!document.querySelector("#modals .modal .pad-focus"), null, "the end-turn dialog's focus");
      await shot("08-dialog");
      for (let i = 0; i < 6 && !(await ev(() => document.querySelector(".pad-focus")?.dataset.value === "force")); i++) {
        const dir = await ev(() => {
          const a = document.querySelector(".pad-focus").getBoundingClientRect();
          const b = document.querySelector('#modals .modal-buttons button[data-value="force"]').getBoundingClientRect();
          const dx = b.left + b.width / 2 - (a.left + a.width / 2);
          const dy = b.top + b.height / 2 - (a.top + a.height / 2);
          return Math.abs(dy) > Math.abs(dx) ? (dy > 0 ? "down" : "up") : dx > 0 ? "right" : "left";
        });
        await press(B[dir]);
      }
      check(await ev(() => document.querySelector(".pad-focus")?.dataset.value === "force"), "the D-pad does not reach End turn anyway");
      await press(B.a);
      step("the end-turn dialog");
    }
    await wait((n) => { const s = window.ffh.S.status; return s.turn > n && s.phase === "human"; }, turn, `turn ${turn + 1}`, 60000);
    await shot("09-next-turn");
    step(`Start ended turn ${turn}`);

    // A finger ends the mode.
    const mid = await ev(() => { const mv = window.ffh.mapView; const r = mv.canvas.getBoundingClientRect(); const k = mv.clearRect(); return { x: r.left + (k.x0 + k.x1) / 2, y: r.top + (k.y0 + k.y1) / 2 }; });
    await page.waitForTimeout(500);
    await page.touchscreen.tap(mid.x, mid.y);
    await wait(() => !document.body.classList.contains("pad-mode"), null, "a tap ends the controller's mode");
    check(await ev(() => !window.ffh.mapView.pad), "the map keeps the controller's flag after a tap");
    step("a tap ends the mode");
  } catch (e) {
    problems.push(e.message);
  } finally {
    await browser.close();
    server.stop();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  return problems;
}

const pw = await loadPlaywright();
if (!pw) {
  process.exit(skipped("web-pad-smoke", "no playwright package"));
}
let bin;
try {
  bin = findBin(args.bin);
} catch (e) {
  console.error(`web-pad-smoke: ${e.message}`);
  process.exit(1);
}
fs.mkdirSync(OUT, { recursive: true });
const problems = await run(pw, bin);
for (const p of problems) console.error(`web-pad-smoke: FAIL ${p}`);
console.log(problems.length ? "web-pad-smoke: FAILED" : `web-pad-smoke: ok (screenshots in ${path.relative(process.cwd(), OUT)})`);
process.exit(problems.length ? 1 : 0);
