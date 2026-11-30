#!/usr/bin/env node
// A clip of the battle screens' replay over a dev fixture (`?battle=<fixture>`: no game is played):
// the watch screen stepped frame by frame on its manual clock (battle_watch.js `dev.manual`,
// `dev.advance`), so the clip runs at the replay's own pace whatever this machine's, each frame a
// screenshot, joined by ffmpeg. For judging how a battle moves (the snap, the blows, the falls),
// which a still cannot show. The map behind the screens is the HD-2D one in software, its frame loop
// idle and its resolution halved (the clip is the screens' frame alone).
//
//   node tools/battle-clip.mjs --bin <built>/ffh-play --out FILE.mp4 [--gif FILE.gif]
//        [--fixture field] [--query "&name=value"] [--from 0] [--to 12] [--fps 30]
//        [--speed 1] [--scale 1] [--crop x,y,w,h] [--gif-fps 20] [--gif-width 640]
//        [--assets crates/ffh-play/assets] [--keep DIR]
//
// `--from`/`--to`: the events played, [from, to) of the fixture's log; `--query`: more of the
// page's address (a prototype's switch); `--crop`: a part of the 1280 x 800 frame;
// `--scale`: the device's pixel ratio (the canvas is supersampled to it); `--keep`: where the
// frames stay (else a temporary directory, removed).

import fs from "node:fs";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import { ROOT, parseArgs, findBin, tempDir, startServer, until, skipped, chromiumLaunch } from "./web-lib.mjs";

const args = parseArgs(process.argv.slice(2), { bin: "value", out: "value", gif: "value", fixture: "value", query: "value", from: "value", to: "value", fps: "value", speed: "value", scale: "value", crop: "value", "gif-fps": "value", "gif-width": "value", assets: "value", keep: "value" });
if (!args.out && !args.gif) throw new Error("give --out FILE.mp4 or --gif FILE.gif");
const ASSETS = path.resolve(args.assets ?? path.join(ROOT, "crates", "ffh-play", "assets"));
const FPS = Number(args.fps ?? 30);
const FROM = Number(args.from ?? 0);
const TO = args.to !== undefined ? Number(args.to) : null;
const CROP = args.crop ? args.crop.split(",").map(Number) : null;
const FRAMES = args.keep ? path.resolve(args.keep) : tempDir("battle-clip");
fs.mkdirSync(FRAMES, { recursive: true });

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

const pw = await loadPlaywright();
if (!pw) process.exit(skipped("battle-clip", "the playwright package was not found"));
if (spawnSync("ffmpeg", ["-version"]).status !== 0) process.exit(skipped("battle-clip", "ffmpeg was not found"));
const server = await startServer({ bin: findBin(args.bin), saves: tempDir("battle-clip-saves"), extra: ["--assets", ASSETS, "--seed", "3", "--opponents", "2", "--world", "WORLDSIZE_DUEL"] });
const browser = await pw.chromium.launch(chromiumLaunch(false));
let failed = false;
let count = 0;
try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: Number(args.scale ?? 1) });
  page.on("pageerror", (e) => ((failed = true), console.error(`page error: ${e.message}`)));
  page.on("console", (m) => m.type() === "error" && console.error(`console: ${m.text()}`));
  const idle = encodeURIComponent(JSON.stringify({ animate: false, renderScale: 0.5, autoQuality: 0 }));
  await page.goto(`${server.url}/?renderer=hd2d&force3d=1&r3d=${idle}&battle=${args.fixture ?? "field"}${args.query ?? ""}`);
  const ready = (expr, what) => until(() => page.evaluate(expr), what, 60000, 100);
  await ready(`!!window.ffh?.battle && window.ffh.battle.screen === "plan" && window.ffh.battle.plan.ready`, "the plan");
  // The HD-2D map started and settled before the clip (its start would slow the first frames).
  await until(() => page.evaluate(`window.ffh.mapView.renderer() === "hd2d" && !!window.ffh.mapView.r3d?.cam`), "the HD-2D map", 180000, 250);
  await until(() => page.evaluate(`window.ffh.mapView.r3d.sprites.atlas.pending === 0`), "the HD-2D sprites", 60000, 250);
  await page.evaluate(() => document.querySelectorAll("#toasts .toast").forEach((t) => t.remove()));
  await page.evaluate(() => document.fonts.ready.then(() => true));
  await page.evaluate(() => (window.ffh.battle.prefs.set("watch", "watch"), window.ffh.battle.plan.attack()));
  await ready(`window.ffh.battle.screen === "watch" && window.ffh.battle.watch.state().ready`, "the battle");
  const n = await page.evaluate(() => window.ffh.battle.watch.state().n);
  const to = Math.min(TO ?? n, n);
  const box = await page.locator("#battle .bt-frame").boundingBox();
  const clip = CROP ? { x: box.x + CROP[0], y: box.y + CROP[1], width: CROP[2], height: CROP[3] } : box;
  const step = (ms) => page.evaluate((ms) => window.ffh.battle.watch.advance(ms), ms);
  await page.evaluate(
    ([from, speed]) => {
      const w = window.ffh.battle.watch;
      w.manual(true);
      w.seek(from);
      w.speed(speed);
    },
    [FROM, Number(args.speed ?? 1)],
  );
  const shoot = () => page.screenshot({ path: path.join(FRAMES, `f_${String(count++).padStart(5, "0")}.png`), clip });
  // a still beat first (paused: the lines breathe, nothing acts), then the events; the clip ends
  // when the event after the last one lands (its lead-in is cut off below) or the battle is over
  // and its last fall has played
  let st = await step(0);
  for (let k = 0; k < Math.ceil(0.3 * FPS); k++) {
    st = await step(1000 / FPS);
    await shoot();
  }
  await page.evaluate(() => window.ffh.battle.watch.play());
  let tail = 0;
  while (count < FPS * 180) {
    st = await step(1000 / FPS);
    await shoot();
    if (st.i > to) break;
    if (st.done && ++tail > FPS * 1.6) break;
  }
  if (st.i > to) {
    // drop the next action's first frames
    const cut = Math.ceil(0.1 * FPS);
    for (let k = 0; k < cut && count > 1; k++) fs.rmSync(path.join(FRAMES, `f_${String(--count).padStart(5, "0")}.png`));
  }
  console.log(`${count} frames at ${FPS} fps (${(count / FPS).toFixed(1)} s), events ${FROM} to ${to}`);
} catch (e) {
  failed = true;
  console.error(e);
} finally {
  await browser.close();
  await server.stop();
}

function ffmpeg(a, what) {
  const r = spawnSync("ffmpeg", ["-hide_banner", "-loglevel", "error", "-y", ...a], { stdio: ["ignore", "inherit", "inherit"] });
  if (r.status !== 0) {
    failed = true;
    console.error(`battle-clip: ffmpeg failed (${what})`);
  }
}

if (!failed && count) {
  const input = ["-framerate", String(FPS), "-i", path.join(FRAMES, "f_%05d.png")];
  if (args.out) {
    const out = path.resolve(args.out);
    fs.mkdirSync(path.dirname(out), { recursive: true });
    // even sides for yuv420p; `neighbor` keeps the pixel art's edges
    ffmpeg([...input, "-vf", "scale=trunc(iw/2)*2:trunc(ih/2)*2:flags=neighbor", "-c:v", "libx264", "-preset", "slow", "-crf", "17", "-pix_fmt", "yuv420p", "-movflags", "+faststart", out], "mp4");
    console.log(out);
  }
  if (args.gif) {
    const gif = path.resolve(args.gif);
    fs.mkdirSync(path.dirname(gif), { recursive: true });
    const vf = `fps=${Number(args["gif-fps"] ?? 20)},scale=${Number(args["gif-width"] ?? 640)}:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=160:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle`;
    ffmpeg([...input, "-vf", vf, gif], "gif");
    console.log(gif);
  }
}
if (!args.keep) fs.rmSync(FRAMES, { recursive: true, force: true });
process.exit(failed ? 1 : 0);
