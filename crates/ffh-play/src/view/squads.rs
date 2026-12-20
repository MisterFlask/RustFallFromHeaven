//! Squads as the human sees them (docs/ENGAGEMENTS.md, "Squads"): each of its units' `squad`
//! (`{id, num, cell, auto}`), and the squads of a plot (the `group` query's, the Armies screen's
//! per army) for the squad board; and where every listed unit stands on the map (`stand`). Pure,
//! like every view.

use std::collections::{BTreeMap, BTreeSet};

use ffh_core::army::{SquadBody, SquadLayout};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::UnitType;

use crate::json::Json;
use crate::view::{city_name, Viewer};

/// The last synced formation and cell, or null when the unit has no cell.
/// `num` is its one-based position within its body. `auto` tracks the layout
/// mode. `automatic` locks player editing under Military State, and `dealt`
/// identifies a commissioned army's temporary line. `hero` names the leader
/// of a hand-set hero formation, shared across all its members.
pub fn unit_squad(g: &Game, u: UnitId) -> Json {
    let unit = &g.units[u];
    let Some(s) = unit.squad.filter(|&s| g.squads.contains(s) && g.unit_in_squads(u)) else { return Json::Null };
    let sq = &g.squads[s];
    let mut before: Vec<SquadId> = Vec::new();
    let mut hero: Option<UnitId> = None;
    if let Some(plot) = g.unit_plot_opt(u) {
        for &x in &g.map.plots[plot].units {
            if !g.units.contains(x) || g.units[x].owner != unit.owner || !g.unit_in_squads(x) {
                continue;
            }
            if sq.hand_set && g.units[x].squad == Some(s) && g.unit_is_hero(x) {
                hero = Some(hero.map_or(x, |h| h.min(x)));
            }
            if let Some(t) = g.units[x].squad.filter(|&t| t < s && g.squads.contains(t) && g.squads[t].body == sq.body && !before.contains(&t)) {
                before.push(t);
            }
        }
    }
    crate::jobj! {
        "id" => s, "num" => before.len() + 1, "cell" => unit.squad_cell, "auto" => !sq.hand_set, "dealt" => sq.dealt,
        "hero" => hero, "automatic" => sq.dealt || (hero.is_none() && g.player_hero_squads_only(unit.owner))
    }
}

/// Where a listed unit stands on its plot (the unit's `stand`): its squad's rank among the squads
/// on the plot with a listed unit, strongest first (0-based), its cell in that squad's layout (a
/// large unit's first) and whether it is large (two cells).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Stand {
    pub rank: u32,
    pub cell: u8,
    pub large: bool,
}

impl Stand {
    pub fn json(&self) -> Json {
        let mut j = crate::jobj! { "rank" => self.rank, "cell" => self.cell };
        if self.large {
            j.set("large", true);
        }
        j
    }
}

/// Where the listed units stand ([`stands`]) and the bound summons of the listed casters
/// (`ffh_core::army::SummonCell`, by caster: its type and stand, in the caster's squad's rank).
#[derive(Default)]
pub struct Stands {
    pub units: BTreeMap<UnitId, Stand>,
    pub summons: BTreeMap<UnitId, Vec<(UnitType, Stand)>>,
}

/// Where each of `units` (the view's unit list) that stands in a squad stands: the layouts as the
/// rules have them now ([`Game::squad_layouts_at`], once per owner and plot), every owner's squads
/// on a plot ranked together by the summed attack rating of their listed units (a large unit
/// counts double; ties: owners by id, then the layouts' order). Units of a squad not in `units`
/// count for nothing; a squad with no listed unit takes no rank. Units in no squad are absent. A
/// listed caster's bound summons stand in its squad's free cells, drawn with it.
pub fn stands(v: &Viewer, units: &[UnitId]) -> Stands {
    let g = v.g;
    let listed: BTreeSet<UnitId> = units.iter().copied().collect();
    // Each plot with a listed squad unit, and its owners there (ascending).
    let mut at: BTreeMap<PlotIdx, BTreeSet<PlayerId>> = BTreeMap::new();
    for &u in units {
        if g.units.contains(u) && g.unit_in_squads(u) {
            if let Some(plot) = g.unit_plot_opt(u) {
                at.entry(plot).or_default().insert(g.units[u].owner);
            }
        }
    }
    let mut out = Stands::default();
    for (plot, owners) in at {
        // (strength, [(unit, cell, large)], its listed casters' summons) of each squad with a
        // listed unit, in the rules' order.
        let mut ranked: Vec<(i64, Vec<(UnitId, u8, bool)>, Vec<ffh_core::army::SummonCell>)> = Vec::new();
        for p in owners {
            for l in g.squad_layouts_at(p, plot) {
                let members: Vec<(UnitId, u8, bool)> = l.units().into_iter().filter(|(u, _)| listed.contains(u)).map(|(u, c)| (u, c, g.unit_engage_large(u))).collect();
                if members.is_empty() {
                    continue;
                }
                let strength = members.iter().map(|&(u, _, large)| g.unit_attack_rating(u) as i64 * (1 + large as i64)).sum();
                let summons = g.squad_summon_cells(&l).into_iter().filter(|s| listed.contains(&s.caster)).collect();
                ranked.push((strength, members, summons));
            }
        }
        // Stable: ties keep the rules' order.
        ranked.sort_by_key(|(s, _, _)| std::cmp::Reverse(*s));
        for (rank, (_, members, summons)) in ranked.into_iter().enumerate() {
            for (u, cell, large) in members {
                out.units.insert(u, Stand { rank: rank as u32, cell, large });
            }
            for s in summons {
                let stand = Stand { rank: rank as u32, cell: s.cell, large: g.d.units[s.unit_type].large };
                out.summons.entry(s.caster).or_default().push((s.unit_type, stand));
            }
        }
    }
    out
}

/// What a squad's body is called: the army's name, "<city> garrison", "<city> guards", or "Loose".
pub fn body_label(g: &Game, body: SquadBody) -> String {
    match body {
        SquadBody::Army(a) => g.armies.get(a).map_or_else(String::new, |a| a.name.clone()),
        SquadBody::Garrison(c) => format!("{} garrison", city_name(g, c)),
        SquadBody::Guard(c) => format!("{} guards", city_name(g, c)),
        SquadBody::Loose => "Loose".to_string(),
    }
}

fn layout_json(g: &Game, owner: PlayerId, l: &SquadLayout, num: u32) -> Json {
    let (kind, army, city) = match l.body {
        SquadBody::Army(a) => ("army", Some(a), None),
        SquadBody::Garrison(c) => ("garrison", None, Some(c)),
        SquadBody::Guard(c) => ("guard", None, Some(c)),
        SquadBody::Loose => ("loose", None, None),
    };
    let max_places = match l.body {
        SquadBody::Guard(c) => g.city_guard_cap(c),
        _ => g.player_squad_places(owner),
    };
    // (A caster's bound summons take places of its squad: `Game::unit_squad_place_cost`.)
    let places: i32 = l.units().iter().map(|&(u, _)| g.unit_squad_place_cost(u)).sum();
    let summons: Vec<Json> = g
        .squad_summon_cells(l)
        .into_iter()
        .map(|s| crate::jobj! { "cell" => s.cell, "type" => Json::idx(s.unit_type), "caster" => s.caster, "large" => g.d.units[s.unit_type].large })
        .collect();
    let dealt = l.squad.is_some_and(|s| g.squad_is_dealt(s)) || matches!(l.body, SquadBody::Army(a) if g.army_squads_dealt(a));
    // Only an army's own unassigned soldiers count. The soldiers serving with heroes
    // have their own places even though the parent roster still includes them.
    let reserve = match l.body {
        SquadBody::Army(a) if dealt && g.armies.contains(a) => g.army_units(a).iter()
            .filter(|&&u| g.units[u].squad.is_none() && g.unit_in_squads(u)).count() as i32,
        _ => 0,
    };
    let hero = g.squad_hero(l);
    crate::jobj! {
        "id" => l.squad,
        "num" => num,
        "body" => body_label(g, l.body),
        "kind" => kind,
        "army" => army,
        "city" => city,
        "auto" => !l.hand_set,
        // A commissioned army's squad (docs/MUSTER.md, section 7): dealt at each battle, read only.
        "dealt" => dealt,
        "hero" => hero,
        "automatic" => dealt || (hero.is_none() && g.player_hero_squads_only(owner)),
        "reserve" => reserve,
        "places" => places,
        "max_places" => max_places,
        "cells" => Json::Arr(l.cells.iter().map(|&c| Json::from(c)).collect()),
        // Its casters' bound summons where its battles call them (docs/ENGAGEMENTS.md, "Summons").
        "summons" => Json::Arr(summons),
    }
}

/// The human's squads on `plot` (all of its bodies there, or only `body`'s), in the rules' order:
/// `[{id, num, body (its label), kind ("army" | "garrison" | "guard" | "loose"), army, city, auto, automatic, hero, dealt, places,
/// max_places, cells (9 unit ids or null, row * 3 + lane, row 0 the front; a large unit in both
/// of its cells), summons ([{cell, type, caster, large}]: its casters' bound summons)}]`. Empty for a plot the human has no squads on (or another player's units).
pub fn plot_squads(v: &Viewer, plot: PlotIdx, body: Option<SquadBody>) -> Json {
    let g = v.g;
    let layouts = g.squad_layouts_at(v.h, plot);
    let nums = Game::squad_numbers(&layouts);
    Json::Arr(layouts.iter().zip(nums).filter(|(l, _)| body.is_none_or(|b| l.body == b)).map(|(l, n)| layout_json(g, v.h, l, n)).collect())
}

/// Every owner's squads on a plot the human sees (the plot query's `squads`, for the read-only
/// board of another player's stack): `[{player, squads}]`, the owners in the order of their first
/// unit on the plot, each `squads` as [`plot_squads`] lists them. A unit the human cannot see
/// leaves its cells empty (null) and its places uncounted; a squad of none the human sees is left
/// out, and so are units whose owner the human does not know (hidden nationality: `v.unit_owner`).
pub fn owner_squads(v: &Viewer, plot: PlotIdx) -> Json {
    let g = v.g;
    let mut owners: Vec<PlayerId> = Vec::new();
    for &u in &g.map.plots[plot].units {
        if g.units.contains(u) && v.unit_visible(u) && v.unit_owner(u) == g.units[u].owner && !owners.contains(&g.units[u].owner) {
            owners.push(g.units[u].owner);
        }
    }
    let seen = |u: UnitId| g.units.contains(u) && v.unit_visible(u) && v.unit_owner(u) == g.units[u].owner;
    let out = owners.into_iter().filter_map(|p| {
        let layouts = g.squad_layouts_at(p, plot);
        let nums = Game::squad_numbers(&layouts);
        let squads: Vec<Json> = layouts
            .iter()
            .zip(nums)
            .filter_map(|(l, n)| {
                let mut l = l.clone();
                for c in l.cells.iter_mut() {
                    if c.is_some_and(|u| !seen(u)) {
                        *c = None;
                    }
                }
                l.cells.iter().any(Option::is_some).then(|| layout_json(g, p, &l, n))
            })
            .collect();
        (!squads.is_empty()).then(|| crate::jobj! { "player" => p, "squads" => Json::Arr(squads) })
    });
    Json::Arr(out.collect())
}
