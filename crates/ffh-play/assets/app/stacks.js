// The stacks on the map, computed without the DOM (tested by assets/test/stacks.test.mjs): each
// tile's stack (head unit and its state: docs/ART.md 10.1, drawn by the HD-2D and 3D maps' dressing;
// the units of its squad and those in no squad beside it, which the HD-2D map draws as figures), the units' moves since the last view (the isometric map's move slide),
// and a stack's force, its owner's relation to the viewer and its threat (the HD-2D stack tags).

/** Civ4's activities as the art's state marks (ui/mark_<state>). Fortified units sleep in C++
 *  (MISSION_FORTIFY sets ACTIVITY_SLEEP), so a sleeping unit that can fight shows the shield. */
export function markOf(activity, { canFight = false, automated = false, promote = false } = {}) {
  if (promote) return "promote";
  if (automated) return "auto";
  switch (activity) {
    case "ACTIVITY_SLEEP":
      return canFight ? "fortify" : "sleep";
    case "ACTIVITY_SENTRY":
    case "ACTIVITY_SENTRY_NAVAL_UNITS":
    case "ACTIVITY_SENTRY_LAND_UNITS":
      return "sentry";
    case "ACTIVITY_HEAL":
      return "heal";
    default:
      return null;
  }
}

/** The head of a stack (the unit drawn first, the one the badge speaks for): the selection's first;
 *  else the front unit of the strongest squad on the tile (of the units that stand in a squad, the
 *  view's `stand`: the lowest `rank`, then the lowest `cell`; docs/ENGAGEMENTS.md "Squads"); else
 *  the viewer's own unit that can move, else its first, else the strongest foreign one (the best
 *  defender stands in front: docs/ART.md 10.1). `strength(unit)` rates a foreign unit. */
export function headUnit(units, me, selected = [], strength = () => 0) {
  const sel = units.find((u) => selected.includes(u.id));
  if (sel) return sel;
  let front = null;
  for (const u of units) {
    if (!u.stand) continue;
    if (!front || u.stand.rank < front.stand.rank || (u.stand.rank === front.stand.rank && u.stand.cell < front.stand.cell)) front = u;
  }
  if (front) return front;
  const own = units.filter((u) => u.owner === me);
  if (own.length) return own.find((u) => (u.moves ?? 0) > 0) ?? own[0];
  let best = units[0] ?? null;
  for (const u of units) if (strength(u) > strength(best)) best = u;
  return best;
}

/** A unit's rating for choosing a stack's head (`headUnit`): its type's rating (the higher of
 *  its attack and defence; docs/UNIT_STATS.md, "Ratings") in the client's data JSON (`data`:
 *  `S.data`). Every map that draws stacks rates units with it. */
export function unitRating(data, u) {
  return data?.tables?.UnitType?.[u?.type]?.rating ?? 0;
}

/** The tier a unit type (`t`, its client data) shows, 1-4: a fighter's, one with a combat class or an
 *  attack (golems, elementals and wraiths have no class); 0 for a worker, a settler or a caravan. */
export function shownTier(t) {
  return t && (t.unit_combat != null || t.attack > 0) && t.tier > 0 ? Math.min(4, t.tier) : 0;
}

/** The highest tier among a stack's units (`shownTier`, as the figures' shields show it); 0 with no
 *  fighter. */
export function stackTier(data, units) {
  let tier = 0;
  for (const u of units ?? []) tier = Math.max(tier, shownTier(data?.tables?.UnitType?.[u?.type]));
  return tier;
}

/** The unit drawn for a stack on the maps: `headUnit` with `unitRating`, so a foreign stack
 *  shows its strongest unit (a worker does not hide the armed unit behind it). */
export function stackHead(units, me, selected, data) {
  return headUnit(units, me, selected, (u) => unitRating(data, u));
}

/** At most this many units in no squad stand with a stack's figures (`stackFigures`). */
export const LOOSE_FIGURES = 3;

/** The units drawn for a stack whose head is `head` (`headUnit`): a squad, then the units in no
 *  squad that stand beside it. The squad is the head's (the units on the tile with its
 *  `stand.rank`), or, for a head in no squad, the tile's front squad (the lowest rank), ordered by
 *  their cell, its casters' bound summons among them (`summonFigures`). The units in no squad (a settler, a worker, a great person) follow, up to
 *  LOOSE_FIGURES of them: the head first when it is one, then in the view's order. Only units for
 *  which `beside(u)` holds stand together (the HD-2D map: land units that are not carried); a head
 *  for which it does not (a ship, a carried unit) is drawn alone. So a settler with an escort shows
 *  beside it whichever of them is selected, and an unselected stack shows its strongest squad. */
/** The bound summons the squad of `rank` shows (the view's `summon_figures` of its casters,
 *  docs/ENGAGEMENTS.md "Summons"): figures of their own, `summon: true`, standing in their cells,
 *  each with a negative id of its own (its caster's, its number) for the drawn card. */
export function summonFigures(units, rank) {
  const out = [];
  for (const u of units) {
    (u.summon_figures ?? []).forEach((f, k) => {
      if (f.stand.rank !== rank) return;
      out.push({ id: -(u.id * 8 + k + 1), owner: u.owner, type: f.type, x: u.x, y: u.y, transport: u.transport, stand: f.stand, summon: true, summoner: u.id });
    });
  }
  return out;
}

export function stackFigures(units, head, beside = (u) => u.transport === null || u.transport === undefined) {
  if (!head) return [];
  if (!beside(head)) return [head];
  // Squads have no formation at sea. Show up to three boats of three, keeping the
  // selected passenger first and each owner's units under their own flag.
  if (head.boats) return [head, ...units.filter((u) => u !== head && u.boats && u.owner === head.owner && beside(u)).slice(0, 8)];
  let rank = head.stand ? head.stand.rank : null;
  if (rank === null) for (const u of units) if (u.stand && beside(u) && (rank === null || u.stand.rank < rank)) rank = u.stand.rank;
  const squad = rank === null ? [] : units.filter((u) => u.stand && u.stand.rank === rank).concat(summonFigures(units, rank)).sort((a, b) => a.stand.cell - b.stand.cell);
  const loose = units.filter((u) => !u.stand && u !== head && beside(u));
  if (!head.stand) loose.unshift(head);
  return squad.concat(loose.slice(0, LOOSE_FIGURES));
}

/** Whether an own stack is ready (the maps' ready dot): with its head selected, whether the head can
 *  move; else whether any of the viewer's own units on the tile can (the head of an unselected
 *  stack is its squad's front unit, which may be spent while another unit is not). */
export function stackReady(units, head, me, selected = []) {
  if (selected.includes(head.id)) return (head.moves ?? 0) > 0;
  return units.some((u) => u.owner === me && (u.moves ?? 0) > 0);
}

/**
 * The stack on one tile as the art draws it: `{head, state}` with state `{own, moves, selected,
 * hp, mark, hero, count, facing}` (web/art/units/stack.js), derived from the head, except `moves`
 * (own stacks: `stackReady`). `units`: the view's units on the tile;
 * `ctx`: { me, selected (unit ids), activity(i) -> name, unitInfo(type) -> {hero, combat, rating},
 * automated(group) -> bool, facing(id) -> 'left'|'right' }.
 */
export function stackState(units, ctx) {
  const info = (u) => ctx.unitInfo?.(u.type) ?? {};
  const head = headUnit(units, ctx.me, ctx.selected ?? [], (u) => info(u).rating ?? 0);
  if (!head) return null;
  const own = head.owner === ctx.me;
  const state = {
    own,
    selected: (ctx.selected ?? []).includes(head.id),
    hp: head.max_hp > 0 ? Math.round((100 * head.hp) / head.max_hp) : 100,
    count: units.length,
    hero: units.some((u) => !!info(u).hero),
    facing: ctx.facing?.(head.id) ?? "right",
  };
  if (own) {
    state.moves = stackReady(units, head, ctx.me, ctx.selected ?? []);
    const promote = units.some((u) => u.owner === ctx.me && u.promo_ready);
    const a = head.activity === null || head.activity === undefined ? null : ctx.activity?.(head.activity);
    const fights = (info(head).combat ?? "NONE") !== "NONE" && (info(head).rating ?? 1) > 0;
    state.mark = markOf(a, { canFight: fights, automated: !!ctx.automated?.(head.group), promote });
  }
  return { head, state };
}

/** The units that changed tile since the last view, for the move slide (iso.js): `prev` is
 *  Map(id -> {x, y}) from the last view; returns `{ positions: Map(id -> {x, y}) for `units`,
 *  moved: [{id, dx, dy}] }` where dx/dy are the wrap-aware net displacement (east, north) of each
 *  unit the client already knew and that moved. A new or vanished unit is never "moved". */
export function unitMoves(prev, units, w, wrap) {
  const positions = new Map();
  const moved = [];
  for (const u of units) {
    positions.set(u.id, { x: u.x, y: u.y });
    const p = prev.get(u.id);
    if (!p || (p.x === u.x && p.y === u.y)) continue;
    let dx = u.x - p.x;
    if (wrap && w > 0) {
      if (dx > w / 2) dx -= w;
      if (dx < -w / 2) dx += w;
    }
    moved.push({ id: u.id, dx, dy: u.y - p.y });
  }
  return { positions, moved };
}

// ---- Who owns a stack, friend or enemy, and how big a problem it is (the HD-2D map's stack tags,
// r3d/hud.js; the plot tooltip, units.js). Force is the rules' (`unit_force`: a unit's rating with
// its combat bonus, scaled by health). The player never sees the number: it is only compared
// (docs/HD2D.md section 9b).

/** The sum of the units' force (raw, x10); a unit without one counts 0. */
export function stackForce(units) {
  let f = 0;
  for (const u of units ?? []) f += u?.force ?? 0;
  return f;
}

/** How the viewer stands to `owner`: "own" | "enemy" | "ally" | "peace". `players`: the view's
 *  players (a Map or an object by id: `war`, `team`, `barbarian`, `vassal_of_us`, `our_master`,
 *  `defensive_pact`); `mePlayer`: the viewer; `meTeam`: its team (else its player entry's). Enemy:
 *  a barbarian, or at war with you; ally: on your team, your vassal, your master, or in a defensive
 *  pact with you. */
export function relationOf(owner, players, mePlayer, meTeam) {
  if (owner === mePlayer) return "own";
  const get = (id) => (typeof players?.get === "function" ? players.get(id) : players?.[id]);
  const p = get(owner);
  if (!p) return "peace";
  if (p.barbarian || p.war) return "enemy";
  const team = meTeam ?? get(mePlayer)?.team;
  if ((team !== undefined && team !== null && p.team === team) || p.vassal_of_us || p.our_master || p.defensive_pact) return "ally";
  return "peace";
}

/** How far (plots) a threat looks for what it threatens. */
export const THREAT_RANGE = 3;

/** Step distance between two plots (the larger of |dx|, |dy|), with the map's x wrap (`w`, `wrap`). */
export function stepDistance(ax, ay, bx, by, w = 0, wrap = false) {
  let dx = Math.abs(ax - bx);
  if (wrap && w > 0) {
    dx %= w;
    dx = Math.min(dx, w - dx);
  }
  return Math.max(dx, Math.abs(ay - by));
}

/** The largest force in `mine` ([{x, y, force}]) within `THREAT_RANGE` plots of (x, y), or null. */
export function strongestNear(x, y, mine, w = 0, wrap = false) {
  let best = null;
  for (const m of mine ?? []) {
    if (stepDistance(x, y, m.x, m.y, w, wrap) > THREAT_RANGE) continue;
    const f = m.force ?? 0;
    if (best === null || f > best) best = f;
  }
  return best;
}

/** How big a problem an enemy stack is: `{level: 0..3, against}`. `stack`: `{x, y, force}` (or
 *  `units`, summed); `mine`: the viewer's stacks and cities, `[{x, y, force}]` (a city with no unit
 *  in it has force 0); `against`: the largest force of `mine` within `THREAT_RANGE` plots, null
 *  when none. With F the stack's force and R `against`: 3 when F >= 2R, 2 when F >= R, 1 when
 *  2F >= R, else 0; 0 when nothing of mine is in range or F is 0. */
export function threatOf(stack, mine, { w = 0, wrap = false } = {}) {
  const F = stack.force ?? stackForce(stack.units);
  const R = strongestNear(stack.x, stack.y, mine, w, wrap);
  if (R === null || F <= 0) return { level: 0, against: R };
  const level = F >= 2 * R ? 3 : F >= R ? 2 : 2 * F >= R ? 1 : 0;
  return { level, against: R };
}

/** An enemy force against `against`, your strongest in range, in words: "4.8× your strongest stack
 *  within 3 tiles". */
export function threatRatio(force, against) {
  if (!(against > 0)) return `no fighting units of yours within ${THREAT_RANGE} tiles`;
  const k = force / against;
  return `${k < 0.1 ? "under 0.1" : k.toFixed(1)}× your strongest stack within ${THREAT_RANGE} tiles`;
}

/** The viewer's stacks (force summed by plot) and cities (force 0) as `threatOf`'s `mine`, from
 *  the view's `units` and `cities` (iterables of entries with `owner`, `x`, `y`). */
export function mineOf(units, cities, mePlayer) {
  const byPlot = new Map();
  for (const u of units ?? []) {
    if (u.owner !== mePlayer) continue;
    const k = `${u.x},${u.y}`;
    const e = byPlot.get(k);
    if (e) e.force += u.force ?? 0;
    else byPlot.set(k, { x: u.x, y: u.y, force: u.force ?? 0 });
  }
  const out = [...byPlot.values()];
  for (const c of cities ?? []) if (c.owner === mePlayer) out.push({ x: c.x, y: c.y, force: 0 });
  return out;
}

const FORCES = new WeakMap();

/** The relations and threats of view `state.view` (the client's state `S`: `view`, `units`,
 *  `cities`, `players`, `map`), computed once a view (keyed by the view object): `{mine,
 *  relation(owner), threat(x, y, force)}`, a threat memoized by plot and force. */
export function viewForces(state) {
  const view = state?.view;
  if (!view || typeof view !== "object") return null;
  let f = FORCES.get(view);
  if (f) return f;
  const meP = view.me?.player ?? null;
  const meT = view.me?.team ?? null;
  const mine = mineOf(state.units?.values?.() ?? [], state.cities?.values?.() ?? [], meP);
  const geo = { w: state.map?.w ?? 0, wrap: !!state.map?.wrap_x };
  const rel = new Map();
  const threats = new Map();
  f = {
    mine,
    relation(owner) {
      let r = rel.get(owner);
      if (r === undefined) rel.set(owner, (r = relationOf(owner, state.players, meP, meT)));
      return r;
    },
    threat(x, y, force) {
      const k = `${x},${y},${force}`;
      let t = threats.get(k);
      if (!t) threats.set(k, (t = threatOf({ x, y, force }, mine, geo)));
      return t;
    },
  };
  FORCES.set(view, f);
  return f;
}
