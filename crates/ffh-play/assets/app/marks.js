// Area effects and tunnels on the map (docs/CARDS.md, "Area effects"; the Lanun's Raging Seas, the
// Weather Engine's Blizzard, Storm and Fog, the Pillar of Dawn; the Khazad's Delve): the view's
// `area_effects` (each with the plots of it you have revealed, sent while you see one of them) and
// `delves` (each tunnel end you have revealed). An effect tints its plots in its kind's colour and
// carries a tag at its centre ("Raging Seas: 12", the turns left); a tunnel end carries a "Delve"
// tag. The plot tooltip's lines are `plotNotes`.
//
// Work sites (docs/WORKS.md): the view's `work_sites`, the plot each of your cities' work crews is
// building on, carry a tag "Mine · 5" (the build, the turns left) with a progress bar under it. The
// city screen's overlay hides these marks; citywork.js draws its city's site with `drawWorkTag`. The
// city screen's crews row reads its words from `crewsRow`. Tile coordinates are never printed: the
// place is the label's ("Mine on Copper") and the plot's own mark.
//
// Each renderer calls its one function after its supply lines (map.js: the flat camera; iso.js: the
// diamond grid; r3d/hud.js: the 3D camera). Pure apart from the drawing: no DOM, no state of its own.

import { S, playerName, dname, turns } from "./state.js";

/** Each kind's colour: tint and tag. */
const KIND_COLOR = {
  raging_seas: "#2a6fd6",
  storm: "#7a7f8c",
  blizzard: "#d8ecff",
  fog: "#b8b8b0",
  pillar_of_dawn: "#f2c94c",
};
const DELVE_COLOR = "#8a5a2b";
/** A work site's tag and its progress bar. */
export const WORK_COLOR = "#6cc24a";

/** The effects to draw: `[{kind, label, owner, x, y, turns_left, plots: [[x, y]...], color}]`. */
export function areaEffects(view = S.view) {
  return (view?.area_effects ?? []).map((e) => ({ ...e, color: KIND_COLOR[e.kind] ?? "#9a9a9a" }));
}

/** The tunnel ends to draw: `[{x, y, to: [x, y], to_place}]` (`to_place`: the other end, named by
 *  the nearest known city). */
export function delveEnds(view = S.view) {
  return view?.delves ?? [];
}

/** The tooltip's lines for plot (x, y): the effects over it and its tunnel. */
export function plotNotes(x, y, view = S.view) {
  const out = [];
  for (const e of areaEffects(view)) {
    if (e.plots.some(([px, py]) => px === x && py === y)) out.push(`${e.label} (${ownerName(e.owner)}): ${e.turns_left} ${e.turns_left === 1 ? "turn" : "turns"} left.`);
  }
  for (const d of delveEnds(view)) {
    if (d.x === x && d.y === y) out.push(`Delve: tunnel to ${d.to_place ?? "another plot"}.`);
  }
  for (const s of workSites(view)) {
    if (s.x !== x || s.y !== y) continue;
    const who = s.city_name ? `Work crews of ${s.city_name}` : "Work crews";
    out.push(`${who}: ${workName(s)}. ${hasTurns(s.turns) ? `${turns(s.turns)}.` : "Stopped."}`);
  }
  return out;
}

// ---------------------------------------------------------------------------------------------
// Work sites (docs/WORKS.md)

const hasTurns = (n) => n !== null && n !== undefined && n >= 0;

/** The work sites to draw: `[{city, city_name, x, y, build, name, label, turns, percent}]`, one
 *  for each of your cities whose crews have a build (the view's `work_sites`; none from an engine
 *  that does not send it). */
export function workSites(view = S.view) {
  return Array.isArray(view?.work_sites) ? view.work_sites.filter((s) => s && Number.isFinite(s.x) && Number.isFinite(s.y)) : [];
}

/** A build's short name ("Mine"): the server's `name`, else the build type's. */
export function workName(b) {
  return b?.name || dname("BuildType", b?.build);
}

/** A build named with its place ("Mine on Copper"): the server's `label`, else the build type's
 *  name without a place. */
export function workLabel(b) {
  return b?.label || dname("BuildType", b?.build);
}

/** A work site's map tag: "Mine · 5", or "Mine" while it has no turn count. */
export function workTagText(s) {
  return hasTurns(s?.turns) ? `${workName(s)} · ${s.turns}` : workName(s);
}

/** A build's progress as a fraction 0..1, or null when the server sent none. */
export function workFrac(b) {
  const p = Number(b?.percent);
  return Number.isFinite(p) ? Math.max(0, Math.min(100, p)) / 100 : null;
}

/** The city screen's crews row for the city query's `crews` (null when there is none):
 *  `{state, label, sub, frac, build}`. `build` (the build, whose x and y place it on the map) and
 *  `frac` are set while the crews build; otherwise `label` is the one line and `sub` is null. */
export function crewsRow(crews) {
  if (!crews) return null;
  const rate = Number.isFinite(crews.rate) ? crews.rate : 0;
  const b = crews.build ?? null;
  const known = ["building", "choosing", "idle", "stopped"];
  let state = known.includes(crews.state) ? crews.state : b ? "building" : rate > 0 ? "idle" : "stopped";
  if (state === "building" && !b) state = rate > 0 ? "idle" : "stopped";
  if (state === "building") {
    const when = hasTurns(b.turns) ? turns(b.turns) : "stopped";
    return { state, label: workLabel(b), sub: `Work crews · ${when} · work rate ${rate}`, frac: workFrac(b), build: b };
  }
  const label = {
    choosing: "Work crews: next build chosen at end of turn",
    idle: "Work crews: nothing to build",
    stopped: "Work crews: stopped (disorder)",
  }[state];
  return { state, label, sub: null, frac: null, build: null };
}

/** A work site's tag centred at (x, y) with its progress bar under it (`drawTag`'s style, in
 *  WORK_COLOR). Shared with citywork.js (the city screen's overlay). */
export function drawWorkTag(g, s, x, y, fs, font = "sans-serif") {
  const box = drawTag(g, workTagText(s), x, y, fs, font, WORK_COLOR);
  const f = workFrac(s);
  if (f === null) return;
  const bw = Math.max(12, box.w - box.h);
  const bh = Math.max(3, Math.round(fs * 0.28));
  const bx = Math.round(x - bw / 2);
  const by = Math.round(y + box.h / 2 + 2);
  g.save();
  g.fillStyle = "rgba(14,12,10,0.88)";
  g.fillRect(bx - 1, by - 1, bw + 2, bh + 2);
  g.fillStyle = WORK_COLOR;
  g.fillRect(bx, by, Math.round(bw * f), bh);
  g.restore();
}

function ownerName(p) {
  try {
    return playerName(p);
  } catch {
    return `Player ${p}`;
  }
}

/** A tag centred at (x, y): `text` in a rounded box of colour `color`, `fs` its font size.
 *  Returns the box's size `{w, h}`. */
function drawTag(g, text, x, y, fs, font, color) {
  g.save();
  g.font = `700 ${Math.round(fs)}px ${font}`;
  g.textAlign = "center";
  g.textBaseline = "middle";
  const w = g.measureText(text).width + fs;
  const hgt = fs + 6;
  const x0 = x - w / 2;
  const y0 = y - hgt / 2;
  const r = hgt / 2;
  g.beginPath();
  g.moveTo(x0 + r, y0);
  g.arcTo(x0 + w, y0, x0 + w, y0 + hgt, r);
  g.arcTo(x0 + w, y0 + hgt, x0, y0 + hgt, r);
  g.arcTo(x0, y0 + hgt, x0, y0, r);
  g.arcTo(x0, y0, x0 + w, y0, r);
  g.closePath();
  g.fillStyle = "rgba(14,12,10,0.88)";
  g.fill();
  g.lineWidth = 1.5;
  g.strokeStyle = color;
  g.stroke();
  g.fillStyle = "#fff4dc";
  g.fillText(text, x, y + 0.5);
  g.restore();
  return { w, h: hgt };
}

/** Fills polygon `pts` `[{x, y}]` with `color` at `alpha`. */
function tint(g, pts, color, alpha) {
  if (!pts || pts.length < 3) return;
  g.save();
  g.globalAlpha = alpha;
  g.fillStyle = color;
  g.beginPath();
  pts.forEach((p, i) => (i ? g.lineTo(p.x, p.y) : g.moveTo(p.x, p.y)));
  g.closePath();
  g.fill();
  g.restore();
}

const tagText = (e) => `${e.label}: ${e.turns_left}`;

/** map.js (the flat map). `m` the MapView. */
export function drawMarksFlat(m, g, font = "sans-serif") {
  const ts = m.cam.ts;
  const fs = Math.max(9, Math.min(12, ts * 0.2));
  const drawn = { effects: 0, delves: 0, works: 0 };
  m.marksDrawn = drawn;
  for (const e of areaEffects()) {
    for (const [x, y] of e.plots) m.eachCopy(x, y, (sx, sy) => tint(g, [{ x: sx, y: sy }, { x: sx + ts, y: sy }, { x: sx + ts, y: sy + ts }, { x: sx, y: sy + ts }], e.color, 0.22));
    m.eachCopy(e.x, e.y, (sx, sy) => drawTag(g, tagText(e), sx + ts / 2, sy + ts * 0.2, fs, font, e.color));
    drawn.effects++;
  }
  for (const d of delveEnds()) {
    m.eachCopy(d.x, d.y, (sx, sy) => drawTag(g, "Delve", sx + ts / 2, sy + ts * 0.2, fs, font, DELVE_COLOR));
    drawn.delves++;
  }
  // Work sites: in the plot's lower half, clear of the tags above.
  for (const s of workSites()) {
    m.eachCopy(s.x, s.y, (sx, sy) => drawWorkTag(g, s, sx + ts / 2, sy + ts * 0.62, fs, font));
    drawn.works++;
  }
}

/** iso.js (the isometric map). `iso` the IsoMap, `f` its frame. */
export function drawMarksIso(iso, g, f, font = "sans-serif") {
  const fs = Math.max(9, 12 * f.s);
  const drawn = { effects: 0, delves: 0, works: 0 };
  iso.marksDrawn = drawn;
  const corners = [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]];
  const at = (x, y) => {
    const c = iso.center(x, y);
    return { x: c.sx, y: c.sy + iso.dropAt(x, y) };
  };
  for (const e of areaEffects()) {
    for (const [x, y] of e.plots) {
      const c = at(x, y);
      tint(g, corners.map(([dx, dy]) => {
        const st = iso.step(dx, dy);
        return { x: c.x + st.x, y: c.y + st.y };
      }), e.color, 0.22);
    }
    const c = at(e.x, e.y);
    drawTag(g, tagText(e), c.x, c.y - 18 * f.s, fs, font, e.color);
    drawn.effects++;
  }
  for (const d of delveEnds()) {
    const c = at(d.x, d.y);
    drawTag(g, "Delve", c.x, c.y - 18 * f.s, fs, font, DELVE_COLOR);
    drawn.delves++;
  }
  // Work sites: on the diamond's front half, clear of the tags above.
  for (const s of workSites()) {
    const c = at(s.x, s.y);
    drawWorkTag(g, s, c.x, c.y + 8 * f.s, fs, font);
    drawn.works++;
  }
}

/** r3d/hud.js (the 3D map). `r3d` the renderer. */
export function drawMarksR3d(r3d, cam, g, inView, font = "sans-serif") {
  const world = r3d.world;
  const ts = r3d.ts;
  const fs = Math.max(9, Math.min(13, ts * 0.12));
  const drawn = { effects: 0, delves: 0, works: 0 };
  r3d.marksDrawn = drawn;
  const ground = (x, y, u, w) => r3d.project(cam, [r3d.nearX(x) + u, world.plotHeight(x, y) + 0.03, -(y + w)]);
  for (const e of areaEffects()) {
    for (const [x, y] of e.plots) {
      const pts = [ground(x, y, 0, 0), ground(x, y, 1, 0), ground(x, y, 1, 1), ground(x, y, 0, 1)];
      if (pts.some((p) => !p) || !pts.some((p) => inView(p))) continue;
      tint(g, pts, e.color, 0.22);
    }
    const p = ground(e.x, e.y, 0.5, 0.5);
    if (p && inView(p)) drawTag(g, tagText(e), p.x, p.y - Math.max(10, ts * 0.15), fs, font, e.color);
    drawn.effects++;
  }
  for (const d of delveEnds()) {
    const p = ground(d.x, d.y, 0.5, 0.5);
    if (p && inView(p)) {
      drawTag(g, "Delve", p.x, p.y - Math.max(10, ts * 0.15), fs, font, DELVE_COLOR);
      drawn.delves++;
    }
  }
  // Work sites: below the plot's centre on screen, clear of the tags above it and of the head of a
  // unit standing on it.
  for (const s of workSites()) {
    const p = ground(s.x, s.y, 0.5, 0.5);
    if (p && inView(p)) {
      drawWorkTag(g, s, p.x, p.y + Math.max(8, ts * 0.14), fs, font);
      drawn.works++;
    }
  }
}

