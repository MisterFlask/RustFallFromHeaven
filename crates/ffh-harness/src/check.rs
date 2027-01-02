//! Cross-checks of the redundant bookkeeping the rules keep (C++ caches and counters that
//! must agree with the objects they count). A disagreement means a port bug: the C++ updates
//! all of them together.

use std::cell::{Cell, RefCell};

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::Idx;

/// A broken invariant, found by [`violations`] or by [`crate::history::History`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation {
    /// The invariant, a short name (`units`, `unique-civ`, ...).
    pub kind: &'static str,
    /// The game turn it was found on.
    pub turn: i32,
    /// The player it is about, when the check names one (the text names it too).
    pub player: Option<PlayerId>,
    pub detail: String,
}

/// Whether army `a` (alive) stands on city `c`'s tile, as its muster there asks. An army whose
/// units are all gone (killed outside a battle and outside its owner's turn) stands nowhere: its
/// owner's next army sync removes it and ends its muster (docs/ARMIES.md, "The army sync"), so
/// until then it passes.
fn musters_on(g: &Game, a: ArmyId, c: CityId) -> bool {
    g.army_units(a).is_empty() || g.army_plot(a) == Some(g.city_plot(c))
}

/// Panics with `invariant: ...` on the first disagreement.
pub fn check(g: &Game) {
    cross_check(g, &|_: &'static str, msg: String| panic!("invariant: {msg} (turn {})", g.game_turn()));
}

/// Every disagreement [`check`] would panic on, for a run that lists them all instead. After a
/// broken list (a dead city, unit or group still listed, slot arrays of different sizes) the
/// checks that index by those lists are left out.
pub fn violations(g: &Game) -> Vec<Violation> {
    let found = RefCell::new(Vec::new());
    cross_check(g, &|kind: &'static str, detail: String| found.borrow_mut().push(Violation { kind, turn: g.game_turn(), player: None, detail }));
    found.into_inner()
}

/// The checks. `report` is told the name and the text of each disagreement; it may panic.
fn cross_check(g: &Game, report: &dyn Fn(&'static str, String)) {
    // The section being checked, and whether a list the later sections index by is broken.
    let kind = Cell::new("slots");
    let broken = Cell::new(false);
    let fail = |msg: String| report(kind.get(), msg);
    let fail_list = |msg: String| {
        broken.set(true);
        report(kind.get(), msg);
    };

    // Slots (players added mid-game, `Game::add_player_slot`): one team slot, setup entry and
    // controller per player slot, and the per-slot arrays sized to them.
    let n = g.num_players();
    if g.num_teams() != n || g.setup.players.len() != n || g.controllers.len() != n {
        fail_list(format!("{n} player slots, {} teams, {} setups, {} controllers", g.num_teams(), g.setup.players.len(), g.controllers.len()));
    }
    for p in g.player_ids() {
        let pl = &g.players[p];
        if pl.alive && (pl.ai_attitude_extra.len() != n || pl.gold_per_turn_by_player.len() != n) {
            fail_list(format!("player {}'s per-player arrays are not sized to {n} slots", p.0));
        }
    }
    for t in g.team_ids() {
        let tm = &g.teams[t];
        if tm.at_war.len() != n || tm.has_met.len() != n {
            fail_list(format!("team {}'s per-team arrays are not sized to {n} slots", t.0));
        }
    }

    if broken.get() {
        return;
    }

    kind.set("raid-war");
    // The raid war (docs/RAIDS.md, section 13): its state is symmetric and implies a war; a
    // vassal and its master are in the same kind of war with every third team.
    for t in g.team_ids() {
        for o in g.team_ids() {
            let (a, b) = (g.teams[t].raid_war[o], g.teams[o].raid_war[t]);
            if a != b.other() || (t == o && a != ffh_core::raid_war::RaidSide::None) {
                fail(format!("raid war sides of teams {} and {} disagree: {a:?} / {b:?}", t.0, o.0));
            }
            if a != ffh_core::raid_war::RaidSide::None && !g.teams[t].at_war[o] {
                fail(format!("teams {} and {} are in a raid war but not at war", t.0, o.0));
            }
            if g.teams[t].raid_quiet[o] != g.teams[o].raid_quiet[t] {
                fail(format!("raid war quiet turns of teams {} and {} disagree", t.0, o.0));
            }
        }
    }
    kind.set("casus-belli");
    // Casus belli (ffh_core::casus_belli): a standing only in a war of conquest, a `Defending`
    // facing a declarer's standing (or another `Defending`), and no casus belli held in a war of
    // conquest.
    for t in g.team_ids() {
        for o in g.team_ids() {
            use ffh_core::casus_belli::WarStanding;
            let (a, b) = (g.teams[t].war_standing[o], g.teams[o].war_standing[t]);
            let full = g.team_war_kind(t, o) == ffh_core::raid_war::WarKind::War;
            if a != WarStanding::None && !full {
                fail(format!("team {} has standing {a:?} with team {} without a war of conquest", t.0, o.0));
            }
            if a == WarStanding::Defending && b == WarStanding::None {
                fail(format!("team {} is defending against team {}, which has no standing", t.0, o.0));
            }
            if full && g.teams[t].casus_belli[o].is_some() {
                fail(format!("team {} holds a casus belli against team {} in a war of conquest", t.0, o.0));
            }
        }
    }
    kind.set("vassals");
    for v in g.team_ids() {
        if !g.team_is_alive(v) {
            continue;
        }
        for m in g.team_ids() {
            if m == v || !g.teams[v].vassal[m] || !g.team_is_alive(m) {
                continue;
            }
            for o in g.team_ids() {
                if o == v || o == m || !g.team_is_alive(o) || g.team_is_barbarian(o) {
                    continue;
                }
                let (kv, km) = (g.team_war_kind(v, o), g.team_war_kind(m, o));
                // A war of either side with a third team reaches the other (vassals join their
                // master's wars); only the kind is checked here.
                let raid = |k| k == ffh_core::raid_war::WarKind::Raid;
                if (raid(kv) || raid(km)) && kv != km {
                    fail(format!("vassal {} is in {} with team {} and its master {} in {}", v.0, kv.name(), o.0, m.0, km.name()));
                }
                if !g.teams[o].vassal[m] && g.teams[v].open_borders[o] != g.teams[m].open_borders[o] {
                    fail(format!("vassal {} open_borders with team {} disagrees with master {}", v.0, o.0, m.0));
                }
            }
            // Vassal waypoint must name a live valid target.
            match g.teams[v].vassal_waypoint {
                ffh_core::vassals::VassalWaypoint::None => {}
                ffh_core::vassals::VassalWaypoint::Assault(c)
                | ffh_core::vassals::VassalWaypoint::Defend(c)
                | ffh_core::vassals::VassalWaypoint::Raid(c) => {
                    if !g.cities.contains(c) {
                        fail(format!("vassal {} waypoint names missing city {:?}", v.0, c));
                    }
                }
                ffh_core::vassals::VassalWaypoint::Support(a) => {
                    if !g.armies.contains(a) {
                        fail(format!("vassal {} waypoint names missing army {:?}", v.0, a));
                    }
                }
            }
        }
    }
    // (That no vassal wins is judged at the victory, by `crate::history`: a game played on after it
    // may make the winner a vassal.)
    for p in g.player_ids() {
        let pl = &g.players[p];
        if (!pl.alive || !g.team_is_a_vassal(pl.team)) && (pl.vassal_bonus_to.is_some() || pl.vassal_bonus_sent.iter().any(|&n| n != 0)) {
            fail(format!("non-vassal/dead player {} still has vassal_bonus_sent", p.0));
        }
    }
    kind.set("slots");
    if let Some(plot) = g.map.plots.first() {
        if plot.culture.len() != n || plot.revealed.len() != n {
            fail(format!("the plots' per-slot arrays are not sized to {n} slots"));
        }
    }

    kind.set("sea");
    // The range fields at sea (docs/NAVAL.md): a cached field equals a fresh one.
    let stale = g.sea_range_cache_stale();
    if !stale.is_empty() {
        fail(format!("the cached range field at sea of teams {stale:?} is stale"));
    }
    // The outposts' trade network cached with them (outposts.rs) equals a fresh build.
    if g.outpost_net_cache_stale() {
        fail("the cached outposts' network is stale".to_string());
    }
    // The seas' stored control and blockade (docs/NAVAL.md, 4.3) equal a fresh computation.
    let stale = g.sea_control_stale();
    if !stale.is_empty() {
        fail(format!("the stored control of seas {stale:?} is stale"));
    }
    kind.set("trade");
    // Trade (docs/TRADE.md): each city's trade yield and each route's stored pay equal a fresh
    // computation; routes and their caravan units refer to each other. What the caravans deliver
    // is as of the last refresh: a resource gained or lost since (a road a worker finished at its
    // owner's turn start) reaches them at the end of that player's turn at the latest, so only a
    // delivery no resource count explains is a disagreement here (`Game::trade_unsound`).
    let stale = g.trade_unsound();
    if let Some(first) = stale.first() {
        fail(format!("trade: {first} ({} disagreements)", stale.len()));
    }

    kind.set("cities");
    // Cities: owner lists, plots, population, team and area counters.
    let mut team_cities = vec![0i32; g.num_teams()];
    let mut team_pop = vec![0i32; g.num_teams()];
    for p in g.player_ids() {
        let pl = &g.players[p];
        let mut pop = 0;
        for &c in &pl.cities {
            if !g.cities.contains(c) {
                fail_list(format!("player {} lists dead city {c:?}", p.0));
                continue;
            }
            let city = &g.cities[c];
            if city.owner != p {
                fail(format!("player {} lists city {} owned by {}", p.0, city.name, city.owner.0));
            }
            let plot = g.city_plot(c);
            if g.map.plots[plot].plot_city != Some(c) {
                fail(format!("city {} of player {} is not on its plot", city.name, p.0));
            }
            pop += city.population;
        }
        if pop != pl.total_population {
            fail(format!("player {} total_population {} != sum of city populations {pop}", p.0, pl.total_population));
        }
        team_cities[pl.team.idx()] += pl.cities.len() as i32;
        team_pop[pl.team.idx()] += pop;
    }
    if g.cities.len() != g.player_ids().map(|p| g.players[p].cities.len()).sum::<usize>() {
        fail(format!("{} cities exist but players list {}", g.cities.len(), g.player_ids().map(|p| g.players[p].cities.len()).sum::<usize>()));
    }
    for t in g.team_ids() {
        if g.teams[t].num_cities != team_cities[t.idx()] {
            fail(format!("team {} num_cities {} != its players' cities {}", t.0, g.teams[t].num_cities, team_cities[t.idx()]));
        }
        if g.teams[t].total_population != team_pop[t.idx()] {
            fail(format!("team {} total_population {} != its players' {}", t.0, g.teams[t].total_population, team_pop[t.idx()]));
        }
    }
    for a in g.map.areas.ids() {
        let area = &g.map.areas[a];
        let mut n = 0;
        let mut per_player = vec![0i32; g.num_players()];
        let mut pop_per_player = vec![0i32; g.num_players()];
        for (c, city) in g.cities.iter() {
            if g.city_area(c) == a {
                n += 1;
                per_player[city.owner.idx()] += 1;
                pop_per_player[city.owner.idx()] += city.population;
            }
        }
        if area.num_cities != n {
            fail(format!("area {a:?} num_cities {} != {n}", area.num_cities));
        }
        for p in g.player_ids() {
            if area.cities_per_player[p] != per_player[p.idx()] {
                fail(format!("area {a:?} cities_per_player[{}] {} != {}", p.0, area.cities_per_player[p], per_player[p.idx()]));
            }
            if area.population_per_player[p] != pop_per_player[p.idx()] {
                fail(format!("area {a:?} population_per_player[{}] {} != {}", p.0, area.population_per_player[p], pop_per_player[p.idx()]));
            }
        }
    }

    kind.set("units");
    // Units: owner lists, plot lists, groups.
    let mut listed = 0;
    for p in g.player_ids() {
        for &u in &g.players[p].units {
            listed += 1;
            if !g.units.contains(u) {
                fail_list(format!("player {} lists dead unit {u:?}", p.0));
                continue;
            }
            let unit = &g.units[u];
            if unit.owner != p {
                fail(format!("player {} lists unit {u:?} owned by {}", p.0, unit.owner.0));
            }
            if let Some(plot) = g.map.plot_xy(unit.x, unit.y) {
                if !g.map.plots[plot].units.contains(&u) {
                    fail(format!("unit {u:?} of player {} at ({}, {}) is not in its plot's list", p.0, unit.x, unit.y));
                }
            }
            match unit.group {
                Some(grp) if g.groups.contains(grp) => {
                    if !g.groups[grp].units.contains(&u) {
                        fail(format!("unit {u:?} of player {} is not in its group's list", p.0));
                    }
                    if g.groups[grp].owner != p {
                        fail(format!("unit {u:?} of player {} is in a group of player {}", p.0, g.groups[grp].owner.0));
                    }
                }
                Some(grp) => fail(format!("unit {u:?} of player {} is in dead group {grp:?}", p.0)),
                None => {}
            }
            if let Some(t) = unit.transport_unit {
                if !g.units.contains(t) {
                    fail(format!("unit {u:?} of player {} is carried by dead unit {t:?}", p.0));
                }
            }
        }
    }
    if listed != g.units.len() {
        fail(format!("{} units exist but players list {listed}", g.units.len()));
    }
    for plot in 0..g.map.plots.len() {
        let pl = &g.map.plots[PlotIdx::from_usize(plot)];
        for &u in &pl.units {
            if !g.units.contains(u) {
                fail_list(format!("plot ({}, {}) lists dead unit {u:?}", pl.x, pl.y));
                continue;
            }
            if (g.units[u].x, g.units[u].y) != (pl.x, pl.y) {
                fail(format!("plot ({}, {}) lists unit {u:?} at ({}, {})", pl.x, pl.y, g.units[u].x, g.units[u].y));
            }
        }
    }
    // Area unit counters (C++ `CvArea::m_iNumUnits`, `m_aiUnitsPerPlayer`,
    // `m_aiAnimalsPerPlayer`): the live units on the area's plots, by owner. A unit counted twice
    // or never (a move that ends with the unit dead) drifts these, and the barbarians' spawn
    // counts read them.
    {
        let n_areas = g.map.areas.ids().iter().map(|a| a.idx() + 1).max().unwrap_or(0);
        let mut units = vec![vec![0i32; g.num_players()]; n_areas];
        let mut animals = vec![vec![0i32; g.num_players()]; n_areas];
        for (u, unit) in g.units.iter() {
            let Some(plot) = g.map.plot_xy(unit.x, unit.y) else { continue };
            let Some(a) = g.map.plots[plot].area else { continue };
            units[a.idx()][unit.owner.idx()] += 1;
            if g.unit_is_animal(u) {
                animals[a.idx()][unit.owner.idx()] += 1;
            }
        }
        for a in g.map.areas.ids() {
            let area = &g.map.areas[a];
            let total: i32 = units[a.idx()].iter().sum();
            if area.num_units != total {
                fail(format!("area {a:?} num_units {} != {total}", area.num_units));
            }
            for p in g.player_ids() {
                if area.units_per_player[p] != units[a.idx()][p.idx()] {
                    fail(format!("area {a:?} units_per_player[{}] {} != {}", p.0, area.units_per_player[p], units[a.idx()][p.idx()]));
                }
                if area.animals_per_player[p] != animals[a.idx()][p.idx()] {
                    fail(format!("area {a:?} animals_per_player[{}] {} != {}", p.0, area.animals_per_player[p], animals[a.idx()][p.idx()]));
                }
            }
        }
    }
    for (grp, group) in g.groups.iter() {
        for &u in &group.units {
            if !g.units.contains(u) {
                fail_list(format!("group {grp:?} lists dead unit {u:?}"));
                continue;
            }
            if g.units[u].group != Some(grp) {
                fail(format!("group {grp:?} lists unit {u:?} of group {:?}", g.units[u].group));
            }
        }
    }

    if broken.get() {
        return;
    }

    kind.set("armies");
    // This game's armies (docs/ARMIES.md): players list their own live armies, and a unit's army
    // is its owner's.
    let mut armies = 0;
    for p in g.player_ids() {
        for &a in &g.players[p].armies {
            armies += 1;
            match g.armies.get(a) {
                None => fail(format!("player {} lists dead army {a:?}", p.0)),
                Some(army) if army.owner != p => fail(format!("player {} lists army {a:?} of player {}", p.0, army.owner.0)),
                // Standing orders (docs/NAVAL.md, 7.2; docs/RAIDS.md; docs/MUSTER.md): a fleet's
                // Patrol and Escort, a land army's Raid and Muster.
                Some(army) => {
                    use ffh_core::army::{EscortTarget, Station};
                    let fleet = army.domain == ffh_core::army::ArmyDomain::Sea;
                    let raid = matches!(army.station, Station::Raid(_) | Station::Muster(_));
                    let caravan = matches!(army.station, Station::Escort(EscortTarget::Caravan(..)));
                    if fleet == raid && army.station != Station::None && !caravan {
                        fail(format!("army {a:?} of player {} ({:?}) has the standing order {:?}", p.0, army.domain, army.station));
                    }
                    // A muster (docs/MUSTER.md): a land army of the city's owner standing on its
                    // tile.
                    if let Station::Muster(c) = army.station {
                        let on = g.cities.get(c).is_some_and(|city| city.owner == p) && musters_on(g, a, c);
                        if fleet || !on {
                            fail(format!("army {a:?} of player {} musters in city {c:?} without standing in it as its owner's", p.0));
                        }
                    }
                    // Commissions (docs/MUSTER.md, sections 5 and 6): a land army of a player with
                    // the military civic; pool picks only while a commissioned army musters.
                    if army.commissioned && (fleet || g.player_commission_civic(p).is_none()) {
                        fail(format!("army {a:?} of player {} is commissioned as a fleet or without the civic", p.0));
                    }
                    if !army.muster_picks.is_empty() && !(army.commissioned && matches!(army.station, Station::Muster(_))) {
                        fail(format!("army {a:?} of player {} holds pool picks without a commissioned muster", p.0));
                    }
                    // A caravan's escort (docs/TRADE.md, 4.4): a route of its owner, a slot of it.
                    if let Station::Escort(EscortTarget::Caravan(r, slot)) = army.station {
                        if g.routes.get(r).is_none_or(|route| route.owner != p) || slot as usize >= ffh_core::trade::CARAVAN_SLOTS {
                            fail(format!("army {a:?} of player {} escorts caravan {slot} of route {r:?}, not its owner's", p.0));
                        }
                    }
                }
            }
        }
        // The muster pool is spent the turn it is given (docs/MUSTER.md, section 6).
        if g.players[p].muster_pool != 0 {
            fail(format!("player {} holds {} production in the muster pool between turns", p.0, g.players[p].muster_pool));
        }
        for &u in &g.players[p].units {
            if let Some(a) = g.units[u].army {
                if g.armies.get(a).map_or(true, |army| army.owner != p) {
                    fail(format!("unit {u:?} of player {} is in army {a:?}, dead or not its owner's", p.0));
                }
                // Fleets (docs/NAVAL.md, 7.1): ships in fleets, land units in armies.
                if g.armies.get(a).is_some_and(|army| g.unit_army_domain(u).is_some_and(|d| d != army.domain)) {
                    fail(format!("unit {u:?} of player {} is in army {a:?} of another domain", p.0));
                }
                // Waypoints (docs/ARMIES.md): a unit on its way is in no army.
                if g.units[u].waypoint.is_some() {
                    fail(format!("unit {u:?} of player {} is on its way to a waypoint and in army {a:?}", p.0));
                }
            }
            if let Some(wp) = g.units[u].waypoint {
                check_waypoint(g, p, wp, &format!("unit {u:?}"), &fail);
            }
        }
        for &c in &g.players[p].cities {
            if let Some(wp) = g.cities[c].waypoint {
                check_waypoint(g, p, wp, &format!("city {c:?}"), &fail);
            }
        }
        // City guards (docs/SIEGES.md): every guard stands in a city of its owner, in no army,
        // with no waypoint, not carried; no city has more than its cap (a barbarian city: than
        // CITY_GUARDS); a city whose type change does not wait for a turn out of siege has guards
        // of its type only; the muster within 0..100, 0 for a full squad.
        for &u in &g.players[p].units {
            if !g.unit_is_city_guard(u) {
                continue;
            }
            let unit = &g.units[u];
            if g.unit_guard_city(u).is_none() {
                fail(format!("guard {u:?} of player {} stands in no city of its owner ({}, {})", p.0, unit.x, unit.y));
            }
            if unit.army.is_some() || unit.waypoint.is_some() || unit.transport_unit.is_some() {
                fail(format!("guard {u:?} of player {} is in army {:?}, has waypoint {:?} or transport {:?}", p.0, unit.army, unit.waypoint, unit.transport_unit));
            }
        }
        for &c in &g.players[p].cities {
            let guards = g.city_guard_units(c);
            let (full, muster) = (g.city_guard_cap(c), g.cities[c].guard_muster);
            // A civilization's cap (its squad places) never falls. A barbarian city's is the
            // band's size, which falls when the game's difficulty does (flexible difficulty):
            // nobody is dismissed, so its squad may stand over the cap (never over CITY_GUARDS),
            // and a muster under way stops at the city's next turn (`city_do_guards`).
            let most = if g.player_is_barbarian(p) { g.d.defines.city_guards.max(full) } else { full };
            if guards.len() as i32 > most {
                fail(format!("city {} of player {} has {} guards (cap {full})", g.cities[c].name, p.0, guards.len()));
            }
            if !(0..100).contains(&muster) || (guards.len() as i32 == most && muster != 0) {
                fail(format!("city {} of player {} has {} guards and muster {muster}", g.cities[c].name, p.0, guards.len()));
            }
            if !g.cities[c].guard_type_waits {
                let t = g.city_guard_type(c);
                if let Some(&u) = guards.iter().find(|&&u| g.units[u].unit_type != t) {
                    let d = g.d;
                    fail(format!(
                        "city {} of player {} has no type change waiting and its guard {u:?} is a {} (created turn {}), not a {}",
                        g.cities[c].name,
                        p.0,
                        d.units[g.units[u].unit_type].base.type_,
                        g.units[u].game_turn_created,
                        d.units[t].base.type_
                    ));
                }
            }
        }
        // Empire orders lead their city's queue (docs/GOVERNORS.md); empire orders only in
        // governed cities.
        for &c in &g.players[p].cities {
            // Raids (docs/RAIDS.md): the modifier is none, contested's or overrun's; the counters
            // within their bounds.
            let (city, d) = (&g.cities[c], &g.d.defines);
            if ![0, d.raid_contested_percent, d.raid_take_percent].contains(&city.raid_percent)
                || !(0..d.raid_strip_turns.max(1)).contains(&city.raid_turns)
                || !(0..=d.raid_recover_turns.max(0)).contains(&city.raid_stripped)
            {
                fail(format!("city {} of player {} has raid percent {}, turns {}, stripped {}", city.name, p.0, city.raid_percent, city.raid_turns, city.raid_stripped));
            }
            let q = &g.cities[c].order_queue;
            let lead = g.city_lead_orders(c);
            if q[lead..].iter().any(|o| o.empire) {
                fail(format!("city {} of player {} has an empire order behind its own production", g.cities[c].name, p.0));
            }
            // (A directly ruled city's lead orders are muster picks, docs/MUSTER.md.)
            if !g.city_is_governed(c) && q[..lead].iter().any(|o| o.muster.is_none()) {
                fail(format!("directly ruled city {} of player {} has empire orders", g.cities[c].name, p.0));
            }
            // A muster pick: an empire order to train, of an army of the city's owner that musters
            // there.
            for o in q.iter() {
                let Some(a) = o.muster else { continue };
                let holds = g.armies.get(a).is_some_and(|army| army.owner == p && army.station == ffh_core::army::Station::Muster(c)) && musters_on(g, a, c);
                if !o.empire || o.order_type != ffh_core::data::OrderType::ORDER_TRAIN || !holds {
                    fail(format!("city {} of player {} holds a muster pick of army {a:?} that does not muster there", g.cities[c].name, p.0));
                }
            }
        }
    }
    if armies != g.armies.len() {
        fail(format!("{} armies exist but players list {armies}", g.armies.len()));
    }

    kind.set("battles");
    // This game's engagement combat (docs/ENGAGEMENTS.md): engagements leave no duel state
    // behind (no unit fighting or attacking between turns, no living unit at full damage), and
    // every kept report is consistent: no battle ran past ENGAGEMENT_ROUNDS, no side's formation
    // used more slots than it had or fewer than its units, every committed unit is accounted for
    // (sat out, fallen, escaped or standing), a taken plot has no defender left; a logged report's
    // fighters stand inside their side's lanes and rows, one per cell, and match its counts.
    let max_hp = g.d.defines.max_hit_points;
    for (u, unit) in g.units.iter() {
        if unit.combat_unit.is_some() || unit.attack_plot_x != ffh_core::defs::INVALID_PLOT_COORD {
            fail(format!("unit {u:?} of player {} is still in combat after the turn", unit.owner.0));
        }
        if unit.damage >= max_hp && !unit.death_delay {
            fail(format!("unit {u:?} of player {} is alive at {} damage", unit.owner.0, unit.damage));
        }
    }
    let max_rounds = g.d.defines.engagement_rounds;
    for r in &g.battle_reports {
        if r.outcome.rounds > max_rounds || r.outcome.rounds < 0 {
            fail(format!("battle report #{} ran {} rounds", r.id, r.outcome.rounds));
        }
        if r.outcome.result == ffh_core::engagement::EngageResult::Taken && r.outcome.defenders_left != 0 {
            fail(format!("battle report #{}: the plot fell with {} defenders left", r.id, r.outcome.defenders_left));
        }
        // The loser is the verdict's on the report's own tally; the plot falls only to a won battle.
        let verdict = ffh_core::engagement::engage_verdict(r.tally());
        if (r.outcome.loser, r.outcome.decided_by) != verdict {
            fail(format!("battle report #{}: {:?} lost by {:?}, the tally {:?} says {verdict:?}", r.id, r.outcome.loser, r.outcome.decided_by, r.tally()));
        }
        if r.outcome.plot_taken && r.outcome.loser != Some(ffh_core::engagement::Side::Defender) {
            fail(format!("battle report #{}: the plot was taken by a side that did not win", r.id));
        }
        for (i, s) in r.sides.iter().enumerate() {
            if s.sat_out + s.fallen + s.escaped + s.standing != s.committed || s.committed <= 0 {
                fail(format!(
                    "battle report #{} side {i}: {} committed, {} sat out, {} fell, {} escaped, {} standing",
                    r.id, s.committed, s.sat_out, s.fallen, s.escaped, s.standing
                ));
            }
            if s.lost.iter().map(|(_, n)| n).sum::<i32>() != s.fallen {
                fail(format!("battle report #{} side {i}: {} fell, its losses by type {:?}", r.id, s.fallen, s.lost));
            }
            // The units called into the battle (summons, units a kill created) fill no slot.
            if s.used > s.slots || s.used < s.committed - s.summons {
                fail(format!("battle report #{} side {i}: {} units filled {} of {} slots", r.id, s.committed, s.used, s.slots));
            }
        }
        if let Some(log) = &r.log {
            for (i, s) in r.sides.iter().enumerate() {
                let slots = &log.slots[i];
                if s.slots != slots.total + slots.river_only || s.lanes != log.lanes[i] as i32 {
                    fail(format!(
                        "battle report #{} side {i} has {} slots and {} lanes, its log {} and {}",
                        r.id,
                        s.slots,
                        s.lanes,
                        slots.total + slots.river_only,
                        log.lanes[i]
                    ));
                }
                let placed: Vec<&ffh_core::engagement::report::LogFighter> = log.fighters.iter().filter(|f| f.side.index() == i && f.place.is_some()).collect();
                // A unit a kill created enters the field with an event (no cell in the log); one
                // none created never fought.
                let entered = log.fighters.iter().filter(|f| f.side.index() == i && f.on_kill && !matches!(f.fate, Some(ffh_core::engagement::report::LogFate::SatOut))).count() as i32;
                let units = placed.len() as i32 + entered;
                if units != s.committed || log.fighters.iter().any(|f| !f.on_kill && f.place.is_some() != f.fate.is_some()) {
                    fail(format!("battle report #{} side {i}: {} committed, {units} placed units in its log", r.id, s.committed));
                }
                let mut cells = std::collections::BTreeSet::new();
                for f in placed {
                    let Some((lane, row)) = f.place else { continue };
                    let last = lane as i32 + f.large as i32;
                    if row as usize >= ffh_core::data::ROWS || last >= log.lanes[i] as i32 {
                        fail(format!("battle report #{} side {i}: unit {:?} stands off its grid at {:?}", r.id, f.unit, f.place));
                    }
                    for l in lane as i32..=last {
                        if !cells.insert((l, row)) {
                            fail(format!("battle report #{} side {i}: two units in lane {l} row {row}", r.id));
                        }
                    }
                }
            }
        }
    }

    kind.set("governors");
    // This game's governors (docs/GOVERNORS.md): a governed city always has production and a
    // role; under a governed civic every city is governed. (An AI's city that knows no process may
    // build nothing where all it could make is a soldier the treasury cannot carry: docs/AI.md,
    // "Cities".)
    for p in g.player_ids() {
        let civics_govern = g.player_civics_govern(p);
        for &c in &g.players[p].cities {
            // An outpost has no governor in any mode (docs/NAVAL.md, 9.2).
            if civics_govern && !g.cities[c].outpost && !g.city_is_governed(c) {
                fail(format!("city {} of player {} is run by hand under a governed civic", g.cities[c].name, p.0));
            }
            let may_idle = !g.players[p].human && !g.d.processes.keys().any(|pr| g.city_can_maintain(c, pr, false));
            if g.city_is_governed(c) && g.cities[c].order_queue.is_empty() && !may_idle {
                fail(format!("governed city {} of player {} has no production", g.cities[c].name, p.0));
            }
            if g.city_is_governed(c) && g.cities[c].role.is_none() {
                fail(format!("governed city {} of player {} has no role", g.cities[c].name, p.0));
            }
        }
        // docs/EMPIRE.md, section 6: under a governed civic every worker is automated.
        if g.player_workers_automated(p).is_some() {
            for &u in &g.players[p].units {
                if g.unit_is_worker(u) && !g.unit_is_dead(u) && !g.units[u].group.is_some_and(|grp| g.groups.contains(grp) && g.groups[grp].automate_type.is_some()) {
                    let grp = g.units[u].group;
                    let n = grp.filter(|&x| g.groups.contains(x)).map_or(0, |x| g.groups[x].units.len());
                    fail(format!(
                        "worker {} of player {} is not automated under a governed civic (group {:?} of {n}, dying {}, cargo {}, at {:?})",
                        u.0, p.0, grp, g.units[u].death_delay, g.unit_is_cargo(u), (g.units[u].x, g.units[u].y)
                    ));
                }
            }
        }
    }

    kind.set("mana");
    // Land mana (ffh_core::mana): each player's tally equals a recount of its plots whose mana
    // counts now, and no entry is negative.
    let mut land_mana: Vec<Vec<i32>> = vec![vec![0; g.d.bonuses.len()]; n];
    for q in g.map.plot_ids() {
        if let (Some(owner), Some(bonus)) = (g.map.plots[q].owner, g.plot_land_mana(q)) {
            land_mana[owner.idx()][bonus.idx()] += 1;
        }
    }
    for p in g.player_ids() {
        for b in g.d.bonuses.keys() {
            let (have, want) = (g.players[p].land_mana[b], land_mana[p.idx()][b.idx()]);
            if have < 0 || have != want {
                fail(format!("player {}'s land mana of {} is {have}, its plots count {want}", p.0, g.d.bonuses[b].base.type_));
            }
        }
    }
    // The tally is in the capital's plot group exactly when the capital's plot has one, and a
    // sphere's mana reaches that plot group from nowhere else but imports, exports and the free
    // mana of its cities (the palaces): never from a plot.
    for p in g.player_ids() {
        let pl = &g.players[p];
        let group = g.player_get_capital_city(p).and_then(|c| g.plot_get_plot_group(g.city_plot(c), p));
        if pl.land_mana_attached != group.is_some() {
            fail(format!("player {}'s land mana is {} its capital's plot group, which {}", p.0, if pl.land_mana_attached { "in" } else { "not in" }, if group.is_some() { "exists" } else { "does not exist" }));
        }
        let Some(group) = group else { continue };
        for b in g.d.bonuses.keys() {
            if g.d.bonuses[b].tech_free.is_none() {
                continue;
            }
            let free: i32 = if g.team_is_bonus_obsolete(pl.team, b) {
                0
            } else {
                pl.cities.iter().filter(|&&c| g.plot_get_plot_group(g.city_plot(c), p) == Some(group)).map(|&c| g.cities[c].free_bonus[b]).sum()
            };
            let want = pl.land_mana[b] + pl.bonus_import[b] - pl.bonus_export[b] + free;
            let have = g.plot_groups[group].num_bonuses[b];
            if have != want {
                fail(format!("player {}'s capital plot group has {have} {}, its land mana, trade and cities give {want}", p.0, g.d.bonuses[b].base.type_));
            }
        }
    }

    kind.set("dead-teams");
    // Captured cities and Dominions (docs/VASSALS.md, section 5): a vassal formed at a capture is
    // the conqueror's and of the old owner's civilization (asserted where the rules do it,
    // `player/capture.rs`); here, no living civilization of a dead team, and no living team that is
    // the vassal of a dead one. A Dominion has its master's techs and no research queue.
    for p in g.player_ids() {
        let pl = &g.players[p];
        if pl.alive && !g.team_is_alive(pl.team) {
            fail(format!("player {} is alive in a dead team", p.0));
        }
    }
    for t in g.team_ids() {
        if !g.team_is_alive(t) {
            continue;
        }
        for m in g.team_ids() {
            if m != t && g.teams[t].vassal[m] && !g.team_is_alive(m) {
                fail(format!("team {} is the vassal of dead team {}", t.0, m.0));
            }
        }
        if g.teams[t].dominion.0 {
            let Some(m) = g.team_dominion_master(t) else {
                fail(format!("team {} is a Dominion without a master", t.0));
                continue;
            };
            for tech in g.d.techs.keys() {
                if g.d.techs[tech].card.is_none() && g.teams[t].has_tech[tech] != g.teams[m].has_tech[tech] {
                    fail(format!("Dominion {} and its master {} differ in {}", t.0, m.0, g.d.techs[tech].base.type_));
                }
            }
            if g.player_ids().any(|p| g.players[p].team == t && !g.players[p].research_queue.is_empty()) {
                fail(format!("Dominion {} has a research queue", t.0));
            }
        }
    }
}

/// A waypoint of player `p`'s (`what`: whose, for the message): an army or fleet names an
/// existing army of `p`'s, a plot is on the map.
fn check_waypoint(g: &Game, p: PlayerId, wp: ffh_core::army::Waypoint, what: &str, fail: &dyn Fn(String)) {
    use ffh_core::army::Waypoint;
    match wp {
        Waypoint::Army(a) => {
            if g.armies.get(a).is_none_or(|army| army.owner != p) {
                fail(format!("{what} of player {} has the waypoint army {a:?}, dead or not its owner's", p.0));
            }
        }
        Waypoint::Plot(q) => {
            if q.idx() >= g.map.plots.len() {
                fail(format!("{what} of player {} has the waypoint plot {q:?}, off the map", p.0));
            }
        }
    }
}

