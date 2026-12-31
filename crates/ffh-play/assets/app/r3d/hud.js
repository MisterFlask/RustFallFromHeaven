// The 3D map's interface marks (docs/R3D.md "Readability"), drawn on the map's 2D canvas over the
// WebGL frame, outside every painterly filter: city name plates (size, capital star, an enemy's
// swords), unit stack tags (owner, friend or enemy, force, threat, state, health), the resource
// markers, the Yields layer's plates, the discs of the selection's path and the combat flashes. Each is
// anchored to a world point and projected with the frame's camera, so it tracks the 3D scene.
// The Sea layer itself is in the world (sealayer.js); here only its cut lanes' labels, the wear
// pips, the harbour marks on the plates, and the boxes a hover or a click finds a sea by.

import { me, dname, tname, ownerLines } from "../state.js";
import { TS as S, unitsAt, turnedLines } from "./turn.js";
import * as T from "../tiles.js";
import { manaSchool, manaColour, manaInk, MANA_SPHERES } from "../mana-art.js";
import { CATALOG } from "./assets/catalog.js";
import { SEA } from "./world.js";
import { drawCityWork } from "../citywork.js";
import { plateTag, plateRing } from "../raids.js";
import { platePips, pipColour } from "../guard_view.js";
import { unwrapSegment, flowOffset, drawLine, drawMark } from "../linedraw.js";
import { tradeLines, tradeShown } from "../trade.js";
import { stackWear, drawWearPip, drawHarbourMark, harbourMark } from "../sea.js";
import { outpostTag } from "../lanes.js";
import { drawMarksR3d } from "../marks.js";
import { holdHit, holdMark, holdsCapital, starHit, winterHit, wonderHit } from "../plates.js";
import { forceShort, stackForce, viewForces } from "../stacks.js";
import { CARDS, RESOURCES } from "./hd2d/art/index.js";
import { ISO_TABLES } from "../iso.js";
import { SPRITES } from "../iso/sprites.js";

const FONT = "system-ui, 'DejaVu Sans', 'Segoe UI', sans-serif";
/** The names on the map (cities, Wonders, armies' owners, area effects): the interface's lettering (hd2d.css
 *  --iso-font). Numbers keep the plain face, which reads better small. */
const NAME_FONT = "Vollkorn, 'Palatino Linotype', 'Book Antiqua', Palatino, Georgia, serif";
let nameFontAsked = false;
/** A canvas does not wait for a web font: ask for its weights once and draw again when they come. */
function askNameFont(redraw) {
  if (nameFontAsked || typeof document === "undefined" || !document.fonts?.load) return;
  nameFontAsked = true;
  Promise.all([400, 600, 700].map((w) => document.fonts.load(`${w} 14px Vollkorn`))).then(redraw, () => {});
}

/** How strongly the terrain map shows its small marks (resource pins, whole guard pips) at `ts` px
 *  a plot: whole at the play zoom, gone on the strategic view, where they would cover the land. */
export function smallMarkAlpha(ts) {
  const t = Math.max(0, Math.min(1, (ts - 38) / 32));
  return t * t * (3 - 2 * t);
}

/** Whether a stack's owner is named beside its shield on the strategic view: only the stack picked
 *  or pointed at, and enemies. Elsewhere the shield's colour says whose it is. */
export const namesOwner = (pin) => !!pin.s.picked || !!pin.hovered || pin.rel === "enemy";

/** The stack tags' and plates' colours by the owner's relation to the viewer (stacks.js
 *  `relationOf`): [body, rim]. */
const RELATION_STYLE = {
  own: ["rgba(18,14,12,0.9)", "#f4ecd8"],
  peace: ["rgba(18,14,12,0.9)", "#8a8478"],
  ally: ["rgba(16,44,32,0.9)", "#5fd08a"],
  enemy: ["rgba(96,20,16,0.92)", "#ff5a40"],
};
const ENEMY_CITY_BODY = "rgba(96,20,16,0.88)";
const PICKED_RIM = "#ffd75a";
const INK = "#f4ecd8";

/** Crossed swords (an enemy's mark) in the square at (x, y) of side `sz`: two strokes, each sword
 *  a blade from its hilt at a lower corner to its point at the opposite upper corner, with a short
 *  crossguard near the hilt. */
function crossedSwords(g, x, y, sz, colour = INK) {
  g.save();
  g.lineCap = "round";
  g.strokeStyle = colour;
  g.lineWidth = Math.max(1.5, sz * 0.15);
  const guard = sz * 0.2;
  for (const dir of [1, -1]) {
    // Hilt at the lower corner, point at the opposite upper corner.
    const hx = dir > 0 ? x : x + sz, hy = y + sz;
    const px = dir > 0 ? x + sz : x, py = y;
    // The guard: across the blade, a quarter of the way up from the hilt.
    const gx = hx + (px - hx) * 0.27, gy = hy + (py - hy) * 0.27;
    g.beginPath();
    g.moveTo(hx, hy);
    g.lineTo(px, py);
    g.moveTo(gx - guard, gy - guard * dir);
    g.lineTo(gx + guard, gy + guard * dir);
    g.stroke();
  }
  g.restore();
}

/** `n` small filled triangles (a threat's level), the first's left at `x`, centred on `cy`, each
 *  `sz` wide with a gap of 2 px. Returns the width drawn. */
function threatTriangles(g, x, cy, n, sz) {
  const gap = 2;
  for (let i = 0; i < n; i++) {
    const x0 = x + i * (sz + gap);
    g.beginPath();
    g.moveTo(x0, cy + sz * 0.45);
    g.lineTo(x0 + sz, cy + sz * 0.45);
    g.lineTo(x0 + sz / 2, cy - sz * 0.45);
    g.closePath();
    g.fillStyle = "#ffb347";
    g.fill();
    g.lineWidth = 1;
    g.strokeStyle = "rgba(20,10,6,0.9)";
    g.stroke();
  }
  return n ? n * sz + (n - 1) * gap : 0;
}

// ---- Resource markers: the resource's own art on a pale disc on a stem (each type and size
// pre-rendered once into an offscreen canvas, then blitted per plot).

/** The art key of BonusType `type` (its HD-2D card, else its isometric sprite; hd2d/sprites.js
 *  resolves the same keys). */
export function resourceArtKey(type) {
  return RESOURCES[type] ?? ISO_TABLES.resourceSprite(type);
}

/** The art's size and opaque box ([x0, y0, x1, y1]) for key `key`, or null. */
export function resourceArtInfo(key) {
  return CARDS[key] ?? SPRITES[key] ?? null;
}

const RES_ART = new Map();
const RES_MARK = new Map();
/** Asks for a HUD repaint when an image has loaded (set by each HUD pass). */
let resRedraw = null;

function resourceArt(key) {
  let a = RES_ART.get(key);
  if (a) return a;
  a = { im: null, ok: false };
  RES_ART.set(key, a);
  if (typeof Image === "undefined" || !resourceArtInfo(key)) return a;
  const im = new Image();
  im.onload = () => {
    a.ok = true;
    resRedraw?.();
  };
  im.src = new URL(Object.hasOwn(CARDS, key) ? `./hd2d/art/${key}.png` : `../iso/${key}.png`, import.meta.url).href;
  a.im = im;
  return a;
}

/** The marker of BonusType `type` (named `name`) at disc radius `rad` (CSS px) for device ratio
 *  `dpr`: a canvas with `ox`, `oy` (the stem's foot, CSS px). Letters
 *  stand in the disc until the art has loaded. */
function resourceMarker(type, name, rad, dpr) {
  const art = resourceArt(resourceArtKey(type));
  const k = `${type}|${rad}|${dpr}|${art.ok ? 1 : 0}`;
  let c = RES_MARK.get(k);
  if (c) return c;
  const pad = 2;
  const cw = rad * 2 + pad * 2;
  const ch = rad * 2.9 + pad * 2;
  c = document.createElement("canvas");
  c.width = Math.ceil(cw * dpr);
  c.height = Math.ceil(ch * dpr);
  const g = c.getContext("2d");
  g.scale(dpr, dpr);
  const cx = rad + pad, cy = rad + pad;
  const mana = type.startsWith("BONUS_MANA");
  g.strokeStyle = "rgba(20,14,8,0.85)";
  g.lineWidth = 1.5;
  g.beginPath();
  g.moveTo(cx, cy + rad);
  g.lineTo(cx, cy + rad * 1.9);
  g.stroke();
  g.beginPath();
  g.arc(cx, cy, rad, 0, Math.PI * 2);
  g.fillStyle = mana ? manaColour(type) : "#f3e8c8";
  g.fill();
  g.stroke();
  const info = resourceArtInfo(resourceArtKey(type));
  if (art.ok && info) {
    const [x0, y0, x1, y1] = info.box ?? [0, 0, info.w, info.h];
    const bw = Math.max(1, x1 - x0), bh = Math.max(1, y1 - y0);
    // The art's px are its table's; the image may be stored at another scale.
    const sx = (art.im.naturalWidth || info.w) / info.w, sy = (art.im.naturalHeight || info.h) / info.h;
    const f = (rad * 1.55) / Math.max(bw, bh);
    g.imageSmoothingEnabled = true;
    g.imageSmoothingQuality = "high";
    g.drawImage(art.im, x0 * sx, y0 * sy, bw * sx, bh * sy, cx - (bw * f) / 2, cy - (bh * f) / 2, bw * f, bh * f);
  } else {
    g.textAlign = "center";
    g.textBaseline = "middle";
    g.fillStyle = mana ? manaInk(type) : "#3a2a10";
    g.font = `700 ${Math.round(rad)}px ${FONT}`;
    g.fillText(mana ? MANA_SPHERES[manaSchool(type)] ?? "Ma" : T.abbrev(name), cx, cy + 0.5);
  }
  c.ox = cx;
  c.oy = cy + rad * 1.9;
  RES_MARK.set(k, c);
  return c;
}

function roundRect(g, x, y, w, h, r) {
  g.beginPath();
  g.moveTo(x + r, y);
  g.arcTo(x + w, y, x + w, y + h, r);
  g.arcTo(x + w, y + h, x, y + h, r);
  g.arcTo(x, y + h, x, y, r);
  g.arcTo(x, y, x + w, y, r);
  g.closePath();
}

// Relative luminance of a "#rrggbb" colour (0..1), for picking readable text on an owner disc.
function hexLum(hex) {
  const h = String(hex).replace("#", "");
  if (h.length < 6) return 0.5;
  const r = parseInt(h.slice(0, 2), 16) / 255, g = parseInt(h.slice(2, 4), 16) / 255, b = parseInt(h.slice(4, 6), 16) / 255;
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function drawHud(r3d, cam) {
  r3d.hudDirty = false;
  drawHudParts(r3d, cam);
  // The spectator mode's markers (this turn's fights, the flags) over the HUD, which clears the
  // 2D canvas (MapView.drawMarkers).
  r3d.view.drawMarkers?.();
}

function drawHudParts(r3d, cam) {
  const v = r3d.view;
  const g = v.ctx;
  g.setTransform(v.dpr, 0, 0, v.dpr, 0, 0);
  g.clearRect(0, 0, v.vw, v.vh);
  r3d.pathEnd = null;
  if (!v.map || !r3d.world) return;
  const ts = r3d.ts;
  const mine = me()?.player;
  // The pins and lettering live on the 2D canvas. A batch of new images
  // can all paint together without redrawing the WebGL world underneath.
  const repaint = () => { r3d.hudDirty = true; };
  askNameFont(repaint);
  const inView = (p, m = 40) => p && p.x > -m && p.y > -m && p.x < v.vw + m && p.y < v.vh + m;

  // The city works through the ground itself. World labels, force badges and resource
  // pins would cover its citizen controls, especially at the smaller zoom steps.
  const screenCity = v.overlay.city;
  // The city screen's work area (citywork.js): each plot's outline on the ground, sampled along
  // its edges so it follows the slopes; its yields and citizen over its centre.
  if (screenCity) {
    r3d.plateHits = [];
    r3d.seaHits = [];
    const world = r3d.world;
    const N = 4;
    const ground = (mx, my) => Math.max(SEA, world.heightAt(mx, my)) + 0.02;
    drawCityWork(g, screenCity, {
      ts, fitYields: r3d.mode === "hd2d",
      outline: (p) => {
        const pts = [];
        const x0 = r3d.nearX(p.x);
        for (const [ax, ay, bx, by] of [[0, 0, 1, 0], [1, 0, 1, 1], [1, 1, 0, 1], [0, 1, 0, 0]]) {
          for (let k = 0; k < N; k++) {
            const u = ax + ((bx - ax) * k) / N;
            const w = ay + ((by - ay) * k) / N;
            const q = r3d.project(cam, [x0 + u, ground(p.x + u, p.y + w), -(p.y + w)]);
            if (!q) return null;
            pts.push([q.x, q.y]);
          }
        }
        return pts.some(([x, y]) => inView({ x, y }, 0)) ? pts : null;
      },
      anchor: (p) => r3d.project(cam, [r3d.nearX(p.x) + 0.5, world.plotHeight(p.x, p.y) + 0.02, -(p.y + 0.5)]),
    }, { hover: v.overlay.hover, redraw: () => v.request() });
    return;
  }

  // The Sea layer (docs/NAVAL.md section 10) is drawn in the world (sealayer.js); its cut lanes'
  // labels here, under every mark.
  // The Yields layer: a veil over the map first, so the art recedes, then the yields' plates,
  // under every other mark.
  if (v.layer === "yield") {
    g.fillStyle = "rgba(8,8,12,0.38)";
    g.fillRect(0, 0, v.vw, v.vh);
    if (ts >= 40) drawYields(r3d, cam, g, inView);
  }

  const seaOn = v.layer === "sea";
  if (seaOn) drawCutLabels(r3d, cam, g, inView);

  // Who owns each stack and city, friend or enemy, and how big a problem a stack is (stacks.js;
  // once a view).
  const forces = viewForces(S);
  const relOf = (owner) => forces?.relation(owner) ?? (owner === mine ? "own" : "peace");
  const threatAt = (s, f) => (forces ? forces.threat(s.x, s.y, f).level : 0);
  const labels = new OwnerLabelLayout(v);
  const taken = ts < 60 ? labels : null;

  // Drawn under every other mark: a pin never covers a city's plate or a stack's tag.
  // Resource markers: on each revealed resource a pin, the resource's own art on a pale disc (a
  // mana node's in its school's colour) on a stem from the prop's spot, from 36 px a plot up (further
  // out a marker would be a plot wide), so resources
  // read where the props disappear among the rocks and shrubs (F12); dimmed on remembered (fogged)
  // plots, as the city plates are. Fog of war is intact: the server sends -1 for unrevealed plots
  // and the remembered bonus for fogged ones.
  // On the terrain map they fade out on the way to the strategic view (`smallMarkAlpha`); the other
  // layers keep them.
  const small = r3d.mode === "hd2d" && v.layer === "terrain" ? smallMarkAlpha(ts) : 1;
  if (ts >= 36 && small > 0.05 && v.map.bonus && (r3d.resourceChips?.() ?? true)) {
    const map = v.map;
    const rr = r3d.visibleRect(cam);
    // On the terrain map the sprite does most of the work close in. Leave the pin
    // legible over units and towns, with the full-sized markers on the economy layers.
    const compact = r3d.mode === "hd2d" && v.layer === "terrain";
    const rad = Math.round(Math.max(9, Math.min(compact ? 10 : 13, ts * 0.125)));
    const dpr = v.dpr || 1;
    // The marker already contains one filtered reduction of the artwork at device resolution.
    // Blit it 1:1 on the pixel grid so a fractional camera position cannot blur it a second time.
    g.save();
    g.resetTransform();
    resRedraw = repaint;
    // Every resource's art starts loading at once (small images), so letters stand in briefly.
    if (!RES_ART.size) for (const bt of S.data?.tables?.BonusType ?? []) resourceArt(resourceArtKey(bt.type));
    for (let y = Math.max(0, Math.floor(rr.y0)); y <= Math.min(map.h - 1, Math.ceil(rr.y1)); y++) {
      for (let xx = Math.floor(rr.x0); xx <= Math.ceil(rr.x1); xx++) {
        const x = T.wrapCoord(xx, map.w, map.wrap_x);
        if (x === null) continue;
        const i = y * map.w + x;
        const b = map.bonus[i];
        if (b == null || b < 0) continue;
        if (map.vis && map.vis[i] === 0) continue;
        const fogged = map.vis && map.vis[i] !== 2;
        // Follow the actual card. The modelled props stand at dress.js BONUS_SPOT.
        const p = r3d.projectResource?.(cam, i, xx - x) ??
          r3d.project(cam, [xx + 0.5 - 0.26, r3d.world.plotHeight(x, y) + 0.18, -(y + 0.5 - 0.2)]);
        if (!inView(p)) continue;
        const type = tname("BonusType", b) ?? "";
        const mk = resourceMarker(type, dname("BonusType", b), rad, dpr);
        // Keep the disc clear of owner names. The thin stem can cross one.
        taken?.add([p.x - mk.ox, p.y - mk.oy, p.x + mk.ox, p.y - mk.oy + 2 * mk.ox]);
        g.globalAlpha = small * (fogged ? 0.55 : compact && !type.startsWith("BONUS_MANA") ? 0.88 : 1);
        g.drawImage(mk, Math.round((p.x - mk.ox) * dpr), Math.round((p.y - mk.oy) * dpr));
      }
    }
    g.restore();
  }

  // Zoomed far out the figures are too small to tell apart: each stack also gets a counter, a
  // small shield in its owner's colour on a stem over the figure (the strategy map's pieces),
  // carrying the stack's force (blank for a stack without force); its outline says the relation,
  // triangles over an enemy's its threat. Beside an enemy's, the picked one and the one pointed at,
  // its owner by name (`drawOwnerLabels`).
  // Leave the shields in place. Choose a side for the names after the city plates have
  // claimed their space, so a wide city name or Wonder can't cut an owner's name in half.
  const pins = [];
  const k = Math.max(0, Math.min(1, (60 - ts) / 16));
  if (taken) {
    g.textAlign = "center";
    g.textBaseline = "middle";
    for (const s of r3d.stacks ?? []) {
      const a = s.anchor;
      if (!a) continue;
      const base = r3d.projectStack(cam, a);
      if (!inView(base)) continue;
      // A shield in the owner's colour on a stem, carrying the stack's force (nothing when it has
      // none: settlers, workers, empty transports).
      const rel = relOf(s.top.owner);
      const F = stackForce(s.units);
      const r = 7 + 4 * k;
      const x = base.x, y = base.y - 9 - 6 * k;
      const ab = F > 0 ? forceShort(F) : "";
      // The shield is as wide as its text needs: two characters fit its own width, a longer
      // force widens it (the text keeps its size).
      g.font = `700 ${Math.round(r * 1.15)}px ${FONT}`;
      const rw = Math.max(r, ab ? g.measureText(ab).width / 2 + 3 : 0);
      g.globalAlpha = 0.7 + 0.3 * k;
      g.strokeStyle = "rgba(15,10,8,0.85)";
      g.lineWidth = 1.5;
      g.beginPath();
      g.moveTo(base.x, base.y);
      g.lineTo(x, y + r);
      g.stroke();
      g.beginPath();
      g.moveTo(x - rw, y - r);
      g.lineTo(x + rw, y - r);
      g.lineTo(x + rw, y + r * 0.2);
      g.quadraticCurveTo(x + rw, y + r * 0.9, x, y + r * 1.5);
      g.quadraticCurveTo(x - rw, y + r * 0.9, x - rw, y + r * 0.2);
      g.closePath();
      g.fillStyle = s.team;
      g.fill();
      g.strokeStyle = s.picked ? "#fff2a8" : rel === "enemy" ? RELATION_STYLE.enemy[1] : rel === "ally" ? RELATION_STYLE.ally[1] : "rgba(15,10,8,0.9)";
      g.lineWidth = s.picked || rel === "enemy" ? 2 : rel === "ally" ? 1.6 : 1.2;
      g.stroke();
      const level = rel === "enemy" ? threatAt(s, F) : 0;
      const sz = Math.max(5, Math.round(r * 0.7));
      if (level) {
        const tw = level * sz + (level - 1) * 2;
        threatTriangles(g, x - tw / 2, y - r - 3 - sz * 0.45, level, sz);
      }
      if (ab) {
        g.lineWidth = 2;
        g.strokeStyle = "rgba(12,8,6,0.9)";
        g.fillStyle = "#f8f2e4";
        g.strokeText(ab, x, y + 1);
        g.fillText(ab, x, y + 1);
      }
      // An own stack that waits for orders: a green dot at the shield's corner (the tag's ready
      // disc, at this zoom; a resting or spent stack has none).
      const resting = s.mark === "fortify" || s.mark === "sleep" || s.mark === "sentry" || s.mark === "heal";
      if (rel === "own" && s.top.owner === mine && !resting && (s.moves ?? s.top.moves > 0)) {
        g.beginPath();
        g.arc(x + rw, y - r, 3.5, 0, Math.PI * 2);
        g.fillStyle = "#4fe06a";
        g.fill();
        g.strokeStyle = "rgba(10,8,6,0.8)";
        g.lineWidth = 1;
        g.stroke();
      }
      g.globalAlpha = 1;
      pins.push({
        s, x, y, rw, r, rel, level, force: F, alpha: 0.7 + 0.3 * k,
        hovered: v.overlay.hover?.x === s.x && v.overlay.hover.y === s.y,
        // The shield's box, its corner dot and its threat's triangles with it.
        box: [x - rw - 4, y - r - (level ? 3 + sz : 4), x + rw + 4, y + r * 1.5],
      });
    }
  }

  // A garrison on a slope can stand well below the city's plot centre. Leave the plate
  // beneath the lowest pair of boots, including when a river forced the squad to one side.
  const feet = new Map();
  if (r3d.mode === "hd2d" && ts >= 60) {
    for (const s of r3d.stacks ?? []) {
      if (!s.onCity) continue;
      const id = v.map.city[s.k];
      feet.set(id, Math.max(feet.get(id) ?? -Infinity, stackFoot(r3d, cam, s)));
    }
  }
  // City plates sit above counters and below stack badges. The capital's crown and the
  // ribbons use the same position for drawing and hit testing (MapView.plateAt).
  const plateHits = [];
  r3d.plateHits = plateHits;
  // Zoomed out, the shield over a city's garrison: the plate keeps clear of its number.
  const garrison = new Map();
  for (const p of pins) if (p.s.onCity) garrison.set(v.map.city[p.s.k], p);
  for (const c of r3d.cities ?? []) {
    // The view's entry as it is now: the dressing keeps the entry its plot was dressed with, and
    // what the plate shows (a siege) changes without a
    // redress of the plot.
    const city = S.cities.get(c.city.id) ?? c.city;
    // At the plot's front edge, clear of the gate where the garrison stands; in front of the walls
    // of a great city that spills over its plot (the catalog's cityReach).
    const reach = CATALOG.cityReach?.({ size: city.size ?? 1, walls: !!city.walls, capital: !!city.capital }) ?? 0.5;
    const p = r3d.project(cam, [r3d.nearX(c.x), c.y, c.z + Math.min(0.92, Math.max(0.56, reach + 0.05))]);
    if (!inView(p, 120)) continue;
    const col = T.playerColor(city.owner, S.players.get(city.owner)?.barbarian);
    const seen = city.visible !== false;
    const fs = Math.max(10, Math.min(15, Math.round(ts * 0.15)));
    // (The serif's letters are smaller for their size: a pixel more.)
    const nameFont = `600 ${fs + 1}px ${NAME_FONT}`;
    g.font = nameFont;
    const name = ts >= 40 ? (city.name ?? "") + outpostTag(city) + plateTag(city) : "";
    const tw = g.measureText(name).width;
    // A city out of sight has no size to show: a block of the owner's colour at the plate's end, as
    // on a stack's tag, in the size disc's place; without a name, a dot of the colour is the marker.
    const sized = city.size != null;
    const sizeR = fs * (sized || name ? 0.78 : 0.55);
    const block = !sized && name ? Math.max(6, Math.round(fs * 0.6)) : 0;
    const lead = block || sizeR * 2 + 4;
    const pad = fs * 0.45;
    // An enemy's city (at war with you, or a barbarian's): a red body and crossed swords after the name.
    const enemy = relOf(city.owner) === "enemy";
    const sw = enemy ? Math.round(fs * 0.8) : 0;
    const w = (name ? tw + pad * 2 : 0) + lead + (enemy ? sw + (name ? fs * 0.2 : pad) : 0);
    // Over the roofs of a painted town, so nothing covers it. At the plot's front for a modelled
    // one, and while a stack stands on the plot behind, which the plate would hide.
    const roof = unitsAt(city.x, city.y + 1).length ? null : r3d.projectTown?.(cam, city) ?? null;
    const { h: tall, wfs, above, centre } = cityPlateLayout(city, fs, p.y, feet.get(city.id), roof?.y);
    const h = sized || name ? tall : lead;
    if (roof) p.x = roof.x;
    p.y = centre;
    // Raids (docs/RAIDS.md, section 8; raids.js): a contested or overrun city's plate is ringed in
    // dashed amber (a besieged one's solid red wins).
    const ring = plateRing(city);
    // City guards (guard_view.js): a pip a guard place under the plate. On the strategic view a
    // garrison at full strength shows none (`smallMarkAlpha`).
    const pips = platePips(city);
    const pipAlpha = ring || pips.some((q) => q.fallen || q.pct < 100) ? 1 : small;
    const pipped = pips.length > 0 && pipAlpha > 0.05;
    const pin = garrison.get(city.id);
    if (pin) {
      const foot = h / 2 + (pipped ? PIP_ROOM(fs) : 0);
      const top = [pin.x, Math.min(p.y, pin.box[1] - foot)];
      // In a crowd, beside the shield instead, where the plate would cover another's number on it.
      const clear = ([px, py]) => !pins.some((q) => q !== pin && q.box[0] < px + w / 2 && q.box[2] > px - w / 2 && q.box[1] < py + foot && q.box[3] > py - h / 2);
      [p.x, p.y] = [top, [pin.box[2] + w / 2, pin.y], [pin.box[0] - w / 2, pin.y]].find(clear) ?? top;
    }
    const x = p.x - w / 2;
    const y = p.y - h / 2;
    g.globalAlpha = seen ? 1 : 0.7;
    g.fillStyle = enemy ? ENEMY_CITY_BODY : "rgba(18,14,12,0.82)";
    roundRect(g, x, y, w, h, h / 2);
    g.fill();
    g.lineWidth = 1.5;
    g.strokeStyle = col;
    g.stroke();
    // Size disc in the owner's colour (or the block).
    g.fillStyle = col;
    if (block) {
      g.save();
      g.beginPath();
      g.rect(x, y, block, h);
      g.clip();
      roundRect(g, x, y, w, h, h / 2);
      g.fill();
      g.restore();
    } else {
      g.beginPath();
      g.arc(x + sizeR + (sized ? 1 : 2), p.y, sizeR, 0, Math.PI * 2);
      g.fill();
    }
    // A dark owner disc (the barbarian #5a1010) gets a light rim and light digit text, so the size
    // never reads as dark-on-dark (F14); mid/bright owner colours keep the dark digit.
    const darkDisc = hexLum(col) < 0.32;
    if (darkDisc && !block) {
      g.lineWidth = 1.2;
      g.strokeStyle = "#c8b89a";
      g.stroke();
    }
    g.font = `700 ${Math.round(fs * 0.95)}px ${FONT}`;
    g.textAlign = "center";
    g.textBaseline = "middle";
    const sizeStr = String(city.size ?? "");
    if (darkDisc) {
      g.lineWidth = 2;
      g.strokeStyle = "rgba(10,8,6,0.85)";
      g.strokeText(sizeStr, x + sizeR + 1, p.y + 0.5);
      g.fillStyle = city.owner === mine ? "#ffe9a8" : "#f4ecd8";
    } else {
      g.fillStyle = "#14100c";
    }
    g.fillText(sizeStr, x + sizeR + 1, p.y + 0.5);
    if (name) {
      g.font = nameFont;
      g.fillStyle = city.owner === mine ? "#ffe9a8" : "#efe6d4";
      g.textAlign = "left";
      g.fillText(name, x + lead + pad, p.y + 0.5);
    }
    if (enemy) crossedSwords(g, x + lead + (name ? pad + tw + fs * 0.2 : pad * 0.5), p.y - sw / 2, sw);
    // Sieges (docs/SIEGES.md): a besieged city's plate is ringed in red, and its guards stand as
    // pips under it (below).
    // A blockaded harbour (docs/NAVAL.md 10): an anchor mark at the plate's left end.
    drawHarbourMark(g, city, x - h * 0.45, p.y, h * 0.42, 1);
    // (The dashed ring stands off the plate, clear of the owner's border.)
    const off = ring ? (ring.dash.length ? 4 : 2) : 0;
    labels.add([x - off - 2 - (harbourMark(city) ? h : 0), y - off - 2, x + w + off + 2, y + h + off + 2]);
    if (ring) {
      g.lineWidth = ring.dash.length ? 3 : 2.5;
      g.strokeStyle = ring.colour;
      g.setLineDash(ring.dash);
      roundRect(g, x - off, y - off, w + off * 2, h + off * 2, (h + off * 2) / 2);
      g.stroke();
      g.setLineDash([]);
    }
    // The guards' pips, each filled by a living guard's HP left, an empty outline for a fallen one.
    if (pipped) {
      g.globalAlpha = (seen ? 1 : 0.7) * pipAlpha;
      const tw2 = Math.max(5, fs * 0.5);
      const th2 = Math.max(7, fs * 0.72);
      const gap = 3;
      const total = pips.length * tw2 + (pips.length - 1) * gap;
      let sx = p.x - total / 2;
      const sy = y + h + 3;
      labels.add([sx - 2, sy - 2, sx + total + 2, sy + th2 + 2]);
      for (const pip of pips) {
        const colour = pipColour(pip);
        if (colour === null) {
          // A fallen guard: a hollow pip, dark inside, so that it reads apart on any ground.
          g.fillStyle = "rgba(18,14,12,0.55)";
          g.fillRect(sx - 1, sy - 1, tw2 + 2, th2 + 2);
          g.strokeStyle = "#9a8a74";
          g.lineWidth = 1;
          g.strokeRect(sx + 0.5, sy + 0.5, tw2 - 1, th2 - 1);
        } else {
          g.fillStyle = "rgba(18,14,12,0.82)";
          g.fillRect(sx - 1, sy - 1, tw2 + 2, th2 + 2);
          const fill = pip.pct / 100;
          g.fillStyle = colour;
          g.fillRect(sx, sy + th2 * (1 - fill), tw2, th2 * fill);
        }
        sx += tw2 + gap;
      }
      g.globalAlpha = seen ? 1 : 0.7;
    }
    // A capital's crown on the plate's left end; an enemy's capital of the war wears one also after its
    // Palace moved away (docs/VASSALS.md, section 7), until the hold's ribbon has it.
    if (city.capital || city.hold?.state === "target") {
      const cw = crownWidth(fs);
      const cx = x + sizeR + 1;
      const foot = y + 2;
      labels.add([cx - cw / 2, foot - cw * 0.72, cx + cw / 2, foot]);
      crown(g, cx - cw / 2, foot, cw, "#ffd75a", "rgba(20,14,8,0.9)");
      plateHits.push(starHit(city, cx, foot - cw * 0.36, cw / 2));
    }
    // The Wonder the city holds (docs/CARDS.md, section 1): a distinct golden ribbon above
    // the city plate so barbarian strongholds and the cities that hold one stand out immediately on
    // the HD-2D map. The tier is the stronghold's (its garrison): a civilization's city shows none.
    // Above it, an ice-blue ribbon on the city where Auric ascended (docs/ARMAGEDDON_ENDING.md).
    let ribbonY = y - above;
    // An enemy's capital of the war (docs/VASSALS.md, section 7): the turns held towards its
    // capitulation, or the demand.
    if (holdsCapital(city)) {
      plateHits.push(holdHit(city, ...holdRibbon(g, p.x, ribbonY, wfs, city.hold, ts < 36, labels)));
      ribbonY += wfs + 7 + RIBBON_GAP;
    }
    if (city.winter) {
      const box = ribbon(g, p.x, ribbonY, wfs, ts >= 36 ? "❄ Endless Winter" : "❄", ICE_RIBBON, labels);
      plateHits.push(winterHit(city, ...box));
      ribbonY += wfs + 7 + RIBBON_GAP;
    }
    if (city.wonder != null) {
      const tier = city.stronghold && city.wonder_band ? ["I", "II", "III"][Math.min(2, Math.max(0, city.wonder_band - 1))] : "";
      const wname = ts >= 36 ? `✦ ${dname("TechType", city.wonder)}${tier ? ` · ${tier}` : ""}` : `✦${tier ? ` ${tier}` : ""}`;
      plateHits.push(wonderHit(city, ...ribbon(g, p.x, ribbonY, wfs, wname, GOLD_RIBBON, labels)));
    }
    g.globalAlpha = 1;
  }

  // Trade routes (docs/TRADE.md, section 9): on the Trade layer, and the Establish preview.
  drawTrade(r3d, cam, g, inView);
  // Area effects and tunnels (marks.js): not on the city screen.
  drawMarksR3d(r3d, cam, g, inView, NAME_FONT, taken, S.view);
  if (pins.length) drawOwnerLabels(g, pins, Math.round(10 + k), taken);

  // Stack badges: over the figure's head. Every one is measured first, then they are placed clear of
  // the plates and of each other (`layoutTags`), then drawn.
  const tags = [];
  const heads = [];
  for (const s of r3d.stacks ?? []) {
    const a = s.anchor;
    if (!a) continue;
    const p = r3d.projectStack(cam, a, r3d.mode === "hd2d" ? 0.012 : 0.04);
    if (!inView(p)) continue;
    const top = s.top;
    // Health bar for the wounded.
    if (top.hp != null && top.max_hp && top.hp < top.max_hp && ts >= 40) {
      const bw = Math.max(18, ts * 0.28);
      const f = Math.max(0, top.hp / top.max_hp);
      g.fillStyle = "rgba(10,8,6,0.85)";
      g.fillRect(p.x - bw / 2 - 1, p.y - 5, bw + 2, 5);
      g.fillStyle = f > 0.6 ? "#7ad04a" : f > 0.3 ? "#e8c040" : "#e04a30";
      g.fillRect(p.x - bw / 2, p.y - 4, bw * f, 3);
      if (ts >= 60) labels.add([p.x - bw / 2 - 1, p.y - 5, p.x + bw / 2 + 1, p.y]);
    }
    // The stack's tag (60 px a plot and up; below, the far-zoom shield): who owns it (a block of
    // the owner's colour at the left end), friend or enemy (the body and rim; an enemy's crossed
    // swords), how big (its force), how big a problem (an enemy's threat, stacks.js threatOf: 0-3
    // triangles), and an own stack's state at the right end. A stack at peace with you and without
    // force has nothing to add to the banner that already flies its owner's colours: no tag.
    if (ts < 60) continue;
    const rel = relOf(top.owner);
    const F = stackForce(s.units);
    if (!F && rel === "peace" && (s.onCity || a.banner)) continue;
    const text = F > 0 ? forceShort(F) : "";
    const level = rel === "enemy" ? threatAt(s, F) : 0;
    const fs = Math.max(11, Math.min(15, Math.round(ts * 0.14)));
    g.font = `700 ${fs}px ${FONT}`;
    g.textAlign = "left";
    g.textBaseline = "middle";
    const bh = fs + 6;
    const ow = Math.max(5, Math.round(fs * 0.5));
    const pad = 4;
    const sw = rel === "enemy" ? Math.round(fs * 0.72) : 0;
    const textW = g.measureText(text).width;
    const triS = Math.max(6, Math.round(fs * 0.55));
    const triW = level ? level * triS + (level - 1) * 2 : 0;
    // An own stack's state: ready (a filled green disc), spent (a hollow ring), resting (its
    // letter in grey: fortified, asleep, sentry, healing), automated (A), a promotion (gold arrow).
    const own = rel === "own" && top.owner === mine;
    const glyph = own ? { fortify: "F", sleep: "Z", sentry: "S", heal: "H", auto: "A", promote: "↑" }[s.mark] ?? null : null;
    const pr = Math.max(4, ts * 0.045);
    const pipW = !own ? 0 : glyph ? g.measureText(glyph).width : pr * 2;
    // (Each part that is there, 5 px after the one before.)
    const parts = [sw, textW, triW, pipW].filter(Boolean);
    const bw = ow + pad * 2 + parts.reduce((a, b) => a + b, 0) + Math.max(0, parts.length - 1) * 5;
    const bx = r3d.stackBadgeX?.(cam, s, p.x, ts, bw) ?? p.x - ts * 0.16 - bw;
    heads.push([p.x - ts * 0.16, p.y, p.x + ts * 0.16, p.y + ts * 0.3]);
    tags.push({
      s, p, rel, own, F, level, text, textW, fs, ow, pad, sw, triS, triW, glyph, pr, pipW,
      x: bx, y: p.y - bh - 7, w: bw, h: bh, foot: () => stackFoot(r3d, cam, s),
    });
  }
  r3d.tagSpots = layoutTags(labels, tags, heads, ts, r3d.tagSpots);
  // A tag moved away from its figures: a stem in the owner's colour back to them, under every tag.
  for (const t of tags) {
    if (!t.stem) continue;
    g.beginPath();
    g.moveTo(t.x + t.w / 2, t.y + t.h / 2);
    g.lineTo(t.p.x, t.p.y);
    g.strokeStyle = "rgba(15,10,8,0.85)";
    g.lineWidth = 3.5;
    g.stroke();
    g.strokeStyle = t.s.team;
    g.lineWidth = 1.5;
    g.stroke();
  }
  // (The one picked last, over the rest.)
  for (const t of [...tags].sort((a, b) => !!a.s.picked - !!b.s.picked)) {
    if (t.host) continue;
    const { s, rel, own, level, text, textW, fs, ow, pad, sw, triS, triW, glyph, pr, pipW, x: bx, y: by, w: bw, h: bh } = t;
    const top = s.top;
    g.font = `700 ${fs}px ${FONT}`;
    g.textAlign = "left";
    g.textBaseline = "middle";
    const [body, rim] = RELATION_STYLE[rel] ?? RELATION_STYLE.peace;
    roundRect(g, bx, by, bw, bh, 3);
    g.fillStyle = body;
    g.fill();
    g.save();
    roundRect(g, bx, by, bw, bh, 3);
    g.clip();
    g.fillStyle = s.team;
    g.fillRect(bx, by, ow, bh);
    g.restore();
    roundRect(g, bx, by, bw, bh, 3);
    g.strokeStyle = s.picked ? PICKED_RIM : rim;
    g.lineWidth = s.picked ? 2.5 : rel === "enemy" ? 1.8 : 1.3;
    g.stroke();
    const cy = by + bh / 2;
    let tx = bx + ow + pad;
    if (sw) {
      crossedSwords(g, tx, cy - sw / 2, sw);
      tx += sw + 5;
    }
    if (text) {
      g.fillStyle = INK;
      g.fillText(text, tx, cy + 0.5);
      tx += textW + 5;
    }
    if (triW) threatTriangles(g, tx, cy, level, triS);
    if (own) {
      const px = bx + bw - pad - pipW / 2;
      if (glyph) {
        g.textAlign = "center";
        g.fillStyle = s.mark === "promote" ? "#ffd75a" : s.mark === "auto" ? INK : "#9aa2ac";
        g.fillText(glyph, px, cy + 0.5);
      } else if (s.moves ?? top.moves > 0) {
        // (`s.moves`: whether the stack is ready, stacks.js stackReady.)
        g.beginPath();
        g.arc(px, cy, pr, 0, Math.PI * 2);
        g.fillStyle = "#4fe06a";
        g.fill();
        g.strokeStyle = "rgba(10,8,6,0.8)";
        g.lineWidth = 1;
        g.stroke();
      } else {
        g.beginPath();
        g.arc(px, cy, pr - 1, 0, Math.PI * 2);
        g.strokeStyle = "#b0553f";
        g.lineWidth = 2;
        g.stroke();
      }
      // The Sea layer: a wear pip for a worn warship of yours (sea.js), under the tag's right end.
      const wear = v.layer === "sea" ? stackWear(s.units, mine) : 0;
      const wr = Math.max(3, ts * 0.04);
      if (wear > 0) drawWearPip(g, px, by + bh + wr + 2, wr, wear, S.data?.defines?.sea_wear_max_percent ?? 50);
    }
  }

  // The boxes of the seas' names and buoys on the Sea layer, for a hover or a click (MapView.seaAt).
  r3d.seaHits = seaOn ? seaHitBoxes(r3d, cam) : [];

  drawPathDiscs(r3d, cam, g, inView);

  // Combat flashes.
  const now = performance.now();
  for (const fl of v.flashes ?? []) {
    const t = Math.min(1, (now - fl.t0) / fl.dur);
    const p = r3d.project(cam, [r3d.nearX(fl.x + 0.5), r3d.world.plotHeight(fl.x, fl.y) + 0.2, -(fl.y + 0.5)]);
    if (!p) continue;
    const a = (1 - t) * 0.6;
    const rr = ts * (fl.kind === "death" ? 0.3 + t * 0.25 : 0.45);
    const grd = g.createRadialGradient(p.x, p.y, 0, p.x, p.y, rr);
    grd.addColorStop(0, `rgba(160,40,40,${a})`);
    grd.addColorStop(1, "rgba(160,40,40,0)");
    g.fillStyle = grd;
    g.beginPath();
    g.arc(p.x, p.y, rr, 0, Math.PI * 2);
    g.fill();
  }
}

/** The discs of path preview `path` (the `path` query): one where each turn ends (tiles.js
 *  `pathTurnMarks`), `{x, y, last, kind, text, turn}`: the last one's `kind` is "attack" or "war" (the
 *  move declares it), drawn as crossed swords (`text` null) with `turn` beside them when it is
 *  more than one turn away; else "move", its number in `text`. */
export function pathDiscs(path) {
  if (!path?.ok || !(path.nodes?.length > 1)) return [];
  const end = path.attack ? "attack" : path.declare_war_team !== null && path.declare_war_team !== undefined ? "war" : "move";
  return T.pathTurnMarks(path.nodes).map((m) => {
    const { x, y } = path.nodes[m.i];
    const kind = m.last ? end : "move";
    return { x, y, last: m.last, kind, text: kind === "move" ? String(m.turn) : null, turn: kind !== "move" && m.turn > 1 ? String(m.turn) : null };
  });
}

/** The radii (CSS px) of the path's discs at `ts` px a plot: a turn's end, the path's end, the
 *  battle plan's left of it; a finger's are larger. `shift`: how far right of the plot's middle the
 *  path's end stands with the plan's disc beside it, so that this one stays on the plot, `w` px
 *  wide where it is drawn. Where the path's end would leave the plot (all of it for a finger, which
 *  taps it; its centre for a mouse) the plan has no disc (0). */
export function discSizes(ts, touch = false, w = ts) {
  const end = Math.max(touch ? 14 : 10, Math.min(17, ts * 0.13));
  const plan = Math.max(touch ? 13 : 8, end * 0.78);
  const shift = Math.max(0, end + 2 * plan + (touch ? 4 : 8) - w * 0.46);
  const fits = shift + (touch ? end + 1.5 : 1) <= w / 2;
  return { turn: Math.max(8, Math.min(12, ts * 0.095)), end, plan: fits ? plan : 0, shift: fits ? shift : 0 };
}

const DISC_STYLE = { move: ["#f5df9c", "#1a1408"], attack: ["#c8321f", INK], war: ["#e08a22", "#1a1408"] };

/** The selection's path over the ground's dots (scene.js draws those): its discs (`pathDiscs`),
 *  and on the plot the pointer is on, left of the path's end, the battle plan's (`overlay.plan`: a
 *  3 x 3 grid, the plan's board), which a click opens (MapView.planAt). On a plot that holds a city
 *  or units they stand at its front, clear of the figures. `r3d.pathEnd`: `{plan: {x, y, r} |
 *  null, box}`, the box they take on that plot, from the moment the path is asked for
 *  (`overlay.aiming`): the tooltip stays off it (MapView.placeTip). */
function drawPathDiscs(r3d, cam, g, inView) {
  const v = r3d.view;
  const o = v.overlay;
  // Plot (x, y)'s place for a disc, `dx` plots from its middle.
  const place = (x, y, dx = 0) => {
    const south = v.map.city[y * v.map.w + x] >= 0 || unitsAt(x, y).length ? 0.27 : 0;
    const my = y + 0.5 - south;
    return r3d.project(cam, [r3d.nearX(x + 0.5) + dx, Math.max(SEA, r3d.world.heightAt(x + 0.5, my)) + 0.02, -my]);
  };
  // (Plots away from the camera are drawn smaller than `r3d.ts`.)
  // (`planOffer` answers in the game's plots; the overlay here is turned with the view: turn.js.)
  const plan = v.planOffer() && o.plan;
  const west = plan && place(plan.x, plan.y, -0.5), east = plan && place(plan.x, plan.y, 0.5);
  const R = discSizes(r3d.ts, v.touch, west && east ? east.x - west.x : undefined);
  const offer = R.plan ? plan : null;
  const at = (x, y) => {
    const p = place(x, y);
    return p && offer?.x === x && offer.y === y ? { ...p, x: p.x + R.shift } : p;
  };
  g.save();
  g.textAlign = "center";
  g.textBaseline = "middle";
  const disc = (x, y, r, fill, rim) => {
    g.beginPath();
    g.arc(x, y, r + 1.5, 0, Math.PI * 2);
    g.fillStyle = "rgba(7,10,18,0.85)";
    g.fill();
    g.beginPath();
    g.arc(x, y, r, 0, Math.PI * 2);
    g.fillStyle = fill;
    g.fill();
    g.lineWidth = 1.5;
    g.strokeStyle = rim;
    g.stroke();
  };
  const number = (text, x, y, r, ink) => {
    g.font = `700 ${Math.round(r * (text.length > 1 ? 1.05 : 1.3))}px ${FONT}`;
    g.fillStyle = ink;
    g.fillText(text, x, y + 0.5);
  };
  for (const d of pathDiscs(o.path)) {
    const p = at(d.x, d.y);
    if (!inView(p)) continue;
    if (!d.last) {
      disc(p.x, p.y, R.turn, "#141c2e", "#d9b25c");
      number(d.text, p.x, p.y, R.turn, "#f5df9c");
      continue;
    }
    const [fill, ink] = DISC_STYLE[d.kind];
    disc(p.x, p.y, R.end, fill, d.kind === "move" ? "#fff6d6" : "#f5df9c");
    if (d.text) number(d.text, p.x, p.y, R.end, ink);
    else crossedSwords(g, p.x - R.end * 0.5, p.y - R.end * 0.5, R.end, ink);
    if (d.turn) {
      const r = R.turn * 0.85, x = p.x + R.end * 0.85, y = p.y - R.end * 0.85;
      disc(x, y, r, "#141c2e", "#d9b25c");
      number(d.turn, x, y, r, "#f5df9c");
    }
  }
  const h = o.hover;
  const p = h && (o.aiming || o.plan) ? at(h.x, h.y) : null;
  if (p) {
    const e = R.end + 3;
    r3d.pathEnd = { plan: null, box: [p.x - e, p.y - e, p.x + e, p.y + e] };
    if (offer && inView(p)) {
      const d = { x: p.x - R.end - R.plan - 5, y: p.y, r: R.plan };
      r3d.pathEnd.plan = d;
      r3d.pathEnd.box[0] = d.x - d.r - 3;
      drawPlanDisc(g, d, disc, v.planHot);
    }
  }
  g.restore();
}

/** The battle plan's disc `d`: the plan's grid of three rows by three lanes; pointed at (`hot`) it
 *  lights and its name stands over it. */
function drawPlanDisc(g, d, disc, hot) {
  disc(d.x, d.y, d.r, hot ? "#f5df9c" : "#d9b25c", "#fff6d6");
  const cell = Math.max(2, Math.round(d.r * 0.36)), gap = Math.max(1, Math.round(d.r * 0.12));
  const side = cell * 3 + gap * 2;
  g.fillStyle = "#1a1408";
  for (let i = 0; i < 9; i++) g.fillRect(Math.round(d.x - side / 2) + (i % 3) * (cell + gap), Math.round(d.y - side / 2) + Math.floor(i / 3) * (cell + gap), cell, cell);
  if (!hot) return;
  g.font = `600 14px ${NAME_FONT}`;
  const w = Math.ceil(g.measureText("Battle plan").width) + 14, y = d.y + d.r + 6;
  g.fillStyle = "rgba(14,20,34,0.94)";
  g.fillRect(d.x - w / 2, y, w, 21);
  g.lineWidth = 1;
  g.strokeStyle = "#d9b25c";
  g.strokeRect(d.x - w / 2 + 0.5, y + 0.5, w - 1, 20);
  g.fillStyle = INK;
  g.fillText("Battle plan", d.x, y + 11);
}

/** The Yields layer: the in-sight plots' food, production and commerce, on a dark plate at the
 *  plot's centre in three fixed slots (food, production, commerce), so a digit's place says which
 *  yield it is; a yield of 0 leaves its slot empty. */
function drawYields(r3d, cam, g, inView) {
  const map = r3d.view.map;
  if (!map.yield || !map.vis) return;
  const ts = r3d.ts;
  const r = r3d.visibleRect(cam);
  const yfs = Math.max(10, Math.min(18, Math.round(ts * 0.16)));
  g.font = `bold ${yfs}px ${FONT}`;
  g.textAlign = "center";
  g.textBaseline = "middle";
  const slot = Math.ceil(g.measureText("0").width * 1.3);
  const pw = slot * 3 + 6, ph = yfs + 4;
  for (let y = Math.max(0, Math.floor(r.y0)); y <= Math.min(map.h - 1, Math.ceil(r.y1)); y++) {
    for (let xx = Math.floor(r.x0); xx <= Math.ceil(r.x1); xx++) {
      const x = T.wrapCoord(xx, map.w, map.wrap_x);
      if (x === null) continue;
      const i = y * map.w + x;
      if (map.vis[i] !== 2) continue;
      const yl = T.unpackYield(map.yield[i]);
      if (!yl || !yl.some((val) => val > 0)) continue;
      const p = r3d.project(cam, [xx + 0.5, r3d.world.plotHeight(x, y) + 0.02, -(y + 0.5)]);
      if (!inView(p)) continue;
      g.fillStyle = "rgba(12,10,8,0.78)";
      roundRect(g, p.x - pw / 2, p.y - ph / 2, pw, ph, 4);
      g.fill();
      for (let j = 0; j < 3; j++) {
        if (!(yl[j] > 0)) continue;
        g.fillStyle = T.YIELD_COLORS[j];
        g.fillText(String(yl[j]), p.x + (j - 1) * slot, p.y + 0.5);
      }
    }
  }
}

/** The lowest pair of boots or front of the formation's ring, in screen pixels.
 *  Both city ribbons and force badges need to clear it on a slope. */
function stackFoot(r3d, cam, s) {
  const x = r3d.nearX(s.anchor.x);
  const ring = s.halfDepth == null ? null : r3d.ringOf(s);
  const front = ring ? ring.ry - ring.y : -Infinity;
  let bottom = -Infinity;
  for (const t of s.anchor.tops) {
    const boot = r3d.project(cam, [x, t.y, Math.max(t.z, front)]);
    if (boot) bottom = Math.max(bottom, boot.y);
  }
  return bottom;
}

/** A plate ribbon's colours: its glow, its body from top to bottom, its rim and its text. */
const GOLD_RIBBON = { glow: "rgba(244, 198, 78, 0.72)", top: "rgba(62, 42, 16, 0.94)", foot: "rgba(30, 18, 10, 0.94)", rim: "#f4c85a", ink: "#ffe89e" };
const ICE_RIBBON = { glow: "rgba(120, 208, 244, 0.8)", top: "rgba(24, 62, 86, 0.95)", foot: "rgba(10, 28, 46, 0.95)", rim: "#9fdcf5", ink: "#e4f7ff" };
/** The hold's ribbon (holdRibbon): counting, not counting (`dim`), and the demand due. */
const HOLD_RIBBON = { glow: "rgba(176, 120, 240, 0.7)", top: "rgba(58, 32, 84, 0.95)", foot: "rgba(28, 14, 46, 0.95)", rim: "#c79bff", ink: "#f1e4ff" };
const HOLD_DIM_RIBBON = { glow: "rgba(0, 0, 0, 0)", top: "rgba(44, 38, 52, 0.94)", foot: "rgba(24, 20, 30, 0.94)", rim: "#8d7fa3", ink: "#d3c8e2" };
const HOLD_DUE_RIBBON = { glow: "rgba(214, 150, 255, 1)", top: "rgba(134, 72, 196, 0.98)", foot: "rgba(84, 36, 138, 0.98)", rim: "#ffe07a", ink: "#ffffff" };
/** The gap between two ribbons over one plate. */
const RIBBON_GAP = 3;

/** The width of a capital's crown on a plate of `fs` px letters. */
const crownWidth = (fs) => Math.round(fs * 1.45);

/** A crown `w` wide with its foot on `y1`, its left end at `x`, in `colour`, outlined in `rim`. */
function crown(g, x, y1, w, colour, rim = null) {
  const h = w * 0.72;
  g.beginPath();
  g.moveTo(x + w * 0.1, y1);
  g.lineTo(x, y1 - h * 0.8);
  g.lineTo(x + w * 0.28, y1 - h * 0.42);
  g.lineTo(x + w * 0.5, y1 - h);
  g.lineTo(x + w * 0.72, y1 - h * 0.42);
  g.lineTo(x + w, y1 - h * 0.8);
  g.lineTo(x + w * 0.9, y1);
  g.closePath();
  if (rim) {
    g.lineJoin = "round";
    g.lineWidth = 3;
    g.strokeStyle = rim;
    g.stroke();
  }
  g.fillStyle = colour;
  g.fill();
}

/** The ribbon of an enemy's capital of the war (plates.js `holdMark`): a crown, a bar with a segment
 *  a turn needed, and the count. Its box, as {@link ribbon}'s. */
function holdRibbon(g, cx, y, wfs, hold, small, labels) {
  const m = holdMark(hold, small);
  const look = hold.state === "due" ? HOLD_DUE_RIBBON : m.dim ? HOLD_DIM_RIBBON : HOLD_RIBBON;
  g.font = `700 ${wfs + 1}px ${NAME_FONT}`;
  const pad = Math.max(6, Math.round(wfs * 0.6));
  const gap = Math.max(4, Math.round(wfs * 0.45));
  const cw = Math.round(wfs * 1.15);
  // (A long hold's segments are narrower, so the bar stays about a plate wide.)
  const seg = m.of ? Math.max(2, Math.min(Math.round(wfs * 0.6), Math.floor((wfs * 7) / m.of))) : 0;
  const bar = m.of * (seg + 1);
  const tw = m.text ? g.measureText(m.text).width : 0;
  const w = pad * 2 + cw + (bar ? gap + bar : 0) + (tw ? gap + tw : 0);
  const h = wfs + 7;
  const x = cx - w / 2;
  const box = ribbonBody(g, x, y, w, h, look, labels);
  const cy = y + h / 2;
  let at = x + pad;
  crown(g, at, cy + cw * 0.36, cw, m.dim ? look.ink : "#ffd75a");
  at += cw + gap;
  if (bar) {
    const bh = Math.round(wfs * 0.62);
    for (let i = 0; i < m.of; i++) {
      g.fillStyle = i < m.filled ? (m.dim ? "#a796c0" : "#ffd75a") : "rgba(255, 255, 255, 0.2)";
      g.fillRect(at + i * (seg + 1), cy - bh / 2, seg, bh);
    }
    at += bar + gap;
  }
  g.fillStyle = look.ink;
  g.textAlign = "left";
  g.textBaseline = "middle";
  if (tw) g.fillText(m.text, at, cy + 0.5);
  return box;
}

/** A ribbon with `text` over a city's plate, centred on `cx`, its top at `y`; its box `[x0, y0, x1, y1]`. */
function ribbon(g, cx, y, wfs, text, look, labels) {
  g.font = `700 ${wfs + 1}px ${NAME_FONT}`;
  const w = g.measureText(text).width + Math.max(6, Math.round(wfs * 0.6)) * 2;
  const h = wfs + 7;
  const x = cx - w / 2;
  const box = ribbonBody(g, x, y, w, h, look, labels);
  g.fillStyle = look.ink;
  g.textAlign = "center";
  g.textBaseline = "middle";
  g.fillText(text, cx, y + h / 2 + 0.5);
  return box;
}

/** A ribbon's glowing body, `w` x `h` at (`x`, `y`); its box. */
function ribbonBody(g, x, y, w, h, look, labels) {
  labels.add([x - 2, y - 2, x + w + 2, y + h + 2]);
  g.save();
  g.shadowColor = look.glow;
  g.shadowBlur = 9;
  const grad = g.createLinearGradient(x, y, x, y + h);
  grad.addColorStop(0, look.top);
  grad.addColorStop(1, look.foot);
  g.fillStyle = grad;
  roundRect(g, x, y, w, h, h / 2);
  g.fill();
  g.restore();
  g.lineWidth = 1.6;
  g.strokeStyle = look.rim;
  roundRect(g, x, y, w, h, h / 2);
  g.stroke();
  return [x, y, x + w, y + h];
}

/** The height of a city's guard pips under its plate, with their gap. */
const PIP_ROOM = (fs) => 3 + Math.max(7, fs * 0.72) + 1;

/** Height of the nameplate, its marks and the lowest safe line for the whole group: a ribbon each
 *  for its Wonder, the Endless Winter and the hold of an enemy's capital.
 *  The capital's crown stands on the plate. With `roof` (the top of a
 *  painted town on screen) the plate stands over it. */
export function cityPlateLayout(city, fs, desired, feet, roof) {
  const h = fs + 8;
  const ribbons = (city.wonder == null ? 0 : 1) + (city.winter ? 1 : 0) + (holdsCapital(city) ? 1 : 0);
  const crowned = city.capital || city.hold?.state === "target";
  const wfs = !ribbons ? 0 : Math.max(9, Math.min(13, Math.round(fs * 0.86)));
  const above = wfs ? (wfs + 7) * ribbons + RIBBON_GAP * (ribbons - 1) + (crowned ? crownWidth(fs) * 0.72 : 4) : crowned ? crownWidth(fs) * 0.72 : 0;
  // (Over the roofs the guard pips hang under the plate: `PIP_ROOM` is theirs.)
  const centre = roof != null ? roof - 2 - PIP_ROOM(fs) - h / 2 : feet == null ? desired : Math.max(desired, feet + 2 + above + h / 2);
  return { h, wfs, above, centre };
}

/** Keep every shield. Name the owners `namesOwner` allows, nearby armies of one owner at their
 *  strongest stack with room for a name. The selection and hover come first, then threats, visitors and our own stacks. */
function drawOwnerLabels(g, pins, fs, taken) {
  const priority = (p) => p.s.picked ? 0 : p.hovered ? 1 : p.rel === "enemy" ? 2 : p.rel === "own" ? 4 : 3;
  pins.sort((a, b) => priority(a) - priority(b) || b.level - a.level || b.force - a.force);
  for (const p of pins) taken.add(p.box);
  const lh = fs + 2;
  g.textAlign = "left";
  g.textBaseline = "middle";
  for (const p of pins) {
    if (!namesOwner(p)) continue;
    const lines = ownerLines(p.s.top.owner);
    if (!lines.length) continue;
    const two = lines.length > 1;
    const fonts = lines.map((_, j) => (j === 0 && two ? `600 ${fs + 1}px ${NAME_FONT}` : `400 ${fs + (two ? 0 : 1)}px ${NAME_FONT}`));
    let tw = 0;
    lines.forEach((t, j) => {
      g.font = fonts[j];
      tw = Math.max(tw, g.measureText(t).width);
    });
    const w = Math.ceil(tw) + 8, h = lines.length * lh + 3;
    const at = taken.placeOwner(p, w, h);
    if (!at) continue;
    g.globalAlpha = p.alpha;
    roundRect(g, at[0], at[1], w, h, 3);
    g.fillStyle = "rgba(18,14,12,0.82)";
    g.fill();
    g.strokeStyle = p.s.picked ? PICKED_RIM : p.s.team;
    g.lineWidth = p.s.picked ? 1.6 : 1.1;
    g.stroke();
    lines.forEach((t, j) => {
      g.font = fonts[j];
      g.fillStyle = j === 0 ? INK : "#c8b89a";
      g.fillText(t, at[0] + 4, at[1] + 2 + lh * (j + 0.5));
    });
    g.globalAlpha = 1;
  }
}

/** Places the stack tags of a frame (`tags`: {s, p, rel, own, F, level, x, y, w, h, foot}) clear of
 *  the city plates and of each other: the picked stack's first, then enemies by threat, other
 *  foreign stacks and your own. One without a free place shares the tag of a stack of the same
 *  owner beside it with at least its threat; never one of your own, whose tag says its state. With nowhere to go at all it stays
 *  over its figures. Sets each tag's x and y, `stem` (it stands away from its figures) and `host`
 *  (the tag it joined). `prev` and what is returned: each stack's spot, for the next frame. */
export function layoutTags(labels, tags, heads, ts, prev) {
  const spots = new Map();
  const id = (t) => `${t.s.k}:${t.s.top.owner}`;
  const rank = (t) => (t.s.picked ? 0 : t.rel === "enemy" ? 1 : t.rel === "own" ? 3 : 2);
  const order = [...tags].sort((a, b) => rank(a) - rank(b) || b.level - a.level || b.F - a.F || a.s.k - b.s.k);
  const placed = [];
  for (const t of order) {
    const at = labels.placeTag(t, heads, ts, prev?.get(id(t)) ?? 0);
    if (!at) {
      const near = (q) => q.s.top.owner === t.s.top.owner && !q.s.picked && q.level >= t.level && Math.hypot(q.p.x - t.p.x, q.p.y - t.p.y) < ts * 1.5;
      if (!t.s.picked && !t.own && (t.host = placed.find(near))) continue;
    } else if (at.spot) {
      spots.set(id(t), at.spot);
      t.stem = Math.hypot(at.x - t.x, at.y - t.y) > t.h;
      t.x = at.x;
      t.y = at.y;
    }
    labels.add([t.x, t.y, t.x + t.w, t.y + t.h]);
    placed.push(t);
  }
  return spots;
}

/** Keep owner names and force badges clear of city marks and panels. Screen rectangles
 *  (`[x0, y0, x1, y1]`) are bucketed into 64 px cells for cheap overlap checks. */
export class OwnerLabelLayout {
  constructor(view) {
    this.view = view;
    this.clear = view.clearRect?.();
    this.cells = new Map();
    this.named = new Map();
    for (const panel of view.labelObstacles ?? []) this.add(panel);
  }
  /** Whether the ground in front of a field formation is free for its tag: no troops or city on
   *  the plot there. */
  footFree(s) {
    if (s.onCity || s.halfDepth == null) return false;
    const { map } = this.view;
    const front = s.y - 1;
    return front >= 0 && map.city[front * map.w + s.x] < 0 && !unitsAt(s.x, front).length;
  }
  /** Where stack tag `t` ({s, p, x, y, w, h, foot}: its own place over the figures) goes: `{spot, x,
   *  y}`, the nearest free place, its own first, that hides the fewest heads (`heads`: boxes); null
   *  when all are taken. `prev`: the spot it had last frame, kept over one a little better, so that
   *  tags do not flicker between two places as the map moves. */
  placeTag(t, heads, ts, prev = 0) {
    const own = [t.x, t.y, t.x + t.w, t.y + t.h];
    if (!prev && !this.hits(own)) return { spot: 0, x: t.x, y: t.y };
    // The tag's mirror place, across the figures.
    const over = 2 * t.p.x - t.x - t.w;
    const step = t.h + 2;
    const places = [[t.x, t.y], [over, t.y]];
    for (const d of [0.5, 1, 1.5, 2]) places.push([t.x, t.y - step * d], [over, t.y - step * d], [t.x, t.y + step * d], [over, t.y + step * d]);
    places.push([t.p.x - t.w / 2, t.y - step], [t.x + step, t.y], [t.x - step, t.y]);
    if (this.footFree(t.s)) places.push([t.x, t.foot() + 4]);
    let best = null, least = Infinity;
    places.forEach(([x, y], spot) => {
      // (On the screen, unless its own place is off it too.)
      if (spot && (x < 2 || y < 2 || x + t.w > this.view.vw - 2 || y + t.h > this.view.vh - 2)) return;
      if (this.hits([x, y, x + t.w, y + t.h])) return;
      let hidden = 0;
      for (const h of heads) {
        const w = Math.min(x + t.w, h[2]) - Math.max(x, h[0]), d = Math.min(y + t.h, h[3]) - Math.max(y, h[1]);
        if (w > 0 && d > 0) hidden += (w * d) / ((h[2] - h[0]) * (h[3] - h[1]));
      }
      const cost = Math.hypot(x - t.x, y - t.y) / ts + (spot ? hidden * 0.6 + 0.05 : 0) - (spot === prev ? 0.12 : 0);
      if (cost < least) [best, least] = [{ spot, x, y }, cost];
    });
    return best;
  }
  /** Leave about two nameplates of space between repetitions. Only a successfully placed
   *  name suppresses nearby duplicates. A distant detachment still gets its own label. */
  placeOwner(p, w, h) {
    const owner = p.s.top.owner;
    const labels = this.named.get(owner) ?? [];
    if (!p.s.picked && !p.hovered && labels.some((q) => Math.abs(p.x - q.x) < 200 && Math.abs(p.y - q.y) < 140)) return null;
    const box = this.beside(p, w, h);
    if (box) {
      this.add(box);
      labels.push(p);
      this.named.set(owner, labels);
    }
    return box;
  }
  /** Prefer a complete label clear of the HUD. There can still be open map outside the
   *  central rectangle, e.g. either side of the orders panel. */
  beside(p, w, h) {
    const y = Math.round(p.y + p.r * 0.25 - h / 2);
    const right = Math.ceil(p.x + p.rw + 5);
    const left = Math.floor(p.x - p.rw - 5) - w;
    const c = this.clear;
    // A garrison's inward side is the gate and skyline. If the outer
    // side is blocked, try above the shield and its threat triangles.
    const side = p.s?.anchor?.side;
    const choices = side == null ? [[right, y], [left, y]] : [
      [side < 0 ? left : right, y],
      [Math.round(p.x - w / 2), Math.floor(p.box[1] - h - 5)],
    ];
    let fallback = null;
    for (const [x, top] of choices) {
      if (x < 1 || x + w >= this.view.vw || top < 1 || top + h >= this.view.vh) continue;
      const box = [x, top, x + w, top + h];
      if (this.hits(box, p.box)) continue;
      if (!c || (x >= c.x0 && x + w <= c.x1 && top >= c.y0 && top + h <= c.y1)) return box;
      fallback ??= box;
    }
    return fallback;
  }
  *keys([x0, y0, x1, y1]) {
    for (let cy = Math.floor(y0 / 64); cy <= Math.floor(y1 / 64); cy++) {
      for (let cx = Math.floor(x0 / 64); cx <= Math.floor(x1 / 64); cx++) yield `${cx},${cy}`;
    }
  }
  add(r) {
    for (const key of this.keys(r)) {
      const c = this.cells.get(key);
      c ? c.push(r) : this.cells.set(key, [r]);
    }
  }
  /** Whether `r` overlaps a rectangle held other than `own` (its own shield's). */
  hits(r, own = null) {
    for (const key of this.keys(r)) {
      for (const o of this.cells.get(key) ?? []) {
        if (o !== own && r[0] < o[2] && o[0] < r[2] && r[1] < o[3] && o[1] < r[3]) return true;
      }
    }
    return false;
  }
}

/** The labels of the outposts' cut lanes on the Sea layer (sealayer.js `cuts`: "Cut: 3", the turns
 *  before your outpost starves), under the cut's mark on the water. `r3d.lanesDrawn`: whether the
 *  frame has lanes, and how many labels it drew. */
function drawCutLabels(r3d, cam, g, inView) {
  const sl = r3d.sea;
  const ts = r3d.ts;
  const drawn = { lines: sl?.laneCount ? 1 : 0, marks: 0 };
  r3d.lanesDrawn = drawn;
  for (const c of sl?.cuts ?? []) {
    const p = r3d.project(cam, [r3d.nearX(c.x) + 0.5, r3d.world.plotHeight(c.x, c.y) + 0.03, -(c.y + 0.5)]);
    if (!inView(p)) continue;
    drawMark(g, c.mark, p.x, p.y + Math.max(16, ts * 0.24), Math.max(9, Math.min(12, ts * 0.11)), FONT);
    drawn.marks++;
  }
}

/** The seas' boxes on the screen (sealayer.js: each name's letters and each buoy), for
 *  `MapView.seaAt`: `[{id, x0, y0, x1, y1}]`, the buoys last (they win where the two overlap). */
function seaHitBoxes(r3d, cam) {
  const sl = r3d.sea;
  const out = [];
  if (!sl) return out;
  const vw = r3d.view.vw, vh = r3d.view.vh;
  const box = (id, pts) => {
    // (A mark off the screen, or behind the eye, finds nothing.)
    if (pts.some((p) => !p || p.x < -vw || p.x > 2 * vw || p.y < -vh || p.y > 2 * vh)) return;
    const xs = pts.map((p) => p.x), ys = pts.map((p) => p.y);
    out.push({ id, x0: Math.min(...xs) - 3, y0: Math.min(...ys) - 3, x1: Math.max(...xs) + 3, y1: Math.max(...ys) + 3 });
  };
  for (const L of sl.labels) {
    const cx = (L.corners[0][0] + L.corners[2][0]) / 2;
    const dx = r3d.nearX(cx) - cx;
    box(L.id, L.corners.map(([mx, my]) => r3d.project(cam, [mx + dx, 0, -my])));
  }
  for (const b of sl.banners) {
    const x = r3d.nearX(b.x);
    const foot = r3d.project(cam, [x, 0, -b.y]);
    const top = r3d.project(cam, [x, 0.76, -b.y]);
    if (!foot || !top) continue;
    const hw = Math.max(8, (foot.y - top.y) * 0.3);
    box(b.id, [{ x: foot.x - hw, y: top.y }, { x: foot.x + hw, y: foot.y + 4 }]);
  }
  return out;
}

/** The trade routes of the Trade layer and the Establish dialog's preview (trade.js): each plot's
 *  centre on the ground, a 2D overlay (no mesh, no texture);
 *  `r3d.tradeDrawn` counts what the frame drew. */
function drawTrade(r3d, cam, g, inView) {
  const v = r3d.view;
  const world = r3d.world;
  const ts = r3d.ts;
  const drawn = { lines: 0 };
  r3d.tradeDrawn = drawn;
  if (!tradeShown(v.layer)) return;
  const still = v.reduceMotion?.() ?? false;
  const offset = flowOffset(performance.now(), Math.max(6, ts * 0.12), still);
  const width = Math.max(2, Math.min(4, ts * 0.035));
  for (const L of tradeLines()) {
    for (const seg of turnedLines(L.segments)) {
      const pts = [];
      for (const [ux, y] of unwrapSegment(seg, r3d.nearX(seg[0][0]), v.map)) {
        const x = T.wrapCoord(ux, v.map.w, v.map.wrap_x) ?? ux;
        const p = r3d.project(cam, [ux + 0.5, world.plotHeight(x, y) + 0.03, -(y + 0.5)]);
        if (p) pts.push(p);
      }
      if (pts.length < 2 || !pts.some((p) => inView(p))) continue;
      drawLine(g, pts, L.color, width * L.width, -offset);
      drawn.lines++;
    }
  }
}
