# Procedural maps

The new-game screen's **Map type** selects **Fractal**, **Erebus**, **Erebus Terra** or **Marches**
(the screen's default, with six opponents on a Standard map, temperate, low sea). The session API uses `setup.map_script: "Fractal" | "Erebus" | "ErebusTerra" | "Marches"`
(`ffh_core::mapscript::MAP_SCRIPT_NAMES`); omitted values retain Fractal, and unknown names are errors. Human and observed games use the same selection. The selected name is recorded
in journals and the existing saved `GameSetup.map_script` field; no binary save-format change.
Loading Erebus restores its script hooks, including for subsequent regeneration. `ffh-play serve|agent --map NAME`
sets the new game's map type.

## Marches

This game's own map type, shown on the new-game screen as **The Marches** (the id and script
name are `Marches`). A march is the contested land between two homelands, the region kind this
map is built around. The map is planned in the units the rules use, then drawn. The plan is
`crates/ffh-core/src/mapscript/marches/layout.rs` (pure, no `Game`, integer math, the map RNG);
the map script that carries it into the game is `crates/ffh-core/src/mapscript/marches.rs`
(`MarchesMapScript`). The map wraps east–west, not north–south ("The ocean wraps east–west",
below). Plot `(x, y)` is index `y * w + x`, `y = 0` the south (hot) row.

### Regions

Every land plot, and the planned water, belongs to a region (`layout::Kind`):

| Kind | What it is |
|---|---|
| `Homeland` | One per civilization: its start and first cities. |
| `March` | Contested land between two neighbouring homelands. |
| `Wilds` | Unclaimed land: later expansion. |
| `Basin` | A planned sea: a bay between two homelands, an inner sea or a channel. |
| `FarShore` | An island nobody starts on, placed at a ship range. |
| `Islet` | A 2-4 plot island, a stepping stone toward a far shore. |

Open ocean has no region (`NO_REGION`).

### The rules it reads

`MarchesMapScript::generate_plot_types` fills `layout::Params` from the data:

| Rule constant | Value | What it sets |
|---|---|---|
| (none: fixed in `layout::Params::new`) | 8 | `march_reach`: the widest gap (plots) between two homelands that makes a hot frontier. A march whose gap is within it is **hot** (`Region::hot`: the land can be fought across at once); a wider one is **wide** (it must be settled first). Until 2026-11-29 it was `SUPPLY_LINE_BUDGET / SUPPLY_COST_LAND` (24 / 3, `supply_reach`: how far an army was supplied past a border in open country); supply lines are removed (docs/SUPPLY.md) and the value kept, so the maps are the same. |
| `SEA_RANGE` and each tech's `sea_range_change` | 8, then +4, +4 | `sea_ranges` = `[8, 12, 16]`: the range tiers far shores are placed at (tier 0 reachable at start, tier 1 and 2 with the range techs). |
| `SEA_TARGET_PLOTS` | 40 | `sea_target`: plots of a named sea; basin budgets. |
| `SEA_MIN_PLOTS` | 6 | `sea_min`: the smallest water body that is a sea of its own. |
| `FAR_SHORE_MIN_PLOTS` | 8 | `far_shore_min`: the smallest island with no start that counts as a far shore. |
| `MIN_WATER_SIZE_FOR_OCEAN` | 10 | `ocean_min`: the smallest water body that counts as ocean for ports and coastal homelands. |

Sea level (low, medium, high: -1, 0, 1) and climate (Temperate, Tropical, Arid, Rocky, Cold) come
from the setup. Each civilization's `home_biome` and `home_coast` become a `HomePref`.

### Stages

`layout::generate` runs `attempt` until the floors hold, at most `MAX_ATTEMPTS` (30) times, and
else keeps the attempt with the fewest violations; the RNG runs on between attempts. The stages,
in the order `attempt` runs them (`Gen::<stage>`):

1. **Sizes** (`sizes`). The zone is the map less 6 plots at each edge. Its area per civilization
   is the cell; a cell under 110 plots is crowded. The homeland budget `hb` (habitable plots) is
   45% of the cell (at least 10) when crowded, else 30% (36..90). The land target is 68%, 58% or
   48% of the zone (low, medium, high sea level). Sites go in an ellipse of the zone's proportions
   whose area is the land target at 80% fill.
2. **Theme** (`choose_theme`, `pre_basins`). Heartland (weight 30); InnerSea (25, 3+ civs): 2-3
   basins around the middle; Spine (20, 4+ civs): a line across the map, ridges where it crosses
   a border; TwinLands (25, 4+ civs): a channel of basins along the line, half the civilizations
   on each side.
3. **Sites and the neighbour graph** (`homeland_sites`, `edges_and_sites`, `wilds_sites`).
   Homeland sites are spread by farthest-point sampling (best of 8 runs); while two are closer
   than `2 * radius(hb) + 1`, `hb` shrinks by 10% (up to 14 times). The Gabriel graph of the sites
   says who is next to whom. An edge's gap is the distance less two homeland radii: 2 or less is
   **touching** (a shared ridge); otherwise a land edge. Some land edges become sea edges: n/4,
   n/2 or 3n/4 of them by sea level (InnerSea n/4 fewer), wide central gaps first, never
   disconnecting the land graph or leaving a homeland with fewer than 2 land edges (1 when it has
   fewer than 3 edges). A land edge gets a March at its midpoint (budget `6 * gap`, 14..60;
   `hot` when `gap <= march_reach`); a sea edge a Basin (budget `7 * gap`, 3/4 to 2 times
   `SEA_TARGET_PLOTS`). Wilds fill the rest up to the land target, each where the clearance from
   every region is largest (at least 5; budget `2 * clearance²`, 20..70).
4. **Growth** (`make_noise`, `grow`, `cleanup`). Regions grow from their sites over a noise cost
   (40..359 a plot) until they reach their budgets, at a speed proportional to the square root of
   the budget, homelands 5/4 faster, so that a crowded map squeezes marches and wilds rather than
   homelands. Land keeps 2 plots from the map edge. Cleanup closes channels narrower than 2 plots
   (the plots go to a March or Wilds), caps a March at max(90, 3/2 of its budget), and makes
   every land region 4-connected. What a full March would take beyond its cap goes to a Wilds,
   never to a homeland. Unclaimed plots connected to the map edge are open ocean; an enclosed
   pocket joins the planned sea around it, or, among land, a neighbouring region (12 plots or
   fewer, a Wilds first) or a new Wilds.
5. **Far shores and islets** (`far_shores`, `coastal`). F = (n + 1) / 2 clamped to 2..6 (1 for
   one civilization); the count is drawn from F - 1 ..= F + 1, at least what floor F4 needs. Their
   land is a tenth of the main land: with three or more, split by random weights so that the
   largest is at least twice the smallest (each `FAR_SHORE_MIN_PLOTS + 4` .. 60 plots); with
   fewer, evenly (`FAR_SHORE_MIN_PLOTS + 4` .. 40). Their tiers cycle 1, 0, 2 over the sea ranges (the last one at tier 1 or beyond if none is yet); a
   site is 5+ plots from the north and south edges and 3+ from land, and the island keeps 2 plots
   of water from other land and 3 from the north and south edges, its bounding box at most 5 : 2.
   Sites and islands keep off the two seam columns (`1 <= x <= w - 2`); ranges, clearances from
   land and the distance between far shores are measured across the seam. An island under
   `FAR_SHORE_MIN_PLOTS + 2` plots is dropped. When no far shore lies past the first range, only
   the ones the floor needs are kept. A tier-2 far shore (a tier-1 one at 40%) gets an islet
   (2-4 plots) halfway along the shortest water path back to a homeland coast (across the seam
   when that is shorter). A land region is
   coastal when 4+ of its plots touch water of `MIN_WATER_SIZE_FOR_OCEAN`+ plots.
6. **Borders** (`borders`). Each region draws a frontier character: Homeland walled 25%, open
   47%, mixed 28%; March open 75%, mixed 25%; Wilds walled 25%, open 42%, mixed 33%. A border is a
   ridge between two homelands, across the Spine line, or when either side asks for one (walled
   always, mixed half the time); else open, and an open border of 4+ plot pairs is a river border
   1 time in 4. A pass is 1 plot (25%), 2 (50%) or 3 (25%) wide; a walled region keeps at most two
   passes, 4 pass plots in all, and its other ridges are closed; a Spine ridge between two
   non-walled regions is closed half the time. Closed ridges that would cut a landmass in two
   reopen with a 1-plot pass, longest first. The ridge's peaks go on the lower-ranked side
   (Homeland > March > Wilds; on equal rank the side with more spare land), unless that side
   would lose more than 45% of its habitable plots. A pass opens onto habitable plots of both
   regions.
7. **Climate and civilizations** (`climate`, `match_civs`). Latitude runs 0..100 over the main
   continent's rows (Tropical -15, Cold +20). Moisture is noise, +15 within 2 plots of water, -20
   in a peak's rain shadow (a peak 1-3 plots west), -20 Arid. A region's natural biome: Snow at
   latitude 90+, Tundra 76+, Jungle at 25 or less if wet (moisture 60+), Desert at 38 or less if
   dry (45 or less), else Woodland if wet, Plains if dry, Grassland; below 76, 1 in 10 is Highland
   (1 in 5 Rocky) and 1 in 15 wet ones Marsh. **A homeland is Grassland, Plains, Woodland or
   Highland** (1 in 8 Highland, else by moisture) **unless its civilization prefers otherwise.**
   Civilizations are matched to homelands by pairwise swaps that lower the total cost (0 for the
   homeland's natural biome being the wanted one, 10 a near one, 20 Plains/Desert or Highland, 40
   else; a Snow, Tundra, Desert or Jungle wish also pays for the wrong latitude; a coast wish on
   an inland homeland 30); then each civilization that wants coast gets a coastal homeland while
   there are enough. A civilization's `home_biome` becomes its homeland's biome.
8. **Capitals and city sites** (`capitals_sites`). The capital is the habitable non-pass plot
   with the best score: own habitable plots in its fat cross × 10, ocean plots × 5, less 5 × the
   distance to the homeland's middle, +90 on the coast for a coast civilization (+30 for the
   others); plots within 2 of foreign land are tried last. In a coastal homeland the capital is
   on the coast for a coast civilization and for 45% of the others (`CAPITAL_COAST_PCT`), with 9+
   own plots in its fat cross. Other sites, 4+ plots from every site: a homeland
   (habitable - 21) / 22 of them (0..3), a March 1 with 14+ habitable plots, a Wilds or far shore
   (habitable + 15) / 30 (at least 1 with 12+). Sites are kept clear of peaks and resources.
   Before the other sites, the capitals even out the civilizations' room (`balance_room`; floor
   F7): a civilization's room is the passable land plots whose nearest capital over land is its
   own, at most 10 steps away (ties to the lower civilization). While the largest room is above
   1.8 times the smallest, the poorest or the richest civilization's capital moves to the plot of
   its homeland, under the same capital rules, that brings the spread down most; leaving the
   coast costs.
9. **Relief** (`relief`, `repair_reach`). Ridges are already peaks. Wilds and Highland regions get
   scattered peaks (4% of interior flat plots, none within 2 of a capital). Hills: 45% of flat
   plots next to a peak, 20% at 2, then the highest-noise 10% of each region's remaining flats
   (35% Highland; 15% and 45% Rocky). Every habitable plot of a landmass stays reachable over
   habitable land: blocking peaks become hills.
10. **Drainage and rivers** (`rivers`). Rivers run on plot corners. Each corner drains to the sea
    by the cheapest path: an edge costs 10..70 (10 plus noise below `RIVER_NOISE`, 61), ×4 beside a
    peak, blocked between two peaks, 1/3 along a river border; so rivers leave a ridge through its
    passes. Rivers meander: an edge that continues the straight run below it costs 6 more per edge
    of that run (`RIVER_STRAIGHT_COST`), and a run past 6 edges (`RIVER_MAX_RUN`) is taken only
    where nothing else drains. River mouths are wet corners at random, 6+ apart, entered at cost 0;
    any other wet corner costs `MOUTH_ENTRY_COST` (320, about 8 edges of average cost), so the land
    drains through few mouths in large basins. Flow is summed
    downstream from moisture; a river is drawn where the flow is in the top 7% of the land plot
    count (at least 8), along every river border, and on one edge of every capital; downstream of
    a river is river. A last pass cuts any straight run past `RIVER_RUN_LIMIT` (7) edges, with
    everything upstream of the cut. Every river ends in water (floor F6).
11. **Ground and cover** (`ground_cover`). Each plot takes its region's biome, mixed at borders
    (35% within 1 plot, 15% within 2). Ground by biome and moisture (Grassland 25% Plains,
    Woodland 40% Plains, Jungle 12% Marsh, ...); a homeland's harsh biome is softened (Desert and
    Tundra homelands: 15% Grass, 35% Plains). Forest on 55% of Woodland, 30% Tundra, 22%
    Grassland, 20% Highland, 14% Plains; Jungle on 40% (homeland) or 55% of Jungle. Desert flats
    by a river get flood plains, 15% of the rest scrub, 3% oases. In a capital's fat cross at most
    a third of the land is barren (desert without flood plains or oasis, or snow).
12. **Seas** (`make_seas`). Each basin is split into round(plots / `SEA_TARGET_PLOTS`) seas (at
    least 1); the remaining water, per 8-connected component (x wrapping), likewise, the
    farthest-point split measured across the seam; a component under `SEA_MIN_PLOTS` joins a
    neighbouring sea. A water body that touches neither the north nor the south edge and holds one
    sea is a lake.
13. **Floors** (`floors`, `Report`). Hard floors, one violation line each:
    F1 the smallest homeland has 85%+ of `hb` habitable plots and the largest at most 135% of the
    smallest; F2 every homeland has a capital, and each capital reaches another over land within
    30 steps (TwinLands: on its side); F3 60%+ of homelands coastal, and every coast civilization
    on the coast when there are enough; F4 at least `far_need` far shores (2; 1 with two
    civilizations; 0 on a Duel-sized map with more than 4), none out of the last range, one past
    the first range when there are 2+; F5 a capital's fat cross holds 9+ own habitable plots on
    the coast, 12+ inland; F6 every river ends in water, no far shore or islet touches other land
    (8-adjacent, across the seam too), TwinLands' two sides do not touch; F7 (2+ civilizations)
    the largest room (stage 8) at most twice the smallest. `Report` also measures (soft): the edges
    by type, far-shore tiers, boxes and distance from the north or south edge (`far_edge`),
    islets, seas, lakes, land, peaks, river edges, each homeland's habitable plots, each
    civilization's room (`room`), the cut between each capital and its nearest neighbour (plots whose loss parts them,
    capped at 16) and the share of homelands with a cut of 3 or fewer (`choke_pct`).

### The ocean wraps east–west

The script reports `wrap_x` true and `wrap_y` false; there is no option. What wraps is the ocean:
column 0 and column `w - 1` are neighbours for every pass of the layout that walks or measures
water. The land does not cross the seam:

- The main continent is unchanged: it keeps 2 plots from all four edges, so the two seam columns
  are always water. The stages that build it (sites, growth, borders, relief, rivers, biomes,
  capitals) walk the grid without wrapping, and floors F1-F3, F5 and F7 read it as before.
- Far shores and islets may come up to the seam but not across it: their plots keep to
  `1 <= x <= w - 2`, and keep their distance from the north and south edges (site 5, plots 3).
  North and south are real edges.
- Wrap-aware in x: the range field from the homelands' coasts (far-shore sites, each far shore's
  and islet's `tier`, the report), the far shores' clearance from land and from each other, the
  islets' water path, the seas' components and their split, the lake rule (a body touching
  neither the north nor the south edge), floor F6's separation check, and the spacing of city
  sites (4+ steps). In the script, steps between plots (`cheb`: lairs, huts, mana, sites) and the
  neighbourhoods of the unique features (Aifon Isle within 2 of a far shore, the Maelstrom 2 from
  land) are measured across the seam; the engine's `plot_xy` and `plot_city` already wrap.

Why: the sea rules range ships from ports (8 steps, 12 and 16 with the range techs), and on a map
that does not wrap each stretch of the outer ocean faces one coast. With the land and the starts
left as they were and only the engine's wrap flag switched on (40 Standard maps, 7
civilizations), the civilizations whose home coast reaches a far shore within 16 sea steps rose
from 2.1 to 3.2 per far shore on average.

A consequence in the rules: the circumnavigation bonus (`circumnavigation_available`,
`game/turn.rs`: the first team to see all the way round gets a free sea move) needs a wrapping map
with at most two thirds land, so it can be won on this map type.

### The Shelf

The north edge (`layout::shelf`, placed by `generate_seas` with `Game::plot_freeze_sea_ice` before the
seas are named). It takes no random number: the same layout always gets the same ice.

- The whole top row is Sea Ice, across the seam too: a road for land units.
- Up to two **landfalls** join it to the main continent, each a bridge of ice 3 plots wide. Of the
  pairs at least a sixth of the map's width apart, it takes one far apart and short. The search
  starts with coasts within 8 rows of the edge and off the rivers' mouths, then allows the mouths,
  then coasts within a quarter and a third of the map's height; failing a pair it takes one, or none.
- A landfall touches no island and no peak, and stays more than 2 plots from a planned city site and
  4 from a capital. A set of landfalls is taken only if no planned port loses the ocean and no far
  shore is cut off from it (`fits`).
- Over 40 layouts (four sizes, 10 seeds): 27 with two landfalls, 12 with one, 1 with none
  (test `the_shelf_rings_the_north_and_shuts_nobody_in`).
- In the continent's top 4 rows (`NORTH_ROWS`) ground outside the homelands is Tundra, partly Snow in
  the last two, without jungle.

The south edge has no generation of its own: row 0 is always water here, and so all of it is the Rim
(docs/NAVAL.md, 3.6).

### Map sizes

`layout::dims`, in plots (wrapping east–west), against the other map types at medium sea level:

| World size | Marches | Fractal | Erebus |
|---|---|---|---|
| Duel | 40 × 28 | 40 × 24 | 32 × 32 |
| Tiny | 48 × 32 | 52 × 32 | 36 × 36 |
| Small | 56 × 40 | 64 × 40 | 40 × 40 |
| Standard | 68 × 44 | 84 × 52 | 52 × 52 |
| Large | 80 × 52 | 104 × 64 | 60 × 60 |
| Huge | 96 × 60 | 128 × 80 | 88 × 88 |

Marches sizes do not change with sea level (Erebus's do; Erebus Terra adds the New World's width).

### The script

`MarchesMapScript` keeps the plan (`Plan`: the layout's `World`, the civilization players in
layout order, the planned sites) for the hooks of one generation. A loaded game restores the
script by name with no plan; every hook then falls back to the engine's default.

| Hook | What it does |
|---|---|
| `get_grid_size`, `get_wrap_x/y`, `get_top/bottom_latitude` | `dims` of the world size; `wrap_x` true, `wrap_y` false; latitudes 85 to 5. |
| `generate_plot_types` | Builds `Params` from the rules and the civilizations, runs `layout::generate`, keeps the plan; ocean, flat, hills and peaks as planned. |
| `generate_terrain_types` | Ground as planned (Grass, Plains, Desert, Tundra, Snow, Marsh); the engine's water. |
| `add_rivers` | The planned river edges. |
| `add_lakes` | None (no unplanned water). |
| `add_features` | Forest, jungle, scrub, flood plains and oases as planned, where the plot can have them. |
| `add_bonuses`, `can_place_bonus_at` | The resource pass (below). `is_bonus_ignore_latitude`: true. |
| `after_generation` | No lair, goody hut or unique feature on a planned site, no lair or hut next to a capital. |
| `can_place_goody_at` | No goody hut on a planned site or within 3 steps of a planned capital. |
| `generate_seas` | The Shelf's ice (above), then the planned seas, cut and named with `Game::map_cut_seas_named(&[(plots, lake)])` as the default cut names them (docs/NAVAL.md, 4.1). |
| `assign_starting_plots` | Each civilization on the best city site near its planned capital (below). |
| `after_starting_resources` | Stray far-shore resources replaced, mana spheres fixed, the starts evened out (below). |
| `normalize_starting_plot_locations`, `normalize_add_river`, `normalize_remove_peaks`, `normalize_add_lakes`, `normalize_remove_bad_terrain` | Skipped: starts are matched on purpose, peaks are ridges, a harsh homeland is meant. The feature, food, terrain and extras normalizers still run. |
| `unique_improvement_plots` | The plots a unique feature should rather go on (below); when none of them is valid, any valid plot (a feature is never lost to the preference). |

**Resources** (`place_bonuses`):

1. The engine's per-type pass (`mapgen_add_unique_bonus_type` / `mapgen_add_non_unique_bonus_type`,
   by `placement_order`), raw mana left out, with a veto (`can_place_bonus_at`): nothing on a
   planned site; far-shore resources (`far_shore`) only on far shores and islets; iron and mithril
   never in a homeland.
2. Raw mana by plan: one in each homeland 2-4 plots from the capital, one in each March within 2
   of its first site, and `habitable / 35` in each Wilds (1 from 14 habitable plots), none within
   2 of another.
3. Homeland floors: every site's fat cross holds a food resource (2 for a capital); each homeland
   has copper or horse (2+ plots from the capital) and a luxury. Added resources are the type
   with the fewest copies on the map that the plot can hold.
4. Balance: against the median homeland total (mana left out), a homeland more than 3 above it
   loses resources (outside the fat crosses first, never below a floor); one more than 2 below
   it gains food resources (in its sites' fat crosses first).
5. A prize in every March with a site: iron, mithril or reagents (fewest copies first), in the
   site's fat cross if one fits, when the March has no strategic resource (`BONUSCLASS_RUSH`).

`bonus_report()` returns the homeland counts after each step (for tools).

**Unique features** (`unique_improvement_plots`): the Guardian on a peak next to a pass; the
Maelstrom in a basin away from land; Aifon Isle within 2 of a far shore or islet; Letum Frigus and
the Ring of Carcer in a Snow or Tundra region, the Mirror of Heaven in a Desert one (not a
homeland when another fits); every other one in a March, Wilds or far shore, 4+ plots from every
capital.

**The measure.** Starts are judged by the city-site value,
`player_ai_found_value(p, x, y, -1, false, &[])` (`starting_loc` false: what the AI thinks of
settling the plot). The start-location value (`starting_loc` true) is not used: with every start
placed, a start's own `min_original_start_dist` is 0, the value is divided by
`1 + 2 * max_step_distance` (137 on Standard) and scaled by the distance to the other starts, so
it measures distance between starts more than land. The city-site value counts resources through
the civilization's team: a resource whose `tech_reveal` the team lacks scores nothing, and on an
unowned plot the cached yields leave resources out.

**Starts** (`assign_starting_plots`): each civilization is first put on the capital planned for its
homeland (when that plot is taken or not habitable, the nearest free habitable plot of its
homeland; a player the plan has no homeland for, none in a generated game, uses the engine's
search). Then, in civilization order, it moves to the best candidate: the planned capital and the
habitable plots of its homeland within 2 steps of it that keep what the plan gave the capital (on a
river when the capital is, `plot_is_river`; coastal when the capital is,
`plot_is_coastal_land(q, MIN_WATER_SIZE_FOR_OCEAN)`) and where it can found
(`player_can_found`). A `home_coast` civilization takes only coastal candidates when there is one.
The highest city-site value wins; ties go to the plot nearer the planned capital, then the lower
plot index. The chosen plot loses its improvement, and lairs and goody huts within 3 steps of it
are cleared (unique features stay).

**Lairs and huts.** The goody-hut pass (`mapgen_add_goodies`) asks `can_place_goody_at`, which
refuses planned sites and plots within 3 steps of a planned capital. The lair pass
(`mapgen_add_improvements`) does not ask it, and the starts are not known when it runs: its lairs
within 3 steps of a start are cleared by `assign_starting_plots`. The start dens ("Start dens",
below: one near every start, on every map type) are placed after the script's hooks and stay.

**After the starts** (`after_starting_resources`, after the engine's normalizers, the far-shore pass
and `mapgen_type_mana_nodes`), in this order:

1. Stray far-shore resources. `normalize_add_extras` adds resources up to 3 steps from a start
   (`NUM_CITY_PLOTS` is 37) and silk has `normalize` set; its second pass uses `plot_can_have_bonus`
   and does not ask `can_place_bonus_at`. The far-shore pass keeps those in a start's fat cross and
   moves the rest to a far shore, but leaves one where no far-shore plot can hold it. Such a
   resource (on a starting landmass, outside every start's fat cross) is replaced by the luxury
   with the fewest copies the plot can hold, of the types the normalizer uses (`normalize`, not
   `far_shore`), else removed.
2. Mana spheres. The engine types the planned raw mana at random; a sphere the civilization's AI
   dislikes (Entropy for a good civilization) sent a start's site value to 1 (the function returns
   1 for a value at or below 0). A node in a start's fat cross whose sphere gives a lower value
   than no node there takes, among the spheres that do not, the one with the fewest copies on the
   map.
3. The equalizer (`equalize_starts`). Let `m` be the median city-site value of the starts, leaving
   out the civilizations on another scale: `Player::sprawling` (the Kuriotates, whose value counts
   37 plots) and any above 4x the lower median. The floor is `m * 80 / 100`. Every other start
   below it gets, up to 12 times, the one change on its fat cross (the 21 plots, the start left
   out) that raises its value most, each tried, measured and undone:
   - a food resource on a plot with no resource and no improvement: `placement_order >= 0`, food
     `yield_change` above 0, not `far_shore`, its `tech_reveal` known to the team,
     `plot_can_have_bonus(.., true)`; the type with the fewest copies;
   - a mana node changed to another sphere (fewest copies first on ties);
   - Desert (not under flood plains or an oasis), Snow or Tundra to Plains, where the plot has no
     resource and its feature can stay;
   - Plains to Grass (flat or hills), where the plot has no resource and its feature can stay;
   - Forest on a flat Grass, Plains or Tundra plot with no feature and no resource;
   - Flat to Hills on a plot with no resource and no flatlands feature, at most 3 per start.

   It stops at the floor (`StartStop::Floor`), when no change raises the value (`NoGain`), or
   after 12 changes (`Steps`); civilizations on another scale are `Skipped`.

**Reports** (for tools and tests): `MarchesMapScript::bonus_report()` (`BonusReport`: each
homeland's resources by kind after the engine's pass, the floors and the balance) and
`start_report()` (`StartReport`: per civilization the planned capital, the chosen start, the
values before and after the equalizer, the other-scale flag, the changes and why it stopped; the
median and the floor; the far-shore resources replaced).

### The civilizations' home data

`data/json/civilizations.jsonc`: `home_biome` (`GRASSLAND`, `PLAINS`, `WOODLAND`, `JUNGLE`,
`DESERT`, `TUNDRA`, `SNOW`, `HIGHLAND`, `MARSH`; absent: no preference) and `home_coast` (the
homeland on the sea), read into `CivilizationInfo::home_biome` / `home_coast`. This game's data,
not FFH2's.

| Civilization | `home_biome` | `home_coast` |
|---|---|---|
| Calabim, Kuriotates | `GRASSLAND` | |
| Hippus | `PLAINS` | |
| Ljosalfar, Svartalfar | `WOODLAND` | |
| Khazad, Luchuirp | `HIGHLAND` | |
| Malakim | `DESERT` | |
| Doviello | `TUNDRA` | |
| Illians | `SNOW` | |
| Lanun | | yes |
| Amurites, Balseraphs, Bannor, Clan of Embers, Elohim, Grigori, Sheaim, Sidar | | |

### Tools

- `ffh map-probe --map Marches [--seed N --size WORLDSIZE_X --civs N]`: the map's structure
  measures as one JSON line (`crates/ffh-cli/src/mapprobe.rs`): per civilization its land
  neighbours, the cut to the nearest one, its own land and its reach by sea; the named seas and
  the far shores (`"far"`: the plots of each land area with no start and 8+ plots), and per far
  shore, in the same order, how many civilizations' home coasts reach its shore water (the water
  of 20+ plot bodies next to it) within 8 and within 16 steps by sea (`"far_reach":[[n8,n16],..]`).
  It runs on any map type.
- `--map NAME` on `ffh autoplay|bench|stats|save|far-shores|map-probe` (any name
  `mapscript::map_script_named` accepts; Fractal by default; `ffh save` + `ffh resume` keep it),
  on `ffh-play serve|agent` (sets the new game's `map_script`) and on `tools/r3d-huge.mjs`;
  `ai_metrics.py --map`.
- `MARCHES_SIZE=3 MARCHES_SEED=1 [MARCHES_CIVS=n] cargo test --release -p ffh-core marches_dump --
  --ignored --nocapture`: one layout as ASCII (`World::ascii`), with its attempt count.
- `node tools/marches-shots.mjs --bin FFH_PLAY --out DIR [--seed N] [--world WORLDSIZE_X]
  [--opponents N]`: the new-game selector with its help, the HD-2D map revealed (overview, the
  human's homeland, the Sea layer).
- Tests: `crates/ffh-core/tests/marches.rs` (the plan on generated maps, repeatability, forced
  civilizations' homes, save and load, turns), `crates/ffh-play/tests/marches.rs` (the selection,
  sizes, starts, save and load, an observed game).

### Measures

`ffh map-probe`, 40 seeds each (1-40), Standard size, 7 civilizations, default settings; measured
on the generated map before the first turn (2026-11-29, with the start dens placed; Marches
wrapping east–west).

| | Fractal | Erebus | Marches |
|---|---|---|---|
| Map (plots) | 84x52 | 52x52 | 68x44 |
| Land plots (median); water share | 891; 76% | 1947; 28% | 1290; 58% |
| Peaks, share of land | 1% | 34% | 7% |
| Civilizations with no land path to another start | 12% | 9% | 0% |
| Nearest start over land, steps (median) | 12 | 15 | 14.5 |
| Own land within 10 steps: best civilization / worst, median map | 3.0 | 2.7 | 1.8 |
| Maps where that ratio is at most 2 | 12% | 18% | 88% |
| Nearest land neighbours parted by closing 3 plots or fewer | 12% | 80% | 40% |
| ... by closing 1 plot | 3% | 37% | 8% |
| Starts with no sea within 8 land steps | 0% | 30% | 1% |
| Starts with a rival's home coast within 8 steps by sea | 96% | 60% | 96% |
| Maps with no far shore | 25% | 45% | 0% |
| Far shores a map (median); their plots (10th / median / 90th percentile) | 1; 9 / 27 / 62 | 1; 45 / 80 / 138 | 4; 12 / 19 / 40 |
| Nearest far shore from a home coast: within 8 / 9-12 / 13-16 / farther or none | 30 / 17 / 14 / 39% | 32 / 5 / 7 / 56% | 57 / 23 / 6 / 14% |
| Civilizations whose home coast reaches a far shore within 8 / 16 sea steps (mean per far shore) | 1.2 / 3.1 | 2.0 / 3.0 | 1.3 / 3.3 |
| Named seas a map (median) | 87 | 19 | 43 |
| Seas touching two civilizations' home coasts; touching none | 8%; 64% | 15%; 38% | 14%; 39% |
| Starts on a river / on the coast / on hills | 61 / 52 / 30% | 64 / 24 / 42% | 100 / 48 / 18% |
| City-site value of the start (median; the Kuriotates left out) | 9304 | 8541 | 10630 |
| Worst start / the map's median start, median map | 0.52 | 0.49 | 0.77 |
| Maps where that is under 0.65 | 29 | 34 | 10 |
| Maps passing four floors together | 3 | 1 | 33 |

Words: *own land* is the passable land nearer to this start over land than to any other; a *home
coast* is the water of 20+ plots next to own land within 8 land steps of the start; the *four
floors* are: every civilization has another start within 24 land steps, at least 60 plots of own
land within 10 steps, the best / worst ratio of that at most 2, and the map has a far shore. The
nearest-far-shore row counts the maps that have one. A median of an even count is the mean of the two
middle values (land plots rounded down); "a map" medians and the worst-start ratio take the upper
middle value. A civilization *reaches* a far shore when its home coast is within that many steps
by sea of the far shore's shore water (the water of 20+ plots next to it): probe field
`far_reach`.

What the numbers say:

- The wrap moved the far shores toward the seam (58 of 116 at Standard over seeds 1-30 have a plot
  within 3 columns of it; none could before) and nearer the homelands across it: the
  civilizations reaching a far shore within 16 sea steps are 3.3 per far shore, against 2.1 before
  the wrap (the experiment above) and 3.1 on Fractal. Main-continent rows moved too, with no rule of
  theirs changed: the far-shore stage draws the map RNG differently, and every later stage draws
  on from there.
- Room is the layout's floor F7 (at most 2 between the planned capitals). The start then moves up
  to 2 steps to a better site, which is why 5 maps of 40 end above 2 (90th percentile 2.2).
- The worst start's aim was 0.80 of the map's median; it is 0.77 at Standard (0.83-0.95 on Duel to
  Small, 0.70-0.75 on Large and Huge; 10 maps each). The starts the equalizer cannot lift are
  ringed by coast and ocean: it adds only food a civilization can see, and a start keeps its
  coast.
- Shared seas are no better than Erebus's. Only the planned Basins are seas by plan; the open
  ocean is cut by distance, as on every map; the seas by the seam run across it.
- Far shores of the third range (13-16) are rare below Large: open ocean that far from every
  homeland coast, 5 plots from the north and south edges and 3 from land, is not there on the
  smaller maps, and with the wrap the ocean by the seam is near the homelands on both sides of it
  (1 tier-2 far shore at Standard over seeds 1-30, 11 on Large, 32 on Huge).
- Per civilization the median start value is 9 600 to 12 700 (the Kuriotates, whose value counts
  37 plots, about 43 000).

Not measured: how games go. Whether a start's numbers predict its score (the test of fairness
this generator was designed for) needs many AI games with one leader in every slot.

## Erebus

`crates/ffh-core/src/mapscript/erebus.rs` adapts **Rich Marinaccio (cephalo)'s Creation/Erebus**
script from the original FFH2 map family. The reference is Creation 1.08 (1.07's geography plus
lfgr's 2019 assertion fixes), [PrivateMaps/Erebus.py](https://github.com/akachi10/FFH2-game-files/blob/master/PrivateMaps/Erebus.py),
Git blob `1b66edd67b621e3c5c7b6c5cceb5f7d1d09446b4`. Original copyright: 2007 Rich Marinaccio;
assertion fixes: lfgr. This is the original valley-based Erebus, distinct from ErebusContinent
and WorldOfErebus.

The geographical algorithm follows the reference's stages:

1. Grow separated seeds into irregular regions on the grid of river intersections. Intersections
   claim their four neighboring plots, leaving unclaimed mountain barriers.
2. Choose a central sea region and grow a connected collection of sea basins. Absorb unclaimed
   spaces adjoining water so narrow unassigned walls do not divide the sea.
3. Find river gates between regions and attach land regions downstream to water in an acyclic
   graph. Region elevation increases upstream. Within each valley, build intersection heights
   outward from its gate and route tributaries downhill.
4. Accumulate rainfall into rivers. Distance from the wettest outlet controls regional moisture;
   drainage lowers local altitude and adds moisture beside rivers.
5. Form mountain rims between valleys, with more hills/peaks at higher elevations and traversable
   river outlets. Unreachable pockets become mountains. Land at the map boundary is mountainous.
6. Assign deserts/plains/grassland by moisture, tundra/snow by altitude, then forests, jungles,
   marshes, scrub, flood plains and oases. Climate settings adjust these thresholds.

A **Rocky** climate multiplies stage 5's odds of a hill and of a peak inside a valley by 1.4 each:
its `hill_range` (7) and `peak_percent` (35) against Temperate's (5 and 25), `Relief` in
`mapscript/erebus.rs`. The rims, passes and random draws are the same. Fractal reads the same two
numbers (`FractalWorldParams::for_climate`): each of its two hill bands widens from 5 to 7 percent
either side, and 16% of the hills are peaks instead of 12%. The other climates share Temperate's
numbers, so their plot types are the same.

The map does not wrap in either direction. Medium-sea-level dimensions in plots are 32², 36²,
40², 52², 60² and 88² for Duel through Huge. As in the reference, sea level changes both sea-region
frequency and map dimensions, keeping more room for playable land when seas are larger.

### Native adaptations

This is a native adaptation, not a seed-identical execution of the Python script. It uses the
engine's deterministic map RNG instead of Python's separate random generator. Region growth is
bounded; drainage accumulation uses a topological pass rather than repeatedly walking complete
tributaries. Gates use intersections with an interior neighbor in both regions. River passes
remain traversable even for short, dry tributaries. Geography is generated once per new map and
held on that game's script instance for the terrain, river and feature hooks.

Resources, starting positions, watchtowers and unique improvements use the port's existing
placement systems. The Python script's civilization-specific starting-region preferences and
landmark relocation are not ported. Its additional-lake/river and climate-flattening normalization
steps remain disabled; existing food normalization is retained. No Python runtime is needed,
including in the browser's WebAssembly engine.

## Start dens

This game's (the owner's decision, 2026-11-29; not in FFH2). Every player starts with an animal
den a few plots from its starting plot, held by a small pack that stays put and worth gold to
whoever clears it: something for the starting squads to fight in the first turns.
(`Game::place_start_dens`, `crates/ffh-core/src/game/start_dens.rs`; tests in
`crates/ffh-core/tests/start_dens.rs`.)

- **When.** In `set_initial_items`, once the starting plots are final (after
  `normalize_starting_plots`, the far shores, the mana nodes, the script hook and the Barbarian
  World cities) and before the free units. None under No Barbarians or No Lairs.
- **Where.** For every alive non-barbarian player with a starting plot, in player order: the land
  plots of the start's area, flat or hills (no peak, nothing impassable), at plot distance 3 or 4
  from the start (`plot_distance`), with no improvement, resource, unit or city, at least 3 plots
  from every other player's start and no nearer to another start than to this one, and not next
  to (step distance 1) a den placed before it, and a short walk from the start: a shortest path of
  at least 3 steps (two steps is the corner of the capital's own land: a diagonal (2, 2) plot is at
  plot distance 3) and at most its plot distance + 2 steps over passable land plots of the area (8 directions; no water, peak
  or impassable plot; units, borders and improvements ignored; a breadth-first flood from the
  start out to 7 steps, once per player), so a den across a lake or a bay does not count. Ranked
  by that walk first (3 steps first), then plot distance (3 before 4), then flat without a feature, flat with one,
  hills; one draw of the game RNG ("Start den") among the equal best. With none at 3 or 4,
  distance 5 is tried; with none there, the player has no den.
- **Which.** A Bear Den on tundra or snow, else a Lion Den, set directly (the dens' terrain
  validity is for building them, not for this). The den's plot is revealed to its player's team:
  the den shows from turn 0, its pack only with vision.
- **The pack.** The den's `den_guards` (Lion Den: three Lions; Bear Den: a Bear and two Wolves),
  the first `start_den_guards` of them by the den player's handicap (Settler to Noble 2, Prince
  and above 3): barbarian units made as a lair's spawn is, with unit AI `UNITAI_CITY_DEFENSE`. Made one after another on one plot, they arrive
  in one loose squad (three Lions: the three front cells). In `ffh-ai` a barbarian garrison on a
  lair holds it and never leaves (docs/AI.md, "A turn"). Nothing in the rules moves them: barbarian
  animals cannot enter owned land, but borders that grow over the den do not bump units (except
  the borders of a team whose Great Wall makes its land a border obstacle to barbarians: then the
  pack is moved off and plays as any barbarian garrison), and no rule culls animals.
- **The den** is an ordinary lair besides: it spawns its animal (`UNITAI_ATTACK`, roaming) at the
  handicap's `lair_spawn_rate`, and a unit at war with the barbarians that enters it destroys it
  (`unit_set_xy`).
- **The reward.** An improvement's `clear_gold` (both dens 75; 40 until 2026-12-17) goes to the
  owner of the unit that destroys it by entering it, human or AI, with the log line
  `Lion Den cleared: +75 gold.` No RNG. The den's tooltip and help entry say it (`Clearing it: +75
  ¤`, from the data: `view/improvement_help.rs`).
- **A pack that loses a battle** on its den without dying is pushed back with the line's
  survivors (docs/ENGAGEMENTS.md, "Squads"): a survivor off the den plays as any barbarian
  garrison and does not walk back.
- **Where they fall** (seeds 1-6, standard map, 6 civs): all 36 players got a den, every one at
  plot distance 3 and a walk of 3 steps.
- **In AI games** (6 seeds, standard map, 6 civs, Noble, 100 turns; 2026-11-29, measured before
  the walk condition, when dens could stand across water): of 36 dens, 30
  stood at turn 25, 19 at turn 50 and 15 at turn 100 (the rest cleared by their own player or a
  neighbour, 40 gold each then); no capital was lost by turn 100; the packs of the dens still standing
  were all on them at turn 100.
- **Barbarian-trait leaders** are at peace with the barbarians and cannot attack their den until
  that peace ends (accepted).

Why packs of two or three (the battle lab, 400 battles each, one starting squad of five tier-1
soldiers attacking the den): a lone animal is no fight (five Warriors beat a lone Wolf every time
with no loss) and a neighbour's squad at parity is a fight the attacker loses. Two Lions fall every
time and cost the squad 0.07 to 0.24 units; three Lions fall 90-99% of the time and cost 0.17 to
0.62 units; a Bear with two Wolves 98-100% and about 0.6 units. Animals get nothing from
fortifying, forest or hills in these battles, so the den's ground hardly changes the fight.

## Strongholds

Barbarian cities that each hold one Wonder (docs/CARDS.md, section 1; the roster is
docs/STRONGHOLD_WONDERS.md), on every map type, since 2026-12-18. `Game::place_wonder_strongholds`
(`crates/ffh-core/src/deck/mod.rs`) founds them at the end of `set_initial_items`, after the start
dens and the players' units, with the game's RNG. A game with No Barbarians has none.

- **How many.** The civilizations plus 2, at least 3 and at most 12. A quarter of them (at least 1)
  are tier III; half of the rest, rounded down (at least 1), are tier II; the others are tier I. Six
  civilizations: 3 / 3 / 2. Each draws a different Wonder of its tier. When no plot is left the
  tier gets fewer.
- **Where.** Land that is not impassable, with no city, improvement, or mana, at least 8 / 9 / 11
  plots (tier I / II / III) from every starting plot and 6 from every city. With no such plot, the
  distance to a city falls to 4; the distance to a start never falls. Of the plots left, the best by
  the barbarians' city-site value, a random 0 to 199, and the tier's own preference: tier I about 8
  plots from the nearest start, tier II about 11, tier III the farther the better, up to 24.
- **What stands in it** (population, buildings, garrison, promotions by tier): docs/CARDS.md,
  section 1.

## Checks

Erebus geometry tests cover all normal map scales and multiple seeds: repeatability, valid
outflow gates, connected seas, nonwrapping boundaries, usable land and terminating river paths.
`crates/ffh-play/tests/erebus.rs` exercises setup validation and round trips, human/observed
selection, full game creation, starting plots, rivers, sea-level sizing, cold climate and saving
and loading; `crates/ffh-play/tests/marches.rs` does the same for Marches (sizes from `layout::dims`,
starts, save and load, an observed game).

## Erebus Terra

**Erebus Terra** is a separate option; ordinary Erebus and Fractal retain their generation.
It grows two independent Erebus-style regional continents with ocean drainage roots, removes
isolated offshore rock fragments and separates them with at least twelve empty ocean columns.
This leaves deep water between their coastal waters, without early coastal stepping stones.
Their east/west orientation is seeded. There is no wrapping.

The main continent uses the selected Erebus size. The map is widened to accommodate the New
World and ocean. The smaller continent targets one-third of the main continent's **habitable
land** (flat land and hills), rather than its mountain-inclusive footprint. Bounded candidate
search adjusts its size; rare small-world draws can reclaim mountain shoulders to keep enough
settleable land. All normal civilizations, including observer-game AI players, start on the
main continent. The New World has no civilization starts; standard barbarian, lair and unique
improvement rules still apply there.

Gems, Silk, Incense and Mithril are exclusive to the New World, with at least two accessible
copies of each. Normal placement skips those types; a generation-only pass after start
normalization, the existing far-shore pass and mana typing removes any copies introduced on the
main continent and guarantees overseas deposits. It uses legal terrain/features and creates a
small suitable biome patch when a resource otherwise has nowhere to grow. Food, copper, iron,
horses and reagents use normal placement. Existing far-shore rules also add overseas mana.
These are initial map-generation rules, not restrictions on later spells or discoveries.

The selected script is saved and restored without changing the binary save format. Geometry
checks cover the two land areas, relative usable size, ocean gap and repeatability. Full game
checks cover human/observer starts, resource exclusivity after normalization, biome validity,
climate/sea levels and save/load.
