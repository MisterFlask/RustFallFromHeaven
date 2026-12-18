#!/usr/bin/env node
// The headless-Chromium smoke test of the browser client (docs/PLAY_DESIGN.md §7 P5, F21):
// starts `ffh-play serve`, loads the page in headless Chromium and plays through the UI with the
// mouse and keyboard: the new-game screen (Start double-clicked), Tab over the waiting groups, W A S D,
// hotkeys right after a selection change, founding a city, the research and production popups,
// the city queue, selecting a unit, the path preview, moving with a right-click, ending turns
// through the end-turn gate, the turn report, saving and loading; then staged saves (`ffh-play
// stage`): the attack odds and an attack, the keep/raze decision modal, popups set aside and
// asked again after a load, the transport picker, Shift waypoints; a game started by another
// client; and a server started with `--panic-at` for the crash screen. Phase 6: the city screen
// (a worked plot clicked off and on, the citizens' automation), the tech tree (F6, a click
// researches), Inspiration (the tree's lanes and its Inspiration line), civics (F3, a pick, the revolution),
// religion (F7), the sliders (F2 and the top bar), diplomacy (F4, the trade screen when a player was met), the cities list (F1), the keys
// (?), the go-to mode (G, Esc), the map layers, the inspector, debug reveal, AI autoplay and the
// spectator mode (play, pause, step, stop), the music (playing since the first click, switched
// off and on in Options; the browser is muted), and the trade screen (`stage trade`: gold offered and
// accepted). The default map (the HD-2D one, or its isometric fallback); the classic interface on
// the flat map (the bitmap type, a frame's time, the zoom steps), which the steps above drive,
// Options and `?renderer=flat`; `?renderer=iso`, the isometric renderer (its sprites,
// picking a unit by its figure, zoom, layers); `?renderer=hd2d`, the HD-2D map, the default (its
// frame, the cards, picking, selection, zoom, pan, layers, a lost context's fallback). Phase 7: the automate buttons (`stage automate`: a
// worker automated with a click, a scout exploring), waypoints (`stage waypoints`: a city's waypoint set to an army
// on the city screen, its line, the army's card on the Armies screen, cleared there; a unit on its
// way in the unit panel), an army held in an invested city (`stage siege-hunger` on the HD-2D map:
// the unit panel's line, the path's refusal; the army's portraits in the selection's card, one
// opening the unit's card in a dialog), the secretary general's election
// popup (`stage election`);
// crusades (`stage crusade`: the call popup, lending with the war confirmation, the Crusades
// screen, a loan proposed); the decks (`stage cards`: the counter's tooltip, the Armageddon deck's slots
// on the Armageddon screen its click opens, a great person's card and its Discover action, card spells cast at a trait picked from
// a list and at a plot picked on the map). The debug start at war (its progress, the game at the attacked
// civilization, the message, the start's save). It
// fails on any console error, page error, failed
// request or HTTP error, and saves screenshots for review.
//
//   node tools/web-smoke.mjs [--bin PATH] [--out DIR] [--turns 4] [--seed 5] [--cdp] [--headed]
//        [--assets DIR]   (serve the client files from DIR: crates/ffh-play/assets, live edits)
//
// The browser: the `playwright` package (resolved normally, then in node's global modules),
// else Chromium driven directly over the DevTools protocol (`--cdp` forces that): the
// executable from $CHROME, or the Playwright browsers in $PLAYWRIGHT_BROWSERS_PATH (or
// /opt/pw-browsers, ~/.cache/ms-playwright). Without a browser the test is SKIPPED: exit 0, or 1
// when $CI is set.
// Screenshots go to --out (default target/web-smoke, not committed). Exit 1 on a failure.

import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { ROOT, parseArgs, findBin, tempDir, startServer, stage, until, skipped } from "./web-lib.mjs";

let args;
try {
  args = parseArgs(process.argv.slice(2), { bin: "v", out: "v", turns: "v", seed: "v", cdp: "flag", headed: "flag", assets: "v" });
} catch (e) {
  console.error(`web-smoke: ${e.message}`);
  process.exit(2);
}
const OUT = path.resolve(args.out ?? path.join(ROOT, "target", "web-smoke"));
const TURNS = Number(args.turns ?? 4);
const SEED = Number(args.seed ?? 5);
const VIEW = { width: 1280, height: 800 };
const ASSETS = args.assets ? ["--assets", path.resolve(args.assets)] : [];

// ------------------------------------------------------------------------------------------
// Browsers: the same small interface over Playwright or the DevTools protocol.

async function loadPlaywright() {
  if (args.cdp) return null;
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

/** Playwright's Chromium as the smoke test's browser. */
async function playwrightBrowser(pw, problems) {
  // FFH_CHROMIUM_CHANNEL=chrome: the installed Chrome (as the r3d tools, web-lib.mjs chromiumLaunch).
  // Muted: the game plays its music from the first click (docs/MUSIC.md), and a test makes no sound.
  const browser = await pw.chromium.launch({ headless: !args.headed, args: ["--mute-audio"], ...(process.env.FFH_CHROMIUM_CHANNEL ? { channel: process.env.FFH_CHROMIUM_CHANNEL } : {}) });
  const page = await browser.newPage({ viewport: VIEW });
  page.on("console", (m) => m.type() === "error" && problems.push(`console: ${m.text()}`));
  page.on("pageerror", (e) => problems.push(`page error: ${e.message}`));
  // A navigation aborts the page's long-poll (net::ERR_ABORTED): not a failure.
  page.on("requestfailed", (r) => r.failure()?.errorText !== "net::ERR_ABORTED" && problems.push(`request failed: ${r.url()} ${r.failure()?.errorText ?? ""}`));
  page.on("response", (r) => r.status() >= 400 && problems.push(`HTTP ${r.status()}: ${r.url()}`));
  return {
    name: `Playwright Chromium ${browser.version()}`,
    goto: (url) => page.goto(url),
    eval: (expr) => page.evaluate(expr),
    mouse: async (x, y, button = "left") => page.mouse.click(x, y, { button }),
    dblclick: (x, y) => page.mouse.dblclick(x, y),
    move: (x, y) => page.mouse.move(x, y),
    key: (key, shift = false) => page.keyboard.press(shift ? `Shift+${key}` : key),
    // A letter held for `ms` (W A S D scroll the map while held).
    hold: async (key, ms) => {
      await page.keyboard.down(key);
      await new Promise((r) => setTimeout(r, ms));
      await page.keyboard.up(key);
    },
    // A held key (Shift): the mouse events meanwhile carry it.
    keyDown: (key) => page.keyboard.down(key),
    keyUp: (key) => page.keyboard.up(key),
    type: (text) => page.keyboard.type(text),
    shot: (file) => page.screenshot({ path: file }),
    close: () => browser.close(),
  };
}

/** The Chromium executable for the DevTools-protocol driver, or null. */
function findChrome() {
  if (process.env.CHROME && fs.existsSync(process.env.CHROME)) return process.env.CHROME;
  const dirs = [process.env.PLAYWRIGHT_BROWSERS_PATH, "/opt/pw-browsers", path.join(os.homedir(), ".cache", "ms-playwright")].filter(Boolean);
  for (const d of dirs) {
    if (!fs.existsSync(d)) continue;
    for (const sub of fs.readdirSync(d).filter((s) => /^chromium-\d+$/.test(s)).sort().reverse()) {
      const exe = path.join(d, sub, "chrome-linux", "chrome");
      if (fs.existsSync(exe)) return exe;
    }
  }
  for (const exe of ["/usr/bin/chromium", "/usr/bin/chromium-browser", "/usr/bin/google-chrome"]) if (fs.existsSync(exe)) return exe;
  return null;
}

/** Chromium driven over the DevTools protocol (node's WebSocket). */
async function cdpBrowser(exe, problems) {
  const profile = tempDir("chrome");
  const proc = spawn(exe, [
    ...(args.headed ? [] : ["--headless=new"]),
    "--remote-debugging-port=0",
    `--user-data-dir=${profile}`,
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-gpu",
    "--no-sandbox",
    "--mute-audio",
    `--window-size=${VIEW.width},${VIEW.height}`,
    "about:blank",
  ], { stdio: ["ignore", "ignore", "pipe"] });
  let err = "";
  const wsUrl = await new Promise((resolve, reject) => {
    const t = setTimeout(() => reject(new Error(`Chromium did not start: ${err}`)), 20000);
    proc.stderr.on("data", (d) => {
      err += d;
      const m = /DevTools listening on (ws:\/\/\S+)/.exec(err);
      if (m) {
        clearTimeout(t);
        resolve(m[1]);
      }
    });
    proc.on("exit", (c) => reject(new Error(`Chromium exited (${c}): ${err}`)));
  });
  const port = new URL(wsUrl).port;
  const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  const target = targets.find((t) => t.type === "page");
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((res, rej) => {
    ws.onopen = res;
    ws.onerror = () => rej(new Error("cannot connect to the page"));
  });
  let id = 0;
  const waiting = new Map();
  const listeners = [];
  ws.onmessage = (ev) => {
    const m = JSON.parse(ev.data);
    if (m.id && waiting.has(m.id)) {
      const { res, rej } = waiting.get(m.id);
      waiting.delete(m.id);
      m.error ? rej(new Error(`${m.error.message} ${m.error.data ?? ""}`)) : res(m.result);
    } else if (m.method) listeners.forEach((f) => f(m));
  };
  const send = (method, params = {}) =>
    new Promise((res, rej) => {
      const n = ++id;
      waiting.set(n, { res, rej });
      ws.send(JSON.stringify({ id: n, method, params }));
    });
  listeners.push((m) => {
    const p = m.params;
    if (m.method === "Runtime.consoleAPICalled" && p.type === "error") problems.push(`console: ${p.args.map((a) => a.value ?? a.description).join(" ")}`);
    if (m.method === "Runtime.exceptionThrown") problems.push(`page error: ${p.exceptionDetails.exception?.description ?? p.exceptionDetails.text}`);
    if (m.method === "Log.entryAdded" && p.entry.level === "error") problems.push(`console: ${p.entry.text} ${p.entry.url ?? ""}`);
    if (m.method === "Network.loadingFailed" && !p.canceled) problems.push(`request failed: ${p.errorText}`);
    if (m.method === "Network.responseReceived" && p.response.status >= 400) problems.push(`HTTP ${p.response.status}: ${p.response.url}`);
  });
  for (const d of ["Page", "Runtime", "Network", "Log"]) await send(`${d}.enable`);
  await send("Emulation.setDeviceMetricsOverride", { width: VIEW.width, height: VIEW.height, deviceScaleFactor: 1, mobile: false });
  const evaluate = async (expr) => {
    const src = typeof expr === "function" ? `(${expr})()` : expr;
    const r = await send("Runtime.evaluate", { expression: src, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(`evaluate: ${r.exceptionDetails.exception?.description ?? r.exceptionDetails.text}`);
    return r.result.value;
  };
  // Modifiers held with keyDown (8 = Shift), carried by the mouse events meanwhile.
  let held = 0;
  const mouseEvent = (type, x, y, button = "none", clickCount = 0) => send("Input.dispatchMouseEvent", { type, x, y, button, clickCount, modifiers: held, buttons: button === "left" ? 1 : button === "right" ? 2 : 0 });
  const KEYS = { Enter: [13, "\r"], Escape: [27, ""], Tab: [9, ""], Delete: [46, ""], Home: [36, ""], F1: [112, ""], F2: [113, ""], F3: [114, ""], F4: [115, ""], F5: [116, ""], F6: [117, ""], F7: [118, ""], F8: [119, ""], F9: [120, ""], ArrowLeft: [37, ""], ArrowUp: [38, ""], ArrowRight: [39, ""], ArrowDown: [40, ""] };
  const MODIFIERS = { Shift: [16, 8, "ShiftLeft"] };
  return {
    name: `Chromium over the DevTools protocol (${exe})`,
    goto: async (url) => {
      const loaded = new Promise((res) => listeners.push((m) => m.method === "Page.loadEventFired" && res()));
      await send("Page.navigate", { url });
      await loaded;
    },
    eval: evaluate,
    mouse: async (x, y, button = "left") => {
      await mouseEvent("mouseMoved", x, y);
      await mouseEvent("mousePressed", x, y, button, 1);
      await mouseEvent("mouseReleased", x, y, button, 1);
    },
    dblclick: async (x, y) => {
      await mouseEvent("mouseMoved", x, y);
      for (const n of [1, 2]) {
        await mouseEvent("mousePressed", x, y, "left", n);
        await mouseEvent("mouseReleased", x, y, "left", n);
      }
    },
    move: (x, y) => mouseEvent("mouseMoved", x, y),
    key: async (key, shift = false) => {
      const [code, text] = KEYS[key] ?? [key.toUpperCase().charCodeAt(0), key];
      const base = { key, windowsVirtualKeyCode: code, modifiers: shift ? 8 : 0 };
      await send("Input.dispatchKeyEvent", { type: text ? "keyDown" : "rawKeyDown", text: text || undefined, ...base });
      await send("Input.dispatchKeyEvent", { type: "keyUp", ...base });
    },
    hold: async (key, ms) => {
      const base = { key, code: `Key${key.toUpperCase()}`, windowsVirtualKeyCode: key.toUpperCase().charCodeAt(0), modifiers: held };
      await send("Input.dispatchKeyEvent", { type: "keyDown", text: key, ...base });
      await new Promise((r) => setTimeout(r, ms));
      await send("Input.dispatchKeyEvent", { type: "keyUp", ...base });
    },
    keyDown: async (key) => {
      const [code, bit, name] = MODIFIERS[key];
      held |= bit;
      await send("Input.dispatchKeyEvent", { type: "rawKeyDown", key, code: name, windowsVirtualKeyCode: code, modifiers: held });
    },
    keyUp: async (key) => {
      const [code, bit, name] = MODIFIERS[key];
      held &= ~bit;
      await send("Input.dispatchKeyEvent", { type: "keyUp", key, code: name, windowsVirtualKeyCode: code, modifiers: held });
    },
    type: (text) => send("Input.insertText", { text }),
    shot: async (file) => fs.writeFileSync(file, Buffer.from((await send("Page.captureScreenshot", { format: "png" })).data, "base64")),
    close: async () => {
      ws.close();
      proc.kill("SIGKILL");
      await new Promise((r) => (proc.exitCode !== null ? r() : proc.once("exit", r)));
      try {
        fs.rmSync(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 50 });
      } catch {
        /* a Chromium helper process was still flushing the temp profile */
      }
    },
  };
}

// ------------------------------------------------------------------------------------------
// The test.

const problems = [];
const steps = [];
let b = null;
let shotN = 0;

async function shot(name) {
  const file = path.join(OUT, `${String(++shotN).padStart(2, "0")}-${name}.png`);
  await b.shot(file);
  steps.push(`screenshot ${path.relative(process.cwd(), file)}`);
}

const S = (expr) => b.eval(`(() => { const S = window.ffh && window.ffh.S; return ${expr}; })()`);
const phase = () => S("S && S.status && S.status.phase");
const modalTitles = () => b.eval(`[...document.querySelectorAll("#modals .backdrop:not(.under) .modal h2")].map((e) => e.textContent)`);
const until2 = (expr, what, ms = 30000) => until(() => b.eval(expr), what, ms);

/** Clicks the element `sel` (its centre) with the mouse. A toast over that point would take the
 *  click (it dismisses the toast and nothing else: the HD-2D map's slow-GPU note comes up over
 *  the middle of the page whenever the frame timing says so, see `hoverUntil`), so the toasts
 *  covering it are removed first. */
async function click(sel, button = "left") {
  const r = await b.eval(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); if (!e) return null; e.scrollIntoView({block: "nearest"}); const r = e.getBoundingClientRect(); const x = r.left + r.width / 2, y = r.top + r.height / 2; if (document.elementFromPoint(x, y)?.closest("#toasts")) for (const t of document.querySelectorAll("#toasts .toast")) t.remove(); return { x, y, disabled: !!e.disabled }; })()`);
  if (!r) throw new Error(`no element ${sel}`);
  if (r.disabled) throw new Error(`${sel} is disabled`);
  await b.mouse(r.x, r.y, button);
}

/** The page position of plot (x, y)'s centre. `reveal` may glide the camera there (map.js
 *  `glideTo`), so wait for it to settle before reading the screen position, as a player would. */
async function plotPos(x, y) {
  await b.eval(`window.ffh.mapView.reveal(${x}, ${y})`);
  await until2(`!window.ffh.mapView.anim`, "the camera to settle");
  return b.eval(`(() => { const m = window.ffh.mapView; const p = m.screenOf(${x}, ${y}); const r = document.querySelector("canvas.map").getBoundingClientRect(); return { x: p.x + r.left, y: p.y + r.top }; })()`);
}

/** Points the mouse at page position `e` on the map until `expr` holds (the plot's tooltip).
 *  Something over that point takes the pointer from the map (no hover, no tooltip): a toast (the
 *  HD-2D map's slow-GPU note comes up whenever its frame timing says so, for 20 s, over the
 *  middle of the map), or a turn-start popup that came after `answerPopups` returned (on a busy
 *  machine). Either made a hover step time out in about half the runs. So, while `expr` does
 *  not hold and the point is covered, the toasts are dismissed or the popups answered, and the
 *  mouse is pointed again.
 *  `plot` ({x, y}): the map plot `e` is the position of. The camera can move under a resting
 *  pointer (a popup answered late starts the turn on its first unit and brings it into view): the
 *  pointer then stood on another plot with nothing over it, and the step waited out its time. With
 *  `plot`, its position is found again each time round and the mouse follows it. */
async function hoverUntil(e, expr, what, plot = null) {
  let at = e;
  const covered = () => `(() => { const el = document.elementFromPoint(${at.x}, ${at.y}); if (el?.closest("#toasts")) { for (const t of document.querySelectorAll("#toasts .toast")) t.remove(); return "toast"; } return el?.closest("#modals") ? "modal" : ""; })()`;
  const point = async () => {
    await b.move(at.x - 3, at.y - 3);
    await b.move(at.x, at.y);
  };
  await point();
  await until(async () => {
    if (await b.eval(expr)) return true;
    const over = await b.eval(covered());
    if (over === "modal") await answerPopups(false);
    let moved = false;
    if (plot) {
      const p = await plotPos(plot.x, plot.y);
      moved = Math.hypot(p.x - at.x, p.y - at.y) > 2;
      if (moved) at = p;
    }
    if (over || moved) await point();
    return false;
  }, what);
}

async function waitHuman(what = "the player's turn", ms = 60000) {
  await until2(`(() => { const S = window.ffh.S; return S.status && S.status.phase === "human" && S.view && S.view.turn === S.status.turn; })()`, what, ms);
  await new Promise((r) => setTimeout(r, 250));
}

/** Answers what the turn start shows: the deferred popups (first enabled choice) and the
 *  blocking decision (keep / first option). */
async function answerPopups(log = true) {
  // Done once no dialog shows twice in a row (the next popup comes after the last answer's
  // command and view refresh).
  let calm = 0;
  for (let k = 0; k < 40; k++) {
    await new Promise((r) => setTimeout(r, 300));
    // A battle fought at the turn's start opens the battle screens (engagement combat): watched,
    // then its report, each closed with Escape; the popups wait for them.
    if (await b.eval(`!!document.getElementById("battle") || !!window.ffh?.battlesPending?.()`)) {
      calm = 0;
      if (await b.eval(`!!document.getElementById("battle") && !!window.ffh?.battle?.screen && window.ffh.battle.screen !== "plan"`)) {
        await b.key("Escape");
        if (log && !(await b.eval(`!!document.getElementById("battle")`))) steps.push("closed a battle's screens");
      }
      continue;
    }
    const titles = await modalTitles();
    if (!titles.length) {
      if (++calm >= 2) return;
      continue;
    }
    calm = 0;
    const has = (sel) => b.eval(`!!document.querySelector(${JSON.stringify(`#modals .backdrop:not(.under) ${sel}`)})`);
    if (await has(".modal.decision")) await click("#modals .modal.decision button.option:not([disabled])");
    else if (await has("button.tech.can-now[data-tech]")) {
      await clickSteady("#modals .backdrop:not(.under) button.tech.can-now[data-tech]");
      // The click selects the tech and its inspector offers Research. Wait for it rather than
      // clicking at once: on a loaded host a popup restored after a load can come on top
      // between the two clicks, or the click can be read as the second press of the selected
      // tech and research it outright (empire.js); either way the top popup no longer shows
      // the tree, and the loop answers what is on top next.
      const research = '#modals .backdrop:not(.under) button[data-tech-action="research"]:not([disabled])';
      const tree = "#modals .backdrop:not(.under) button.tech.can-now[data-tech]";
      await until2(`!!document.querySelector(${JSON.stringify(research)}) || !document.querySelector(${JSON.stringify(tree)})`, "the clicked tech's Research button, or the tree answered");
      if (await b.eval(`!!document.querySelector(${JSON.stringify(research)})`)) await click(research);
    }
    else if (await has("button.build[data-order]:not([disabled])")) await click("#modals .backdrop:not(.under) button.build[data-order]:not([disabled])");
    else if (await has("button.option:not([disabled])")) await click("#modals .backdrop:not(.under) button.option:not([disabled])");
    else await b.key("Escape");
    if (log) steps.push(`answered "${titles.at(-1)}"`);
  }
}

async function newGame(url, saves) {
  await b.goto(url);
  await until2("window.ffh && window.ffh.ready", "the client to boot");
  // No game: the title screen, its HD-2D picture loaded, its menu up (New game: the new-game screen).
  await until2(`!document.getElementById("title-screen").hidden && !!document.getElementById("title-new")`, "the title screen");
  await until2(`(() => { const im = document.querySelector("#title-screen img.title-picture"); return !!im && im.complete && im.naturalWidth > 1; })()`, "the title screen's picture");
  await new Promise((r) => setTimeout(r, 400));
  await shot("title");
  steps.push("the title screen with its menu");
  await click("#title-new");
  await until(async () => (await modalTitles()).includes("New game"), "the new-game screen");
  // The civilizations' list drives the form; picking one shows its leaders' cards.
  await click('#modals button.civ-item[data-civ="CIVILIZATION_BANNOR"]');
  await until2(`!!document.querySelector("#modals button.leader-card[data-leader]:not([data-leader=''])")`, "the Bannor's leaders");
  await click('#modals button.civ-item[data-civ=""]');
  await shot("new-game");
  await b.eval(`(() => {
    const set = (id, v) => { const e = document.getElementById(id); e.value = v; e.dispatchEvent(new Event("change")); };
    set("ng-map_script", "Fractal"); set("ng-sea_level", "SEALEVEL_MEDIUM");
    set("ng-world", "WORLDSIZE_TINY"); set("ng-seed", "${SEED}"); set("ng-opponents", "2");
  })()`);
  // A double click on Start starts one game (P5 review: it started two).
  const start = await b.eval(`(() => { const r = document.querySelector("#modals .modal-buttons button.primary").getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; })()`);
  await b.dblclick(start.x, start.y);
  await waitHuman("the first turn");
  await until2(`document.getElementById("title-screen").hidden`, "the title screen to go");
  const games = fs.readdirSync(saves).filter((f) => fs.statSync(path.join(saves, f)).isDirectory());
  if (games.length !== 1) throw new Error(`a double click on Start made ${games.length} games: ${games}`);
  steps.push(`new game (Start double-clicked: one game): turn ${await S("S.status.turn")}`);
  await shot("first-turn");
  // The plain URL (fresh, no stored choice) opens the default renderer, the HD-2D map (docs/HD2D.md,
  // look.js) -- or, where WebGL2 renders in software (a browser without a GPU, as on CI), its
  // fallback, the isometric 2.5D map. The checks below drive the classic interface, on the flat map
  // that wears it; switch to it explicitly.
  await until2(`!window.ffh.mapView.r3dLoading && ["hd2d", "iso"].includes(window.ffh.mapView.renderer())`, "the default renderer (the HD-2D map or its isometric fallback)", 180000);
  const [dflt, why] = await b.eval("[window.ffh.mapView.renderer(), window.ffh.mapView.r3dError?.code ?? null]");
  if (dflt === "iso" && why !== "software-webgl") throw new Error(`the default HD-2D map fell back to the isometric one (${why ?? "no reason given"})`);
  steps.push(dflt === "hd2d" ? "the default renderer is the HD-2D map" : "the default renderer is the HD-2D map, here (software WebGL2) its isometric fallback");
  // The isometric map is deprecated (docs/ISO.md): a choice of it remembered from when Options
  // offered it asks for the HD-2D map (look.js). Where that cannot run the isometric map still
  // draws, as its fallback: the HD-2D map's refusal shows it was the one asked for.
  await b.eval(`localStorage.setItem("ffh.renderer", "iso")`);
  await b.goto(`${url}/`);
  await until2("window.ffh && window.ffh.ready", "the client to boot (a remembered isometric map)");
  await until2(`!window.ffh.mapView.r3dLoading && ["hd2d", "iso"].includes(window.ffh.mapView.renderer())`, "the HD-2D map (or its fallback) for a remembered isometric map", 180000);
  const [old, oldWhy] = await b.eval("[window.ffh.mapView.renderer(), window.ffh.mapView.r3dError?.code ?? null]");
  if (old === "iso" && oldWhy !== "software-webgl") throw new Error(`a remembered isometric map was drawn, not the HD-2D map (${oldWhy ?? "the HD-2D map was not tried"})`);
  steps.push("a remembered isometric map asks for the HD-2D map");
  // (The steps below drive the flat map: remembered, as Options remembers it.)
  await b.eval(`localStorage.setItem("ffh.renderer", "flat")`);
  await b.goto(`${url}/?renderer=flat`);
  await until2("window.ffh && window.ffh.ready", "the client to boot (flat)");
}

/** The classic interface (docs/ART.md, look.js) on the flat map, the sprite-less debug renderer
 *  that wears it (the HD-2D and isometric maps wear the isometric one): the art loaded, the
 *  interface uses the bitmap type and frames, the map is not blank, a frame takes little time, the
 *  zoom goes through the flat map's steps, and Options offers the HD-2D map and the flat one
 *  (not the isometric map: deprecated, docs/ISO.md). */
async function classicClient() {
  await until2("!!(window.ffh.look.art || window.ffh.look.error)", "the art to load");
  const err = await b.eval("window.ffh.look.error ? String(window.ffh.look.error.message || window.ffh.look.error) : null");
  if (err) throw new Error(`the art did not load: ${err}`);
  if ((await b.eval("window.ffh.mapView.renderer()")) !== "flat") throw new Error("the map is not the flat one");
  // (Waited for, not read once: the type and icons can come a moment after the art, as the page
  // settles on the flat map and the first view draws the top bar; a single read failed 1 run in 6.)
  await until2(`document.documentElement.classList.contains("art") && !!document.querySelector("#btn-techs .ui-ptext") && !!document.querySelector("#empire canvas.ui-px")`, "the interface's bitmap type and icons", 10000);
  const look = await b.eval(`(() => {
    const mv = window.ffh.mapView;
    const times = [];
    for (let k = 0; k < 15; k++) { const t = performance.now(); mv.draw(); times.push(performance.now() - t); }
    times.sort((a, b) => a - b);
    const c = mv.canvas;
    const g = c.getContext("2d", { willReadFrequently: true });
    const w = Math.min(240, c.width >> 1), h = Math.min(240, c.height >> 1);
    const d = g.getImageData((c.width - w) >> 1, (c.height - h) >> 1, w, h).data;
    const colours = new Set();
    for (let i = 0; i < d.length; i += 4) colours.add((d[i] << 16) | (d[i + 1] << 8) | d[i + 2]);
    return { colours: colours.size, median: times[7] };
  })()`);
  if (look.colours < 8) throw new Error(`the flat map is nearly blank (${look.colours} colours in the middle of the view)`);
  if (look.median > 60) throw new Error(`a flat frame takes ${look.median.toFixed(1)} ms (median of 15)`);
  await shot("flat-map");
  steps.push(`flat map, classic interface: ${look.colours} colours mid-view, a frame in ${look.median.toFixed(1)} ms (median)`);
  // The zoom steps, through the flat map's own, and back.
  const keys = ["-", "-", "+", "+", "+", "-"];
  const zs = await b.eval("window.ffh.mapView.zooms()");
  let ts = await b.eval("window.ffh.mapView.cam.ts");
  const want = keys.map((k) => (ts = zs[Math.max(0, Math.min(zs.length - 1, zs.indexOf(ts) + (k === "+" ? 1 : -1)))]));
  const zooms = [];
  for (const k of keys) {
    await b.key(k);
    zooms.push(await b.eval("window.ffh.mapView.cam.ts"));
  }
  if (JSON.stringify(zooms) !== JSON.stringify(want)) throw new Error(`the flat map's zoom steps: ${zooms}, not ${want}`);
  steps.push(`zoom steps ${zooms.join(" ")}`);
  // Options (the gear): the map's choices are the HD-2D map and the flat one, the one drawing
  // checked. The isometric map is deprecated (docs/ISO.md) and no longer among them.
  await click("#btn-tools");
  await dialog("Options");
  const offered = await b.eval(`[...document.querySelectorAll('input[name="option-renderer"]')].map((i) => (i.checked ? "*" : "") + i.value)`);
  if (JSON.stringify(offered) !== JSON.stringify(["hd2d", "*flat"])) throw new Error(`Options offers the maps ${offered}, not hd2d and flat (checked)`);
  await closeDialog("Options");
  steps.push("Options: the HD-2D map and the flat one (the isometric map is not a choice)");
}

/** `?renderer=flat`: the P5 renderer, kept for debugging, on the same game. */
async function flatRenderer(url) {
  await b.goto(`${url}/?renderer=flat`);
  await until2("window.ffh && window.ffh.ready", "the client to boot (flat)");
  await waitHuman("the game in the flat renderer");
  if ((await b.eval("window.ffh.mapView.renderer()")) !== "flat") throw new Error("?renderer=flat did not keep the flat renderer");
  await answerPopups(false);
  await shot("flat-renderer");
  steps.push("?renderer=flat: the flat map of P5");
}

/** `?renderer=iso`: the isometric renderer (docs/ISO.md) on the same game: its sprites load, the
 *  frame is drawn (not blank), a click on a unit's figure (which stands up into the plots behind)
 *  selects it, the hover follows the mouse, the zoom steps, the political layer, and back to the flat
 *  map. */
async function rendererIso(url) {
  await b.goto(`${url}/?renderer=iso`);
  await until2("window.ffh && window.ffh.ready", "the client to boot (iso)");
  await waitHuman("the game in the isometric renderer");
  await answerPopups(false);
  if ((await b.eval("window.ffh.mapView.renderer()")) !== "iso") throw new Error("?renderer=iso did not keep the isometric renderer");
  await until2("(() => { const im = window.ffh.mapView.iso.sprites.images; return im.size > 3 && [...im.values()].every((e) => e.ok); })()", "the isometric sprites to load", 60000);
  const colours = await b.eval(`(() => {
    const mv = window.ffh.mapView;
    mv.draw();
    const d = mv.ctx.getImageData(0, 0, mv.canvas.width, mv.canvas.height).data;
    const seen = new Set();
    for (let i = 0; i < d.length; i += 4 * 37) seen.add(((d[i] >> 3) << 10) | ((d[i + 1] >> 3) << 5) | (d[i + 2] >> 3));
    return seen.size;
  })()`);
  if (colours < 64) throw new Error(`the isometric frame is nearly blank (${colours} colours)`);
  // A click on the upper body of one of our units' figures (not a garrison: those are hidden)
  // selects that unit's plot.
  const mine = await b.eval(`(() => {
    const S = window.ffh.S;
    const inCity = (u) => [...S.cities.values()].some((c) => c.x === u.x && c.y === u.y);
    const u = S.view.units.find((u) => u.owner === S.view.me.player && !inCity(u));
    return u ? { x: u.x, y: u.y } : null;
  })()`);
  let clicked = false;
  if (mine) {
    await plotPos(mine.x, mine.y);
    const p = await b.eval(`(() => {
      const mv = window.ffh.mapView;
      mv.draw();
      const h = mv.iso.hits.find((h) => h.x === ${mine.x} && h.y === ${mine.y} && h.fig);
      if (!h) return null;
      const x = (h.fig.x0 + h.fig.x1) / 2, y = h.fig.y0 + (h.fig.y1 - h.fig.y0) * 0.35;
      const q = mv.iso.screenToMap(x, y);
      if (!q || q.x !== ${mine.x} || q.y !== ${mine.y}) return null;
      const r = mv.canvas.getBoundingClientRect();
      return { x: x + r.left, y: y + r.top };
    })()`);
    if (p) {
      await b.eval("window.ffh.units.clearSelection && window.ffh.units.clearSelection()");
      await b.mouse(p.x, p.y);
      await until2(`(() => { const s = window.ffh.S.sel; return !!s && s.x === ${mine.x} && s.y === ${mine.y}; })()`, "a click on a unit's figure to select it (iso)");
      // The hover at the clicked point (checked above to pick the unit's plot): a pixel or two
      // off it may be the transparent edge of the figure, over the plot behind.
      await b.move(p.x, p.y);
      await until2(`(() => { const h = window.ffh.mapView.overlay.hover; return !!h && h.x === ${mine.x} && h.y === ${mine.y}; })()`, "the hover on the unit's plot (iso)");
      clicked = true;
    }
  }
  const zooms = [];
  for (const k of ["-", "-", "+", "+", "+", "-"]) {
    await b.key(k);
    zooms.push(await b.eval("window.ffh.mapView.cam.ts"));
  }
  if (JSON.stringify(zooms) !== JSON.stringify([64, 48, 64, 96, 128, 96])) throw new Error(`isometric zoom steps: ${zooms}`);
  await b.eval(`window.ffh.setLayer("political")`);
  await b.eval("window.ffh.mapView.draw()");
  await b.eval(`window.ffh.setLayer("terrain")`);
  await b.eval("window.ffh.mapView.draw()");
  await shot("renderer-iso");
  // The city screen over the isometric map: its plots worked by clicking them on the map.
  await cityScreen();
  await b.eval(`window.ffh.setRenderer("flat")`);
  await until2(`window.ffh.mapView.renderer() === "flat"`, "the flat map after the isometric one");
  steps.push(`?renderer=iso: a frame of ${colours} colours, ${clicked ? "a click on a unit's figure selects it, hover, " : ""}zoom ${zooms.join(" ")}, political layer, back to the flat map`);
}

/** `?renderer=hd2d`: the HD-2D map (docs/HD2D.md), the default, on the same game: its WebGL frame
 *  is drawn and not blank, the sprites load and the units stand as cards, picking through the
 *  relief finds the plot under every plot's screen point, a click selects a unit, the hover follows
 *  the mouse, the zoom steps and a pan, the political layer, back to the flat map, and a lost WebGL
 *  context falls back to the isometric map. Software rendering is slow, so the frame loop is idle
 *  (no animation) and the internal resolution halved. */
async function rendererHd2d(url) {
  const cfg = encodeURIComponent(JSON.stringify({ animate: false, renderScale: 0.5 }));
  // `--disable-gpu` makes WebGL2 software (SwiftShader), which the renderer refuses by default
  // (docs/R3D.md §1); `force3d=1` overrides the guard so the test still exercises the HD-2D map.
  await b.goto(`${url}/?renderer=hd2d&r3d=${cfg}&force3d=1`);
  await until2("window.ffh && window.ffh.ready", "the client to boot (hd2d)");
  await waitHuman("the game in the HD-2D map");
  await answerPopups(false);
  await until2(`window.ffh.mapView.renderer() === "hd2d" && !!window.ffh.mapView.r3d.cam`, "the HD-2D map's first frame", 180000);
  await until2(`window.ffh.mapView.r3d.sprites.atlas.pending === 0`, "the HD-2D sprites to load", 60000);
  const frame = await b.eval(`(() => {
    const r = window.ffh.mapView.r3d;
    r.render(1);
    const gl = r.gl;
    const w = 48, h = 48, x = (r.canvas.width - w) >> 1, y = (r.canvas.height - h) >> 1;
    const px = new Uint8Array(w * h * 4);
    gl.readPixels(x, y, w, h, gl.RGBA, gl.UNSIGNED_BYTE, px);
    const colours = new Set();
    for (let i = 0; i < px.length; i += 4) colours.add((px[i] << 16) | (px[i + 1] << 8) | px[i + 2]);
    return { colours: colours.size, cards: r.sprites.bufs.units?.n ?? 0, statics: r.sprites.bufs.static?.n ?? 0 };
  })()`);
  if (frame.colours < 16) throw new Error(`the HD-2D frame is nearly blank (${frame.colours} colours mid-view)`);
  if (frame.cards < 1) throw new Error("the HD-2D map stands no unit as a card");
  // Picking: the plot under each in-view plot's centre on screen is that plot (the ground's relief
  // and the camera's perspective do not shift the logical grid) -- unless nearer ground hides that
  // centre (a peak in front, under the map's low camera), where the click finds what is seen.
  const pick = await b.eval(`(() => {
    const mv = window.ffh.mapView, r = mv.r3d, S = window.ffh.S;
    const c = mv.center();
    let n = 0, hidden = 0, bad = [];
    for (let dy = -3; dy <= 3; dy++) for (let dx = -4; dx <= 4; dx++) {
      const x = ((c.x + dx) % S.map.w + S.map.w) % S.map.w, y = c.y + dy;
      if (y < 0 || y >= S.map.h || S.map.vis[y * S.map.w + x] === 0) continue;
      const p = r.screenOf(x, y);
      if (p.x < 0 || p.y < 0 || p.x > mv.vw || p.y > mv.vh) continue;
      const q = r.screenToMap(p.x, p.y);
      n++;
      if (q && q.x === x && q.y === y) continue;
      // How far along the ray the ground was met, against the plot's centre (both on the ray).
      const [o, d] = r.ray(r.camera(), p.x, p.y), g = r.groundAt(p.x, p.y);
      const along = (wx, wz) => Math.hypot(wx - o[0], wz - o[2]);
      if (g && along(g[0], -g[1]) < along(r.nearX(x + 0.5), -(y + 0.5)) - 0.01) hidden++;
      else bad.push([x, y, q && [q.x, q.y]]);
    }
    return { n, hidden, bad };
  })()`);
  if (pick.n < 10 || pick.bad.length) throw new Error(`HD-2D picking: ${pick.bad.length} of ${pick.n} plots picked wrong: ${JSON.stringify(pick.bad.slice(0, 5))}`);
  // A click on one of our units selects it.
  const mine = await b.eval(`(() => { const S = window.ffh.S; const u = S.view.units.find((u) => u.owner === S.view.me.player); return u ? { x: u.x, y: u.y } : null; })()`);
  if (mine) {
    await b.eval("window.ffh.units.clearSelection && window.ffh.units.clearSelection()");
    const p = await plotPos(mine.x, mine.y);
    await b.mouse(p.x, p.y);
    await until2(`(() => { const s = window.ffh.S.sel; return !!s && s.x === ${mine.x} && s.y === ${mine.y}; })()`, "a click on a unit to select it (HD-2D)");
    // The hover follows the mouse.
    await b.move(p.x + 3, p.y + 2);
    await until2(`(() => { const h = window.ffh.mapView.overlay.hover; return !!h && h.x === ${mine.x} && h.y === ${mine.y}; })()`, "the hover on the unit's plot (HD-2D)");
  }
  // The zoom steps (pixels a plot) and back, through the renderer's own steps; a key pans.
  const keys = ["-", "-", "+", "+", "+", "-"];
  const zs = await b.eval("window.ffh.mapView.zooms()");
  let ts = await b.eval("window.ffh.mapView.cam.ts");
  const want = keys.map((k) => (ts = zs[Math.max(0, Math.min(zs.length - 1, zs.indexOf(ts) + (k === "+" ? 1 : -1)))]));
  const zooms = [];
  for (const k of keys) {
    await b.key(k);
    zooms.push(await b.eval("window.ffh.mapView.cam.ts"));
  }
  if (JSON.stringify(zooms) !== JSON.stringify(want)) throw new Error(`HD-2D zoom steps: ${zooms}, not ${want}`);
  const before = await b.eval("[window.ffh.mapView.cam.cx, window.ffh.mapView.cam.cy]");
  await b.key("ArrowLeft");
  const after = await b.eval("[window.ffh.mapView.cam.cx, window.ffh.mapView.cam.cy]");
  if (before[0] === after[0]) throw new Error("the arrow key did not pan the HD-2D map");
  await b.eval(`window.ffh.setLayer("political")`);
  await until2("window.ffh.mapView.r3d.scene.overlayOpts.political === 1", "the political layer in HD-2D");
  await b.eval(`window.ffh.setLayer("terrain")`);
  await b.eval("window.ffh.mapView.r3d.render(1)");
  await shot("renderer-hd2d");
  // The city screen over the HD-2D map (citywork.js on its HUD): a token per citizen in the panel,
  // a worked plot clicked off and on on the 3D map.
  const city = await S("S.view.cities.find((c) => c.owner === S.view.me.player) || null");
  let cityStep = "no city for the city screen";
  if (city) {
    await b.eval(`window.ffh.emit("open-city", ${city.id})`);
    await dialog(city.name);
    await until2(`!!document.querySelector(".modal.city-overlay .cpeople")`, "the city screen's citizens (HD-2D)");
    const tokens = await b.eval(`document.querySelectorAll(".modal.city-overlay .cpeople .cperson").length`);
    if (tokens !== city.size) throw new Error(`the city screen shows ${tokens} citizen tokens for a city of size ${city.size}`);
    await cityOverlay(city);
    cityStep = `the city screen (${tokens} citizen tokens, a plot clicked off and on on the 3D map)`;
  }
  // Back to the flat map: the WebGL canvas goes.
  await b.eval(`window.ffh.setRenderer("flat")`);
  await until2(`window.ffh.mapView.renderer() === "flat" && !document.querySelector("canvas.map3d")`, "the flat map after the HD-2D map");
  // A lost WebGL context (a driver reset) hands the map to the HD-2D map's fallback, the isometric
  // one; then back to the flat map for what follows.
  await b.eval(`window.ffh.setRenderer("hd2d")`);
  await until2(`window.ffh.mapView.renderer() === "hd2d" && !!window.ffh.mapView.r3d.cam && document.querySelectorAll("canvas.map3d").length === 1`, "the HD-2D map again", 180000);
  const canLose = await b.eval(`(() => { const x = window.ffh.mapView.r3d.gl.getExtension("WEBGL_lose_context"); if (x) x.loseContext(); return !!x; })()`);
  if (canLose) await until2(`window.ffh.mapView.renderer() === "iso" && !document.querySelector("canvas.map3d")`, "the isometric map after the HD-2D map's context was lost");
  await b.eval(`window.ffh.setRenderer("flat")`);
  await until2(`window.ffh.mapView.renderer() === "flat" && !document.querySelector("canvas.map3d")`, "the flat map after the HD-2D map");
  steps.push(`?renderer=hd2d: a frame of ${frame.colours} colours mid-view, ${frame.cards} unit cards and ${frame.statics} other cards, ${pick.n} plots picked right through the relief (${pick.hidden} hidden behind nearer ground), click-select, hover, zoom ${zooms.join(" ")}, pan, political layer, ${cityStep}, back to the flat map${canLose ? ", a lost WebGL context falls back to the isometric map" : " (no WEBGL_lose_context: context loss not checked)"}`);
}

/** Records the page's POST bodies in `window.__posts` (from now on). */
async function recordPosts() {
  await b.eval(`(() => {
    if (!window.__recording) {
      window.__recording = true;
      const f = window.fetch.bind(window);
      window.fetch = (u, o) => {
        if (o && o.method === "POST") try { window.__posts.push(JSON.parse(o.body)); } catch {}
        return f(u, o);
      };
    }
    window.__posts = [];
  })()`);
}
const posted = () => b.eval(`window.__posts.filter((p) => p.k === "cmd")`);

/** Tab (Civ4's W; "Next") reaches every group the cycle selects (`selectable`: C++
 *  `readyToSelect()`), not just the two nearest each other (P5 review). */
async function cycleAll() {
  const ready = await S("S.view.groups.filter((g) => g.selectable).map((g) => g.id)");
  if (ready.length < 2) return steps.push(`Tab: ${ready.length} group waiting, nothing to cycle`);
  const seen = new Set([await S("S.sel ? S.units.get(S.sel.units[0]).group : null")]);
  for (let k = 0; k < 2 * ready.length; k++) {
    await b.key("Tab");
    await new Promise((r) => setTimeout(r, 120));
    seen.add(await S("S.sel ? S.units.get(S.sel.units[0]).group : null"));
  }
  const missed = ready.filter((g) => !seen.has(g));
  if (missed.length) throw new Error(`Tab never selected groups ${missed} of ${ready}`);
  steps.push(`Tab selected all ${ready.length} waiting groups`);
}

/** A hotkey pressed right after the selection changed acts on the new selection, never with the
 *  previous selection's actions (P5 review): select the settler, see its Found action, then in
 *  one tick select another group and press B (nothing to found: nothing is sent) or Space
 *  (that group skips). */
async function staleSelection() {
  const pick = await S(`(() => {
    const me = S.view.me.player;
    const found = (u) => S.data.tables.UnitType[u.type].found;
    const settler = S.view.units.find((u) => u.owner === me && found(u));
    const other = settler && S.view.units.find((u) => u.owner === me && u.group !== settler.group && !found(u) && S.view.pending.ready_groups.includes(u.group));
    return other ? { settler: settler.group, other: other.group, units: S.groups.get(other.group).units } : null;
  })()`);
  if (!pick) return steps.push("no second group for the selection check");
  await b.eval(`window.ffh.units.selectGroup(${pick.settler})`);
  await until2(`!!document.querySelector('#unit-panel button.action[data-type="MISSION_FOUND"]:not([disabled])')`, "the settler's Found action");
  await recordPosts();
  const stale = await b.eval(`(() => {
    window.ffh.units.selectGroup(${pick.other});
    const shown = !!document.querySelector('#unit-panel button.action[data-type="MISSION_FOUND"]');
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "b", bubbles: true }));
    return shown;
  })()`);
  if (stale) throw new Error("the settler's Found action is drawn under the other group");
  await new Promise((r) => setTimeout(r, 500));
  let sent = await posted();
  if (sent.length) throw new Error(`B after the selection changed sent ${JSON.stringify(sent)}`);
  if (await S("S.view.cities.some((c) => c.owner === S.view.me.player)")) throw new Error("a city was founded");
  await b.eval(`window.ffh.units.selectGroup(${pick.settler})`);
  await until2(`!!document.querySelector('#unit-panel button.action[data-type="MISSION_FOUND"]:not([disabled])')`, "the settler's Found action again");
  await b.eval(`(() => {
    window.ffh.units.selectGroup(${pick.other});
    document.dispatchEvent(new KeyboardEvent("keydown", { key: " ", bubbles: true }));
  })()`);
  await until(async () => (sent = await posted()).length > 0, "the skip of the other group");
  if (sent.length !== 1 || sent[0].c !== "mission" || JSON.stringify(sent[0].units) !== JSON.stringify(pick.units)) throw new Error(`Space after the selection changed sent ${JSON.stringify(sent)} (want a mission of ${pick.units})`);
  steps.push("hotkeys right after a selection change act on the new selection");
  await new Promise((r) => setTimeout(r, 300));
  await b.eval("window.ffh.units.clearSelection()");
}

async function foundCity() {
  const settler = await S(`(() => { const u = S.view.units.find((u) => u.owner === S.view.me.player && S.data.tables.UnitType[u.type].found); return u || null; })()`);
  if (!settler) throw new Error("no settler");
  const p = await plotPos(settler.x, settler.y);
  await b.mouse(p.x, p.y);
  await until2(`window.ffh.S.sel && window.ffh.S.sel.units.includes(${settler.id})`, "the settler selected");
  await until2(`!!document.querySelector('#unit-panel button.action[data-type="MISSION_FOUND"]:not([disabled])')`, "the Found action");
  await b.key("b");
  await until2(`window.ffh.S.view.cities.some((c) => c.owner === window.ffh.S.view.me.player)`, "a city");
  steps.push("founded a city with B");
  // The research popup, then the city's production chooser (C++ order).
  await until(async () => (await modalTitles()).length > 0, "the popups after founding");
  await shot("research-popup");
  await answerPopups();
  await shot("after-popups");
  const research = await S("S.view.me.research");
  if (!research) throw new Error("no research chosen through the popup");
  const city = await S("S.view.cities.find((c) => c.owner === S.view.me.player)");
  if (!city.production) throw new Error("no production chosen through the popup");
}

/** The city's production queue: no ✕ on the only order (the exe pops only from a longer queue,
 *  P5 review); Shift-click appends, then ✕ removes the appended order. */
async function cityQueue() {
  const city = await S("S.view.cities.find((c) => c.owner === S.view.me.player)");
  await b.eval(`window.ffh.emit("open-city", ${city.id})`);
  const count = (what) => `document.querySelectorAll("#modals .backdrop:not(.under) ol.queue ${what}").length`;
  await until2(`${count("li")} === 1 && !document.querySelector("#modals ol.queue li.dim")`, "the city's queue of one order");
  if (await b.eval(count("button"))) throw new Error("a remove button on the only order");
  await b.keyDown("Shift");
  await click("#modals .backdrop:not(.under) button.build[data-order]:not([disabled])");
  await b.keyUp("Shift");
  await until2(`${count("li")} === 2 && ${count("button")} === 2`, "the appended order with remove buttons");
  await click('#modals .backdrop:not(.under) ol.queue button[data-index="1"]');
  await until2(`${count("li")} === 1 && ${count("button")} === 0`, "the appended order removed");
  await b.key("Escape");
  await until(async () => !(await modalTitles()).length, "the city dialog closed");
  steps.push("city queue: appended with Shift, removed with ✕, no ✕ on the only order");
}

/** This game's armies (docs/ARMIES.md; the new-game screen starts with them on): an army unit's
 *  panel has the Army section, F5 opens the Armies screen (an army renamed there), and the city
 *  screen has the garrison line. */
async function armiesUi() {
  const unit = await S(`(() => { const S = window.ffh.S; const me = S.view.me.player; return S.view.units.find((u) => u.owner === me && u.army_unit) || null; })()`);
  if (!unit) return steps.push("armies: no army unit to try");
  await b.eval(`window.ffh.units.select([${unit.id}])`);
  await until2(`!!document.querySelector('#unit-panel button.action[data-kind="army"]')`, "the unit panel's army actions");
  await shot("army-actions");
  await b.eval(`window.ffh.units.clearSelection()`);
  await b.key("F5");
  await until(async () => (await modalTitles()).includes("Armies"), "the Armies screen");
  const armies = await S("window.ffh.S.view.armies.length");
  await until2(`document.querySelectorAll("#modals .army-card").length === ${armies} && !!document.querySelector("#modals ul.garrisons")`, "every army and the garrisons listed");
  let renamed = "";
  if (armies) {
    await b.eval(`(() => { const i = document.querySelector("#modals .army-card input.army-name"); i.value = "Smoke Host"; i.dispatchEvent(new Event("change")); })()`);
    await until2(`window.ffh.S.view.armies.some((a) => a.name === "Smoke Host")`, "the army renamed");
    renamed = ", an army renamed";
  }
  await shot("armies-screen");
  await b.key("Escape");
  await until(async () => !(await modalTitles()).length, "the Armies screen closed");
  const city = await S("S.view.cities.find((c) => c.owner === S.view.me.player)");
  await b.eval(`window.ffh.emit("open-city", ${city.id})`);
  await until2(`/^Garrison: /.test(document.querySelector("#modals .backdrop:not(.under) .army-garrison")?.textContent ?? "")`, "the city's garrison line");
  await b.key("Escape");
  await until(async () => !(await modalTitles()).length, "the city dialog closed");
  steps.push(`armies: the panel's army actions, F5 lists ${armies} arm${armies === 1 ? "y" : "ies"}${renamed}; the city's garrison`);
}

/** This game's governors (docs/GOVERNORS.md): the game starts in Despotism, where a city is run by
 *  hand until it is handed to a governor: the city screen's Governance section says so and its
 *  toggle hands the capital over and takes it back; F9's Governors screen is the mode line and
 *  the list of the cities run by hand. */
async function governorsUi() {
  const city = await S("S.view.cities.find((c) => c.owner === S.view.me.player)");
  await b.eval(`window.ffh.emit("open-city", ${city.id})`);
  const section = `#modals .backdrop:not(.under) .section.governance`;
  await until2(`!!document.querySelector(${q(section)})`, "the city's Governance section");
  const text = await b.eval(`document.querySelector(${q(section)}).textContent`);
  if (!/Run by hand/.test(text)) throw new Error(`the capital is not run by hand: ${text}`);
  await clickSteady(`${section} button.govern-toggle`);
  await until2(`/^Governed\\. Role: /.test(document.querySelector(${q(`${section} p`)})?.textContent ?? "")`, "the capital handed to a governor");
  await until2(`/Run by hand/.test(document.querySelector(${q(`${section} button.govern-toggle`)})?.textContent ?? "")`, "the toggle to take it back");
  await clickSteady(`${section} button.govern-toggle`);
  await until2(`/^Run by hand\\./.test(document.querySelector(${q(`${section} p`)})?.textContent ?? "")`, "the capital taken back");
  await b.key("Escape");
  await until(async () => !(await modalTitles()).length, "the city dialog closed");
  await b.key("F9");
  await until(async () => (await modalTitles()).includes("Governors"), "the Governors screen");
  const n = await S("S.view.cities.filter((c) => c.owner === S.view.me.player).length");
  await until2(`document.querySelectorAll("#modals table.governors tbody tr").length === ${n}`, "every city listed");
  const mode = await b.eval(`document.querySelector("#modals .governors-mode")?.textContent ?? ""`);
  if (!/^Government: .+\. Governed: 0 of \d+ cit(y|ies)\.$/.test(mode)) throw new Error(`the Governors screen's mode line: ${mode}`);
  await shot("governors-screen");
  await b.key("Escape");
  await until(async () => !(await modalTitles()).length, "the Governors screen closed");
  steps.push(`governors: the capital run by hand, handed to a governor and taken back from the city screen; F9 says "${mode}" and lists ${n} cit${n === 1 ? "y" : "ies"}`);
}

/** Governors v2 under a governed government (`stage governors`: Aristocracy, two governed cities,
 *  an army by the capital): F9 has the mode line, a priority toggled, a role card per city; F9's
 *  Empire order picks a unit, then the city (the suggestion pre-selected: one click), and the
 *  order is in the city's queue; a second one is ordered with a click on an outlined city on the
 *  map; the capital's city screen offers empire orders only and says so; the civics screen's
 *  preview of Despotism says the cities stay governed. */
async function stagedGovernors(bin, saves) {
  const st = await loadStaged(bin, saves, "governors");
  await b.key("F9");
  await until(async () => (await modalTitles()).includes("Governors"), "the Governors screen");
  await until2(`document.querySelectorAll("#modals .role-card").length === 2`, "a role card per governed city");
  const mode = await b.eval(`document.querySelector("#modals .governors-mode")?.textContent ?? ""`);
  if (!/Every city is run by a governor\.$/.test(mode)) throw new Error(`the Governors screen's mode line: ${mode}`);
  const card = await b.eval(`document.querySelector("#modals .role-card").textContent`);
  if (!/Role: /.test(card) || !/Plan: /.test(card) || !/Other roles: /.test(card)) throw new Error(`a role card: ${card}`);
  await click(`#modals label.priority[data-role="1"] input`);
  await until2(`(async () => (await window.ffh.api.query("governors")).priorities.includes(1))()`, "a priority set");
  await until2(`!!document.querySelector('#modals label.priority[data-role="1"] input:checked')`, "the priority ticked");
  await shot("governors-governed");
  await b.key("Escape");
  await until(async () => !(await modalTitles()).length, "the Governors screen closed");
  // F9's Empire order -> the unit -> the city (suggested) -> one click.
  const onOrder = `(async () => { let n = 0; for (const c of [${st.capital}, ${st.city}]) n += (await window.ffh.api.query("city", { city: c })).queue.filter((o) => o.empire).length; return n; })()`;
  const orderUnit = async () => {
    await b.key("F9");
    await until(async () => (await modalTitles()).includes("Governors"), "the Governors screen");
    await clickSteady(`#modals button.empire-order`);
    await dialog("Empire order");
    // (An item both governed cities can build: the second order is placed in `st.city` on the map.)
    await clickSteady(`${TOP} button.empire-item[data-order="0"]:not([disabled])[title^="2 governed"]`);
    await dialog(/: which city\?$/);
    await until2(`document.querySelectorAll(${q(`${TOP} tr.empire-city.picked`)}).length === 1 && /suggested/.test(document.querySelector(${q(`${TOP} tr.empire-city.picked`)}).textContent)`, "the suggested city pre-selected");
  };
  await orderUnit();
  await shot("empire-order-city");
  await click(`${TOP} .modal-buttons button.primary`);
  await until2(`(async () => (await ${onOrder}) === 1)()`, "the empire order placed");
  await b.key("Escape");
  await until(async () => !(await modalTitles()).length, "the Governors screen closed");
  // A second one through the map: the capable cities outlined, a click on one orders it there.
  await orderUnit();
  await clickSteady(`${TOP} .modal-buttons button:nth-child(2)`);
  await until(async () => !(await modalTitles()).length, "the screens closed for the map");
  await until2(`document.body.classList.contains("picking")`, "the city pick on the map");
  await new Promise((r) => setTimeout(r, 500));
  await shot("empire-order-map");
  const at = await S(`[S.cities.get(${st.city}).x, S.cities.get(${st.city}).y]`);
  const p = await plotPos(at[0], at[1]);
  await b.mouse(p.x, p.y);
  await until2(`(async () => (await ${onOrder}) === 2)()`, "the second unit on order, from the map");
  // The capital's city screen: empire orders only, and the line that says so.
  await b.eval(`window.ffh.emit("open-city", ${st.capital})`);
  await until2(`/The governor builds the rest/.test(document.querySelector(${q(`${TOP} .governed-note`)})?.textContent ?? "")`, "the governed city's production note");
  await until2(`/Role: /.test(document.querySelector(${q(`${TOP} .section.governance`)})?.textContent ?? "")`, "the city's role");
  await shot("city-governed");
  await b.key("Escape");
  await until(async () => !(await modalTitles()).length, "the city dialog closed");
  // Civics: Despotism's preview says the cities stay governed.
  const despotism = await S(`S.data.tables.CivicType.findIndex((t) => t.type === "CIVIC_DESPOTISM")`);
  await b.key("F3");
  await dialog("Civics");
  await clickSteady(`${TOP} button.civic[data-civic="${despotism}"]`);
  await until2(`/Your cities stay governed until you take them back\\./.test(document.querySelector(${q(`${TOP} .civic-rule-change`)})?.textContent ?? "")`, "the civics preview of who runs the cities");
  await closeDialog("Civics");
  steps.push(`governors (stage governors): "${mode}"; a priority set, a role card per city; an empire order from F9 in one click on the suggestion, a second by a click on an outlined city on the map; the governed city screen; the civics preview`);
}

async function moveUnit() {
  const unit = await S(`(() => { const S = window.ffh.S; const me = S.view.me.player; return S.view.units.find((u) => u.owner === me && u.moves > 0 && S.data.tables.UnitType[u.type].attack > 0) || null; })()`);
  if (!unit) return steps.push("no unit to move");
  const p = await plotPos(unit.x, unit.y);
  await b.mouse(p.x, p.y);
  await until2(`window.ffh.S.sel && window.ffh.S.sel.units.includes(${unit.id})`, "the unit selected");
  // A land plot two steps away with a path.
  const target = await b.eval(`(async () => {
    const S = window.ffh.S;
    for (const [dx, dy] of [[2,0],[-2,0],[0,2],[0,-2],[2,1],[-2,-1],[1,2],[-1,-2],[1,0],[-1,0],[0,1],[0,-1]]) {
      const x = (${unit.x} + dx + S.map.w) % S.map.w, y = ${unit.y} + dy;
      if (y < 0 || y >= S.map.h) continue;
      const r = await window.ffh.api.query("path", { units: [${unit.id}], x, y });
      if (r.ok && r.declare_war_team === null && !r.attack) return { x, y };
    }
    return null;
  })()`);
  if (!target) return steps.push("no reachable plot near the unit");
  const t = await plotPos(target.x, target.y);
  await b.move(t.x - 3, t.y - 3);
  await b.move(t.x, t.y);
  await until2(`(() => { const p = window.ffh.mapView.overlay.path; return p && p.ok && p.nodes.length > 1; })()`, "the path preview");
  await until2(`!document.querySelector("#mapwrap .tooltip").hidden`, "the tooltip");
  await shot("path-preview");
  await b.mouse(t.x, t.y, "right");
  await until2(`(() => { const u = window.ffh.S.units.get(${unit.id}); return !u || u.x !== ${unit.x} || u.y !== ${unit.y} || window.ffh.S.view.groups.some((g) => g.units.includes(${unit.id}) && g.missions.length); })()`, "the unit to move");
  steps.push(`moved unit ${unit.id} toward (${target.x}, ${target.y}) with a right-click`);
}

/** Enter while groups wait selects the next one and does not end the turn (Civ4: CONTROL_ENDTURN
 *  only while the end-turn message is up, else CONTROL_CYCLEUNIT; P6 review). */
async function enterCycles() {
  const waiting = await S("S.view.groups.filter((g) => g.selectable).map((g) => g.id)");
  if (!waiting.length) return steps.push("Enter: no group waiting");
  if (await S("window.ffh.S.status.phase !== 'human'")) return steps.push("Enter: not the player's turn");
  await recordPosts();
  await b.key("Enter");
  await until2(`(() => { const S = window.ffh.S; const g = S.sel && S.units.get(S.sel.units[0]); return !!g && ${JSON.stringify(waiting)}.includes(g.group); })()`, "Enter to select a waiting group");
  await new Promise((r) => setTimeout(r, 400));
  const sent = (await posted()).filter((c) => c.c === "end_turn");
  if (sent.length) throw new Error(`Enter ended the turn while ${waiting.length} groups waited`);
  if ((await modalTitles()).includes("End the turn?")) throw new Error("Enter asked to end the turn while groups waited");
  steps.push(`Enter with ${waiting.length} groups waiting: the next one selected, the turn not ended`);
}

/** Ends `n` turns with the End turn button (the gate when units wait: end anyway). */
async function endTurns(n) {
  await enterCycles();
  for (let k = 0; k < n; k++) {
    const turn = await S("S.status.turn");
    await click("#end-turn");
    // The end-turn gate when units wait for orders: end anyway.
    await new Promise((r) => setTimeout(r, 400));
    const titles = await modalTitles();
    if (titles.includes("End the turn?")) {
      if (k === 0) await shot("end-turn-gate");
      await click('#modals .modal-buttons button:not(.primary):last-child');
    }
    await until2(`(() => { const S = window.ffh.S; return S.status && (S.status.turn > ${turn} || S.status.phase === "decision"); })()`, `turn ${turn + 1}`, 60000);
    await waitHuman(`turn ${turn + 1}`);
    await answerPopups();
    steps.push(`ended turn ${turn}`);
  }
  await b.eval(`document.querySelector('#bottom-tabs button[data-tab="report"]').click()`);
  await shot("turn-report");
  const report = await S("S.report");
  if (!report) throw new Error("no turn report");
}

const TOP = "#modals .backdrop:not(.under)";
const q = (sel) => JSON.stringify(sel);
/** Waits for the dialog titled `title`, or one matching the regex. */
const dialog = (title) => until(async () => (await modalTitles()).some((t) => (title instanceof RegExp ? title.test(t) : t === title)), `the dialog ${title}`);
async function closeDialog(title) {
  await b.key("Escape");
  await until(async () => !(await modalTitles()).includes(title), `the dialog ${title} closed`);
}

/** The city screen (P6): a worked plot clicked stops being worked (a specialist instead, the
 *  citizens' automation off), clicked again it is worked; the automation back on. With the
 *  isometric map the plots are clicked on the map, which frames the city (Civ4's city view). */
async function cityScreen() {
  const city = await S("S.view.cities.find((c) => c.owner === S.view.me.player) || null");
  if (!city) return steps.push("no city for the city screen");
  const p = await plotPos(city.x, city.y);
  await b.dblclick(p.x, p.y);
  await dialog(city.name);
  if (await b.eval("!!(window.ffh.mapView.iso || window.ffh.mapView.r3d)")) return cityOverlay(city);
  const screen = `${TOP} .modal.city-screen`;
  await until2(`!!document.querySelector(${q(`${screen} .cgrid .cplot.centre`)})`, "the city screen's plots");
  await shot("city-screen");
  const worked = await b.eval(`(() => { const e = document.querySelector(${q(`${screen} .cplot.worked:not(.centre)`)}); return e ? e.dataset.i : null; })()`);
  if (worked === null) {
    steps.push("city screen: no worked plot to click");
  } else {
    const sel = `${screen} .cplot[data-i="${worked}"]`;
    await click(sel);
    await until2(`(() => { const e = document.querySelector(${q(sel)}); return e && !e.classList.contains("worked"); })()`, "the plot no longer worked");
    await until2(`!!document.querySelector(${q(`${screen} .slot.full`)}) && !document.querySelector("#city-auto-citizens").checked`, "a specialist in a slot and the automation off");
    await shot("city-specialist");
    await click(sel);
    await until2(`(() => { const e = document.querySelector(${q(sel)}); return e && e.classList.contains("worked"); })()`, "the plot worked again");
    await click("#city-auto-citizens");
    await until2(`document.querySelector("#city-auto-citizens").checked`, "the automation back on");
    steps.push(`city screen: plot ${worked} clicked off (a specialist) and on, the automation off and on`);
  }
  await closeDialog(city.name);
}

/** The city screen over the isometric map: the city's plots worked by clicking them on the map. */
async function cityOverlay(city) {
  const o = "window.ffh.mapView.overlay.city";
  await until2(`!!${o} && ${o}.id === ${city.id} && !window.ffh.mapView.anim`, "the city's plots on the map");
  await shot("city-screen");
  const worked = await b.eval(`(() => { const q = ${o}.plots.find((p) => p.worked && p.i !== 0); return q ? { i: q.i, x: q.x, y: q.y } : null; })()`);
  if (!worked) {
    steps.push("city screen (map): no worked plot to click");
  } else {
    const at = () => b.eval(`(() => { const m = window.ffh.mapView; const p = m.screenOf(${worked.x}, ${worked.y}); const r = document.querySelector("canvas.map").getBoundingClientRect(); return { x: p.x + r.left, y: p.y + r.top }; })()`);
    const isWorked = `(() => { const c = ${o}; return !!c && c.plots.find((p) => p.i === ${worked.i}).worked; })()`;
    let q = await at();
    await b.mouse(q.x, q.y);
    await until2(`!${isWorked}`, "the plot no longer worked (clicked on the map)");
    await until2(`!!document.querySelector(".modal.city-overlay .slot.full") && !document.querySelector("#city-auto-citizens").checked`, "a specialist in a slot and the automation off");
    await shot("city-specialist");
    q = await at();
    await b.mouse(q.x, q.y);
    await until2(isWorked, "the plot worked again");
    await click("#city-auto-citizens");
    await until2(`document.querySelector("#city-auto-citizens").checked`, "the automation back on");
    steps.push(`city screen (map): plot ${worked.i} clicked off (a specialist) and on on the map, the automation off and on`);
  }
  await closeDialog(city.name);
  await until2(`!${o}`, "the map back from the city");
}

/** The empire screens (P6) through their keys: the tech tree, civics, religion, the sliders,
 *  diplomacy, the cities list. */
async function empireScreens() {
  // F6: the full-screen tech tree; clicking a tech inspects it in the right-hand sidebar,
  // clicking an unlock opens the recursive inspector tray, and Research now starts researching.
  await b.key("F6");
  await dialog("Technology");
  await until2(`document.querySelectorAll(${q(`${TOP} button.tech`)}).length > 10`, "the techs");
  await until2(`!!document.querySelector(${q(`${TOP} .ti-sidebar .ti-title`)})`, "the right-hand tech details sidebar");
  await shot("tech-tree");
  const tech = await b.eval(`(() => { const e = [...document.querySelectorAll(${q(`${TOP} button.tech.can`)})].find((x) => !x.classList.contains("researching")); return e ? Number(e.dataset.tech) : null; })()`);
  if (tech !== null) {
    await click(`${TOP} button.tech[data-tech="${tech}"]`);
    await until2(`!!document.querySelector(${q(`${TOP} button.tech.selected[data-tech="${tech}"]`)})`, "the tech selected in the tree");
    // Open an unlock card into the recursive inspector tray if the selected tech has one, and recurse one level deeper.
    const hasUnlock = await b.eval(`!!document.querySelector(${q(`${TOP} .ti-sidebar [data-open-kind]`)})`);
    if (hasUnlock) {
      await click(`${TOP} .ti-sidebar [data-open-kind]`);
      await until2(`document.querySelectorAll(${q(`${TOP} .ti-tray .ti-pane`)}).length === 1`, "the first recursive inspector pane");
      const hasChild = await b.eval(`!!document.querySelector(${q(`${TOP} .ti-tray .ti-pane [data-child-kind]`)})`);
      if (hasChild) {
        await click(`${TOP} .ti-tray .ti-pane [data-child-kind]`);
        await until2(`document.querySelectorAll(${q(`${TOP} .ti-tray .ti-crumb[data-crumb-idx]`)}).length === 2`, "the second recursive inspector pane");
        await b.key("Escape");
        await until2(`document.querySelectorAll(${q(`${TOP} .ti-tray .ti-crumb[data-crumb-idx]`)}).length === 1`, "Esc closed the deepest inspector pane");
      }
      await b.key("Escape");
      await until2(`document.querySelector(${q(`${TOP} .ti-tray`)})?.classList.contains("hidden")`, "Esc closed the inspector tray while keeping the tech tree open");
      await new Promise((r) => setTimeout(r, 200));
    }
    await click(`${TOP} button[data-tech-action="research"]:not([disabled])`);
    await until2(`(() => { const r = window.ffh.S.view.me.research; return !!r && r.tech === ${tech}; })()`, "the research picked in the tech tree");
    await until2(`!!document.querySelector(${q(`${TOP} button.tech.researching[data-tech="${tech}"]`)})`, "the tree showing it");
    steps.push(`tech tree (F6): inspected & researching ${tech}`);
  }
  await closeDialog("Technology");
  // The top bar's research button opens the tree too. Inspiration (docs/PORTING.md, "Inspiration"):
  // the tech lanes' names on the bands, no doctrine left anywhere, and the tree's Inspiration line
  // as the server's state says. This game is short of the first draw (the line gives its turn);
  // after a draw the line names the Inspired techs, the tree badges them and the top bar counts
  // them -- checked here only if the server reports a draw.
  await click("#research-button");
  await dialog("Technology");
  await until2(`!!document.querySelector(${q(`${TOP} .inspiration-line`)})`, "the tree's Inspiration line");
  await until2(`document.querySelectorAll(${q(`${TOP} .tree-lane-name`)}).length > 1`, "the tech lanes' bands");
  const lanes = await b.eval(`[...document.querySelectorAll(${q(`${TOP} .tree-lane-name`)})].map((e) => e.title)`);
  if (!lanes.some((n) => /^arcane$/i.test(n))) throw new Error(`the tech lanes' names: ${lanes.join(", ")}`);
  if (await b.eval(`!!document.querySelector("#doctrine-button, [data-paths], [data-path]")`)) throw new Error("a doctrine control is still drawn");
  const insp = await b.eval(`(async () => { const t = await window.ffh.api.query("techs"); return { insp: t.inspiration, targets: t.techs.filter((x) => x.inspired_target).map((x) => x.tech), sped: t.techs.filter((x) => !x.has && !x.disabled && x.research_mods?.inspired).map((x) => x.tech) }; })()`);
  // Every tech Inspiration multiplies is lit (the violet look), and no other.
  const lit = await b.eval(`[...document.querySelectorAll(${q(`${TOP} button.tech:is(.inspired, .inspired-target)`)})].map((e) => Number(e.dataset.tech)).sort((a, b) => a - b)`);
  if (JSON.stringify(lit) !== JSON.stringify([...insp.sped].sort((a, b) => a - b))) throw new Error(`the lit techs ${JSON.stringify(lit)} are not those Inspiration multiplies ${JSON.stringify(insp.sped)}`);
  if (!insp.insp || !Number.isInteger(insp.insp.next)) throw new Error(`the techs query's inspiration: ${JSON.stringify(insp.insp)}`);
  // (The line's aria-label is its text: its tech names are buttons, which the bitmap look letters.)
  const line = await b.eval(`document.querySelector(${q(`${TOP} .inspiration-line`)}).getAttribute("aria-label")`);
  if (!line.includes(`turn ${insp.insp.next}`)) throw new Error(`the Inspiration line does not give the next draw (turn ${insp.insp.next}): ${line}`);
  const left = insp.insp.techs.filter((x) => !x.has).map((x) => x.tech);
  if (!left.length) {
    if (!/^Next Inspired draw: turn \d+$/.test(line.trim())) throw new Error(`the Inspiration line before a draw: ${line}`);
    if (await b.eval(`!!document.querySelector("#inspired-button")`)) throw new Error("the top bar shows Inspired techs before a draw");
    if (await b.eval(`!!document.querySelector(${q(`${TOP} button.tech.inspired-target, ${TOP} button.tech.inspired`)})`)) throw new Error("the tree marks Inspired techs before a draw");
    steps.push(`Inspiration: the tree's lanes (${lanes.length}) named, no doctrine; before the first draw the line says "${line.trim()}"`);
  } else {
    for (const t of insp.targets) await until2(`!!document.querySelector(${q(`${TOP} button.tech.inspired-target[data-tech="${t}"] .tech-inspired`)})`, `the Inspired badge on tech ${t}`);
    await until2(`document.querySelectorAll(${q(`${TOP} .inspiration-line button.inspired-tech`)}).length === ${left.length}`, "the Inspired techs on the line");
    await until2(`(document.querySelector("#inspired-button")?.getAttribute("aria-label") ?? "").split(", ").length === ${left.length}`, "the top bar's Inspired techs");
    steps.push(`Inspiration: the tree's lanes named, no doctrine; ${left.length} Inspired techs badged in the tree, on the line and in the top bar`);
  }
  await shot("tech-tree-inspiration");
  await closeDialog("Technology");
  // F3: civics: a pick shows the change, the revolution when it is possible.
  await b.key("F3");
  await dialog("Civics");
  await until2(`!!document.querySelector(${q(`${TOP} button.civic`)})`, "the civics");
  const civic = await b.eval(`(() => { const e = document.querySelector(${q(`${TOP} button.civic:not(.current):not([disabled])`)}); return e ? Number(e.dataset.civic) : null; })()`);
  if (civic === null) steps.push("civics (F3): no civic available");
  else {
    await click(`${TOP} button.civic[data-civic="${civic}"]`);
    await until2(`(() => { const e = document.querySelector(${q(`${TOP} button.civic[data-civic="${civic}"]`)}); return !!e && e.classList.contains("chosen") && !document.querySelector(${q(`${TOP} .civic-summary.dim`)}); })()`, "the proposed change");
    await shot("civics");
    if (await b.eval(`!document.querySelector(${q(`${TOP} .modal-buttons button.primary`)}).disabled`)) {
      await click(`${TOP} .modal-buttons button.primary`);
      // With anarchy, a question first (Cancel has the focus): answer it.
      await until(async () => { const t = await modalTitles(); return !t.includes("Civics") || t.includes("Start the revolution?"); }, "the revolution or its question");
      if ((await modalTitles()).includes("Start the revolution?")) await click(`${TOP} .modal-buttons button.primary`);
      await until(async () => { const t = await modalTitles(); return !t.includes("Civics") && !t.includes("Start the revolution?"); }, "the revolution");
      const now = await b.eval(`window.ffh.api.query("civics").then((c) => c.options.some((o) => o.civics.some((x) => x.civic === ${civic} && x.current)) || c.anarchy > 0)`);
      if (!now) throw new Error(`the revolution to civic ${civic} did not happen`);
      steps.push(`civics (F3): revolution to civic ${civic}`);
    } else steps.push(`civics (F3): civic ${civic} proposed, no revolution possible`);
  }
  if ((await modalTitles()).includes("Civics")) await closeDialog("Civics");
  // F7: religion.
  await b.key("F7");
  await dialog("Religion");
  await until2(`!!document.querySelector(${q(`${TOP} table.scores tr[data-religion]`)})`, "the religions");
  await closeDialog("Religion");
  // The sliders (the top bar's button; F2): research down a step and back.
  await click("#sliders-button");
  await dialog("Finances");
  const row = await b.eval(`(() => { const r = [...document.querySelectorAll(${q(`${TOP} table.sliders tr`)})].find((tr) => tr.querySelector("button.minus:not([disabled])")); return r ? Number(r.dataset.commerce) : null; })()`);
  if (row !== null) {
    const before = await S(`S.view.me.commerce_percent[${row}]`);
    await click(`${TOP} table.sliders tr[data-commerce="${row}"] button.minus`);
    await until2(`window.ffh.S.view.me.commerce_percent[${row}] < ${before}`, "the slider down");
    await until2(`!!document.querySelector(${q(`${TOP} table.sliders tr[data-commerce="${row}"] button.plus:not([disabled])`)})`, "the + button");
    await shot("sliders");
    await click(`${TOP} table.sliders tr[data-commerce="${row}"] button.plus`);
    await until2(`window.ffh.S.view.me.commerce_percent[${row}] === ${before}`, "the slider back");
    steps.push(`sliders: commerce ${row} ${before}% down a step and back`);
  }
  await closeDialog("Finances");
  await b.key("F2");
  await dialog("Finances");
  await closeDialog("Finances");
  // F4: diplomacy; the trade screen with a player met.
  await b.key("F4");
  await dialog("Foreign affairs");
  await until2(`!document.querySelector(${q(`${TOP} .modal-body p.dim`)}) || document.querySelector(${q(`${TOP} .modal-body p.dim`)}).textContent !== "…"`, "the players");
  if (await b.eval(`!!document.querySelector(${q(`${TOP} button[data-trade]`)})`)) {
    await click(`${TOP} button[data-trade]`);
    await dialog(/^Trade/);
    await until2(`!!document.querySelector(${q(`${TOP} .trade .trade-side`)})`, "the trade tables");
    await shot("trade");
    await b.key("Escape");
    steps.push("diplomacy (F4): the trade screen");
  } else steps.push("diplomacy (F4): nobody met yet");
  await until(async () => (await modalTitles()).includes("Foreign affairs"), "back to foreign affairs");
  await closeDialog("Foreign affairs");
  // F1: the cities.
  await b.key("F1");
  await dialog("Your cities");
  await closeDialog("Your cities");
  steps.push("empire screens: F6 tech tree, F3 civics, F7 religion, F2 sliders, F4 diplomacy, F1 cities");
}

/** The help display (?) at How to play, then its keys; the go-to mode (G, then Esc), the map layers. */
async function keysAndLayers() {
  await b.key("?");
  await dialog("Help");
  await until2(`!!document.querySelector('#modals .help-article[data-topic="play"]') && !!document.querySelector('#modals .help-topic.on[data-topic="play"]')`, "the help at How to play");
  await click(`#modals .help-topic[data-topic="keys"]`);
  await until2(`!!document.querySelector('#modals .help-article[data-topic="keys"]') && !!document.querySelector('#modals .help-topic.on[data-topic="keys"]')`, "the help at the keys");
  await closeDialog("Help");
  if (!(await S("!!S.sel"))) await b.key("Tab");
  if (await S("!!S.sel")) {
    await until2(`window.ffh.units.currentActions().length > 0`, "the selection's actions");
    if (await b.eval(`window.ffh.units.currentActions().some((a) => a.kind === "target" && a.mode === "INTERFACEMODE_GO_TO" && a.enabled)`)) {
      await b.key("g");
      await until2(`(() => { const m = window.ffh.units.currentMode(); return !!m && m.kind === "target" && m.action.mode === "INTERFACEMODE_GO_TO"; })()`, "the go-to mode (G)");
      await b.key("Escape");
      await until2(`!window.ffh.units.currentMode()`, "the go-to mode left (Esc)");
      steps.push("G: the go-to mode, Esc leaves it");
    }
  }
  // W A S D held scroll the map smoothly and leave the selection as it is (W no longer cycles).
  const view = () => b.eval(`(() => { const v = window.ffh.mapView; const S = window.ffh.S; return { cx: v.cam.cx, w: v.map.w, sel: S.sel ? S.sel.units.join() : "" }; })()`);
  // The east-west move, the short way round a wrapping map.
  const east = (v0, v1) => ((((v1.cx - v0.cx) % v0.w) + v0.w * 1.5) % v0.w) - v0.w / 2;
  for (const [k, sign] of [["d", 1], ["a", -1]]) {
    const v0 = await view();
    await b.hold(k, 350);
    // The glide eases out after the release, on the page's frames (slow while the machine is busy).
    await until2(`(() => { const s = window.ffh.mapView.scroll; return !s.raf && !s.held.size; })()`, `the map at rest after ${k.toUpperCase()}`, 20000);
    const v1 = await view();
    if (!(sign * east(v0, v1) > 0.3)) throw new Error(`${k.toUpperCase()} held did not scroll the map: ${JSON.stringify([v0, v1])}`);
    if (v1.sel !== v0.sel) throw new Error(`${k.toUpperCase()} changed the selection: ${v0.sel} -> ${v1.sel}`);
  }
  steps.push("W A S D: the map scrolls while D and A are held, the selection stays");
  for (const layer of ["political", "yield", "sea", "terrain"]) {
    await click(`#mapwrap .layers button[data-layer="${layer}"]`);
    await until2(`window.ffh.mapView.layer === "${layer}" && document.querySelector('#mapwrap .layers button[data-layer="${layer}"]').classList.contains("active")`, `the ${layer} layer`);
    if (layer !== "terrain") await shot(`layer-${layer}`);
  }
  steps.push("map layers: political, yields, sea, terrain");
  // Named seas (docs/NAVAL.md 10): the Seas screen (the menu's Seas) and a sea's panel from it.
  if (await S("(S.view.seas || []).length > 0")) {
    const shown = await b.eval(`(() => { const e = document.getElementById("btn-seas"); if (!e || e.hidden) return false; const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0; })()`);
    if (shown) await click("#btn-seas");
    else await b.eval(`window.ffh.openScreen("seas")`);
    await dialog("Seas");
    await until2(`document.querySelectorAll("#modals .modal table.seas tr[data-sea]").length > 0`, "the Seas screen's rows");
    await shot("seas-screen");
    const name = await b.eval(`document.querySelector("#modals .modal table.seas tr[data-sea] td.sea-name").textContent`);
    await click("#modals .modal table.seas tr[data-sea] td button");
    await dialog(name);
    await until2(`!!document.querySelector("#modals .sea-panel .sea-control")`, "the sea's panel");
    await shot("sea-panel");
    await closeDialog(name);
    await closeDialog("Seas");
    steps.push(`seas: the Seas screen and the panel of ${name}`);
  } else steps.push("seas: none seen yet");
}

/** The tools (P6): the inspector, debug reveal, the Armageddon counter, AI autoplay, the spectator mode. */
async function toolsAndSpectate() {
  const tool = async (id, title) => {
    await click("#btn-tools");
    await dialog("Options");
    await click("#options-debug");
    await dialog("Tools");
    await click(`#${id}`);
    if (title) await dialog(title);
  };
  // The inspector: our player.
  await tool("tool-inspect", "Inspector");
  await b.eval(`[...document.querySelectorAll(${q(`${TOP} .modal-body .row button.small`)})].find((x) => x.textContent === "your player").click()`);
  await until2(`/^Player \{/.test(document.querySelector(${q(`${TOP} pre.inspect`)}).textContent)`, "the player inspected");
  await shot("inspector");
  await closeDialog("Inspector");
  steps.push("inspector: the player's rules data");
  // Debug reveal on and off.
  await tool("tool-reveal");
  await until2(`window.ffh.S.status.reveal === true && !!document.querySelector("#phase .badge.reveal")`, "debug reveal on");
  await shot("debug-reveal");
  await tool("tool-reveal");
  await until2(`window.ffh.S.status.reveal === false && !document.querySelector("#phase .badge.reveal")`, "debug reveal off");
  steps.push("debug reveal on and off");
  // The Armageddon counter set to 60, then back to where it was.
  const doom0 = await S("S.view.me.armageddon");
  for (const v of [60, doom0]) {
    await tool("tool-armageddon", "Armageddon counter");
    await b.eval(`document.getElementById("armageddon-value").value = "${v}"`);
    if (v === 60) await shot("armageddon-dialog");
    await click(`${TOP} .modal-buttons button.primary`);
    await until2(`Math.abs(window.ffh.S.view.me.armageddon - ${v}) <= 1`, `the Armageddon counter at ${v}`);
  }
  steps.push(`Armageddon counter: set to 60 and back to ${doom0}`);
  // AI autoplay for one turn.
  let turn = await S("S.status.turn");
  await tool("tool-autoplay", "AI autoplay");
  await b.eval(`document.getElementById("autoplay-turns").value = "1"`);
  await click(`${TOP} .modal-buttons button.primary`);
  await until2(`window.ffh.S.status.turn > ${turn}`, "the autoplay turn", 90000);
  await waitHuman("control after the autoplay");
  if (await S("S.view.me.ai_auto_play")) throw new Error("still on AI autoplay after its turn");
  await answerPopups();
  steps.push(`AI autoplay: turn ${turn} played by the AI`);
  // A long AI autoplay stopped from the top bar (P6 review: nothing could stop it).
  turn = await S("S.status.turn");
  await tool("tool-autoplay", "AI autoplay");
  await b.eval(`document.getElementById("autoplay-turns").value = "5000"`);
  await click(`${TOP} .modal-buttons button.primary`);
  await until2(`!!document.querySelector("#autoplay-stop")`, "the autoplay bar's Stop", 60000);
  await shot("autoplay-running");
  await click("#autoplay-stop");
  // The server's reply: the turn it took the stop at (the turns played before the click depend
  // on how fast the machine runs them; what Stop owes is control by the next turn after that).
  await until2(`!!window.ffh.tools.lastAutoplayStop()`, "the server's answer to Stop", 60000);
  const stop = await b.eval("window.ffh.tools.lastAutoplayStop()");
  await waitHuman("control after the stopped autoplay", 120000);
  const stoppedAt = await S("S.status.turn");
  if (await S("S.status.ai_auto_play")) throw new Error("the AI autoplay is still on after Stop");
  if (!stop.stopping || !(stop.turn >= turn) || stoppedAt > stop.turn + 1) throw new Error(`Stop taken at turn ${stop.turn} (autoplay from ${turn}), control at turn ${stoppedAt}`);
  if (await S("!!document.querySelector('#autoplay-stop')")) throw new Error("the autoplay bar stays after Stop");
  await answerPopups();
  steps.push(`AI autoplay of 5000 turns from turn ${turn} stopped from the top bar at turn ${stop.turn}: control at turn ${stoppedAt}`);
  // The spectator mode: plays, pauses, steps, stops.
  turn = await S("S.status.turn");
  await tool("tool-spectate");
  await until2(`!!document.querySelector("#phase .spectate") && window.ffh.S.status.reveal === true`, "the spectator bar and the reveal");
  await until2(`window.ffh.S.status.turn >= ${turn + 2}`, "two spectated turns", 120000);
  await shot("spectating");
  if ((await modalTitles()).length) throw new Error(`dialogs while spectating: ${await modalTitles()}`);
  // The phase label changes width while turns advance; wait for the bar to settle before aiming.
  await clickSteady("#spectate-pause");
  await until2(`!!document.querySelector("#spectate-play") && !window.ffh.tools.spectatorBusy()`, "the spectator mode paused", 60000);
  await waitHuman("the paused spectator mode");
  const paused = await S("S.status.turn");
  await new Promise((r) => setTimeout(r, 600));
  if ((await S("S.status.turn")) !== paused) throw new Error("turns went on after the pause");
  await click("#spectate-step");
  await until2(`window.ffh.S.status.turn === ${paused + 1} && !window.ffh.tools.spectatorBusy()`, "one stepped turn", 60000);
  await click("#spectate-stop");
  await until2(`!document.querySelector("#phase .spectate") && window.ffh.S.status.reveal === false`, "the spectator mode stopped (reveal off)");
  await waitHuman("control after spectating");
  await answerPopups();
  steps.push(`spectator mode: turns ${turn}-${paused} played, paused, one step, stopped`);
}

/** The music (docs/MUSIC.md): on unless switched off, playing since the first click; Options →
 *  Sound switches it off (the volume slider then disabled) and on again. The browser is muted;
 *  the page's audio context runs all the same. */
async function musicOptions() {
  const music = (expr) => b.eval(`import("./app/music.js").then(({ music }) => (${expr}))`);
  if (!(await music("music.available"))) throw new Error("the music is not available in this browser");
  await until(() => music("music.on && music.playing"), "the music playing since the first click");
  await click("#btn-tools");
  await dialog("Options");
  const sliderOff = () => b.eval(`document.getElementById("opt-music-volume").disabled`);
  if (await sliderOff()) throw new Error("the volume slider is disabled while the music is on");
  await click("#opt-music");
  await until(() => music("!music.on && !music.playing"), "the music off");
  if (!(await sliderOff())) throw new Error("the volume slider is not disabled while the music is off");
  await click("#opt-music");
  await until(() => music("music.on && music.playing"), "the music on again");
  // The piece: another one (the second in the list), then Vigil again; the music goes on playing.
  const pieceSel = `document.getElementById("opt-music-piece")`;
  const other = await b.eval(`${pieceSel}?.options[1]?.value ?? null`);
  if (!other) throw new Error("the piece select has fewer than two pieces");
  for (const id of [other, "vigil"]) {
    await b.eval(`(() => { const s = ${pieceSel}; s.value = ${JSON.stringify(id)}; s.dispatchEvent(new Event("change", { bubbles: true })); })()`);
    await new Promise((r) => setTimeout(r, 1500));
    await until(() => music(`music.on && music.playing && music.piece === ${JSON.stringify(id)}`), `the music playing ${id}`);
    if ((await b.eval(`${pieceSel}.value`)) !== id) throw new Error(`the piece select does not show ${id}`);
  }
  await shot("options-sound");
  await closeDialog("Options");
  steps.push("the music: playing since the first click, switched off and on, another piece and back in Options");
}

async function saveAndLoad() {
  await click("#btn-save");
  await until(async () => (await modalTitles()).includes("Save the game"), "the save dialog");
  await b.eval(`document.getElementById("save-name").select()`);
  await b.type("smoke");
  await b.key("Enter");
  await until2(`[...document.querySelectorAll("#toasts .toast")].some((t) => t.textContent.startsWith("Saved"))`, "the saved toast");
  steps.push("saved as smoke");
  const turn = await S("S.status.turn");
  await click("#btn-load");
  await until2(`!!document.querySelector('#modals button.save[data-save$="/smoke"]')`, "the save in the load screen");
  await shot("load-screen");
  await click('#modals button.save[data-save$="/smoke"]');
  await leaveGame();
  await waitHuman("the loaded game");
  if ((await S("S.status.turn")) !== turn) throw new Error("the loaded game is at another turn");
  steps.push("loaded smoke");
}

/** A save clicked in the load screen while a game is played asks "Leave the current game?"
 *  (Cancel focused): Leave. Returns once the question is answered or the load went ahead without
 *  one (the load screen closed). */
async function leaveGame() {
  const leave = '#modals .modal-buttons button[data-value="leave"]';
  await until2(`!!document.querySelector(${JSON.stringify(leave)}) || !document.querySelector('#modals [data-tag="load"]')`, "the leave question or the load");
  if (!(await b.eval(`!!document.querySelector(${JSON.stringify(leave)})`))) return;
  if (await b.eval(`document.activeElement?.dataset?.value === "leave"`)) throw new Error("the leave question has Leave focused (Enter would leave)");
  await click(leave);
}

/** Loads a staged save (`ffh-play stage KIND`) through the load screen. */
async function loadStaged(bin, saves, kind, { answer = true } = {}) {
  const st = await stage(bin, kind, path.join(saves, `staged-${kind}`));
  await loadSave(`staged-${kind}/${kind}`, st.turn);
  if (answer) await answerPopups(false);
  return st;
}

/** Loads save `name` (`GAME/SAVE`) through the load screen and waits for its first turn `turn`
 *  (a new journal: also when the page already shows a game at that turn). */
async function loadSave(name, turn) {
  const journal = await S("S.status && S.status.game && S.status.game.journal");
  await click("#btn-load");
  const sel = `#modals button.save[data-save="${name}"]`;
  await until2(`!!document.querySelector(${JSON.stringify(sel)})`, `the save ${name} in the load screen`);
  // The list arrives after the dialog opens and its rows move as it settles: click once it stands still.
  await clickSteady(sel);
  await leaveGame();
  await until2(`(() => { const S = window.ffh.S; return S.status && S.status.phase === "human" && S.status.game && S.status.game.journal !== ${JSON.stringify(journal)} && S.status.turn === ${turn} && S.view && S.view.turn === ${turn}; })()`, `the game ${name}`);
  await new Promise((r) => setTimeout(r, 300));
}

/** Clicks `sel` once it has stood still for a moment (a dialog whose body loads after it
 *  opens, such as the city screen, moves its buttons). */
async function clickSteady(sel, ms = 10000) {
  const t0 = Date.now();
  let last = "";
  let still = 0;
  while (still < 3 && Date.now() - t0 < ms) {
    const r = await b.eval(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); if (!e) return ""; const r = e.getBoundingClientRect(); return [r.left, r.top, r.width, r.height].join(","); })()`);
    still = r && r === last ? still + 1 : 0;
    last = r;
    await new Promise((res) => setTimeout(res, 120));
  }
  await click(sel);
}

/** Sets aside the popup whose title matches `re` (waiting for it): presses its "Later", or its
 *  close button when the dialog shows no button row (the full-screen tech tree: a popup closed
 *  either way is set aside for the turn). */
async function later(re) {
  await until(async () => (await modalTitles()).some((t) => re.test(t)), `a popup ${re}`);
  const TOP = "#modals .backdrop:not(.under)";
  const shown = await b.eval(`(() => { const e = document.querySelector(${JSON.stringify(`${TOP} .modal-buttons button[data-value="later"]`)}); return !!e && e.getClientRects().length > 0; })()`);
  await clickSteady(shown ? `${TOP} .modal-buttons button[data-value="later"]` : `${TOP} .modal-head button.close`);
  await until(async () => !(await modalTitles()).some((t) => re.test(t)), `the popup ${re} set aside`);
}

/** A staged attack: the odds and modifiers in the tooltip over the enemy, then the attack. */
async function stagedAttack(bin, saves) {
  const st = await loadStaged(bin, saves, "attack");
  const u = await S(`S.units.get(${st.unit})`);
  const p = await plotPos(u.x, u.y);
  await b.mouse(p.x, p.y);
  await until2(`window.ffh.S.sel && window.ffh.S.sel.units.length === 1 && window.ffh.S.sel.units[0] === ${st.unit}`, "the warrior selected");
  const e = await plotPos(st.x, st.y);
  await b.move(e.x - 3, e.y - 3);
  await b.move(e.x, e.y);
  await until2(`!!document.querySelector("#mapwrap .tooltip .tip-combat .odds")`, "the attack odds in the tooltip");
  const odds = await b.eval(`document.querySelector("#mapwrap .tooltip .tip-combat").textContent`);
  // A land attack is a formation battle: the tooltip says so, with the duel's odds of the
  // strongest pair as a rough guide.
  if (!/Battle: \d+ of yours can fight/.test(odds) || !/odds[^%]*\d+(\.\d)?%/i.test(odds)) throw new Error(`the odds tooltip: ${odds}`);
  await shot("attack-odds");
  // Watch for the combat flash (units.js flashCombat -> mapView.flashTile) across the resolution:
  // count the calls. Polling `mapView.flashes` missed it when a slow software-rendered frame held
  // the page past the flash's 460-620 ms.
  await b.eval(`(() => {
    const mv = window.ffh.mapView;
    const own = Object.prototype.hasOwnProperty.call(mv, "flashTile");
    const orig = mv.flashTile;
    window.__flashes = 0;
    mv.flashTile = function (...a) { window.__flashes++; return orig.apply(this, a); };
    window.__unflash = () => { if (own) mv.flashTile = orig; else delete mv.flashTile; };
  })()`);
  // A right-click: the attack at once, in the rules' formation (no plan).
  await b.mouse(e.x, e.y, "right");
  await until2(`(() => { const S = window.ffh.S; const me = S.units.get(${st.unit}); return !S.units.has(${st.enemy}) || !me || me.hp < me.max_hp; })()`, "the combat");
  const flashed = await b.eval(`(() => { const n = window.__flashes || 0; window.__unflash(); return n; })()`);
  if (!flashed) throw new Error("no combat flash was shown on the attack");
  const won = await S(`!S.units.has(${st.enemy})`);
  // An attack without the plan (a right-click, a move) opens the battle screens by itself
  // (watched, the default).
  await battleScreen("watch", "the battle screens opened by the attack");
  await closeBattle();
  steps.push(`attacked from the odds tooltip (${odds.replace(/\s+/g, " ").slice(0, 40)}…): ${won ? "won" : "lost or damaged"}; combat flash shown; the battle screens opened by themselves`);
}

/** Raids (docs/RAIDS.md, section 8; `stage raid-order`): the army's Raid action, enabled with its
 *  take's calculation, taken from the unit panel; the army's line says so; Stop raiding ends it. */
async function stagedRaid(bin, saves) {
  const st = await loadStaged(bin, saves, "raid-order");
  await b.eval(`window.ffh.units.select(${JSON.stringify(st.units)})`);
  const raid = '#unit-panel button.action[data-kind="army"][data-type="raid"]';
  await until2(`!!document.querySelector(${q(raid)}) && !document.querySelector(${q(raid)}).disabled`, "the Raid action");
  const calc = await b.eval(`(window.ffh.units.currentActions().find((a) => a.army === "raid")?.calc ?? []).length`);
  if (!calc) throw new Error("the Raid action has no calculation");
  await click(raid);
  await until2(`window.ffh.S.view.armies.find((a) => a.id === ${st.army})?.station?.kind === "raid"`, "the Raid order taken");
  await until2(`/Raiding /.test(document.querySelector("#unit-panel .army-line")?.textContent ?? "")`, "the army's Raid line");
  await shot("raid-order");
  const stop = '#unit-panel button.action[data-kind="army"][data-type="stop_raid"]';
  await until2(`!!document.querySelector(${q(stop)})`, "Stop raiding");
  await click(stop);
  await until2(`window.ffh.S.view.armies.find((a) => a.id === ${st.army})?.station?.kind === "none"`, "the Raid order ended");
  steps.push("raid: the order taken from the unit panel (its calculation in the action), the army's line, Stop raiding");
}

/** A staged capture: the move into the enemy city and its keep/raze decision modal. */
async function stagedCapture(bin, saves) {
  const st = await loadStaged(bin, saves, "capture");
  const u = await S(`S.units.get(${st.unit})`);
  const p = await plotPos(u.x, u.y);
  await b.mouse(p.x, p.y);
  await until2(`window.ffh.S.sel && window.ffh.S.sel.units.includes(${st.unit})`, "the warrior selected");
  const c = await plotPos(st.x, st.y);
  await b.move(c.x - 3, c.y - 3);
  await b.move(c.x, c.y);
  await until2(`/size \\d/.test(document.querySelector("#mapwrap .tooltip").textContent || "")`, "the tooltip over the city");
  await b.mouse(c.x, c.y, "right");
  await until(async () => (await modalTitles()).some((t) => /Captured city|keep|Disband/i.test(t)), "the keep/raze decision modal", 30000);
  await shot("decision");
  await click('#modals .modal.decision button.option[data-option="0"]');
  await until2(`(() => { const S = window.ffh.S; const c = S.view && S.view.cities.find((c) => c.x === ${st.x} && c.y === ${st.y}); return c && c.owner === S.view.me.player; })()`, "the city to be ours");
  steps.push("captured a city through the keep/raze decision modal");
  await answerPopups();
}

/** Ordinary and epic lairs both block on two results in the rolled category; the second
 *  button resolves the exploration. Earlier popups can consume RNG after loading the fixture. */
async function stagedLairs(bin, saves) {
  for (const kind of ["lair", "lair-epic"]) {
    const st = await loadStaged(bin, saves, kind);
    await b.eval(`window.ffh.units.select([${st.unit}])`);
    await until2(`window.ffh.units.currentActions().some(a => a.enabled && a.cmd?.data1 === ${st.spell})`, "Explore Lair action");
    // Start the real action without awaiting it: its request waits for the blocking answer.
    await b.eval(`void window.ffh.api.send({ k: "cmd", c: "do_command", units: [${st.unit}], command: "COMMAND_CAST", data1: ${st.spell}, data2: -1, confirmed: true })`);
    await until2(`window.ffh.S.status?.decision?.kind === "lair_outcome"`, "the lair choice");
    const decision = await S("S.status.decision");
    if (decision.options.length !== 2 || decision.options[0].label === decision.options[1].label || !decision.title.startsWith("Explore Lair: ")) throw new Error(`invalid lair offers: ${JSON.stringify(decision)}`);
    await shot(kind);
    await click('#modals .modal.decision button.option[data-option="1"]');
    await until2(`window.ffh.S.status?.phase === "human" && !document.querySelector("#modals .modal.decision")`, "the chosen result applied");
    steps.push(`${kind}: two results offered (${decision.title}); second chosen`);
  }
}

/** The trade screen (P6, `stage trade`: a civilization met at peace, gold trading): F4, Trade…,
 *  the leader's greeting, the tables, 7 gold put into the deal (its value, the totals and the
 *  answer shown before proposing), Propose: accepted with the leader's thanks, the gold gone. */
async function stagedTrade(bin, saves) {
  await loadStaged(bin, saves, "trade");
  const gold = await S("S.view.me.gold");
  await b.key("F4");
  await dialog("Foreign affairs");
  await until2(`!!document.querySelector(${q(`${TOP} button[data-trade]`)})`, "the Trade button");
  await click(`${TOP} button[data-trade]`);
  await dialog(/^Trade with/);
  await until2(`document.querySelectorAll(${q(`${TOP} .trade .trade-side`)}).length === 2`, "the trade tables");
  const says = `${TOP} .leader-head blockquote.leader-says`;
  await until2(`(() => { const e = document.querySelector(${q(says)}); return !!e && e.textContent.length > 3 && !/\\[|…/.test(e.textContent); })()`, "the leader's greeting");
  const greeting = await b.eval(`document.querySelector(${q(says)}).textContent`);
  const ours = `${TOP} .trade .trade-side:first-child .trade-item[data-item="TRADE_GOLD"]`;
  await click(`${ours} button`);
  await until2(`!!document.querySelector(${q(`${ours}.on input.amount`)})`, "the gold amount");
  await b.eval(`(() => { const i = document.querySelector(${q(`${ours} input.amount`)}); i.value = "7"; i.dispatchEvent(new Event("input")); })()`);
  // The leader's values and the answer before proposing (a gift: its value, effect and tiers;
  // accepted).
  const summary = `${TOP} .trade-summary`;
  await until2(`document.querySelector(${q(`${summary} div[data-answer]`)})?.dataset.answer === "accepted"`, "the answer shown before proposing");
  const totals = await b.eval(`document.querySelector(${q(summary)}).textContent`);
  const value = await b.eval(`document.querySelector(${q(`${ours} .trade-value`)}).textContent`);
  if (!/Value of this gift: \d+/.test(totals) || !/Gift tiers: /.test(totals) || !/^\+\d+$/.test(value)) throw new Error(`gift summary "${totals}", gold value "${value}"`);
  await shot("trade");
  await click(`${TOP} .modal-buttons button.primary`);
  await until2(`document.querySelector(${q(`${TOP} p[data-answer]`)})?.dataset.answer === "accepted"`, "the deal accepted");
  await until2(`(() => { const e = document.querySelector(${q(says)}); return !!e && e.textContent !== ${q(greeting)} && e.textContent.length > 3 && !/\\[|…/.test(e.textContent); })()`, "the leader's thanks");
  await until2(`window.ffh.S.view.me.gold === ${gold - 7}`, "7 gold given");
  await shot("trade-thanks");
  await closeDialog(await b.eval(`document.querySelector(${q(`${TOP} .modal-head h2`)}).textContent`));
  await closeDialog("Foreign affairs");
  steps.push("trade screen (stage trade): the leader's greeting; 7 gold offered as a gift (value, effect, tiers, the answer shown first), accepted with thanks");
}

/** A real Sundering faction: its new minor leader's own portrait and a spoken response to
 *  the parent of the same civilization, which has no civilization-pair bark entry. */
async function stagedBreakaway(bin, saves) {
  const st = await loadStaged(bin, saves, "breakaway");
  await b.key("F4");
  await dialog("Foreign affairs");
  const trade = `${TOP} button[data-trade="${st.with}"]`;
  await until2(`!!document.querySelector(${q(trade)})`, "the breakaway's Trade button");
  await click(trade);
  await dialog(/^Trade with/);
  const head = `${TOP} .leader-head[data-player="${st.with}"]`;
  const file = `leader_${st.leader.replace(/^LEADER_/, "").toLowerCase()}.png`;
  await until2(`(() => { const i = document.querySelector(${q(`${head} img.leader-portrait`)}); return !!i && i.complete && i.naturalWidth === 384 && i.src.endsWith(${q(file)}); })()`, "the minor leader's own full portrait");
  await until2(`(() => { const e = document.querySelector(${q(`${head} .leader-says`)}); return !!e && e.textContent.length > 3 && !/\\[|…|TXT_KEY_/.test(e.textContent); })()`, "the minor leader's response to its parent");
  await shot("breakaway-leader");
  await closeDialog(await b.eval(`document.querySelector(${q(`${TOP} .modal-head h2`)}).textContent`));
  await closeDialog("Foreign affairs");
  steps.push(`breakaway faction: ${st.leader} has its own portrait and speaks to its parent`);
}

/** The leader moments (`stage diplomacy`: an AI leader met the human, then declared war): loading
 *  the save, the leader's first contact speaks, "Farewell"; then its war declaration, "So be it";
 *  F4, Trade…: at war since this turn, the leader refuses to talk. */
async function stagedDiplomacy(bin, saves) {
  await loadStaged(bin, saves, "diplomacy", { answer: false });
  const leader = (comment) => `${TOP} .modal.leader[data-comment="${comment}"]`;
  const spoken = (comment) => `(() => { const e = document.querySelector(${q(`${leader(comment)} blockquote.leader-says`)}); return !!e && e.textContent.length > 3 && !/\\[/.test(e.textContent); })()`;
  await until2(spoken("AI_DIPLOCOMMENT_FIRST_CONTACT"), "the leader's first contact");
  await shot("leader-first-contact");
  await click(`${leader("AI_DIPLOCOMMENT_FIRST_CONTACT")} button.reply[data-reply="exit"]`);
  await until2(spoken("AI_DIPLOCOMMENT_DECLARE_WAR"), "the leader's war declaration");
  await shot("leader-declares-war");
  await click(`${leader("AI_DIPLOCOMMENT_DECLARE_WAR")} button.reply`);
  await until2(`!document.querySelector("#modals .modal.leader")`, "the leader screens closed");
  // The popups held back while the leader spoke (the research chooser) come next.
  await answerPopups(false);
  await b.key("F4");
  await dialog("Foreign affairs");
  await until2(`!!document.querySelector(${q(`${TOP} button[data-trade]`)})`, "the Trade button");
  await click(`${TOP} button[data-trade]`);
  await dialog(/^Trade with/);
  const says = `${TOP} .leader-head blockquote.leader-says`;
  await until2(`(() => { const e = document.querySelector(${q(says)}); return !!e && e.textContent.length > 3 && !/\\[|…/.test(e.textContent); })() && /refuses to talk/.test(document.querySelector(${q(`${TOP} p.warn`)})?.textContent ?? "")`, "the leader's refusal to talk");
  await shot("leader-refuses");
  await closeDialog(await b.eval(`document.querySelector(${q(`${TOP} .modal-head h2`)}).textContent`));
  await closeDialog("Foreign affairs");
  steps.push("leader moments (stage diplomacy): first contact, war declared, then a refusal to talk");
}

/** The decks (docs/CARDS.md), `stage cards`: the Armageddon counter's tooltip names the next card,
 *  and a click on the counter opens the Armageddon screen with the deck's 10 slots (30 revealed),
 *  inside the window; a Great Bard's card in the unit panel, its Discover action named for the
 *  card and disabled (its need missing); Legacy of Kings cast at a trait picked from a list, and
 *  Starmetal Meteor at a plot picked on the map, each confirmed, then shown spent. */
async function stagedCards(bin, saves) {
  const st = await loadStaged(bin, saves, "cards");
  const counter = "#empire button.stat.armageddon";
  await until2(`!!document.querySelector(${q(counter)})`, "the Armageddon counter");
  await b.eval(`(() => { const e = document.querySelector(${q(counter)}); const r = e.getBoundingClientRect(); e.dispatchEvent(new MouseEvent("mouseenter", { clientX: r.left + 2, clientY: r.top + 2 })); })()`);
  await until2(`/Next card: /.test(document.querySelector(".tooltip.richtip:not([hidden])")?.textContent ?? "")`, "the next card in the counter's tooltip");
  await b.eval(`document.querySelector(${q(counter)}).dispatchEvent(new MouseEvent("mouseleave"))`);
  await click(counter);
  await dialog("Armageddon");
  const screen = `${TOP} .modal.armageddon-screen`;
  await until2(`document.querySelectorAll(${q(`${screen} [data-threshold]`)}).length === 10 && !!document.querySelector(${q(`${screen} .doom-entry.revealed[data-threshold="30"]`)})`, "the Armageddon deck's slots on the Armageddon screen");
  await until2(`(() => { const r = document.querySelector(${q(screen)}).getBoundingClientRect(); return r.top >= 0 && r.bottom <= innerHeight && r.right <= innerWidth; })()`, "the Armageddon screen inside the window");
  await shot("armageddon-deck");
  await closeDialog("Armageddon");
  // True Wonder housed in the capital (docs/CARDS.md): shown in the city screen.
  const wcity = await S("S.view.cities.find((c) => c.owner === S.view.me.player && c.wonder !== null) || null");
  if (!wcity) throw new Error("staged cards save has no True Wonder city");
  const wp = await plotPos(wcity.x, wcity.y);
  await b.dblclick(wp.x, wp.y);
  await dialog(wcity.name);
  await until2(`/True Wonder/.test(document.querySelector(".section.city-wonder")?.textContent ?? "") && /Elemental Foundry/.test(document.querySelector(".section.city-wonder")?.textContent ?? "")`, "the True Wonder section in the city screen");
  await shot("true-wonder");
  await closeDialog(wcity.name);
  // Legacy of Kings: a trait from a list, then the card spell's confirmation.
  const spent = (spell) => `window.ffh.S.view.me.world_actions.some((a) => a.spell === ${spell} && a.cast)`;
  await click(`#world-actions button.world-action[data-spell="${st.legacy}"]`);
  const option = `${TOP} .modal[data-tag="cast-target"] button.option`;
  await until2(`!!document.querySelector(${q(option)})`, "the traits to choose from");
  await shot("card-choice");
  await click(option);
  await dialog("Cast Legacy of Kings?");
  await click(`${TOP} .modal-buttons button.primary`);
  await until2(spent(st.legacy), "Legacy of Kings cast");
  // Starmetal Meteor: a plot picked on the map (one with no unit around, so no figure covers it).
  // On a loaded host a late refresh of the selection after the last cast can leave the pick before
  // the click lands (units.js: a selection leaves any mode), and the click then only hovers the
  // map. The pick is then entered again, at most three times. (The pick also ends when the click
  // lands, just before the confirmation comes up, so only a confirmation that does not come while
  // the pick has ended is retried.)
  const meteorTitle = "Cast Starmetal Meteor?";
  const asked = `[...document.querySelectorAll("#modals .backdrop:not(.under) .modal h2")].some((e) => e.textContent === ${q(meteorTitle)})`;
  for (let tries = 1; ; tries++) {
    await click(`#world-actions button.world-action[data-spell="${st.meteor}"]`);
    await until2(`document.body.classList.contains("picking")`, "the target pick");
    const at = await S(`(() => { const a = S.view.me.world_actions.find((x) => x.spell === ${st.meteor}); const near = (t) => [...S.units.values()].some((u) => Math.abs(u.x - t.at[0]) <= 1 && Math.abs(u.y - t.at[1]) <= 1); return (a.targets.find((t) => !near(t)) ?? a.targets[0]).at; })()`);
    const p = await plotPos(at[0], at[1]);
    await b.mouse(p.x, p.y);
    try {
      await until2(asked, `the dialog ${meteorTitle}`, 15000);
      break;
    } catch (e) {
      if (tries >= 3 || (await b.eval(`document.body.classList.contains("picking")`))) throw e;
      console.log(`web-smoke: the meteor's pick had ended before the click (try ${tries}); picking again`);
    }
  }
  await click(`${TOP} .modal-buttons button.primary`);
  await until2(spent(st.meteor), "Starmetal Meteor cast");
  await shot("card-spells-spent");
  steps.push("the decks (stage cards): the counter's tooltip, the Armageddon deck's slots on the Armageddon screen; a Great Bard's card and its Discover action; Legacy of Kings cast at a trait from a list, Starmetal Meteor at a plot picked on the map");
}

/** Selects the group of unit `u` with a click on its plot. */
async function selectUnit(u) {
  const unit = await S(`S.units.get(${u})`);
  const p = await plotPos(unit.x, unit.y);
  await b.mouse(p.x, p.y);
  await until2(`window.ffh.S.sel && window.ffh.S.sel.units.includes(${u})`, `unit ${u} selected`);
}

const automated = (u) => `(() => { const S = window.ffh.S; const u = S.units.get(${u}); const g = u && S.groups.get(u.group); return !!g && g.automated !== null && g.automated !== undefined; })()`;

/** P7, `stage automate`: the worker's Automation section; a click automates it and the AI gives
 *  it orders at once (it waits for none); the scout explores by its button; the unit panel marks
 *  automated units. */
async function stagedAutomate(bin, saves) {
  const st = await loadStaged(bin, saves, "automate");
  await selectUnit(st.worker);
  const build = '#unit-panel button.action[data-kind="automate"][data-type="AUTOMATE_BUILD"]';
  await until2(`!!document.querySelector(${q(build)})`, "the automate buttons");
  // The worker's builds, with their turns.
  await until2(`[...document.querySelectorAll('#unit-panel button.action[data-kind="mission"][data-type="MISSION_BUILD"]')].length > 0`, "the worker's builds");
  await shot("automate-actions");
  await click(build);
  await until2(automated(st.worker), "the worker automated");
  await until2(`(() => { const S = window.ffh.S; const u = S.units.get(${st.worker}); const g = u && S.groups.get(u.group); return !!g && (g.missions.length > 0 || !g.ready); })()`, "the automated worker's orders");
  await selectUnit(st.scout);
  const explore = '#unit-panel button.action[data-kind="automate"][data-type="AUTOMATE_EXPLORE"]';
  await until2(`!!document.querySelector(${q(explore)})`, "the scout's explore button");
  if (await b.eval(`!!document.querySelector(${q(build)})`)) throw new Error("a scout is offered the workers' automation");
  await click(explore);
  await until2(automated(st.scout), "the scout exploring");
  // Its group, not a click on its plot: the automated worker may have stepped into the capital
  // (out of a beast's reach), where a click selects the army there.
  await b.eval(`window.ffh.units.selectGroup(window.ffh.S.units.get(${st.worker}).group)`);
  await until2(`window.ffh.S.sel && window.ffh.S.sel.units.includes(${st.worker})`, `unit ${st.worker} selected`);
  await until2(`!!document.querySelector("#unit-panel .badge.auto")`, "the automated badge");
  await shot("automated");
  steps.push("automate buttons (stage automate): a worker (improve all cities) and a scout (explore) automated with a click");
}

/** Waypoints, `stage waypoints` (docs/ARMIES.md): the capital's waypoint set to the army with the
 *  city screen's selector and its line; the army's card on the Armies screen says which cities and
 *  how many units are on the way, and an untick there clears the capital's; the city screen's
 *  Plot… picks a plot on the map (Esc cancels); the unit on its way shows its waypoint in the unit
 *  panel and keeps its orders. */
async function stagedWaypoints(bin, saves) {
  const st = await loadStaged(bin, saves, "waypoints");
  const armyName = await S(`S.view.armies.find((a) => a.id === ${st.army}).name`);
  const line = `${TOP} .city-waypoint .waypoint-line`;
  const lineText = `(document.querySelector(${q(line)})?.textContent ?? "")`;
  // The city screen: none, then the army.
  await b.eval(`window.ffh.emit("open-city", ${st.capital})`);
  await until2(`${lineText} === "Waypoint: none"`, "the capital's waypoint line");
  await b.eval(`(() => { const s = document.querySelector(${q(`${TOP} select.city-waypoint-pick`)}); s.value = "army:${st.army}"; s.dispatchEvent(new Event("change")); })()`);
  await until2(`${lineText} === ${q(`Waypoint: the ${armyName}`)}`, "the capital's waypoint set to the army");
  await shot("city-waypoint");
  await b.key("Escape");
  await until(async () => !(await modalTitles()).length, "the city dialog closed");
  // The Armies screen: both cities, one unit on the way; the capital unticked.
  const names = await S(`[S.cities.get(${st.capital}).name, S.cities.get(${st.city}).name]`);
  await b.key("F5");
  await until(async () => (await modalTitles()).includes("Armies"), "the Armies screen");
  const card = `#modals .army-card[data-army="${st.army}"]`;
  const of = `(document.querySelector(${q(`${card} .waypoint-of > span`)})?.textContent ?? "")`;
  await until2(`/^Waypoint of: /.test(${of}) && ${of}.includes(${q(names[0])}) && ${of}.includes(${q(names[1])})`, "the army's Waypoint of");
  await until2(`/^On the way: 1/.test(document.querySelector(${q(`${card} .waypoint-units`)})?.textContent ?? "")`, "the army's unit on the way");
  await b.eval(`document.querySelector(${q(`${card} details.waypoint-pick`)}).open = true`);
  await shot("army-waypoint");
  await click(`${card} label.waypoint-city[data-city="${st.capital}"] input`);
  await until2(`(async () => !(await window.ffh.api.query("armies")).armies.find((a) => a.id === ${st.army}).waypoint_cities.some((c) => c.city === ${st.capital}))()`, "the capital's waypoint cleared");
  await until2(`!(${of}).includes(${q(names[0])})`, "the capital gone from Waypoint of");
  await b.key("Escape");
  await until(async () => !(await modalTitles()).length, "the Armies screen closed");
  // Plot…: the city screen closes into a pick on the map; Esc ends it with nothing set; again,
  // a click on the army's plot (revealed land, no city) sets the waypoint there; then cleared.
  const wpKind = `(async () => (await window.ffh.api.query("city", { city: ${st.capital} })).waypoint)()`;
  const openCapital = async () => {
    await b.eval(`window.ffh.emit("open-city", ${st.capital})`);
    await until2(`/^Waypoint: /.test(${lineText})`, "the capital's waypoint line");
  };
  await openCapital();
  await click(`${TOP} button.waypoint-plot`);
  await until(async () => !(await modalTitles()).length, "the city screen closed for the map");
  await until2(`document.body.classList.contains("picking")`, "the plot pick on the map");
  await b.key("Escape");
  await until2(`!document.body.classList.contains("picking")`, "the plot pick ended by Esc");
  if ((await b.eval(`${wpKind}.then((w) => w.kind)`)) !== "none") throw new Error("Esc in the plot pick set a waypoint");
  await openCapital();
  await click(`${TOP} button.waypoint-plot`);
  await until2(`document.body.classList.contains("picking")`, "the plot pick on the map, again");
  const [px, py] = await S(`(() => { const a = S.view.armies.find((a) => a.id === ${st.army}); return [a.x, a.y]; })()`);
  const pp = await plotPos(px, py);
  await new Promise((r) => setTimeout(r, 300));
  await shot("waypoint-plot-pick");
  await b.mouse(pp.x, pp.y);
  await until2(`(async () => { const w = await ${wpKind}; return w.kind === "plot" && w.x === ${px} && w.y === ${py}; })()`, "the capital's waypoint set to the plot");
  await openCapital();
  await until2(`${lineText} === ${q(`Waypoint: plot ${px}, ${py}`)}`, "the city screen's plot waypoint line");
  await shot("city-waypoint-plot");
  await b.eval(`(() => { const s = document.querySelector(${q(`${TOP} select.city-waypoint-pick`)}); s.value = "none"; s.dispatchEvent(new Event("change")); })()`);
  await until2(`${lineText} === "Waypoint: none"`, "the capital's waypoint cleared");
  await b.key("Escape");
  await until(async () => !(await modalTitles()).length, "the city dialog closed");
  // The unit on its way: its line in the unit panel, and its orders.
  await b.eval(`window.ffh.units.select([${st.unit}])`);
  await until2(`/^Waypoint: the .+ \\(\\d+ turns?\\)$/.test(document.querySelector("#unit-panel .waypoint-line")?.textContent ?? "")`, "the unit's waypoint line");
  const orders = await b.eval(`document.querySelectorAll("#unit-panel button.action").length`);
  if (!orders) throw new Error("the unit on its way offers no orders");
  await shot("unit-waypoint");
  await b.eval(`window.ffh.units.clearSelection()`);
  steps.push(`waypoints (stage waypoints): the capital's waypoint set to the ${armyName} on the city screen; the army's Waypoint of and On the way on the Armies screen, the capital cleared there; Plot…: Esc sets nothing, a click on the map sets plot ${px}, ${py}, then cleared; the unit on its way in the unit panel with ${orders} orders`);
}

/** Waits until the battle overlay shows screen `name` and it is ready. */
async function battleScreen(name, what = `the battle ${name} screen`) {
  const ready = { plan: "window.ffh.battle.plan.ready", watch: "window.ffh.battle.watch.state().ready", report: "window.ffh.battle.report.ready" }[name];
  await until2(`!!window.ffh.battle && window.ffh.battle.screen === ${q(name)} && ${ready}`, what, 30000);
}

/** Closes the battle overlay from whichever screen shows (Esc: the watch screen goes to the
 *  report, the report and the plan close). */
async function closeBattle() {
  for (let k = 0; k < 3 && (await b.eval(`!!window.ffh.battle && !!window.ffh.battle.screen`)); k++) {
    await b.key("Escape");
    await new Promise((r) => setTimeout(r, 300));
  }
  await until2(`!document.getElementById("battle")`, "the battle overlay closed");
}

/** Engagement combat, `stage engagement` (docs/ENGAGEMENTS.md, formation battles): the army next
 *  to the enemy city shows its role, A, Dv and HP in the unit panel; the tooltip over the city says
 *  it is a battle; a Shift+right-click opens the battle plan in the rules' auto formation (no
 *  Auto-arrange; a click on a unit of the line moves nobody; a forecast); Enter
 *  attacks (Escape and Cancel do
 *  not close the plan while the attack is on its way; a keep/raze decision over the overlay
 *  answered if the city falls), the combat flash comes from the battle's report, the attack's messages wait for the
 *  screens to close, the watch screen plays the engine's log and the report shows it; the map's
 *  marker and the message's link open the battle again. */
async function stagedEngagement(bin, saves) {
  const st = await loadStaged(bin, saves, "engagement");
  await selectUnit(st.units[0]);
  await until2(`window.ffh.S.sel.units.length === ${st.units.length}`, "the army selected");
  await until2(`!!document.querySelector("#unit-panel .badge.role, #unit-panel .engage-line, #unit-panel .value.engage")`, "the unit's battle numbers in the panel");
  const e = await plotPos(st.x, st.y);
  await b.move(e.x - 3, e.y - 3);
  await b.move(e.x, e.y);
  await until2(`/Battle: \\d+ of yours can fight/.test(document.querySelector("#mapwrap .tooltip .tip-combat")?.textContent ?? "")`, "the battle in the tooltip");
  await b.eval(`(() => {
    const mv = window.ffh.mapView;
    const own = Object.prototype.hasOwnProperty.call(mv, "flashTile");
    const orig = mv.flashTile;
    window.__flashes = 0;
    mv.flashTile = function (...a) { window.__flashes++; return orig.apply(this, a); };
    window.__unflash = () => { if (own) mv.flashTile = orig; else delete mv.flashTile; };
  })()`);
  // The plan (Shift+right-click; a right-click attacks at once): the rules' auto formation and
  // its forecast.
  await b.keyDown("Shift");
  await b.mouse(e.x, e.y, "right");
  await b.keyUp("Shift");
  await battleScreen("plan");
  const placed = await b.eval(`window.ffh.battle.plan.formation.length`);
  if (!placed) throw new Error("the plan's auto formation puts nobody in the line");
  // The board shows the auto formation: no Auto-arrange, and a click on a unit of the line moves
  // nobody.
  if (await b.eval(`[...document.querySelectorAll("#battle button")].some((x) => /Auto/.test(x.textContent))`)) throw new Error("the plan still offers Auto-arrange");
  const before = await b.eval(`JSON.stringify(window.ffh.battle.plan.formation)`);
  const at = await b.eval(`(() => { const p = window.ffh.battle.plan; const f = p.preview.fighters.find((g) => g.side === 0 && g.lane !== null && !!p.point(g.b)); return f ? p.point(f.b) : null; })()`);
  if (!at) throw new Error("no unit of the line to click on the board");
  const clicks = await b.eval(`window.ffh.battle.plan.clicks`);
  await b.mouse(at.x, at.y);
  await until2(`window.ffh.battle.plan.clicks > ${clicks}`, "the board took the click");
  if ((await b.eval(`JSON.stringify(window.ffh.battle.plan.formation)`)) !== before) throw new Error("a click on the board moved a unit");
  const plan = await b.eval(`(() => { const p = window.ffh.battle.plan; return { errors: p.errors, forecast: !!p.forecast }; })()`);
  if (plan.errors.length) throw new Error(`the plan has errors: ${plan.errors.join("; ")}`);
  if (!plan.forecast) throw new Error("the plan has no forecast");
  await new Promise((r) => setTimeout(r, 600));
  await shot("engagement-plan");
  // Attack: while it is on its way (held here before the engage command goes) the plan cannot be
  // closed, by Escape nor by Cancel: the battle's screens take over from it.
  await b.eval(`(() => {
    const src = window.ffh.battle.source;
    const orig = src.attack;
    window.__attackGate = new Promise((r) => (window.__attackGo = r));
    src.attack = async (r) => { await window.__attackGate; src.attack = orig; return orig(r); };
  })()`);
  await b.key("Enter");
  await until2(`window.ffh.battle.plan.busy`, "the attack on its way");
  await b.key("Escape");
  const cancel = await b.eval(`(() => { const c = [...document.querySelectorAll("#battle button")].find((x) => x.textContent.trim() === "Cancel"); if (c) c.click(); return !!c && c.disabled; })()`);
  await new Promise((r) => setTimeout(r, 300));
  if (!cancel) throw new Error("the plan's Cancel is not disabled while the attack is on its way");
  if (!(await b.eval(`!!document.getElementById("battle") && window.ffh.battle.screen === "plan" && window.ffh.battle.plan.busy`))) throw new Error("the plan closed while its attack was on its way");
  // If the city falls, its keep/raze decision comes over the overlay.
  await b.eval(`window.__attackGo()`);
  await until(async () => (await modalTitles()).some((t) => /Captured city|keep|raze/i.test(t)) || (await b.eval(`!!window.ffh.battle && window.ffh.battle.screen === "watch"`)), "the battle (or the keep/raze decision over it)", 60000);
  if ((await modalTitles()).some((t) => /Captured city|keep|raze/i.test(t))) await click('#modals .modal.decision button.option[data-option="0"]');
  await battleScreen("watch", "the battle's watch screen");
  const flashed = await b.eval(`(() => { const n = window.__flashes || 0; window.__unflash(); return n; })()`);
  if (!flashed) throw new Error("no combat flash was shown for the battle");
  // The attack's messages (a defensive strike, the city captured) wait for the screens to close.
  const early = await b.eval(`[...document.querySelectorAll("#toasts .toast.log")].map((t) => t.textContent).join("; ")`);
  if (early) throw new Error(`the attack's messages showed over the battle screens: ${early}`);
  const n = await b.eval(`window.ffh.battle.watch.state().n`);
  if (n < 1) throw new Error("the watch screen's log has no event");
  await b.eval(`(() => { const w = window.ffh.battle.watch; w.pause(); w.seek(Math.floor(w.state().n / 2)); w.step(); })()`);
  await new Promise((r) => setTimeout(r, 500));
  await shot("engagement-watch");
  // The snap (battle_snap.js): the first action with a blow, frozen in its held beat, has its pair
  // lifted out of the field.
  const blow = await b.eval(`window.ffh.battle.watch.find((e) => (e.hits && e.hits.length > 0) || !!e.heal)`);
  if (blow >= 0) {
    const held = await b.eval(`JSON.stringify(window.ffh.battle.watch.freeze(${blow}, 300))`);
    const s = JSON.parse(held);
    if (!s || !s.hold || !Object.keys(s.roles).length) throw new Error(`the watch screen's snap does not stage the battle's first blow: ${held}`);
    await new Promise((r) => setTimeout(r, 200));
    await shot("engagement-snap");
  }
  await b.key("Escape");
  await battleScreen("report", "the battle's report");
  await new Promise((r) => setTimeout(r, 500));
  await shot("engagement-report");
  await closeBattle();
  // The popups the battle held back (a captured city's production) come now.
  await until(async () => (await modalTitles()).length > 0, "the popups held back during the battle", 10000).catch(() => {});
  await answerPopups(false);
  const report = await S(`S.view.battles && S.view.battles[0] && S.view.battles[0].id`);
  if (report === null || report === undefined) throw new Error("the view lists no battle");
  // The map's marker opens the battle again (watched).
  await until2(`(window.ffh.mapView.overlay.battles || []).length === 1`, "the battle's marker on the map");
  await b.eval(`window.ffh.mapView.reveal(${st.x}, ${st.y})`);
  await until2(`!window.ffh.mapView.anim`, "the camera to settle");
  const mk = await b.eval(`(() => { const mv = window.ffh.mapView; const p = mv.battleMarkerAt(mv.overlay.battles[0]); const r = document.querySelector("canvas.map").getBoundingClientRect(); return p && { x: p.x + r.left, y: p.y + r.top }; })()`);
  if (!mk) throw new Error("the battle's marker is off screen");
  await b.mouse(mk.x, mk.y);
  await battleScreen("watch", "the battle watched from its marker");
  await closeBattle();
  // The message's link opens its report.
  await b.eval(`window.ffh.setTab ? window.ffh.setTab("messages") : document.querySelector('#bottom-tabs button[data-tab="messages"]').click()`);
  const link = `#bottom-body button[data-battle="${report}"][data-open="report"]`;
  await until2(`!!document.querySelector(${q(link)})`, "the battle's link in the messages");
  await click(link);
  await battleScreen("report", "the battle's report from its message");
  await closeBattle();
  steps.push(`engagement (stage engagement): the plan (${placed} in the line, no Auto-arrange, a click on the board moving nobody, its forecast), the attack (the plan held open, by Escape and Cancel, while it is on its way), the flash from the report, its messages held until the screens close, the watch and report screens of the engine's log (${n} events); the map's marker and the message's link open it again`);
}

/** P7, `stage election`: the human secretary general's election popup (deferred, like events
 *  and votes): a resolution put to the vote. */
async function stagedElection(bin, saves) {
  const st = await loadStaged(bin, saves, "election", { answer: false });
  const opt = `${TOP} .modal[data-tag="election"] button.option[data-option="0"]`;
  const shown = `!!document.querySelector(${q(opt)})`;
  // Target earlier popup kinds explicitly: a generic .option can become the election's
  // first resolution between this read and click(), answering the election before we see it.
  for (let k = 0; k < 20 && !(await b.eval(shown)); k++) {
    const other = ["event", "vote", "decision"].map(tag => `${TOP} .modal[data-tag="${tag}"] button.option:not([disabled])`).join(", ");
    if (await b.eval(`!!document.querySelector(${q(other)})`)) await click(other);
    await new Promise((r) => setTimeout(r, 400));
  }
  await until2(shown, "the election popup", 30000);
  await shot("election");
  await click(opt);
  await until2(`(window.ffh.S.view.pending.elections ?? []).every((e) => e.selection !== ${st.selection})`, "the election answered");
  steps.push("election popup (stage election): a resolution put to the vote");
  await answerPopups(false);
}

/** Crusades (docs/CRUSADE.md, `stage crusade`), in the classic interface: the call popup
 *  (pledged), the lend dialog and its war confirmation (a unit lent), the Crusades advisor (the
 *  menu's button), troops lent to the ally as a deal from the trade screen (agreed, refused or
 *  countered and declined). [`crusadeHd2d`] drives the same in the HD-2D map. */
async function stagedCrusade(bin, saves) {
  const st = await loadStaged(bin, saves, "crusade", { answer: false });
  const pledge = `${TOP} .modal button.option[data-pledge="yes"]`;
  // The popups before it in order (events, votes, elections) are answered first.
  for (let k = 0; k < 20 && !(await b.eval(`!!document.querySelector(${q(pledge)})`)); k++) {
    // (Never the call's own buttons: the call can come between the test above and this click,
    // and its first option is Pledge, which then went unseen: 1 full run in 6.)
    const other = `${TOP} .modal button.option:not([disabled]):not([data-pledge])`;
    if (await b.eval(`!!document.querySelector(${q(other)})`)) await click(other);
    await new Promise((r) => setTimeout(r, 400));
  }
  await until2(`!!document.querySelector(${q(pledge)})`, "the crusade call popup", 30000);
  await shot("crusade-call");
  await click(pledge);
  await until2(`(window.ffh.S.view.pending.crusade_calls ?? []).every((c) => c.crusade !== ${st.crusade})`, "the call answered");
  await until(async () => (await modalTitles()).some((t) => /Lend units now/.test(t)), "the lend question");
  await click(`${TOP} .modal-buttons button.primary`);
  await dialog("Lend units");
  const boxes = `${TOP} .checks input[type=checkbox]`;
  await until2(`document.querySelectorAll(${q(boxes)}).length > 0`, "the lendable units");
  await b.eval(`(() => { const b = document.querySelector(${q(boxes)}); b.checked = true; b.dispatchEvent(new Event("change")); })()`);
  await shot("crusade-lend");
  await click(`${TOP} #crusade-lend`);
  // Lending is war: the confirmation, then the units serve the Host.
  await until(async () => (await modalTitles()).some((t) => /Declare war/.test(t)), "the war confirmation");
  await click(`${TOP} .modal-buttons button.primary`);
  await until(async () => !(await modalTitles()).includes("Lend units"), "the unit lent");
  await answerPopups(false);
  await until2(`(() => { const e = document.getElementById("btn-crusades"); return !!e && !e.hidden; })()`, "the Crusades advisor");
  await click("#btn-crusades");
  await dialog("Crusades");
  const row = `${TOP} tr[data-crusade="${st.crusade}"]`;
  await until2(`!!document.querySelector(${q(row)}) && /1 serving/.test(document.querySelector(${q(row)}).textContent)`, "the crusade with our lent unit");
  await shot("crusades");
  await closeDialog("Crusades");
  await proposeLoan(st, "loan");
  steps.push("crusades (stage crusade): a call pledged, a unit lent after the war confirmation, the Crusades advisor, troops lent as a deal from the trade screen");
  await answerPopups(false);
}

/** From Foreign affairs, the trade screen with the staged ally: troops lent (the Troops item
 *  opens the troops screen, where a unit is picked) and proposed as the deal, answered (accepted,
 *  declined, or countered and the counter declined). */
async function proposeLoan(st, name) {
  await b.key("F4");
  await dialog("Foreign affairs");
  const trade = `${TOP} button[data-trade="${st.ally}"]`;
  await until2(`!!document.querySelector(${q(trade)})`, "the Trade button");
  await click(trade);
  await dialog(/^Trade with/);
  const add = `${TOP} .trade-item.troops[data-side="give"] button.small:not([disabled])`;
  await until2(`!!document.querySelector(${q(add)})`, "the Troops item (lend)");
  await click(add);
  await dialog(/^Lend troops to/);
  const boxes = `${TOP} .lend-units input[type=checkbox]`;
  await until2(`document.querySelectorAll(${q(boxes)}).length > 0`, "the units to lend in the troops screen");
  await b.eval(`(() => { const b = document.querySelector(${q(boxes)}); b.checked = true; b.dispatchEvent(new Event("change")); })()`);
  await shot(`${name}-troops`);
  await click(`${TOP} .modal-buttons button.primary`);
  await until(async () => !(await modalTitles()).some((t) => /^Lend troops to/.test(t)), "the troops screen closed");
  await until2(`!!document.querySelector(${q(`${TOP} .trade-item.troops.on`)})`, "the troops in the deal");
  await shot(name);
  await click(`${TOP} .modal-buttons button.primary`);
  let countered = false;
  await until(async () => {
    const t = await modalTitles();
    if (t.includes("Counter-offer")) {
      countered = true;
      await click(`${TOP} .modal-buttons button[data-value="null"]`);
      return false;
    }
    return countered ? !t.includes("Counter-offer") : b.eval(`!!document.querySelector("#modals .modal[data-tag=trade] p[data-answer]")`);
  }, "the loan answered");
  await closeDialog(await b.eval(`document.querySelector("#modals .modal[data-tag=trade] h2").textContent`));
  await closeDialog("Foreign affairs");
}

/** An army held in an invested city (docs/SIEGES.md), `stage siege-hunger` on the HD-2D map (the
 *  default renderer): the unit panel says it is held, and a move out of the city that is no attack
 *  is refused with the same words in the path's tooltip. */
async function siegeHeldHd2d(url, bin, saves) {
  const cfg = encodeURIComponent(JSON.stringify({ animate: false, renderScale: 0.5 }));
  await b.goto(`${url}/?renderer=hd2d&r3d=${cfg}&force3d=1`);
  await until2("window.ffh && window.ffh.ready", "the client to boot (hd2d)");
  await waitHuman("the game in the HD-2D map");
  await answerPopups(false);
  const st = await stage(bin, "siege-hunger", path.join(saves, "staged-siege-held"));
  await loadSave("staged-siege-held/siege-hunger", st.turn);
  // The staged turn's research popup comes seconds after the view on the software-rendered HD-2D
  // map, long after `answerPopups` has seen two calm rounds: it is waited for here, so it is
  // answered now and does not open over the steps below.
  await until2(`!window.ffh.S.view?.pending?.research_needed || !!document.querySelector("#modals .modal")`, "the staged turn's research popup", 60000);
  await answerPopups(false);
  await until2(`window.ffh.mapView.renderer() === "hd2d" && !!window.ffh.mapView.r3d.cam`, "the HD-2D map", 180000);
  const held = "moves only to attack until the siege lifts.";
  await until2(`(window.ffh.S.view.armies.find((a) => a.id === ${st.army})?.held ?? "").endsWith(${JSON.stringify(held)})`, "the held army in the view");
  await b.eval(`window.ffh.units.select(${JSON.stringify(st.defenders)})`);
  await until2(`window.ffh.S.sel && window.ffh.S.sel.units.length === ${st.defenders.length}`, "the held army selected");
  // The selection's card: a portrait per selected unit; a click on one opens its card in a dialog,
  // Escape closes it and the selection stays. (One unit: its big portrait.)
  const units = st.defenders;
  const face = units.length > 1 ? `#unit-panel .iso-gallery .unit-chip.portrait[data-unit="${units[0]}"]` : "#unit-panel .iso-portrait.opens";
  await until2(units.length > 1 ? `document.querySelectorAll("#unit-panel .iso-gallery .unit-chip.portrait").length === ${units.length}` : `!!document.querySelector(${q(face)})`, "a portrait per selected unit in the card");
  await click(face);
  await until2(`!!document.querySelector('#modals .modal[data-tag="unit-card"] .unit-card .uc-stats')`, "the unit's card in its dialog");
  await b.key("Escape");
  await until2(`!document.querySelector('#modals .modal[data-tag="unit-card"]') && window.ffh.S.sel?.units.length === ${units.length}`, "the dialog closed by Escape, the selection kept");
  await until2(`(document.querySelector("#unit-panel .army-held")?.textContent ?? "").endsWith(${JSON.stringify(held)})`, "the held line in the unit panel");
  const [wx, wy] = st.withdraw;
  const e = await plotPos(wx, wy);
  await hoverUntil(e, `(document.querySelector("#mapwrap .tooltip .tip-held")?.textContent ?? "").endsWith(${JSON.stringify(held)})`, "the held reason in the path's tooltip", { x: wx, y: wy });
  await shot("hd2d-siege-held");
  await b.eval(`window.ffh.units.clearSelection()`);
  steps.push(`an army held in an invested city (stage siege-hunger, HD-2D): the unit panel's line and the path's refusal; the selection's card: ${st.defenders.length} portraits, a click opens the unit's card`);
}

/** Crusades in the HD-2D map (the default; docs/CRUSADE.md, "Human play"), on a fresh `stage
 *  crusade`: the rail's Crusades advisor marked while the call waits, the call popup over the
 *  map, the units lent from the call's lend dialog (after the war confirmation), the Crusades
 *  advisor with its Show button bringing the camera to the Host, troops lent to the ally from
 *  the trade screen; then back to the flat map. */
async function crusadeHd2d(url, bin, saves) {
  const cfg = encodeURIComponent(JSON.stringify({ animate: false, renderScale: 0.5 }));
  await b.goto(`${url}/?renderer=hd2d&r3d=${cfg}&force3d=1`);
  await until2("window.ffh && window.ffh.ready", "the client to boot (hd2d)");
  await waitHuman("the game in the HD-2D map");
  await answerPopups(false);
  const st = await stage(bin, "crusade", path.join(saves, "staged-crusade-hd2d"));
  await loadSave("staged-crusade-hd2d/crusade", st.turn);
  await until2(`window.ffh.mapView.renderer() === "hd2d" && !!window.ffh.mapView.r3d.cam && document.documentElement.classList.contains("iso")`, "the HD-2D map and its interface", 180000);
  await until2(`(() => { const e = document.querySelector("#iso-rail #btn-crusades"); return !!e && !e.hidden && e.classList.contains("attention"); })()`, "the rail's Crusades advisor, marked");
  const pledge = `${TOP} .modal button.option[data-pledge="yes"]`;
  for (let k = 0; k < 20 && !(await b.eval(`!!document.querySelector(${q(pledge)})`)); k++) {
    // (Never the call's own buttons: the call can come between the test above and this click,
    // and its first option is Pledge, which then went unseen: 1 full run in 6.)
    const other = `${TOP} .modal button.option:not([disabled]):not([data-pledge])`;
    if (await b.eval(`!!document.querySelector(${q(other)})`)) await click(other);
    await new Promise((r) => setTimeout(r, 400));
  }
  await until2(`!!document.querySelector(${q(pledge)}) && !!document.querySelector("#modals .modal.crusade .leader-portrait")`, "the call popup with the target's leader (HD-2D)", 30000);
  await b.eval("window.ffh.mapView.r3d.render(1)");
  await shot("hd2d-crusade-call");
  // The rules are in the help display: the title bar's (i) opens it at the crusade topic, over the
  // call; another topic is a click away; closing it gives the call back.
  await click(`${TOP} .modal.crusade .modal-head button.info`);
  await dialog("Help");
  await until2(`!!document.querySelector('#modals .help-article[data-topic="crusades"]')`, "the help at the crusade topic");
  await click(`${TOP} .help-topic[data-topic="crusades.lending"]`);
  await until2(`/Credit and the spoils/.test(document.querySelector('#modals .help-article[data-topic="crusades.lending"]')?.textContent ?? "")`, "the lending topic");
  await b.eval("window.ffh.mapView.r3d.render(1)");
  await shot("hd2d-crusade-help");
  await closeDialog("Help");
  await until2(`!!document.querySelector(${q(pledge)})`, "the call again after the help");
  await click(pledge);
  await until(async () => (await modalTitles()).some((t) => /Lend units now/.test(t)), "the lend question (HD-2D)");
  await until2(`!document.querySelector("#iso-rail #btn-crusades").classList.contains("attention")`, "the advisor's mark gone with the answer");
  // The staged warriors in the capital, picked in the lend dialog (with their map figures).
  const pick = await S(`(() => {
    const me = S.view.me.player, cap = S.view.cities.find((c) => c.owner === me);
    const ids = S.view.units.filter((u) => u.owner === me && u.x === cap.x && u.y === cap.y && !u.guard && S.data.tables.UnitType[u.type].attack > 0).map((u) => u.id);
    return { ids, x: cap.x, y: cap.y };
  })()`);
  const ids = pick.ids;
  if (ids.length < 3) throw new Error(`the staged warriors are not in the capital: ${JSON.stringify(pick)}`);
  const at = { x: pick.x, y: pick.y };
  await click(`${TOP} .modal-buttons button.primary`);
  await dialog("Lend units");
  await until2(`document.querySelectorAll(${q(`${TOP} .lend-units label.check .iso-sprite`)}).length > 0`, "the lendable units with their figures");
  await b.eval(`(() => { for (const id of ${JSON.stringify(ids)}) { const b = document.querySelector(${q(`${TOP} .lend-units label.check`)} + "[data-unit='" + id + "'] input"); b.checked = true; b.dispatchEvent(new Event("change")); } })()`);
  await b.eval("window.ffh.mapView.r3d.render(1)");
  await shot("hd2d-crusade-lend");
  await click(`${TOP} #crusade-lend`);
  await until(async () => (await modalTitles()).some((t) => /Declare war/.test(t)), "the war confirmation (HD-2D)");
  await click(`${TOP} .modal-buttons button.primary`);
  await until2(`window.ffh.S.view.units.filter((u) => u.lent_by === window.ffh.S.view.me.player).length === ${ids.length}`, "the units lent");
  await answerPopups(false);
  await click("#iso-rail #btn-crusades");
  await dialog("Crusades");
  const row = `${TOP} tr[data-crusade="${st.crusade}"]`;
  await until2(`!!document.querySelector(${q(row)}) && /${ids.length} serving/.test(document.querySelector(${q(row)}).textContent)`, "the crusade with the units lent (HD-2D)");
  await b.eval("window.ffh.mapView.r3d.render(1)");
  await shot("hd2d-crusades");
  const showHost = `${row} button[data-show-host]`;
  await until2(`!!document.querySelector(${q(showHost)})`, "the Show the Host button");
  // The camera away first, so that Show has somewhere to bring it from.
  await b.eval(`window.ffh.mapView.centerOn(${at.x} + 9, ${at.y}, { animate: false })`);
  const inView = `(() => { const m = window.ffh.mapView, s = m.screenOf(${at.x}, ${at.y}), r = m.clearRect(), k = m.cam.ts; return !!s && s.x > r.x0 + k && s.x < r.x1 - k && s.y > r.y0 + k && s.y < r.y1 - k; })()`;
  if (await b.eval(inView)) throw new Error("the Host's plot is still in view with the camera moved away");
  await click(showHost);
  await until(async () => !(await modalTitles()).includes("Crusades"), "the Crusades screen closed by Show");
  await until2(`!window.ffh.mapView.anim && ${inView}`, "the camera at the Host");
  await b.eval("window.ffh.mapView.r3d.render(1)");
  await shot("hd2d-crusade-host");
  await proposeLoan(st, "hd2d-loan");
  await b.eval(`window.ffh.setRenderer("flat")`);
  await until2(`window.ffh.mapView.renderer() === "flat" && !document.querySelector("canvas.map3d")`, "the flat map after the HD-2D crusade");
  steps.push(`crusades in the HD-2D map (stage crusade): the rail's advisor marked while the call waited, the call popup with the target's leader and its (i) opening the help display, ${ids.length} units lent from the lend dialog after the war confirmation, Show the Host from the Crusades advisor, troops lent to the ally as a deal from the trade screen`);
}

/** Shift waypoints, on the staged AutoMoves situation (the warrior `ready` is the only group
 *  waiting; another has orders): with Shift-right-clicks (P5 review), or (`how` "goto") in the
 *  go-to mode, G then Shift-clicks (C++ `selectionListMove` with bShift: P6 review). While Shift
 *  is held nothing is sent and the warrior stays selected (the go-to mode stays on); on release
 *  both legs are sent for the warrior, appended (the go-to mode ends), and its orders end at the
 *  second. */
async function shiftWaypoints(bin, saves, how = "right") {
  const st = await loadStaged(bin, saves, "automoves");
  const w = await S(`S.units.get(${st.ready})`);
  const p = await plotPos(w.x, w.y);
  await b.mouse(p.x, p.y);
  await until2(`window.ffh.S.sel && window.ffh.S.sel.units.length === 1 && window.ffh.S.sel.units[0] === ${st.ready}`, "the waiting warrior selected");
  // Two land plots: one with a path, then a neighbour of it with a path (neither the start).
  const t = await b.eval(`(async () => {
    const S = window.ffh.S;
    const ok = async (x, y) => { const r = await window.ffh.api.query("path", { units: [${st.ready}], x, y }); return r.ok && r.declare_war_team === null && !r.attack; };
    const around = [[1,0],[-1,0],[0,1],[0,-1],[1,1],[-1,-1],[1,-1],[-1,1]];
    const at = (x, y, dx, dy) => ({ x: (x + dx + S.map.w) % S.map.w, y: y + dy });
    for (const [dx, dy] of around) {
      const a = at(${w.x}, ${w.y}, dx, dy);
      if (a.y < 0 || a.y >= S.map.h || !(await ok(a.x, a.y))) continue;
      for (const [ex, ey] of around) {
        const c = at(a.x, a.y, ex, ey);
        if (c.y < 0 || c.y >= S.map.h || (c.x === ${w.x} && c.y === ${w.y})) continue;
        if (await ok(c.x, c.y)) return [a, c];
      }
    }
    return null;
  })()`);
  if (!t) return steps.push("no two plots for the waypoints");
  const p1 = await plotPos(t[0].x, t[0].y);
  const p2 = await plotPos(t[1].x, t[1].y);
  const p1b = await plotPos(t[0].x, t[0].y);
  if (p1.x !== p1b.x || p1.y !== p1b.y) throw new Error("the map moved while placing the waypoints");
  const button = how === "goto" ? "left" : "right";
  const goTo = `(() => { const m = window.ffh.units.currentMode(); return !!m && m.kind === "target" && m.action.mode === "INTERFACEMODE_GO_TO"; })()`;
  if (how === "goto") {
    await until2(`window.ffh.units.currentActions().some((a) => a.kind === "target" && a.mode === "INTERFACEMODE_GO_TO" && a.enabled)`, "the warrior's go-to action");
    await b.key("g");
    await until2(goTo, "the go-to mode (G)");
  }
  await recordPosts();
  await b.keyDown("Shift");
  await b.mouse(p1.x, p1.y, button);
  await until2(`(() => { const w = window.ffh.units.pendingWaypoints(); return w && w.points.length === 1; })()`, "the first waypoint");
  if (how === "goto" && !(await b.eval(goTo))) throw new Error("the go-to mode ended at the first Shift-click");
  await b.mouse(p2.x, p2.y, button);
  await until2(`(() => { const w = window.ffh.units.pendingWaypoints(); return w && w.points.length === 2; })()`, "the second waypoint");
  await new Promise((r) => setTimeout(r, 300));
  const early = await posted();
  if (early.length) throw new Error(`sent while Shift was held: ${JSON.stringify(early)}`);
  if (!(await S(`S.sel && S.sel.units.length === 1 && S.sel.units[0] === ${st.ready}`))) throw new Error("the selection moved while Shift was held");
  await shot(how === "goto" ? "waypoints-goto" : "waypoints");
  await b.keyUp("Shift");
  if (how === "goto") await until2("!window.ffh.units.currentMode()", "the go-to mode to end when Shift is released");
  await until(async () => (await posted()).filter((c) => c.c === "move").length >= 2, "the waypoints sent");
  const sent = (await posted()).filter((c) => c.c === "move");
  const want = t.map(({ x, y }) => ({ units: [st.ready], x, y, append: true }));
  const got = sent.map(({ units, x, y, append }) => ({ units, x, y, append }));
  if (JSON.stringify(got) !== JSON.stringify(want)) throw new Error(`the waypoints sent: ${JSON.stringify(got)}, want ${JSON.stringify(want)}`);
  await waitHuman("the control point after the waypoints");
  await until2(`(() => {
    const S = window.ffh.S;
    const u = S.units.get(${st.ready});
    const g = u && S.groups.get(u.group);
    const last = g && g.missions.length ? g.missions[g.missions.length - 1] : null;
    return u && ((u.x === ${t[1].x} && u.y === ${t[1].y}) || (last && last.d1 === ${t[1].x} && last.d2 === ${t[1].y}));
  })()`, "the warrior's orders to end at the second waypoint", 10000);
  steps.push(`${how === "goto" ? "G, Shift-click" : "Shift-right-click"}: two waypoints held, sent on release, the warrior's orders end at (${t[1].x}, ${t[1].y})`);
}

/** A staged load: the warrior's Load action asks which of two triremes (the LOADUNIT picker);
 *  the second one picked, the warrior is in it. */
async function stagedLoad(bin, saves) {
  const st = await loadStaged(bin, saves, "load", { answer: false });
  // Popups set aside ("Later") in one game come back in the next one at the same turn (P5
  // review: C++ saves the popup queue with the player): load the same save again.
  await later(/^Choose research$/);
  await later(/^What should .* build\?$/);
  await loadSave("staged-load/load", st.turn);
  await until(async () => (await modalTitles()).includes("Choose research"), "the research popup again in the game loaded at the same turn", 10000);
  steps.push("popups set aside come back after loading a game at the same turn");
  await answerPopups(false);
  const p = await plotPos(st.x, st.y);
  await b.mouse(p.x, p.y);
  await until2(`!!document.querySelector('#unit-panel .unit-row[data-unit="${st.unit}"]')`, "the warrior in the stack list");
  await click(`#unit-panel .unit-row[data-unit="${st.unit}"]`);
  await until2(`window.ffh.S.sel && window.ffh.S.sel.units.length === 1 && window.ffh.S.sel.units[0] === ${st.unit}`, "the warrior selected");
  await until2(`!!document.querySelector('#unit-panel button.action[data-kind="load"]:not([disabled])')`, "the Load action");
  await click('#unit-panel button.action[data-kind="load"]');
  const pick = st.transports[1];
  await until(async () => (await modalTitles()).includes("Load into which transport?"), "the transport picker");
  await shot("transport-picker");
  await click(`#modals .modal-buttons button[data-value="${pick}"]`);
  await until2(`(() => { const u = window.ffh.S.units.get(${st.unit}); return u && u.transport === ${pick}; })()`, "the warrior in the picked trireme");
  steps.push(`loaded the warrior into trireme ${pick} through the transport picker`);
}

/** The Duel map of each procedural map type, as the new-game form makes it (width, height, and
 *  whether it wraps east-west and north-south). */
const DUEL_MAPS = {
  Erebus: { w: 32, h: 32, wrap_x: false, wrap_y: false },
  ErebusTerra: { w: 68, h: 32, wrap_x: false, wrap_y: false },
  Marches: { w: 40, h: 28, wrap_x: true, wrap_y: false },
};

/** A map type (Erebus, ErebusTerra, Marches) is selected through the actual new-game form;
 *  the form opens on the Marches, Standard, six opponents and low sea, with a rolled seed. */
async function erebusMap(bin, mapType = "Erebus") {
  const saves = tempDir("smoke-erebus");
  const server = await startServer({ bin, saves, extra: ASSETS });
  try {
    await b.goto(`${server.url}/?renderer=flat`);
    await until2("window.ffh && window.ffh.ready", "the Erebus client to boot");
    await until2('!!document.getElementById("title-new") && !document.getElementById("title-screen").hidden', "the Erebus title screen");
    await click("#title-new");
    await until2('!!document.getElementById("ng-map_script")', "the map-type selector");
    const choices = await b.eval('Array.from(document.getElementById("ng-map_script").options, o => o.value)');
    if (JSON.stringify(choices) !== JSON.stringify(["Fractal", "Erebus", "ErebusTerra", "Marches"])) throw new Error(`map types: ${choices}`);
    const defaults = await b.eval('["ng-map_script", "ng-world", "ng-opponents", "ng-climate", "ng-sea_level"].map((id) => document.getElementById(id).value).join(" ")');
    if (defaults !== "Marches WORLDSIZE_STANDARD 6 CLIMATE_TEMPERATE SEALEVEL_LOW") throw new Error(`the form's defaults: ${defaults}`);
    await b.eval(`(() => {
      for (const [id, value] of [["ng-map_script", "${mapType}"], ["ng-sea_level", "SEALEVEL_MEDIUM"], ["ng-world", "WORLDSIZE_DUEL"], ["ng-seed", "19"], ["ng-opponents", "1"]]) {
        const el = document.getElementById(id); el.value = value; el.dispatchEvent(new Event("change"));
      }
    })()`);
    await shot(mapType === "Erebus" ? "erebus-selection" : `${mapType.toLowerCase()}-selection`);
    await click("#modals .modal-buttons button.primary");
    await waitHuman(`the first ${mapType} turn`, 120000);
    const map = await S("S.map");
    const want = DUEL_MAPS[mapType];
    if (map.w !== want.w || map.h !== want.h || !!map.wrap_x !== want.wrap_x || !!map.wrap_y !== want.wrap_y) throw new Error(`${mapType} geography: ${map.w}x${map.h}, wrap ${map.wrap_x}/${map.wrap_y}`);
    const wraps = want.wrap_x ? (want.wrap_y ? "wrapping both ways" : "east-west wrapping") : (want.wrap_y ? "north-south wrapping" : "nonwrapping");
    steps.push(`${mapType} selected in New game: a ${want.w}x${want.h} ${wraps} world; Fractal remains the default`);
  } finally {
    await b.goto("about:blank");
    await server.stop();
    fs.rmSync(saves, { recursive: true, force: true });
  }
}

/** "Start at war (debug)" on the new-game screen: the search's progress shows, then the game
 *  opens at the attacked civilization with a message naming the attacker, and the start is saved
 *  as `war-start` in the game's directory. */
async function warStart(bin) {
  const saves = tempDir("smoke-war");
  const server = await startServer({ bin, saves, extra: ASSETS });
  try {
    await b.goto(server.url);
    await until2("window.ffh && window.ffh.ready", "the client to boot");
    await until2(`!document.getElementById("title-screen").hidden && !!document.getElementById("title-new")`, "the title screen");
    await click("#title-new");
    await until(async () => (await modalTitles()).includes("New game"), "the New game dialog");
    await b.eval(`(() => {
      const set = (id, v) => { const e = document.getElementById(id); e.value = v; e.dispatchEvent(new Event("change")); };
      set("ng-map_script", "Fractal"); set("ng-sea_level", "SEALEVEL_MEDIUM"); set("ng-opponents", "3");
      set("ng-world", "WORLDSIZE_TINY"); set("ng-seed", "5");
    })()`);
    // The war start sits in the closed "Debug" fold after the victory conditions.
    await b.eval(`document.getElementById("ng-debug").open = true`);
    await click("#ng-war");
    await until2(`/turn \\d+/.test(document.getElementById("ng-war-note")?.textContent ?? "")`, "the search's progress", 60000);
    // The start can open on a decision (an ally's request for troops): answered after the
    // message is read, before the player's turn.
    await until2(`(() => { const S = window.ffh.S; return S.status && (S.status.phase === "human" || S.status.phase === "decision"); })()`, "the war start", 120000);
    await until2(`document.getElementById("title-screen").hidden`, "the title screen to go");
    await until2(`[...document.querySelectorAll("#toasts .toast")].some((t) => /is about to attack your/.test(t.textContent))`, "the war start's message");
    await answerPopups(false);
    await waitHuman("the war start's turn");
    const dirs = fs.readdirSync(saves).filter((f) => fs.existsSync(path.join(saves, f, "war-start.ffhsave")));
    if (dirs.length !== 1) throw new Error(`the war start's save: ${fs.readdirSync(saves)}`);
    await shot("war-start");
    steps.push(`start at war: player ${await S("S.status.human")} at turn ${await S("S.status.turn")} (${dirs[0]}/war-start)`);
  } finally {
    await b.goto("about:blank");
    await server.stop();
    fs.rmSync(saves, { recursive: true, force: true });
  }
}

/** A game started by another client while the page shows the title screen with the New game
 *  dialog open: both go (P5 review). */
async function newGameElsewhere(bin) {
  const saves = tempDir("smoke-elsewhere");
  const server = await startServer({ bin, saves, extra: ASSETS });
  try {
    await b.goto(server.url);
    await until2("window.ffh && window.ffh.ready", "the client to boot");
    await until2(`!document.getElementById("title-screen").hidden && !!document.getElementById("title-new")`, "the title screen");
    await click("#title-new");
    await until(async () => (await modalTitles()).includes("New game"), "the New game dialog");
    const r = await fetch(`${server.url}/api`, {
      method: "POST",
      headers: { "X-FFH": "1", "Content-Type": "application/json" },
      body: JSON.stringify({ id: 1, k: "session", op: "new", setup: { seed: 9, world: "WORLDSIZE_DUEL", opponents: 1 } }),
    });
    if (!(await r.json()).ok) throw new Error("another client could not start a game");
    await waitHuman("the game another client started");
    await until2(`document.getElementById("title-screen").hidden`, "the title screen to go", 10000);
    await until(async () => !(await modalTitles()).includes("New game"), "the New game dialog to close", 10000);
    steps.push("the title screen and its New game dialog went when another client started a game");
  } finally {
    await b.goto("about:blank");
    await server.stop();
    fs.rmSync(saves, { recursive: true, force: true });
  }
}

async function crashScreen(bin) {
  const saves = tempDir("smoke-crash");
  const server = await startServer({ bin, saves, extra: [...ASSETS, "--new", "--world", "WORLDSIZE_DUEL", "--opponents", "1", "--seed", "2", "--panic-at", "1"] });
  try {
    await b.goto(server.url);
    await until2("window.ffh && window.ffh.ready", "the client to boot");
    await waitHuman("the crash test game");
    await answerPopups(false);
    await click("#end-turn");
    await new Promise((r) => setTimeout(r, 400));
    if ((await modalTitles()).includes("End the turn?")) await click('#modals .modal-buttons button:not(.primary):last-child');
    await until(async () => (await modalTitles()).includes("The game crashed"), "the crash screen", 60000);
    const text = await b.eval(`document.querySelector("#modals pre.report").textContent`);
    if (!/deliberate panic/.test(text) || !/ffh-play replay/.test(text)) throw new Error(`the crash report: ${text}`);
    await shot("crash");
    steps.push("crash screen with the replay command");
  } finally {
    // Leave the page before the server goes, or its long-poll fails.
    await b.goto("about:blank");
    await server.stop();
    fs.rmSync(saves, { recursive: true, force: true });
  }
}

async function main() {
  const pw = await loadPlaywright();
  const chrome = pw ? null : findChrome();
  if (!pw && !chrome) {
    return skipped("web-smoke", "no browser: neither the playwright package nor a Chromium executable");
  }
  const bin = findBin(args.bin);
  fs.mkdirSync(OUT, { recursive: true });
  for (const f of fs.readdirSync(OUT)) if (f.endsWith(".png")) fs.rmSync(path.join(OUT, f));
  const saves = tempDir("smoke");
  const server = await startServer({ bin, saves, extra: ASSETS });
  try {
    b = pw ? await playwrightBrowser(pw, problems) : await cdpBrowser(chrome, problems);
    console.log(`web-smoke: ${b.name}; server ${server.url}; screenshots in ${OUT}`);
    const t0 = Date.now();
    await newGame(server.url, saves);
    await classicClient();
    await cycleAll();
    await staleSelection();
    await foundCity();
    await cityQueue();
    await armiesUi();
    await governorsUi();
    await moveUnit();
    await endTurns(TURNS);
    await cityScreen();
    await empireScreens();
    await keysAndLayers();
    await toolsAndSpectate();
    await musicOptions();
    await saveAndLoad();
    await stagedAttack(bin, saves);
    await stagedCapture(bin, saves);
    await stagedTrade(bin, saves);
    await stagedBreakaway(bin, saves);
    await stagedDiplomacy(bin, saves);
    await stagedAutomate(bin, saves);
    await stagedWaypoints(bin, saves);
    await stagedRaid(bin, saves);
    await stagedGovernors(bin, saves);
    await stagedEngagement(bin, saves);
    await stagedElection(bin, saves);
    await stagedCrusade(bin, saves);
    await stagedCards(bin, saves);
    await stagedLoad(bin, saves);
    await shiftWaypoints(bin, saves);
    await shiftWaypoints(bin, saves, "goto");
    await flatRenderer(server.url);
    await rendererIso(server.url);
    await rendererHd2d(server.url);
    await stagedLairs(bin, saves);
    await crusadeHd2d(server.url, bin, saves);
    await siegeHeldHd2d(server.url, bin, saves);
    await erebusMap(bin);
    await erebusMap(bin, "ErebusTerra");
    await erebusMap(bin, "Marches");
    await warStart(bin);
    await newGameElsewhere(bin);
    await crashScreen(bin);
    console.log(`web-smoke: ${steps.length} steps in ${((Date.now() - t0) / 1000).toFixed(1)} s`);
  } catch (e) {
    problems.push(`step failed: ${e.message}`);
    try {
      await b?.shot(path.join(OUT, "failure.png"));
      problems.push(`see ${path.join(OUT, "failure.png")}`);
    } catch {
      /* the browser is gone */
    }
  } finally {
    await b?.goto("about:blank").catch(() => {});
    await b?.close();
    await server.stop();
    fs.rmSync(saves, { recursive: true, force: true });
  }
  for (const s of steps) console.log(`  ${s}`);
  if (problems.length) {
    for (const p of problems) console.error(`FAIL: ${p}`);
    return 1;
  }
  console.log("web-smoke: ok");
  return 0;
}

process.exit(await main());
