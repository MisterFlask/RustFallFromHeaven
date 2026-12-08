// Synthetic scenes for the 3D lab (docs/R3D.md "Lab"): small hand-written maps in the shape of the
// server's `map` and `view` replies, so recipes and the pipeline can be looked at without a game.
// Real-game screenshots use the real client (`?renderer=hd2d`); these are for focused iteration.
//
// Map legend (one char per plot, the first row is the NORTH edge):
//   ~ ocean   - coast   . grassland   , plains   d desert   t tundra   s snow   m marsh
//   h grass hills   n plains hills   ^ peak (on tundra)
//   f forest (grass)   F forest on hills   y young forest   a ancient forest   j jungle
//   b burnt forest   x broken lands   X burning sands   p fields of perdition   P perdition hills
//   o oasis (desert)   l flood plains (desert)   i ice (on ocean)   v volcano (peak)

const LEGEND = {
  "~": ["TERRAIN_OCEAN", "PLOT_OCEAN"],
  "-": ["TERRAIN_COAST", "PLOT_OCEAN"],
  ".": ["TERRAIN_GRASS", "PLOT_LAND"],
  ",": ["TERRAIN_PLAINS", "PLOT_LAND"],
  d: ["TERRAIN_DESERT", "PLOT_LAND"],
  t: ["TERRAIN_TUNDRA", "PLOT_LAND"],
  s: ["TERRAIN_SNOW", "PLOT_LAND"],
  m: ["TERRAIN_MARSH", "PLOT_LAND"],
  h: ["TERRAIN_GRASS", "PLOT_HILLS"],
  n: ["TERRAIN_PLAINS", "PLOT_HILLS"],
  "^": ["TERRAIN_TUNDRA", "PLOT_PEAK"],
  f: ["TERRAIN_GRASS", "PLOT_LAND", "FEATURE_FOREST"],
  F: ["TERRAIN_GRASS", "PLOT_HILLS", "FEATURE_FOREST"],
  y: ["TERRAIN_GRASS", "PLOT_LAND", "FEATURE_FOREST_NEW"],
  a: ["TERRAIN_GRASS", "PLOT_LAND", "FEATURE_FOREST_ANCIENT"],
  j: ["TERRAIN_GRASS", "PLOT_LAND", "FEATURE_JUNGLE"],
  b: ["TERRAIN_PLAINS", "PLOT_LAND", "FEATURE_FOREST_BURNT"],
  x: ["TERRAIN_BROKEN_LANDS", "PLOT_LAND"],
  X: ["TERRAIN_BURNING_SANDS", "PLOT_LAND"],
  p: ["TERRAIN_FIELDS_OF_PERDITION", "PLOT_LAND"],
  P: ["TERRAIN_FIELDS_OF_PERDITION", "PLOT_HILLS"],
  o: ["TERRAIN_DESERT", "PLOT_LAND", "FEATURE_OASIS"],
  l: ["TERRAIN_DESERT", "PLOT_LAND", "FEATURE_FLOOD_PLAINS"],
  i: ["TERRAIN_OCEAN", "PLOT_OCEAN", "FEATURE_ICE"],
  v: ["TERRAIN_BROKEN_LANDS", "PLOT_PEAK", "FEATURE_VOLCANO"],
  // Mixed grounds and features (for judging the catalog's mixes in their real placement).
  w: ["TERRAIN_MARSH", "PLOT_LAND", "FEATURE_FOREST"],
  k: ["TERRAIN_TUNDRA", "PLOT_LAND", "FEATURE_FOREST"],
  K: ["TERRAIN_SNOW", "PLOT_HILLS", "FEATURE_FOREST"],
  z: ["TERRAIN_DESERT", "PLOT_LAND", "FEATURE_SCRUB"],
  q: ["TERRAIN_BROKEN_LANDS", "PLOT_LAND", "FEATURE_FOREST"],
  r: ["TERRAIN_BURNING_SANDS", "PLOT_LAND", "FEATURE_FLAMES"],
  O: ["TERRAIN_BROKEN_LANDS", "PLOT_LAND", "FEATURE_OBSIDIAN_PLAINS"],
  g: ["TERRAIN_FIELDS_OF_PERDITION", "PLOT_LAND", "FEATURE_TORMENTED_SOULS"],
  J: ["TERRAIN_GRASS", "PLOT_HILLS", "FEATURE_JUNGLE"],
};

/** Each sphere before and after connection, on open ground for comparing its silhouette: the
 *  deposit, its node, and (but Ice) the deposit whose mana counts with no node (`mana_on`). */
export function mana(data) {
  const spheres = ["AIR", "BODY", "CHAOS", "DEATH", "EARTH", "ENCHANTMENT", "ENTROPY", "FIRE", "ICE", "LAW", "LIFE", "METAMAGIC", "MIND", "NATURE", "SHADOW", "SPIRIT", "SUN", "WATER"];
  const bonuses = [], improvements = [], manaOn = [];
  spheres.forEach((s, i) => {
    const x = 2 + (i % 6) * 3, y = 2 + Math.floor(i / 6) * 4;
    bonuses.push([x, y, `BONUS_MANA_${s}`], [x + 1, y, `BONUS_MANA_${s}`]);
    if (s !== "ICE") {
      improvements.push([x + 1, y, `IMPROVEMENT_MANA_${s}`]);
      bonuses.push([x + 2, y, `BONUS_MANA_${s}`]);
      manaOn.push([x + 2, y]);
    } else improvements.push([x + 1, y, "IMPROVEMENT_LETUM_FRIGUS"]);
  });
  return { map: buildMap(data, Array(14).fill(".".repeat(22)), { bonuses, improvements, mana_on: manaOn }), view: buildView(data, {}), focus: [11, 6] };
}

/** A `map` reply from rows of legend chars (north first) and overlays:
 *  rivers [[x, y, bits]], routes [[x, y]], improvements [[x, y, "IMPROVEMENT_X"]], bonuses
 *  [[x, y, "BONUS_X"]], mana_on [[x, y]] (the plot's mana counts), owners [[x0, y0, x1, y1,
 *  player]], fog [[x, y]] (fogged), hidden [[x, y]] (unrevealed). */
export function buildMap(data, rows, o = {}) {
  const idx = (kind, type) => (type ? data.tables[kind].findIndex((e) => e.type === type) : -1);
  const h = rows.length;
  const w = rows[0].length;
  const n = w * h;
  const map = { w, h, wrap_x: !!o.wrap, wrap_y: false, map_rev: "lab", full: true, reveal: true };
  for (const k of ["vis", "plot_type", "terrain", "feature", "bonus", "improvement", "route", "owner", "river", "city", "yield"]) map[k] = new Array(n).fill(-1);
  for (let row = 0; row < h; row++) {
    const y = h - 1 - row;
    for (let x = 0; x < w; x++) {
      const i = y * w + x;
      const c = rows[row][x];
      const L = LEGEND[c] ?? LEGEND["."];
      map.vis[i] = 2;
      map.terrain[i] = idx("TerrainType", L[0]);
      map.plot_type[i] = idx("PlotType", L[1]);
      map.feature[i] = idx("FeatureType", L[2]);
      map.river[i] = 0;
      map.yield[i] = 2 | (1 << 8) | (1 << 16);
    }
  }
  for (const [x, y, bits] of o.rivers ?? []) map.river[y * w + x] |= bits;
  for (const [x, y] of o.routes ?? []) map.route[y * w + x] = 0;
  for (const [x, y, t] of o.improvements ?? []) map.improvement[y * w + x] = idx("ImprovementType", t);
  for (const [x, y, t] of o.bonuses ?? []) map.bonus[y * w + x] = idx("BonusType", t);
  map.mana_on = new Array(n).fill(0);
  for (const [x, y] of o.mana_on ?? []) map.mana_on[y * w + x] = 1;
  for (const [x0, y0, x1, y1, p] of o.owners ?? []) for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) map.owner[y * w + x] = p;
  for (const [x, y] of o.fog ?? []) map.vis[y * w + x] = 1;
  for (const [x, y] of o.hidden ?? []) {
    const i = y * w + x;
    for (const k of ["plot_type", "terrain", "feature", "bonus", "improvement", "route", "owner", "river", "city", "yield"]) map[k][i] = -1;
    map.vis[i] = 0;
  }
  for (const c of o.cities ?? []) map.city[c.y * w + c.x] = c.id;
  return map;
}

/** River bits from a path of plot corners (map coordinates, y from the south): a step along a row
 *  of corners is the south edge of the plot above it (bit 1), a step along a column the east edge
 *  of the plot to its left (bit 2). */
export function riverBits(corners) {
  const out = [];
  for (let k = 0; k + 1 < corners.length; k++) {
    const [ax, ay] = corners[k], [bx, by] = corners[k + 1];
    if (ay === by) out.push([Math.min(ax, bx), ay, 1]);
    else out.push([ax - 1, Math.min(ay, by), 2]);
  }
  return out;
}

/** A `view` reply: players, cities, units (the fields the renderers read). */
export function buildView(data, { players = [], cities = [], units = [], me = 0 } = {}) {
  const idx = (kind, type) => data.tables[kind].findIndex((e) => e.type === type);
  return {
    view_version: 1,
    turn: 1,
    reveal: true,
    // As the server's: the viewer's civilization is on `me` (the others' on `players`).
    me: { player: me, team: me, civ: players[me] ? idx("CivilizationType", players[me].civ) : null },
    players: players.map((p, k) => ({ id: p.id ?? k, name: p.civ, civ: idx("CivilizationType", p.civ), team: p.id ?? k, barbarian: !!p.barbarian, alive: true, state_religion: p.religion ? idx("ReligionType", p.religion) : null })),
    cities: cities.map((c) => ({ visible: true, walls: false, ...c })),
    // (`stand`: its place in a squad, as the server's: { rank, cell, large? }; only where given.)
    units: units.map((u, k) => ({ id: u.id ?? 1000 + k, owner: u.owner ?? 0, type: idx("UnitType", u.type), x: u.x, y: u.y, hp: u.hp ?? 100, max_hp: 100, moves: 1, max_moves: 1, group: k, ...(u.stand ? { stand: u.stand } : {}) })),
    groups: [],
    group_cycle: [],
    pending: { ready_groups: [] },
    log_next: 0,
  };
}

/** The vertical slice: a coast, a river, forests of three kinds, hills and a mountain range, a
 *  human town, an elven city in its ancient wood, a corrupted infernal march, farms, mines,
 *  a lair, a mana node, armies and monsters. */
export function showcase(data) {
  const rows = [
    "~~~~~~----......hhh^^^tt",
    "~~~~---.....ffhh^^^^ht..",
    "~~~---..,,..ffFFh^^Fh..y",
    "~~---.,,,,...ffFhhFFf.yy",
    "~~--..,,,,....fffffaaa.y",
    "~~--..,.,,.....ffaaaaaa.",
    "~---..,,,......faaaaaaa.",
    "~--...,,.mm.....faaaa...",
    "~--..,,.mmm.....,.....xx",
    "~--..,..,.m...,,,...xxpX",
    "~~--..,,,,....,,,..xxpPX",
    "~~~--......,,,,...xxXppv",
    "~~~~---.......,..xxXXpPv",
    "~~~~~~---......xxXXXppvv",
  ];
  const h = rows.length;
  const Y = (row) => h - 1 - row;
  // River: from the hills down to the coast, along plot edges (see riverBits), skirting the town.
  const rivers = riverBits([[13, 11], [13, 10], [12, 10], [12, 9], [11, 9], [11, 8], [10, 8], [9, 8], [9, 7], [8, 7], [8, 6], [7, 6], [7, 5], [6, 5], [6, 4], [5, 4], [5, 3], [4, 3]]);
  const town = { id: 1, owner: 0, x: 7, y: Y(6), name: "Aldenhal", capital: true, size: 9, walls: true };
  const elves = { id: 2, owner: 1, x: 19, y: Y(5), name: "Evermore", capital: true, size: 7 };
  const hell = { id: 3, owner: 2, x: 21, y: Y(10), name: "Thrall's Gate", capital: false, size: 5 };
  const village = { id: 4, owner: 0, x: 4, y: Y(10), name: "Saltmere", capital: false, size: 3 };
  const routes = [];
  for (let x = 4; x <= 12; x++) routes.push([x, Y(8)]);
  for (const p of [[7, Y(7)], [7, Y(6)], [4, Y(9)], [4, Y(10)], [13, Y(7)], [14, Y(7)], [15, Y(6)], [16, Y(6)], [17, Y(5)], [18, Y(5)], [19, Y(5)]]) routes.push(p);
  const map = buildMap(data, rows, {
    rivers,
    routes,
    improvements: [
      [8, Y(8), "IMPROVEMENT_FARM"], [6, Y(8), "IMPROVEMENT_FARM"], [9, Y(7), "IMPROVEMENT_FARM"], [6, Y(5), "IMPROVEMENT_COTTAGE"],
      [8, Y(5), "IMPROVEMENT_HAMLET"], [5, Y(7), "IMPROVEMENT_VILLAGE"], [14, Y(2), "IMPROVEMENT_MINE"], [16, Y(3), "IMPROVEMENT_MINE"],
      [10, Y(4), "IMPROVEMENT_PASTURE"], [20, Y(1), "IMPROVEMENT_DUNGEON"], [14, Y(9), "IMPROVEMENT_MANA_FIRE"], [22, Y(4), "IMPROVEMENT_FORT"],
      [19, Y(12), "IMPROVEMENT_RUINS"], [2, Y(8), "IMPROVEMENT_FISHING_BOATS"], [12, Y(11), "IMPROVEMENT_TOWER"],
    ],
    bonuses: [
      [8, Y(8), "BONUS_WHEAT"], [10, Y(4), "BONUS_HORSE"], [14, Y(2), "BONUS_GOLD"], [16, Y(3), "BONUS_IRON"], [2, Y(8), "BONUS_FISH"],
      [14, Y(9), "BONUS_MANA"], [21, Y(6), "BONUS_MANA"], [11, Y(10), "BONUS_COW"], [2, Y(4), "BONUS_WHALE"], [20, Y(8), "BONUS_GEMS"],
    ],
    owners: [[2, Y(11), 11, Y(3), 0], [15, Y(7), 23, Y(2), 1], [18, Y(13), 23, Y(8), 2]],
    cities: [town, elves, hell, village],
  });
  const view = buildView(data, {
    players: [{ civ: "CIVILIZATION_BANNOR" }, { civ: "CIVILIZATION_LJOSALFAR" }, { civ: "CIVILIZATION_SHEAIM" }, { civ: "CIVILIZATION_BARBARIAN", barbarian: true }],
    cities: [town, elves, hell, village],
    units: [
      { owner: 0, type: "UNIT_SWORDSMAN", x: 9, y: Y(6) },
      { owner: 0, type: "UNIT_ARCHER", x: 9, y: Y(6) },
      { owner: 0, type: "UNIT_HORSEMAN", x: 11, y: Y(8) },
      { owner: 0, type: "UNIT_WORKER", x: 6, y: Y(8) },
      { owner: 0, type: "UNIT_ADEPT", x: 13, y: Y(8) },
      { owner: 0, type: "UNIT_TRIREME", x: 2, y: Y(7) },
      { owner: 1, type: "UNIT_ARCHER", x: 17, y: Y(6) },
      { owner: 1, type: "UNIT_HUNTER", x: 21, y: Y(3) },
      { owner: 2, type: "UNIT_IMP", x: 19, y: Y(9) },
      { owner: 2, type: "UNIT_WARRIOR", x: 20, y: Y(11) },
      { owner: 3, type: "UNIT_WOLF", x: 12, y: Y(1) },
      { owner: 3, type: "UNIT_GIANT_SPIDER", x: 15, y: Y(0) },
      { owner: 3, type: "UNIT_ACHERON", x: 22, y: Y(12) },
      { owner: 0, type: "UNIT_SETTLER", x: 10, y: Y(10) },
    ],
  });
  return { map, view, focus: [12, Y(7)] };
}

/** A great walled town by a river (down its west side, then along its front), a farm beside it, a
 *  cottage and farms round it, a unit on the plot behind it and its garrison, and a small walled
 *  town with its garrison: the towns keep out of the water and off their neighbours' ground, their
 *  garrisons stand on dry ground inside their walls (docs/R3D.md §6). Best framed at ts=150. */
export function riverTown(data) {
  const rows = ["..........", "....,,....", "..f.......", "..........", "..........", "...,,....."];
  const rivers = riverBits([[3, 6], [3, 5], [3, 4], [3, 3], [4, 3], [5, 3], [6, 3], [7, 3], [8, 3], [9, 3], [10, 3]]);
  const town = { id: 1, owner: 0, x: 3, y: 3, name: "Riverford", capital: true, size: 10, walls: true };
  const fort = { id: 2, owner: 0, x: 6, y: 4, name: "Stoneholt", capital: false, size: 3, walls: true };
  const routes = [[3, 3], [4, 3], [5, 3], [6, 4], [3, 2], [3, 1]];
  const map = buildMap(data, rows, {
    rivers,
    routes,
    improvements: [[4, 3, "IMPROVEMENT_FARM"], [4, 4, "IMPROVEMENT_COTTAGE"], [2, 4, "IMPROVEMENT_FARM"], [4, 2, "IMPROVEMENT_FARM"]],
    bonuses: [[4, 3, "BONUS_WHEAT"]],
    owners: [[0, 0, 9, 5, 0]],
    cities: [town, fort],
  });
  const view = buildView(data, {
    players: [{ civ: "CIVILIZATION_BANNOR" }],
    cities: [town, fort],
    units: [
      { type: "UNIT_SWORDSMAN", x: 3, y: 3 },
      { type: "UNIT_ARCHER", x: 3, y: 3 },
      { type: "UNIT_WARRIOR", x: 3, y: 3 },
      { type: "UNIT_HORSEMAN", x: 3, y: 4 },
      { type: "UNIT_ARCHER", x: 6, y: 4 },
      { type: "UNIT_WARRIOR", x: 6, y: 4 },
    ],
  });
  return { map, view, focus: [4.7, 3.5] };
}

/** The look target (docs/R3D.md §16): the composition of the owner's reference image -- a walled
 *  town on golden grass at the top, a river winding from the north-east to the south-west under two
 *  stone bridges, a crossroads of dirt roads, farms with a cottage and haystacks on the right, a
 *  wheat field, scattered trees thickening into woods at the right and a rocky rise at the bottom
 *  right. No units: the reference shows the land itself. Best framed at ts=150-170. */
export function reference(data) {
  const rows = [
    ",,,,..,,,,....ff",
    ",,,,..,,,,...f.f",
    ",,,,.,,,,,....ff",
    ",,,,,..,,.......",
    ",,.,,,.,,.....f.",
    "..,,,,.,......f.",
    "................",
    "......,,,....ff.",
    "......,,,,...fff",
    "....,,,,,,..fffh",
    "...,,,,,,,..ffhh",
  ];
  const h = rows.length;
  const w = rows[0].length;
  const rivers = riverBits([[16, 9], [15, 9], [14, 9], [14, 8], [13, 8], [12, 8], [12, 7], [11, 7], [10, 7], [10, 6], [9, 6], [8, 6], [7, 6], [7, 5], [6, 5], [5, 5], [4, 5], [4, 4], [3, 4], [2, 4], [2, 3], [1, 3], [0, 3]]);
  const town = { id: 1, owner: 0, x: 7, y: 8, name: "Aldenhal", capital: true, size: 9, walls: true };
  const routes = [[7, 8], [7, 7], [7, 6], [7, 5]];
  for (let x = 0; x < w; x++) routes.push([x, 4]);
  const map = buildMap(data, rows, {
    rivers,
    routes,
    improvements: [
      [14, 7, "IMPROVEMENT_FARM"], [15, 7, "IMPROVEMENT_FARM"], [13, 6, "IMPROVEMENT_COTTAGE"],
      [10, 5, "IMPROVEMENT_COTTAGE"], [11, 5, "IMPROVEMENT_FARM"], [10, 3, "IMPROVEMENT_FARM"], [11, 3, "IMPROVEMENT_FARM"],
    ],
    bonuses: [[10, 3, "BONUS_WHEAT"]],
    owners: [[0, 0, w - 1, h - 1, 0]],
    cities: [town],
  });
  const view = buildView(data, { players: [{ civ: "CIVILIZATION_BANNOR" }], cities: [town] });
  return { map, view, focus: [8, 5.6] };
}

/** Worked land along a river (fields.js): farms, a plantation, a winery, pastures and mushrooms on
 *  both banks of a river that turns twice, so their fields keep to the bank tops along an edge,
 *  inside a turn and beside a corner; two units at the water's edge (their rings on the water). */
export function fields(data) {
  const rows = ["..........", ".,,.......", "..........", "..........", "..,,......", "..........", ".........."];
  const rivers = riverBits([[0, 4], [1, 4], [2, 4], [3, 4], [3, 3], [4, 3], [5, 3], [6, 3], [7, 3], [8, 3], [8, 4], [9, 4], [10, 4]]);
  const map = buildMap(data, rows, {
    rivers,
    improvements: [
      [1, 4, "IMPROVEMENT_FARM"], [2, 4, "IMPROVEMENT_PASTURE"], [1, 3, "IMPROVEMENT_FARM"], [2, 3, "IMPROVEMENT_FARM"], [3, 3, "IMPROVEMENT_FARM"],
      [4, 3, "IMPROVEMENT_FARM"], [5, 3, "IMPROVEMENT_PASTURE"], [6, 3, "IMPROVEMENT_PLANTATION"], [8, 3, "IMPROVEMENT_PASTURE"],
      [4, 2, "IMPROVEMENT_FARM"], [5, 2, "IMPROVEMENT_WINERY"], [6, 2, "IMPROVEMENT_MUSHROOMS"], [8, 4, "IMPROVEMENT_FARM"],
    ],
    bonuses: [[1, 4, "BONUS_WHEAT"], [2, 4, "BONUS_HORSE"], [5, 3, "BONUS_COW"], [6, 3, "BONUS_BANANA"], [4, 2, "BONUS_WHEAT"], [5, 2, "BONUS_WINE"], [8, 3, "BONUS_SHEEP"]],
    owners: [[0, 0, 9, 6, 0]],
  });
  const view = buildView(data, {
    players: [{ civ: "CIVILIZATION_BANNOR" }, { civ: "CIVILIZATION_BARBARIAN", barbarian: true }],
    units: [{ owner: 0, type: "UNIT_WARRIOR", x: 7, y: 3 }, { owner: 0, type: "UNIT_ARCHER", x: 3, y: 2 }],
  });
  return { map, view, focus: [4.6, 3.3] };
}

/** A grid for inspecting recipes: `names` (asset names), each in a row of `variants`, on flat
 *  grass. Returns the scene and the instance list to show. */
export function grid(data, names, variants = 6, { ground = ".", spacing = 1 } = {}) {
  const w = Math.max(6, Math.ceil(variants * spacing) + 2);
  const h = Math.max(4, Math.ceil(names.length * spacing) + 2);
  const rows = Array.from({ length: h }, () => ground.repeat(w));
  const map = buildMap(data, rows);
  const view = buildView(data, { players: [{ civ: "CIVILIZATION_BANNOR" }] });
  const items = [];
  names.forEach((name, row) => {
    for (let v = 0; v < variants; v++) items.push({ asset: name, variant: v, row, mx: 1.5 + v * spacing, my: h - 1.5 - row * spacing });
  });
  return { map, view, items, focus: [w / 2, h / 2] };
}

/** Settlements side by side, for the architecture: a row per civilization (its cities at `sizes`,
 *  then its improvements `imps`, all on its own land so they take its family), two plots apart on
 *  flat grass. Capital on the first city; walls from size `walls` up. */
export function settlements(data, civs, sizes = [2, 6, 12], imps = [], { walls = 8, ground = ".", coast = false } = {}) {
  const cols = sizes.length + imps.length;
  const w = Math.max(6, cols * 2 + 1);
  const h = Math.max(4, civs.length * 2 + 1);
  // coast: a strip of coastal water just south of each civilization's row (harbours face it).
  const wet = new Set(coast ? civs.map((_, k) => h - 3 - k * 2) : []);
  const rows = Array.from({ length: h }, (_, row) => (wet.has(h - 1 - row) ? "-" : ground).repeat(w));
  const cities = [], improvements = [], owners = [];
  let id = 1;
  civs.forEach((civ, k) => {
    const y = h - 2 - k * 2;
    owners.push([0, y - 1 < 0 ? 0 : y - 1, w - 1, Math.min(h - 1, y + 1), k]);
    sizes.forEach((size, c) => cities.push({ id: id++, owner: k, x: 1 + c * 2, y, name: `${civ.replace("CIVILIZATION_", "")} ${size}`, capital: c === 0, size, walls: size >= walls }));
    imps.forEach((t, c) => improvements.push([1 + (sizes.length + c) * 2, y, t]));
  });
  const map = buildMap(data, rows, { improvements, owners, cities });
  const view = buildView(data, { players: civs.map((civ) => ({ civ })), cities });
  return { map, view, focus: [w / 2, h / 2] };
}

/** Any map from legend rows (north first, equal lengths), dressed for real: forests, flora and
 *  rocks as the game would place them; `river` a path of plot corners (riverBits). */
export function fromRows(data, rows, { wrap = false, hidden = null, river = null, routes = null, improvements = [] } = {}) {
  const hide = [];
  if (hidden) for (let y = hidden[1]; y <= hidden[3]; y++) for (let x = hidden[0]; x <= hidden[2]; x++) hide.push([x, y]);
  const map = buildMap(data, rows, { wrap, hidden: hide, rivers: river ? riverBits(river) : [], routes: routes ?? [], improvements });
  const view = buildView(data, { players: [{ civ: "CIVILIZATION_BANNOR" }] });
  return { map, view, focus: [rows[0].length / 2, rows.length / 2] };
}

/** The region moods side by side (hd2d/mood.js, docs/HD2D.md §6): four civilizations' lands in a
 *  two by two, each with a town, woods, hills and open ground, a coast along the south. `civs`
 *  (four, north-west, north-east, south-west, south-east) and `religions` (as many, "" for none).
 *  Best framed with `renderer=hd2d&ts=40` for the whole, or a quarter's centre at `ts=96`
 *  (north-west 6,8; north-east 18,8; south-west 6,3; south-east 18,3). */
export function moods(data, civs = ["CIVILIZATION_ILLIANS", "CIVILIZATION_AMURITES", "CIVILIZATION_MERCURIANS", "CIVILIZATION_KHAZAD"], religions = []) {
  const rows = [
    "ff.,,.hhff..ff.,,.hhff..",
    "f..,.f.h.ff.f..,.f.h.ff.",
    ".f.,..fn,.f..f.,..fn,.f.",
    "ff..,.,...ff.ff..,.,...f",
    ".hh..f..,.f..hh..f..,.f.",
    "fhh.,.f..ff.fhh.,.f..ff.",
    "ff..,.hhff..ff.,,.hhff..",
    "f..,.f.h.ff.f..,.f.h.ff.",
    ".f.,..fn,.f..f.,..fn,.f.",
    "ff..,.,...ff.ff..,.,...f",
    ".hh..f..,...-.hh..f..,..",
    "---------------------~~~",
  ];
  // (y from the south, as the map's plots.)
  const towns = [[5, 8], [17, 8], [5, 3], [17, 3]];
  const cities = towns.map(([x, y], k) => ({ id: k + 1, owner: k, x, y, name: civs[k]?.replace("CIVILIZATION_", "") ?? "Town", capital: true, size: 7 }));
  const map = buildMap(data, rows, {
    owners: [[0, 6, 11, 11, 0], [12, 6, 23, 11, 1], [0, 0, 11, 5, 2], [12, 0, 23, 5, 3]],
    improvements: [[3, 7, "IMPROVEMENT_FARM"], [15, 7, "IMPROVEMENT_FARM"], [3, 2, "IMPROVEMENT_COTTAGE"], [14, 1, "IMPROVEMENT_MINE"]],
    cities,
  });
  const view = buildView(data, {
    players: civs.slice(0, 4).map((civ, k) => ({ civ, religion: religions[k] || null })),
    cities,
  });
  return { map, view, focus: [12, 6] };
}

/** The HD-2D look target (docs/HD2D.md, docs/art/hd2d-reference.png): an elven city on a bend of a
 *  river in the Ljosalfar's forest, snowy peaks to the west, a golden town on the hills beyond,
 *  the Sheaim's corrupted land to the north-east with its city, a mana node and a mage's tower, and
 *  infernal hell land to the south-west and south-east; groups of Ljosalfar archers, warriors, a
 *  hunter and an adept (selected), Sheaim mages, imps and wolves. Best framed with
 *  `renderer=hd2d&ts=96` (the default focus). */
export function hd2d(data) {
  const rows = [
    "^^^ffff,,nn,ffwfmmf.",
    "^^hfff.f,nh,fff,mmwf",
    "^shfffaf,.,.ff.f.mff",
    "^hfffaaff.,ff-f.fwf.",
    "hhffaaaa.,.ff--ffwff",
    "hffaaaff.f.ff,ff.ff.",
    "hfaaff...ff.fff.,fff",
    "ffaff.f.fff.ff.f,.xx",
    "fffff.fffff.f.f.fxxv",
    "xxfff.f.ff,f.,ff.xpX",
    "XxxXf.ff.f.f,.f.xxpX",
    "XpXxx.f.ff.f,fxpXpXv",
    "pPXxx.,f.ff..,.xXppX",
    "pXXxxx.,,.f,f.xxXpXX",
  ];
  const h = rows.length;
  // The river from the north edge, round the elven city's east and south sides, to the south-west.
  const turns = [[11, 14], [11, 10], [10, 10], [10, 9], [9, 9], [9, 7], [6, 7], [6, 5], [4, 5], [4, 3], [3, 3], [3, 0]];
  const corners = [turns[0]];
  for (let k = 1; k < turns.length; k++) {
    let [x, y] = corners[corners.length - 1];
    const [tx, ty] = turns[k];
    // Each turn runs along one axis: a corner a plot.
    while (x !== tx || y !== ty) {
      if (x !== tx) x += Math.sign(tx - x);
      else y += Math.sign(ty - y);
      corners.push([x, y]);
    }
  }
  const elves = { id: 1, owner: 0, x: 8, y: 7, name: "Eärlann", capital: true, size: 9 };
  const sheaim = { id: 2, owner: 1, x: 16, y: 10, name: "Sheaim", capital: true, size: 9 };
  const golden = { id: 3, owner: 3, x: 9, y: 12, name: "Aurelis", capital: true, size: 7 };
  const hell = { id: 4, owner: 2, x: 2, y: 2, name: "Pyre", capital: true, size: 6 };
  const hell2 = { id: 5, owner: 2, x: 17, y: 1, name: "Cinder", capital: false, size: 3 };
  const map = buildMap(data, rows, {
    rivers: riverBits(corners),
    routes: [[8, 7], [8, 6], [8, 5], [7, 5], [6, 5], [5, 5], [9, 5], [10, 5], [11, 5], [12, 6], [13, 7], [14, 8], [15, 9], [16, 10], [9, 8], [9, 9], [9, 10], [9, 11], [9, 12]],
    improvements: [
      [13, 8, "IMPROVEMENT_TOWER"], [14, 10, "IMPROVEMENT_MANA_ENTROPY"], [10, 4, "IMPROVEMENT_FARM"], [6, 9, "IMPROVEMENT_COTTAGE"], [4, 3, "IMPROVEMENT_MANA_FIRE"],
      [7, 6, "IMPROVEMENT_COTTAGE"], [11, 5, "IMPROVEMENT_MINE"], [9, 9, "IMPROVEMENT_FARM"], [5, 7, "IMPROVEMENT_LUMBERMILL"], [17, 11, "IMPROVEMENT_RUINS"],
    ],
    bonuses: [
      [10, 4, "BONUS_WHEAT"], [3, 7, "BONUS_GOLD"], [11, 6, "BONUS_GOLD"], [18, 8, "BONUS_GEMS"], [14, 10, "BONUS_MANA_ENTROPY"], [12, 3, "BONUS_MANA_WATER"],
      [4, 3, "BONUS_MANA_FIRE"], [11, 5, "BONUS_GOLD"], [7, 4, "BONUS_DEER"], [16, 12, "BONUS_GEMS"], [9, 9, "BONUS_WHEAT"], [13, 10, "BONUS_FISH"],
    ],
    owners: [[1, 3, 12, 10, 0], [13, 6, 19, 13, 1], [5, 11, 12, 13, 3], [0, 0, 6, 3, 2], [13, 0, 19, 5, 2]],
    cities: [elves, sheaim, golden, hell, hell2],
  });
  const view = buildView(data, {
    players: [{ civ: "CIVILIZATION_LJOSALFAR" }, { civ: "CIVILIZATION_SHEAIM" }, { civ: "CIVILIZATION_INFERNAL" }, { civ: "CIVILIZATION_BANNOR" }, { civ: "CIVILIZATION_BARBARIAN", barbarian: true }],
    cities: [elves, sheaim, golden, hell, hell2],
    units: [
      { owner: 0, type: "UNIT_ARCHER", x: 6, y: 8 },
      { owner: 0, type: "UNIT_WARRIOR", x: 10, y: 7 },
      { owner: 0, type: "UNIT_ADEPT", x: 11, y: 8 },
      { owner: 0, type: "UNIT_HUNTER", x: 5, y: 5 },
      { owner: 0, type: "UNIT_ARCHER", x: 8, y: 7 },
      { owner: 0, type: "UNIT_WARRIOR", x: 12, y: 5 },
      { owner: 1, type: "UNIT_MAGE", x: 15, y: 9 },
      { owner: 1, type: "UNIT_WARRIOR", x: 14, y: 11 },
      { owner: 2, type: "UNIT_IMP", x: 4, y: 2 },
      { owner: 2, type: "UNIT_HELLHOUND", x: 16, y: 4 },
      { owner: 4, type: "UNIT_WOLF", x: 3, y: 9 },
      { owner: 3, type: "UNIT_WARRIOR", x: 10, y: 11 },
    ],
  });
  return { map, view, focus: [9.5, 6.4] };
}

/** The stacks as squads (HD-2D: hd2d/dress.js squadSpots), two plots apart on open grassland with
 *  hills at the back. North row (y 6), west to east: a lone warrior; a swordsman with an archer
 *  behind; three in one front row; five (three front, two middle); a full six of mixed types (three
 *  front, three rear). South row (y 3): a War Elephant (a large unit: two cells) with two others;
 *  two squads and a worker on one plot (only the stronger squad is drawn); a foreign squad of four;
 *  a lone worker (no squad). East: a city with a full six as its garrison (y 6) and one with two
 *  (y 3). Best framed with `renderer=hd2d&ts=64`. */
export function squads(data) {
  const rows = [
    "hhn,....,,....nh",
    "h,......,,......",
    "..,.............",
    "......,,........",
    "................",
    "..,.......,.....",
    ".......,........",
    "................",
    "................",
  ];
  const big = { id: 1, owner: 0, x: 12, y: 6, name: "Aldenhal", capital: true, size: 7 };
  const small = { id: 2, owner: 0, x: 12, y: 3, name: "Saltmere", capital: false, size: 3 };
  const map = buildMap(data, rows, { owners: [[0, 0, 15, 8, 0]], routes: [[12, 6], [12, 5], [12, 4], [12, 3]], cities: [big, small] });
  const at = (x, y, list, owner = 0) => list.map(([type, rank, cell, large]) => ({ owner, type, x, y, stand: { rank, cell, ...(large ? { large: true } : {}) } }));
  const units = [
    ...at(1, 6, [["UNIT_WARRIOR", 0, 1]]),
    ...at(3, 6, [["UNIT_SWORDSMAN", 0, 1], ["UNIT_ARCHER", 0, 4]]),
    ...at(5, 6, [["UNIT_AXEMAN", 0, 0], ["UNIT_SWORDSMAN", 0, 1], ["UNIT_WARRIOR", 0, 2]]),
    // A settler escorted by that squad: it stands in no squad, in a file at the squad's right.
    { owner: 0, type: "UNIT_SETTLER", x: 5, y: 6 },
    ...at(7, 6, [["UNIT_SWORDSMAN", 0, 0], ["UNIT_AXEMAN", 0, 1], ["UNIT_SWORDSMAN", 0, 2], ["UNIT_ARCHER", 0, 3], ["UNIT_ARCHER", 0, 4]]),
    ...at(9, 6, [["UNIT_HORSEMAN", 0, 0], ["UNIT_AXEMAN", 0, 1], ["UNIT_CHARIOT", 0, 2], ["UNIT_ARCHER", 0, 6], ["UNIT_ADEPT", 0, 7], ["UNIT_LONGBOWMAN", 0, 8]]),
    ...at(1, 3, [["UNIT_WAR_ELEPHANT", 0, 0, true], ["UNIT_SWORDSMAN", 0, 2], ["UNIT_ARCHER", 0, 4]]),
    ...at(3, 3, [["UNIT_ARCHER", 1, 0], ["UNIT_ARCHER", 1, 1], ["UNIT_AXEMAN", 0, 0], ["UNIT_SWORDSMAN", 0, 1], ["UNIT_HORSEMAN", 0, 2]]),
    { owner: 0, type: "UNIT_WORKER", x: 3, y: 3 },
    ...at(5, 3, [["UNIT_WARRIOR", 0, 0], ["UNIT_AXEMAN", 0, 1], ["UNIT_WARRIOR", 0, 2], ["UNIT_MAGE", 0, 4]], 1),
    { owner: 0, type: "UNIT_WORKER", x: 7, y: 3 },
    ...at(12, 6, [["UNIT_SWORDSMAN", 0, 0], ["UNIT_AXEMAN", 0, 1], ["UNIT_SWORDSMAN", 0, 2], ["UNIT_ARCHER", 0, 3], ["UNIT_LONGBOWMAN", 0, 4], ["UNIT_ARCHER", 0, 5]]),
    ...at(12, 3, [["UNIT_WARRIOR", 0, 1], ["UNIT_ARCHER", 0, 4]]),
  ];
  const view = buildView(data, {
    players: [{ civ: "CIVILIZATION_BANNOR" }, { civ: "CIVILIZATION_SHEAIM" }],
    cities: [big, small],
    units,
  });
  return { map, view, focus: [7.5, 4.6] };
}

/** The civilizations' dyes on the shared figures (hd2d/civdye.js): the same squad -- three
 *  swordsmen, a ranger and a mage, figures shared by every civilization -- for eight
 *  civilizations, in two rows of four on open grassland, each on its owner's land. Framed with
 *  `renderer=hd2d&ts=110`. */
export const DYE_CIVS = ["BANNOR", "SHEAIM", "LANUN", "LJOSALFAR", "ILLIANS", "MALAKIM", "GRIGORI", "CLAN_OF_EMBERS"];
export function dyes(data) {
  const rows = Array.from({ length: 6 }, () => "............");
  const spots = DYE_CIVS.map((_, k) => [1 + (k % 4) * 3, k < 4 ? 1 : 4]);
  const owners = spots.map(([x, y], k) => [x - 1, y - 1, x + 1, y + 1, k]);
  const squad = [["UNIT_SWORDSMAN", 0, 0], ["UNIT_SWORDSMAN", 0, 1], ["UNIT_SWORDSMAN", 0, 2], ["UNIT_RANGER", 1, 3], ["UNIT_MAGE", 1, 4]];
  const units = spots.flatMap(([x, y], owner) => squad.map(([type, rank, cell]) => ({ owner, type, x, y, stand: { rank, cell } })));
  return {
    map: buildMap(data, rows, { owners }),
    view: buildView(data, { players: DYE_CIVS.map((c) => ({ civ: `CIVILIZATION_${c}` })), units }),
    focus: [5.5, 3],
  };
}

/** Tribal villages, hilltop sites, exposed mountain flanks and mana-producing landmarks. */
export function sites(data) {
  const rows = Array.from({ length: 9 }, () => Array(14).fill("."));
  const terrain = [[3, 5, "J"], [6, 5, "h"], [9, 4, "h"], [10, 6, "^"], [12, 5, "^"]];
  for (let x = 0; x < 14; x++) rows[0][x] = "-";
  for (const [x, y, char] of terrain) rows[8 - y][x] = char;
  const improvements = [[3, 5, "IMPROVEMENT_GOODY_HUT"], [3, 2, "IMPROVEMENT_GOODY_HUT"],
    [6, 5, "IMPROVEMENT_MINE"], [9, 4, "IMPROVEMENT_TOWER"],
    [6, 2, "IMPROVEMENT_STANDING_STONES"], [10, 1, "IMPROVEMENT_MIRROR_OF_HEAVEN"]];
  const bonuses = [[6, 2, "BONUS_MANA_EARTH"], [10, 1, "BONUS_MANA_SUN"]];
  return { map: buildMap(data, rows.map((r) => r.join("")), { improvements, bonuses }),
    view: buildView(data, {}), focus: [7, 4] };
}

/** The world improvements (the rules' `unique`) beside ordinary sites, for their size and where
 *  they stand on their plots (hd2d/dress.js WONDER, standingSite): Odio's Prison in a wood on a
 *  coast, a row on open ground with a stack before one of them and before a bear den, two with a
 *  resource at their foot, Letum Frigus and a tower on hills, the sea's sites. Framed with
 *  `renderer=hd2d&ts=150`; the wood at `cx=2.5&cy=5&ts=230`. */
export function wonders(data) {
  const rows = [
    "~~~~~~~~~~~~",
    "-ffff.....h-",
    "-ffff.....h-",
    "-ffff......-",
    "-..........-",
    "-..........-",
    "------------",
    "~~~~~~~~~~~~",
  ];
  const improvements = [
    [1, 5, "IMPROVEMENT_ODIOS_PRISON"], [3, 5, "IMPROVEMENT_BEAR_DEN"], [4, 6, "IMPROVEMENT_LUMBERMILL"],
    [6, 5, "IMPROVEMENT_YGGDRASIL"], [8, 5, "IMPROVEMENT_DRAGON_BONES"], [10, 5, "IMPROVEMENT_LETUM_FRIGUS"], [10, 6, "IMPROVEMENT_TOWER"],
    [1, 2, "IMPROVEMENT_POOL_OF_TEARS"], [3, 2, "IMPROVEMENT_BEAR_DEN"], [5, 2, "IMPROVEMENT_MIRROR_OF_HEAVEN"],
    [7, 2, "IMPROVEMENT_COTTAGE"], [9, 2, "IMPROVEMENT_MINE"],
    [3, 0, "IMPROVEMENT_MAELSTROM"], [6, 0, "IMPROVEMENT_AIFON_ISLE"], [9, 0, "IMPROVEMENT_FISHING_BOATS"],
  ];
  const bonuses = [[6, 5, "BONUS_FRUIT_OF_YGGDRASIL"], [8, 5, "BONUS_IVORY"], [9, 2, "BONUS_COPPER"]];
  const units = [
    { owner: 0, type: "UNIT_SWORDSMAN", x: 1, y: 2 },
    { owner: 0, type: "UNIT_SWORDSMAN", x: 3, y: 2 },
    { owner: 0, type: "UNIT_WARRIOR", x: 5, y: 3 },
    { owner: 0, type: "UNIT_WARRIOR", x: 4, y: 2 },
  ];
  return { map: buildMap(data, rows, { improvements, bonuses }),
    view: buildView(data, { players: [{ civ: "CIVILIZATION_BANNOR" }], units }), focus: [6, 3.6] };
}
