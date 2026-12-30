// A banner (compose.py draw_banner): a pole 96 art px tall with a swallow-tailed flag in a colour
// and a gold charge, its base at the canvas's (4, 95). The isometric map plants it by cities and
// stacks in the owner's colour (iso.js); the battle screens plant one behind each side's line and
// show its flag in the sides' panels, in the side's battle colour (battle_stage.js `sideColors`).

import * as T from "./tiles.js";
import { S, me, isBarbarian } from "./state.js";
import { h } from "./dom.js";
import { leaderPortrait } from "./portraits.js";
import { CIV_FLAGS, drawFlag } from "./flags.js";

export const BANNER_W = 40;
export const BANNER_H = 96;
/** Where the pole stands on the banner's canvas: its base. */
export const BANNER_FOOT = [4, 95];

function canvas(w, h) {
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  return c;
}

/** Player `p`'s colour (the map's borders and banners); the barbarians' dark red. */
export function ownerColor(p) {
  return T.playerColor(p, isBarbarian(p));
}

/** A CSS colour (#rgb, #rrggbb, rgb(...) or hsl(...), as tiles.js gives) as [r, g, b]. */
export function rgbOf(css) {
  const c = canvas(1, 1).getContext("2d");
  c.fillStyle = css;
  c.fillRect(0, 0, 1, 1);
  const [r, g, b] = c.getImageData(0, 0, 1, 1).data;
  return [r, g, b];
}

/** A colour darkened to `k`. */
export function darken(css, k) {
  const [r, g, b] = rgbOf(css);
  return `rgb(${Math.round(r * k)},${Math.round(g * k)},${Math.round(b * k)})`;
}

/** The banner in colour `fg` with its dark `dk`, at 1x. */
export function drawBanner(fg, dk) {
  const c = canvas(BANNER_W, BANNER_H);
  const g = c.getContext("2d");
  g.fillStyle = "#5c3a1e";
  g.fillRect(3, 4, 4, 92);
  g.fillStyle = "#8c6034";
  g.fillRect(3, 4, 1, 92);
  g.fillStyle = "#ecc448";
  g.strokeStyle = "#785014";
  g.beginPath();
  g.ellipse(4.5, 3.5, 3.5, 3.5, 0, 0, Math.PI * 2);
  g.fill();
  g.stroke();
  g.beginPath();
  for (const [i, [x, y]] of [[7, 8], [36, 8], [36, 40], [21, 48], [7, 40]].entries()) i ? g.lineTo(x, y) : g.moveTo(x, y);
  g.closePath();
  g.fillStyle = fg;
  g.fill();
  g.strokeStyle = dk;
  g.lineWidth = 1.5;
  g.stroke();
  g.fillStyle = "#ecc448";
  g.fillRect(9, 10, 26, 2);
  g.fillStyle = "#f0c846";
  for (const [x, y, w, h] of [[17, 18, 8, 3], [15, 21, 10, 6], [14, 27, 4, 6], [22, 27, 4, 6], [24, 15, 4, 4]]) g.fillRect(x, y, w, h);
  return c;
}

const BANNERS = new Map();

/** Player `p`'s banner canvas (1x), made on first use. */
export function bannerOf(p) {
  return bannerIn(ownerColor(p));
}

/** A battle standard in the side's colour. Disguises and recolours may fly
 *  different designs in the same colour. Older sides keep the plain standard. */
export function bannerIn(fg, civ = null) {
  const custom = CIV_FLAGS[civ]?.battle;
  const key = custom ? `${civ}:${fg}` : fg;
  let c = BANNERS.get(key);
  if (!c) {
    if (custom) {
      c = canvas(BANNER_W, BANNER_H);
      const g = c.getContext("2d");
      g.translate(BANNER_FOOT[0] - 6, 0); // the map pole is centred on 6
      g.fillStyle = fg; // the canvas normalizes opaque CSS colours to #rrggbb
      drawFlag(g, civ, g.fillStyle, { compact: true });
    } else c = drawBanner(fg, darken(fg, 0.45));
    BANNERS.set(key, c);
  }
  return c;
}

/** A flag in colour `fg` for a panel: the top of the banner (its finial and flag), drawn `k` CSS
 *  px an art px, unsmoothed. */
export function flagChip(fg, { k = 1, title = null, civ = null } = {}) {
  const H = 52;
  const el = h("canvas.bt-flag", { "aria-hidden": "true", title });
  el.width = BANNER_W;
  el.height = H;
  el.getContext("2d").drawImage(bannerIn(fg, civ), 0, 0, BANNER_W, H, 0, 0, BANNER_W, H);
  el.style.width = `${BANNER_W * k}px`;
  el.style.height = `${H * k}px`;
  return el;
}

/** The leader of battle side `side` (`{player, leader?}`): the host's, else the player's as the
 *  view knows it, or null. */
export function sideLeader(side) {
  if (side?.leader !== null && side?.leader !== undefined) return side.leader;
  const p = side?.player;
  if (p === null || p === undefined) return null;
  const pl = S.players?.get(p) ?? (me()?.player === p ? me() : null);
  return pl?.leader ?? null;
}

/** A battle side's badge for its panel: its flag in `color` (the side's battle colour) and its
 *  leader's portrait (each left out when there is none); `right`: mirrored, for the panel on the
 *  right. */
export function sideBadge(side, { right = false, size = 52, color = null, title = null, civ = null } = {}) {
  const p = side?.player;
  const fg = color ?? (p === null || p === undefined ? null : ownerColor(p));
  const flag = fg ? flagChip(fg, { civ }) : null;
  const leader = sideLeader(side);
  const port = leader === null ? null : leaderPortrait(leader, { size, title: title ?? undefined });
  if (!flag && !port) return null;
  const parts = right ? [port, flag] : [flag, port];
  return h("div.bt-badge", parts.filter(Boolean));
}
