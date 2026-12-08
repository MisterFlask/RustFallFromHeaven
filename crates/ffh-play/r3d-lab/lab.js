// The 3D lab (docs/R3D.md "Lab"): the real 3D renderer (app/r3d/map3d.js) on a synthetic scene,
// without a game server. `tools/r3d-lab.mjs` serves it and takes screenshots; open it in a browser
// to look around (drag, wheel, the 3D panel).
//
//   lab.html?scene=showcase                     the vertical-slice scene
//   lab.html?scene=reference&ts=160             the look target's composition (docs/R3D.md §16)
//   lab.html?scene=rivertown&ts=150             a great town by a river among farms, a unit
//                                               behind it, a small walled town; their garrisons
//   lab.html?scene=sites&renderer=hd2d          villages, hilltop sites, peaks and mana landmarks
//   lab.html?scene=wonders&renderer=hd2d&ts=150  the world improvements beside ordinary sites: in a
//                                               wood, with stacks, with resources, on hills, at sea
//   lab.html?scene=fields                       farms, pastures and the like along a river
//   lab.html?scene=squads&renderer=hd2d&ts=64   stacks as squads of one to six figures, two
//                                               squads on a plot, a large unit, garrisons
//   lab.html?scene=dyes&renderer=hd2d&ts=110 one squad of shared figures for eight
//                                               civilizations, each in its dye (hd2d/civdye.js)
//   lab.html?scene=moods&renderer=hd2d          four civilizations' region moods in a two by two
//            &civs=CIVILIZATION_A,...(4)&religions=RELIGION_X,,...   (scenes.js moods)
//   lab.html?grid=tree.oak,tree.pine&variants=6 recipes in rows of variants on flat grass
//            &param=x (all rows) or &params=a,b,c (one per row; repeat a name for several params)
//            &ground=.  &spacing=1
//   &cx=..&cy=..&ts=..                         camera (map point, pixels per plot)
//   &r3d=painterly|plain|{json}                pipeline overrides (as in the client)
//   &renderer=hd2d                             the HD-2D mode (docs/HD2D.md); scene=hd2d is its
//                                              look target's composition
//   &float=1                                   (grid) things stand on the water, not the sea floor
//   &scale=1.4                                 (grid) every item at this scale (a catalog's scale)
//   scene=cities&civs=CIVILIZATION_A,CIVILIZATION_B&sizes=2,6,12&imps=IMPROVEMENT_COTTAGE,...
//        &walls=8&coast=1                      settlements side by side: a row per civilization
//                                              (coast=1: water south of each row)
//   rows=ffff.aaaa,jjjj.wwww                   a map from legend rows (scenes.js LEGEND, north
//                                              first), dressed by the real placement; separate the
//                                              rows with ';' when they hold ',' (plains)
//        &wrap=1  &hidden=x0,y0,x1,y1          the map wraps east-west (any scene); a rectangle unrevealed
//        &river=x,y;x,y;...                    a river along those plot corners (y from the south,
//                                              a step of one corner at a time)
//        &routes=x,y;x,y;...                   a road on those plots (y from the south)
//        &imps=x,y,IMPROVEMENT_MINE;...        standing works on those plots (y from the south)
//   &fogRect=x0,y0,x1,y1                      (any scene) a rectangle remembered, not in sight
//   &sel=x,y&select=1&hover=x,y&targets=x,y;x,y&path=x,y;x,y&attack=1&layer=political  overlays
//   &ritual=1                                  (any scene with cities) the city nearest the camera's
//                                              point performs a ritual (its beam and storm, ritual.js);
//                                              &ritual=all every city, &ritual=id:3,id:5 those ids
//        &ritualType=PROJECT_RITUAL_RAGING_SEAS    the ritual (its look); cycle: each city another,
//                                              in RITUAL_LOOK_OF's order (from the first look:
//                                              &ritualFrom=N)

import { S, setData, setView, setMap } from "/app/state.js";
import { Map3D } from "/app/r3d/map3d.js";
import { MapHd2d } from "/app/r3d/hd2d/index.js";
import { RITUAL_LOOK_OF } from "/app/r3d/ritual.js";
import { showcase, reference, riverTown, fields, grid, settlements, fromRows, hd2d, mana, sites, wonders, moods, squads, dyes } from "./scenes.js";

const q = new URLSearchParams(location.search);

async function main() {
  const data = await (await fetch("/lab/data.json")).json();
  setData(data);
  let scene;
  if (q.get("grid")) {
    const names = q.get("grid").split(",").filter(Boolean);
    scene = grid(data, names, Number(q.get("variants") ?? 6), { ground: q.get("ground") ?? ".", spacing: Number(q.get("spacing") ?? 1) });
  } else if (q.get("rows")) {
    const rows = q.get("rows");
    const river = q.get("river")?.split(";").filter(Boolean).map((p) => p.split(",").map(Number));
    const routes = q.get("routes")?.split(";").filter(Boolean).map((p) => p.split(",").map(Number));
    // imps=x,y,IMPROVEMENT_MINE;...: standing works on the rows' plots.
    const improvements = q.get("imps")?.split(";").filter(Boolean).map((p) => { const [x, y, t] = p.split(","); return [Number(x), Number(y), t]; });
    scene = fromRows(data, rows.split(rows.includes(";") ? ";" : ","), { wrap: q.get("wrap") === "1", hidden: q.get("hidden")?.split(",").map(Number), river, routes, improvements });
  } else if (q.get("scene") === "cities") {
    const list = (k, d) => (q.get(k) ?? d).split(",").filter(Boolean);
    scene = settlements(data, list("civs", "CIVILIZATION_BANNOR"), list("sizes", "2,6,12").map(Number), list("imps", ""), { walls: Number(q.get("walls") ?? 8), coast: q.get("coast") === "1" });
  } else if (q.get("scene") === "reference") {
    scene = reference(data);
  } else if (q.get("scene") === "rivertown") {
    scene = riverTown(data);
  } else if (q.get("scene") === "fields") {
    scene = fields(data);
  } else if (q.get("scene") === "hd2d") {
    scene = hd2d(data);
  } else if (q.get("scene") === "moods") {
    const list = (k) => q.get(k)?.split(",") ?? undefined;
    scene = moods(data, list("civs"), list("religions") ?? []);
  } else if (q.get("scene") === "sites") {
    scene = sites(data);
  } else if (q.get("scene") === "wonders") {
    scene = wonders(data);
  } else if (q.get("scene") === "mana") {
    scene = mana(data);
  } else if (q.get("scene") === "squads") {
    scene = squads(data);
  } else if (q.get("scene") === "dyes") {
    scene = dyes(data);
  } else {
    scene = showcase(data);
  }
  // &fogRect=x0,y0,x1,y1: those plots remembered rather than in sight (the fog of war's frontier).
  const fogRect = q.get("fogRect")?.split(",").map(Number);
  if (fogRect) for (let y = fogRect[1]; y <= fogRect[3]; y++) for (let x = fogRect[0]; x <= fogRect[2]; x++) if (scene.map.vis[y * scene.map.w + x] > 1) scene.map.vis[y * scene.map.w + x] = 1;
  // &ritual=1 | all | id:N,id:M: cities performing a ritual (the view record's `ritual`).
  const ritual = q.get("ritual");
  if (ritual && scene.view.cities.length) {
    const cs = scene.view.cities;
    const [fx, fy] = [Number(q.get("cx") ?? scene.focus[0]), Number(q.get("cy") ?? scene.focus[1])];
    const near = cs.reduce((a, c) => (Math.hypot(c.x + 0.5 - fx, c.y + 0.5 - fy) < Math.hypot(a.x + 0.5 - fx, a.y + 0.5 - fy) ? c : a));
    const ids = ritual.split(",").filter((s) => s.startsWith("id:")).map((s) => Number(s.slice(3)));
    const type = q.get("ritualType");
    const types = Object.keys(RITUAL_LOOK_OF);
    let k = Number(q.get("ritualFrom") ?? 0);
    for (const c of cs) {
      if (!(ritual === "all" || ids.includes(c.id) || (!ids.length && c === near))) continue;
      c.ritual = "Ritual";
      c.ritual_type = type === "cycle" ? types[k++ % types.length] : type ?? undefined;
    }
  }
  setView(scene.view);
  // &wrap=1 on any scene: its map wraps east-west (a game's map does, and the ground's noise is
  // laid out for the wrap, docs/R3D.md §11.1).
  if (q.get("wrap") === "1") scene.map.wrap_x = true;
  setMap(scene.map);
  const wrap = document.getElementById("mapwrap");
  const canvas = wrap.querySelector("canvas.map");
  const view = {
    wrap,
    canvas,
    ctx: canvas.getContext("2d"),
    cam: { cx: Number(q.get("cx") ?? scene.focus[0]), cy: Number(q.get("cy") ?? scene.focus[1]), ts: Number(q.get("ts") ?? 96) },
    vw: wrap.clientWidth,
    vh: wrap.clientHeight,
    dpr: 1,
    map: scene.map,
    overlay: { path: null, targets: null, hover: null, sel: null, units: [], waypoints: null },
    layer: q.get("layer") ?? "terrain",
    flashes: [],
    reduceMotion: () => false,
    request() {
      r3d.draw();
    },
  };
  canvas.width = view.vw;
  canvas.height = view.vh;
  // Overlays: &sel=x,y &hover=x,y &targets=x,y;x,y &path=x,y;x,y (&attack=1) &select=1 (the units
  // on the sel plot are selected).
  const pts = (k) => (q.get(k) ?? "").split(";").filter(Boolean).map((p) => p.split(",").map(Number));
  if (q.get("sel")) view.overlay.sel = { x: pts("sel")[0][0], y: pts("sel")[0][1] };
  if (q.get("hover")) view.overlay.hover = { x: pts("hover")[0][0], y: pts("hover")[0][1] };
  if (q.get("targets")) view.overlay.targets = pts("targets");
  if (q.get("path")) view.overlay.path = { ok: true, attack: q.get("attack") === "1", declare_war_team: null, nodes: pts("path").map(([x, y], k) => ({ x, y, turns: k })) };
  if (q.get("select") && view.overlay.sel) {
    // (`select=1`: every unit on the plot; `select=UNIT_SETTLER`: the units of that type there.)
    const only = q.get("select").startsWith("UNIT_") ? q.get("select") : null;
    const here = S.view.units.filter((u) => u.x === view.overlay.sel.x && u.y === view.overlay.sel.y && (!only || S.data.tables.UnitType[u.type]?.type === only));
    S.sel = { units: here.map((u) => u.id), x: view.overlay.sel.x, y: view.overlay.sel.y };
    view.overlay.units = S.sel.units;
  }
  const r3d = q.get("renderer") === "hd2d" ? new MapHd2d(view) : new Map3D(view);
  // The programs compile (in parallel where the browser can); a compile that takes too long is an
  // error, as in the game (r3d/gl.js, whenCompiled).
  await r3d.ready();
  if (scene.items) {
    // Grid mode: the recipes in rows, not the dressing.
    r3d.sync();
    const list = scene.items.map((it, k) => ({
      asset: it.asset,
      variant: it.variant,
      param: (q.get("params") ? q.get("params").split(",")[it.row] : null) ?? q.get("param") ?? "",
      x: it.mx,
      // &float=1: things that float (boats, whales, ice) on the water of a "-" or "~" ground.
      y: q.get("float") ? Math.max(0, r3d.world.heightAt(it.mx, it.my)) : r3d.world.heightAt(it.mx, it.my),
      z: -it.my,
      yaw: Number(q.get("yaw") ?? 0),
      sx: Number(q.get("scale") ?? 1), sy: Number(q.get("scale") ?? 1), sz: Number(q.get("scale") ?? 1),
      phase: k * 0.13,
      tint: [1, 1, 1],
      id: (k + 1) / (scene.items.length + 2),
      team: [0.75, 0.2, 0.15],
      protect: q.get("protect") ? 1 : 0,
      plot: -1,
    }));
    r3d.scene.setInstances("static", list);
    r3d.scene.setInstances("units", []);
    r3d.stacks = [];
    r3d.cities = [];
  }
  // Drag to pan, wheel to zoom.
  let down = null;
  canvas.addEventListener("pointerdown", (e) => (down = { x: e.clientX, y: e.clientY, cx: view.cam.cx, cy: view.cam.cy }));
  canvas.addEventListener("pointerup", () => (down = null));
  canvas.addEventListener("pointermove", (e) => {
    if (!down) return;
    const p = r3d.panDelta(down.cx, down.cy, e.clientX - down.x, e.clientY - down.y);
    view.cam = { ...view.cam, ...p };
    r3d.draw();
  });
  canvas.addEventListener("wheel", (e) => {
    e.preventDefault();
    const zs = r3d.zooms();
    const i = zs.findIndex((z) => z >= view.cam.ts);
    view.cam = { ...view.cam, ts: zs[Math.max(0, Math.min(zs.length - 1, (i < 0 ? zs.length - 1 : i) + (e.deltaY < 0 ? 1 : -1)))] };
    r3d.draw();
  }, { passive: false });
  // The HD-2D mode's sprites load as images: a capture waits for them.
  if (r3d.sprites) {
    r3d.sync();
    await r3d.whenReady();
    r3d.viewSeen = null;
    r3d.sync();
    await r3d.whenReady();
  }
  window.lab = { r3d, view, S, ready: true };
}

main().catch((e) => {
  document.body.append(Object.assign(document.createElement("pre"), { textContent: String(e.stack ?? e) }));
  window.lab = { error: String(e.stack ?? e) };
});
