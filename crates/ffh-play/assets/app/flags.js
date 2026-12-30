// Each civilization's flag (docs/HD2D.md §5h): its own cloth, field and charge, drawn by code in
// the colour of whoever flies it -- so two leaders of one civilization fly the same design in
// different colours -- and each civilization's own colours, which its first player takes.
// No DOM here beyond the 2D context it is given: the node tests draw into a stub.

/** A civilization's colours and flag, by its short name (iso.js civShortName):
 *  `color` its own colour (the field's, and its borders' and plates': tiles.js playerColor),
 *  `second` the field's second colour, `ink` the charge's, `tail` the cloth's foot (swallow, point,
 *  square, round, triple, fangs, ragged), `field` how the two colours divide it (plain, chief,
 *  bordure, pale, stripe, fess, bars, bend, chevron, lozengy, foot) and `charge` (CHARGES).
 *  `battle` also flies this design on the compact standards in battle. */
export const CIV_FLAGS = {
  amurites: { color: "#5560d8", second: "#e6e9f5", ink: "#f4f1e4", tail: "point", field: "chief", charge: "moon" },
  balseraphs: { color: "#d14fa6", second: "#f3d54a", ink: "#fbf6e6", tail: "triple", field: "lozengy", charge: "mask" },
  bannor: { color: "#cf3a30", second: "#f4eedc", ink: "#f4eedc", tail: "swallow", field: "bordure", charge: "sword" },
  calabim: { color: "#8e1f47", second: "#1d1418", ink: "#e9dfc8", tail: "fangs", field: "foot", charge: "bat" },
  clan_of_embers: { color: "#e8792b", second: "#2b1a12", ink: "#2b1a12", tail: "ragged", field: "bend", charge: "flame" },
  doviello: { color: "#7d6a58", second: "#e9dfc8", ink: "#e9dfc8", tail: "ragged", field: "plain", charge: "claws" },
  elohim: { color: "#ece7d6", second: "#6fb1dd", ink: "#3f7fb8", tail: "round", field: "bordure", charge: "hand" },
  grigori: { color: "#5c85a6", second: "#24364e", ink: "#f4eedc", tail: "square", field: "pale", charge: "star" },
  hippus: { color: "#c99a45", second: "#5a3418", ink: "#4a2a12", tail: "swallow", field: "fess", charge: "horseshoe" },
  illians: { color: "#9adcf0", second: "#ffffff", ink: "#2c5f8a", tail: "point", field: "chief", charge: "snowflake" },
  infernal: { color: "#6b1414", second: "#d8481c", ink: "#ffb060", tail: "ragged", field: "foot", charge: "horns" },
  khazad: { color: "#b0702c", second: "#3c3c46", ink: "#f2d27a", tail: "square", field: "bordure", charge: "anvil" },
  kuriotates: { color: "#b58be6", second: "#f2d27a", ink: "#f8e9a8", tail: "round", field: "chief", charge: "crown" },
  lanun: { color: "#2aa39c", second: "#f4eedc", ink: "#f4eedc", tail: "swallow", field: "bars", charge: "anchor" },
  ljosalfar: { color: "#49a84c", second: "#f2d27a", ink: "#f6efd2", tail: "point", field: "chevron", charge: "tree" },
  luchuirp: { color: "#9aa63a", second: "#5a3a1c", ink: "#3c2612", tail: "square", field: "chevron", charge: "gear" },
  malakim: { color: "#edc531", second: "#f8f3e2", ink: "#a8441c", tail: "round", field: "plain", charge: "sun" },
  mercurians: { color: "#f3e7b0", second: "#d9a93a", ink: "#b0791a", tail: "swallow", field: "chief", charge: "wings" },
  sheaim: { color: "#6c3fa3", second: "#17121e", ink: "#d2b6ff", tail: "triple", field: "foot", charge: "gate" },
  sidar: { color: "#a9a6bd", second: "#2e3138", ink: "#2e3138", tail: "point", field: "bordure", charge: "hourglass" },
  svartalfar: { color: "#45386a", second: "#111016", ink: "#b7e36a", tail: "fangs", field: "bend", charge: "spider" },
  scaled_kingdom: { color: "#08796e", second: "#182c56", ink: "#ffdd66", tail: "square", field: "foot", charge: "pyramid", battle: true },
  brood: { color: "#971978", second: "#321837", ink: "#ffeaba", tail: "triple", field: "bordure", charge: "spindle", battle: true },
  scorched_host: { color: "#233f89", second: "#db3428", ink: "#fff1cc", tail: "swallow", field: "stripe", charge: "cockade", battle: true },
  barbarian: { color: "#5a1010", second: "#140a0a", ink: "#e9dfc8", tail: "ragged", field: "plain", charge: "skull" },
  // The other wild factions, by the view's `wild` (docs/BARBARIANS.md).
  animals: { color: "#56611f", second: "#2c3310", ink: "#e9dfc8", tail: "ragged", field: "plain", charge: "claws" },
  devils: { color: "#1f1416", second: "#8a1c10", ink: "#ff8a3a", tail: "fangs", field: "foot", charge: "horns" },
  guardians: { color: "#49646b", second: "#1f2b30", ink: "#e9dfc8", tail: "square", field: "bordure", charge: "gate" },
};

/** The flag of a civilization with none of its own (a mod's, an unknown one): the old banner's. */
const PLAIN = { color: "#888888", second: "#f4eedc", ink: "#f4eedc", tail: "swallow", field: "plain", charge: "star" };

/** The charges, 15 art pixels wide, one row a string ('#' the ink). */
export const CHARGES = {
  pyramid: ["......###......", ".....#####.....", ".....#####.....", ".....#####.....", "......###......", "...............", "......###......", "......###......", "....#######....", "....#######....", "..#####.#####..", "..####...####..", "######...######", "######...######"],
  spindle: ["##...........##", "#.#.........#.#", ".###.......###.", "...#.......#...", "...#########...", ".....#####.....", ".....#####.....", ".....#####.....", ".....#####.....", ".....#####.....", "...#########...", "...#.......#...", "..#.........#..", ".#...........#.", "#.............#"],
  cockade: [".....#####.....", "....#######....", "...###...###...", "..###.....###..", "..##..###..##..", "..##..###..##..", "..##..###..##..", "..###.....###..", "...###...###...", "....#######....", "....###.###....", "...####.####...", "...###...###...", "..##.......##..", "..#.........#.."],

  sword: [".......#.......", "......###......", "......###......", "......###......", "......###......", "......###......", "......###......", "......###......", "......###......", "..###########..", "..###########..", "......###......", "......###......", "......###......", ".....#####....."],
  sun: [".......#.......", ".#.....#.....#.", "..#....#....#..", "...#.......#...", ".....#####.....", "....#######....", "....#######....", "###.#######.###", "....#######....", "....#######....", ".....#####.....", "...#.......#...", "..#....#....#..", ".#.....#.....#.", ".......#......."],
  snowflake: [".......#.......", ".....#.#.#.....", "..#...###...#..", "...#...#...#...", "....#..#..#....", ".#...#.#.#...#.", "..#...###...#..", "###############", "..#...###...#..", ".#...#.#.#...#.", "....#..#..#....", "...#...#...#...", "..#...###...#..", ".....#.#.#.....", ".......#......."],
  flame: [".......#.......", "......##.......", "......##.......", ".....###...#...", ".....####..#...", "....#####.##...", "...######.##...", "...#########...", "..##########...", "..###########..", "..###.#######..", "..##...######..", "..##....####...", "...##...###....", "....#######...."],
  hammer: ["..###########..", "..###########..", "..###########..", "..###########..", "..###########..", "......###......", "......###......", "......###......", "......###......", "......###......", "......###......", "......###......", "......###......", "......###......", "......###......"],
  anvil: ["....#######....", "....#######....", "....#######....", ".......#.......", ".......#.......", "...............", "##############.", ".#############.", "...#########...", ".....#####.....", ".....#####.....", "...#########...", "..###########.."],
  gear: ["......###......", "..##..###..##..", "..###.###.###..", "...#########...", "....###.###....", ".####.....####.", "#####.....#####", "####.......####", "#####.....#####", ".####.....####.", "....###.###....", "...#########...", "..###.###.###..", "..##..###..##..", "......###......"],
  tree: [".......#.......", ".....#####.....", "....#######....", "...#########...", "..###########..", "..###########..", ".#############.", ".#############.", "..###########..", "...#########...", ".....#####.....", ".......#.......", ".......#.......", "......###......", "....#######...."],
  spider: ["#.....#.#.....#", ".#....#.#....#.", "..#...#.#...#..", "...#.#####.#...", "....#######....", ".##.#######.##.", "#..#########..#", "....#######....", ".##.#######.##.", "#..#.#####.#..#", "...#..###..#...", "..#...###...#..", ".#.....#.....#.", "#.............#"],
  bat: ["#.............#", "##...........##", "###..#...#..###", "####.##.##.####", "###############", "###############", "###############", ".#############.", ".###.#####.###.", "..#...###...#..", ".......#......."],
  horns: ["#.............#", "##...........##", "##...........##", "###.........###", ".###..###..###.", ".#############.", "..###########..", "..###########..", "..##..###..##..", "..##..###..##..", "..###########..", "...####.####...", "....#######....", "....#.#.#.#....", "....#.#.#.#...."],
  gate: [".......#.......", ".......#.......", "....#######....", "...##.....##...", "..##.......##..", "..#....#....#..", "..#...###...#..", "###..#####..###", "..#...###...#..", "..#....#....#..", "..##.......##..", "...##.....##...", "....#######....", ".......#.......", ".......#......."],
  moon: ["....####.......", "..####.........", ".####..........", ".###......#....", "####......#....", "####....#####..", "####.....###...", "####.....#.#...", "####...........", ".###...........", ".####..........", "..####.....#...", "....#####.##...", "......#####...."],
  mask: [".#############.", "###############", "###############", "##...#####...##", "##...#####...##", "###############", "###############", "#######.#######", ".######.######.", ".#.#########.#.", "..#..#####..#..", "...##.....##...", ".....#####....."],
  crown: ["#......#......#", "#......#......#", "##....###....##", "##....###....##", "###..#####..###", "###############", "###############", "###############", "###############", "...............", "###############", "###############"],
  hand: ["....#.#.#......", "....#.#.#.#....", "....#.#.#.#....", "....#.#.#.#....", "....#.#.#.#....", ".#..#######....", ".##.#######....", "..#########....", "..#########....", "...########....", "...########....", "....######.....", "....######.....", "....######....."],
  wings: ["#.............#", "##...........##", "###.........###", "####.......####", "#####..#..#####", "######.#.######", ".#####.#.#####.", "..####.#.####..", ".#####.#.#####.", "..####.#.####..", "...###.#.###...", "....##.#.##....", ".......#.......", ".......#.......", ".......#......."],
  horseshoe: ["....#######....", "..###########..", ".####.....####.", ".###.......###.", "###.........###", "###.........###", "###.........###", "###.........###", "###.........###", "###.........###", ".###.......###.", ".###.......###.", ".####.....####.", ".####.....####."],
  anchor: ["......###......", ".....#...#.....", ".....#...#.....", "......###......", ".......#.......", "...#########...", ".......#.......", ".......#.......", ".......#.......", "#......#......#", "##.....#.....##", ".##....#....##.", "..###..#..###..", "...#########...", ".....#####....."],
  claws: ["...##...##...##", "...##...##...##", "..##...##...##.", "..##...##...##.", "..##...##...##.", ".##...##...##..", ".##...##...##..", ".##...##...##..", "##...##...##...", "##...##...##...", "#....#....#....", "#....#....#...."],
  hourglass: ["###############", "###############", ".#...........#.", ".##.........##.", "..###.....###..", "...####.####...", ".....#####.....", ".......#.......", ".....##.##.....", "...##.....##...", "..##.......##..", ".##....#....##.", ".#....###....#.", "###############", "###############"],
  skull: ["....#######....", "..###########..", ".#############.", ".#############.", ".##...###...##.", ".##...###...##.", ".#############.", "..#####.#####..", "...#########...", "...#.#.#.#.#...", "...#.#.#.#.#..."],
  star: [".......#.......", ".......#.......", "......###......", "......###......", ".....#####.....", "...#########...", "###############", "...#########...", ".....#####.....", "......###......", "......###......", ".......#.......", ".......#......."],
};

const rgbOf = (hex) => [1, 3, 5].map((k) => parseInt(hex.slice(k, k + 2), 16));
const hexOf = (c) => "#" + c.map((v) => Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, "0")).join("");
const lumOf = (c) => (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) / 255;
/** How far apart two colours look (0..~765: the redmean distance). */
export function colourDistance(a, b) {
  const [r1, g1, b1] = rgbOf(a), [r2, g2, b2] = rgbOf(b);
  const rm = (r1 + r2) / 2, dr = r1 - r2, dg = g1 - g2, db = b1 - b2;
  return Math.sqrt((2 + rm / 256) * dr * dr + 4 * dg * dg + (2 + (255 - rm) / 256) * db * db);
}

/** The flag of `civ` (its short name) flown in `color` (a #rrggbb; the civilization's own without):
 *  the design with its second colour and its ink kept apart from that colour -- a second colour
 *  too near it gives way to a darker or paler tone of it, an ink that would not read on it to
 *  cream or soot. */
export function flagOf(civ, color = null) {
  const d = CIV_FLAGS[civ] ?? PLAIN;
  const field = color ?? d.color;
  const f = rgbOf(field), L = lumOf(f);
  let second = d.second, ink = d.ink;
  if (colourDistance(second, field) < 150) second = hexOf(f.map((v) => (L > 0.45 ? v * 0.45 : v + (255 - v) * 0.7)));
  if (Math.abs(lumOf(rgbOf(ink)) - L) < 0.28) ink = L > 0.5 ? "#2a1c14" : "#f4eedc";
  return { ...d, color: field, second, ink };
}

/** Draws the flag on its pole into a 2D context, 40 px wide, the pole's foot the bottom
 *  middle of the pole (x 4-8) -- the banner sprite's layout (hd2d/dress.js bannerKey). */
export function drawFlag(g, civ, color = null, { compact = false } = {}) {
  const F = flagOf(civ, color);
  const px = (x, y, w, h, col) => {
    g.fillStyle = col;
    g.fillRect(x, y, w, h);
  };
  const shade = (hex, k) => hexOf(rgbOf(hex).map((v) => v * k));
  // Pole, finial and crossbar.
  px(4, 8, 4, g.canvas.height - 8, "#4a2c14");
  px(4, 8, 1, g.canvas.height - 8, "#8a5a2c");
  px(3, 2, 6, 6, "#f0c040");
  px(4, 1, 4, 1, "#fff0a0");
  px(3, 7, 6, 1, "#8a5a10");
  px(4, 12, 32, 3, "#6a4018");
  px(34, 11, 3, 5, "#f0c040");
  // The cloth: 26 wide from the crossbar down, its foot cut by the tail.
  const top = 15, L = 9, R = 35, W = R - L, mid = (L + R) / 2;
  const chief = 14;
  // Compact battle standards have the same pole, but only 52 px for the
  // finial, cloth and charge in a leader badge. Keep the emblem at 1:1.
  const len = compact ? 34 : { square: 74, round: 78, point: 84, swallow: 78, fangs: 82, triple: 80, ragged: 76 }[F.tail] ?? 78;
  const bottom = top + len;
  const cut = (x, y) => {
    const u = x + 0.5 - L, d = (bottom - y) * (compact ? 1.5 : 1), c = Math.abs(x + 0.5 - mid);
    switch (F.tail) {
      case "square": return false;
      case "round": return d < 10 && c > Math.sqrt(Math.max(0, 13 * 13 - (10 - d) * (10 - d) * 1.6));
      case "point": return d < 16 && c > (d / 16) * 13;
      case "swallow": return d < 14 && c < ((14 - d) / 14) * 7;
      case "fangs": return d < 18 && c < ((18 - d) / 18) * 11;
      case "triple": {
        const t = ((u % (W / 3)) + W / 3) % (W / 3), h = Math.abs(t - W / 6);
        return d < 12 && h > (d / 12) * (W / 6);
      }
      case "ragged": return d < 4 + ((x * 7 + ((x * x) % 5) * 3) % 9);
      default: return false;
    }
  };
  const fieldAt = (x, y) => {
    const u = x - L, v = y - top;
    switch (F.field) {
      case "chief": return v < chief ? 1 : 0;
      case "bordure": return u < 3 || u >= W - 3 || v < 3 ? 1 : 0;
      case "pale": return u >= W / 2 ? 1 : 0;
      case "stripe": return Math.abs(u + 0.5 - W / 2) < 3 ? 1 : 0;
      case "fess": return v >= 44 && v < 54 ? 1 : 0;
      case "bars": return v >= 42 && Math.floor((v - 42) / 5) % 2 === 0 ? 1 : 0;
      case "bend": return Math.abs(v - 42 - (u - W / 2) * 1.2) < 5 ? 1 : 0;
      case "chevron": return Math.abs(v - 46 + Math.abs(u + 0.5 - W / 2) * 0.9) < 3.5 ? 1 : 0;
      case "lozengy": return (Math.floor((u + v * 0.6) / 6) + Math.floor((u - v * 0.6 + 60) / 6)) % 2 ? 1 : 0;
      case "foot": return v >= len - (compact ? 10 : 26) ? 1 : 0;
      default: return 0;
    }
  };
  const solid = (x, y) => x >= L && x < R && y >= top && y < bottom && !cut(x, y);
  for (let y = top; y < bottom; y++) {
    for (let x = L; x < R; x++) {
      if (!solid(x, y)) continue;
      // Gold trim down the hoist and fly and along the foot's cut; folds in the cloth.
      const edge = !solid(x - 1, y) || !solid(x + 1, y) || !solid(x, y + 1);
      const fold = ((x - L) % 9 < 2 ? 0.86 : 1) * (y < top + 3 ? 1.12 : 1);
      px(x, y, 1, 1, edge ? "#e8b838" : shade(fieldAt(x, y) ? F.second : F.color, fold));
    }
  }
  // The charge, in the upper field (under a chief), with a one-pixel shade under it so it reads
  // on either colour.
  const rows = CHARGES[F.charge] ?? CHARGES.star;
  const offset = compact ? 4 : F.field === "chief" ? chief + 4 : 10;
  const cw = 15, x0 = Math.round(mid - cw / 2), y0 = top + offset + Math.floor((16 - rows.length) / 2);
  const dark = lumOf(rgbOf(F.ink)) > 0.5 ? "rgba(20,12,8,0.55)" : "rgba(255,250,235,0.5)";
  for (let pass = 0; pass < 2; pass++)
    rows.forEach((row, j) => {
      for (let i = 0; i < row.length; i++) if (row[i] === "#" && solid(x0 + i, y0 + j)) px(x0 + i + (pass ? 0 : 1), y0 + j + (pass ? 0 : 1), 1, 1, pass ? F.ink : dark);
    });
  return F;
}

/** The fallback colours of a second player of a civilization (and of a civilization whose own
 *  colour another player's is too like): spread round the wheel, tried in order. */
export const SPARE_COLORS = ["#3c7fe0", "#d8452f", "#3fb06a", "#e0c03c", "#a35bd6", "#e08a2c", "#3fc1c9", "#d659a3", "#f0f0f0", "#8fb83a", "#6b6bd6", "#c97f5a", "#2c2c34", "#7f4fd6", "#5bd6a0", "#b8b8b8"];

/** Every player's colour: its civilization's own, in player order; a player whose civilization's
 *  colour is taken, or too like one already given (a second Doviello leader; two reds), takes
 *  the spare furthest from all those given. `players`: [{id, civ (short name),
 *  barbarian, wild (which wild faction, CIV_FLAGS)}].
 *  Returns a Map id -> #rrggbb. Deterministic: the same players get the same colours. */
export function assignColors(players) {
  const out = new Map(), taken = [];
  const NEAR = 110;
  for (const p of [...players].sort((a, b) => a.id - b.id)) {
    if (p.barbarian) {
      out.set(p.id, (CIV_FLAGS[p.wild] ?? CIV_FLAGS.barbarian).color);
      continue;
    }
    let c = CIV_FLAGS[p.civ]?.color ?? null;
    if (!c || taken.some((t) => colourDistance(t, c) < NEAR)) {
      let best = null, bestD = -1;
      for (const s of SPARE_COLORS) {
        const d = Math.min(...taken.map((t) => colourDistance(t, s)), 1e9);
        if (d > bestD) [best, bestD] = [s, d];
      }
      c = best;
    }
    taken.push(c);
    out.set(p.id, c);
  }
  return out;
}
