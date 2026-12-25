// The 2D line drawing the maps share for the lines they draw over the ground: outposts' lanes
// (lanes.js), trade routes (trade.js), the lanes on the Sea layer (r3d/sealayer.js) and the HD-2D
// map's overlay (r3d/hud.js). A cased, dashed line in its owner's colour (yours in the interface's
// vellum), a slow flow of dashes along it, and a pill-shaped mark on it.
//
// The renderers project the points themselves (each has its own camera) and call these helpers on
// their 2D canvas. Pure apart from the drawing: no DOM, no state of its own.

/** The colour of your own lines: the vellum of the interface (other players': their colour). */
export const OWN_COLOR = "#f5e6b8";

/** Points along a segment unwrapped across a wrapping map's seam: each column next to the one
 *  before (`x0` the first point's column as the caller places it). `[[x, y]] -> [[ux, y]]`. */
export function unwrapSegment(seg, x0, map) {
  const out = [];
  let ux = x0;
  let [px, py] = seg[0];
  let uy = py;
  for (let k = 0; k < seg.length; k++) {
    const [x, y] = seg[k];
    if (k) {
      let dx = x - px;
      let dy = y - py;
      if (map?.wrap_x) {
        if (dx > map.w / 2) dx -= map.w;
        if (dx < -map.w / 2) dx += map.w;
      }
      // (A map cut open, r3d/turn.js: on over its edge.)
      if (map?.cut_y) dy -= Math.round(dy / map.h) * map.h;
      ux += dx;
      uy += dy;
    }
    px = x;
    py = y;
    out.push([ux, uy]);
  }
  return out;
}

/** The dash offset at `now` (ms): the dashes flow toward the segment's first point at `speed` px a
 *  second; 0 under reduced motion. */
export function flowOffset(now, speed, still = false) {
  return still ? 0 : ((now / 1000) * speed) % 1e6;
}

/**
 * Draws one segment of a line on 2D context `g`: `pts` `[{x, y}]` on the canvas, `color`, `width`
 * (px of the coloured stroke), the flow's `offset` (flowOffset). A dark casing under a dashed
 * stroke, so it reads over any ground.
 */
export function drawLine(g, pts, color, width, offset) {
  if (!pts || pts.length < 2) return;
  g.save();
  g.lineJoin = "round";
  g.lineCap = "round";
  g.beginPath();
  pts.forEach((p, i) => (i ? g.lineTo(p.x, p.y) : g.moveTo(p.x, p.y)));
  g.setLineDash([]);
  g.strokeStyle = "rgba(10,8,6,0.45)";
  g.lineWidth = width + 2.5;
  g.stroke();
  const dash = Math.max(4, width * 2.6);
  g.setLineDash([dash, dash * 1.1]);
  // A positive offset moves the dashes back along the path: toward its first point.
  g.lineDashOffset = offset;
  g.strokeStyle = color;
  g.lineWidth = width;
  g.stroke();
  g.restore();
}

/** Draws mark `m` (`{state, text}`, `state` "hunger" or "starvation": its colours; lanes.js
 *  `laneMark`) centred at (x, y) on 2D context `g`, `fs` its font size. */
export function drawMark(g, m, x, y, fs, font) {
  g.save();
  g.font = `700 ${Math.round(fs)}px ${font}`;
  g.textAlign = "center";
  g.textBaseline = "middle";
  const w = g.measureText(m.text).width + fs;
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
  g.fillStyle = m.state === "starvation" ? "rgba(120,20,16,0.92)" : "rgba(110,72,10,0.92)";
  g.fill();
  g.lineWidth = 1.5;
  g.strokeStyle = m.state === "starvation" ? "#ff7a5a" : "#ffc94a";
  g.stroke();
  g.fillStyle = "#fff4dc";
  g.fillText(m.text, x, y + 0.5);
  g.restore();
}
