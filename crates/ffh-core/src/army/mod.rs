//! Armies and garrisons (this game's own rules, not FFH2's; docs/ARMIES.md).
//!
//! **Armies.** An army is a persistent, named container of land combat units (`Army`,
//! `Unit::army`): it moves as one, as a selection group does (its units are kept in one group by
//! [`Game::player_army_sync`]), and several armies may share a plot. Heroes, summons, animals and
//! non-combat units are not army units: they move on their own or along with an army's group.
//! Mages and recon units are army units (the owner's decision, 2026-11-29). An army unit on its
//! own (after a split, a move out of a city, a lone scout) is a one-unit army.
//!
//! **Garrisons.** An army unit in one of its owner's cities, in no army, is in
//! that city's garrison. The garrison does not move: a unit that leaves the city leaves the
//! garrison (and becomes, or joins, an army). Units go from the garrison into an army on the
//! city's plot and back freely; the garrison and every army on the plot defend the city together
//! (the rules' defender choice already takes every unit on the plot).
//!
//! **Army sync.** Units change groups for many reasons (a split, a join, the AI's own grouping),
//! so the army of each group is settled by [`Game::player_army_sync`] after every human command,
//! after each army command, after an effect that forces units off their tile (the Mercurian Gate,
//! Roar, an event's journey) and in the player's turn processing (`player_do_turn`, Civ4's doTurn
//! at the end of its turn): each group of army units keeps one army, the oldest group holding
//! units of an army keeps that army (a split-off part becomes a new army), a group whose units had
//! no army gets a new one, and an army without units is gone (an army whose units all went to
//! another army's group, Civ4's Group button, hands that army the fleets escorting it).
//!
//! **Recruitment.** A trained unit appears in the city that trained it, an ordinary unit (in its
//! garrison when it is an army unit). A city's waypoint (`waypoint.rs`) sends the units it trains
//! to a plot or an army under an ordinary go-to order; on their way they are in no army and no
//! garrison (the sync leaves them out).

use std::collections::{BTreeMap, BTreeSet, BinaryHeap};
use std::cmp::Reverse;
use std::sync::OnceLock;

use ffh_data::*;

use crate::game::Game;
use crate::ids::*;

mod commission;
mod fleet;
mod muster;
mod squad;
mod upkeep;
mod waypoint;

pub use fleet::{ArmyDomain, EscortTarget, Station};
pub use muster::MusterResult;
pub use squad::{Squad, SquadBody, SquadDest, SquadLayout, SummonCell, SQUADS_DEALT, SQUAD_CELLS, SQUAD_LANES};
pub use upkeep::SoldierTally;
pub use waypoint::Waypoint;

/// A persistent army (`Game::armies`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Army {
    pub id: ArmyId,
    pub owner: PlayerId,
    pub name: String,
    /// The group its units are in (set by `player_army_sync`).
    pub group: Option<GroupId>,
    /// The size its owner's AI means it to have (0: none); the rules do not read it.
    pub target_size: i32,
    /// Disbanded: it marches to this city, whose garrison its units join on arrival.
    pub disband_to: Option<CityId>,
    /// The game turn it was formed.
    pub formed_turn: i32,
    /// Land (an army) or sea (a fleet: an army of ships, docs/NAVAL.md section 7).
    pub domain: ArmyDomain,
    /// Its standing order: a fleet's Patrol or Escort (docs/NAVAL.md, 7.2), a land army's Raid
    /// (docs/RAIDS.md) or Muster (docs/MUSTER.md), an Escort of a caravan (docs/TRADE.md, 4.4).
    pub station: Station,
    /// Some of its units were carried by ships at the last army sync: when they land, the units
    /// that stand on one plot are put back into one group (each carried unit has a group of its
    /// own while aboard).
    pub carried: bool,
    /// It holds a commission of its owner's military civic (docs/MUSTER.md, section 5): left out
    /// of the soldiers' upkeep curve, it musters from the pool, its squads are formed at each
    /// battle and its soldiers are promoted automatically. A land army's only.
    pub commissioned: bool,
    /// A commissioned army's muster picks (docs/MUSTER.md, section 6), in order: unit type and
    /// unit AI (as an order's `data2`: -1 the type's default). Empty unless it is commissioned
    /// and holds `Station::Muster`.
    pub muster_picks: Vec<(UnitType, i32)>,
    /// The pool's production put into its first pick (section 6).
    pub muster_progress: i32,
    /// The game turn its Muster order was taken (either kind): the pool pays the oldest first.
    pub muster_since: i32,
}

/// Why an army command is refused.
pub type ArmyResult = Result<(), &'static str>;

/// `UNITCOMBAT_RECON` (looked up once).
pub fn recon_unit_combat(d: &GameData) -> Option<UnitCombatType> {
    static RECON: OnceLock<Option<UnitCombatType>> = OnceLock::new();
    *RECON.get_or_init(|| d.ty::<UnitCombatType>("UNITCOMBAT_RECON"))
}

/// `PROMOTION_HERO` (looked up once: the army checks run over every unit type and unit; the view's unit card asks whether a type is a hero).
pub fn hero_promotion(d: &GameData) -> Option<PromotionType> {
    static HERO: OnceLock<Option<PromotionType>> = OnceLock::new();
    *HERO.get_or_init(|| d.ty::<PromotionType>("PROMOTION_HERO"))
}

/// English ordinal ("1st", "2nd", "11th", "23rd").
fn ordinal(n: i32) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// "a Warrior", "an Axeman", "a Black Wind" (in place of the "The" of "The Black Wind").
pub(crate) fn with_article(name: &str) -> String {
    let name = name.strip_prefix("The ").unwrap_or(name);
    let vowel = name.chars().next().is_some_and(|c| "AEIOUaeiou".contains(c));
    format!("{} {name}", if vowel { "an" } else { "a" })
}

impl Game {
    /// Whether a unit of type `unit_type` is an army unit: a land combat unit with a unit combat
    /// that is not an animal (`UnitInfo::animal`) or a hero (a type
    /// with `PROMOTION_HERO` for free, which no unit of it could lose: [`Game::unit_is_army_unit`]
    /// refuses every hero). Mages (`UNITCOMBAT_ADEPT`) and recon units (`UNITCOMBAT_RECON`) are
    /// army units since 2026-11-29 (docs/ARMIES.md, "Army units").
    pub fn unit_type_is_army_unit(&self, unit_type: UnitType) -> bool {
        let info = &self.d.units[unit_type];
        // (The Caravan, docs/TRADE.md 3.2, is none: it has no attack, and is named here too.)
        if info.domain_type != Some(DomainType::DOMAIN_LAND) || info.attack_rating() <= 0 || info.animal || Some(unit_type) == self.caravan_unit_type() {
            return false;
        }
        if hero_promotion(self.d).is_some_and(|h| info.free_promotions[h]) {
            return false;
        }
        info.unit_combat_type.is_some()
    }

    /// Whether unit `u` is a recon unit (`UNITCOMBAT_RECON`).
    pub fn unit_is_recon(&self, u: UnitId) -> bool {
        recon_unit_combat(self.d).is_some_and(|r| self.unit_get_unit_combat_type(u) == Some(r))
    }

    /// Whether army `a` is a land army whose units are all recon units (at least one).
    pub fn army_is_recon_only(&self, a: ArmyId) -> bool {
        let army = &self.armies[a];
        if army.domain != ArmyDomain::Land {
            return false;
        }
        let mut any = false;
        for &u in &self.players[army.owner].units {
            if self.units[u].army == Some(a) {
                if !self.unit_is_recon(u) {
                    return false;
                }
                any = true;
            }
        }
        any
    }

    /// Whether unit `u` belongs in armies and garrisons: an army unit type, not a hero, not a
    /// summon, not the barbarians', not a city guard (docs/SIEGES.md: guards stand in their city's
    /// guard squad, in no army and no garrison).
    pub fn unit_is_army_unit(&self, u: UnitId) -> bool {
        let unit = &self.units[u];
        if self.player_is_barbarian(unit.owner) || unit.duration > 0 || self.unit_is_city_guard(u) || !self.unit_type_is_army_unit(unit.unit_type) || !self.unit_can_fight(u) {
            return false;
        }
        !hero_promotion(self.d).is_some_and(|h| unit.has_promotion[h])
    }

    /// Whether unit `u` is a hero (holds `PROMOTION_HERO`).
    pub fn unit_is_hero(&self, u: UnitId) -> bool {
        hero_promotion(self.d).is_some_and(|h| self.units[u].has_promotion[h])
    }

    /// The city whose garrison unit `u` is in, if any: an army unit in no army and not on its way
    /// to a waypoint, in one of its owner's cities.
    pub fn unit_garrison_city(&self, u: UnitId) -> Option<CityId> {
        let unit = &self.units[u];
        if unit.army.is_some() || unit.waypoint.is_some() || self.unit_is_city_guard(u) || !self.unit_is_army_unit(u) {
            return None;
        }
        let plot = self.unit_plot_opt(u)?;
        self.map.plots[plot].plot_city.filter(|&c| self.cities.contains(c) && self.cities[c].owner == unit.owner)
    }

    /// The units of army `a`.
    pub fn army_units(&self, a: ArmyId) -> Vec<UnitId> {
        let owner = self.armies[a].owner;
        self.players[owner].units.iter().copied().filter(|&u| self.units[u].army == Some(a)).collect()
    }

    /// The garrison of city `c`: its owner's army units on its plot in no army.
    pub fn city_garrison_units(&self, c: CityId) -> Vec<UnitId> {
        let owner = self.cities[c].owner;
        let plot = self.city_plot(c);
        self.map.plots[plot].units.iter().copied().filter(|&u| self.units[u].owner == owner && self.unit_garrison_city(u) == Some(c)).collect()
    }

    /// The plot army `a` stands on.
    pub fn army_plot(&self, a: ArmyId) -> Option<PlotIdx> {
        let g = self.armies[a].group.filter(|&g| self.groups.contains(g))?;
        self.group_plot(g)
    }

    /// Whether `name` is an auto-generated default name (`"1st Group"`, `"2nd Army"`, ...).
    pub(crate) fn is_default_ordinal_name(name: &str, kind: &str) -> bool {
        let Some(prefix) = name.strip_suffix(&format!(" {kind}")) else {
            return false;
        };
        let Some(digits) = prefix
            .strip_suffix("st")
            .or_else(|| prefix.strip_suffix("nd"))
            .or_else(|| prefix.strip_suffix("rd"))
            .or_else(|| prefix.strip_suffix("th"))
        else {
            return false;
        };
        !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
    }

    /// Lowest unused ordinal name `"Nth {kind}"` among player `p`'s land/sea groups.
    pub(crate) fn next_ordinal_name(&self, p: PlayerId, kind: &str) -> String {
        let taken: BTreeSet<String> = self.players[p].armies.iter().map(|&a| self.armies[a].name.clone()).collect();
        (1..).map(|n| format!("{} {kind}", ordinal(n))).find(|n| !taken.contains(n)).expect("a free name")
    }

    /// A new group of `p`: land groups start as `"Nth Group"` (renamed `"Nth Army"` when
    /// formed into an army under Military State); fleets start as `"Nth Fleet"`, numbered apart.
    fn army_create(&mut self, p: PlayerId, domain: ArmyDomain) -> ArmyId {
        self.players[p].army_count += 1;
        let kind = match domain {
            ArmyDomain::Land => "Group",
            ArmyDomain::Sea => "Fleet",
        };
        let name = self.next_ordinal_name(p, kind);
        let turn = self.game_turn();
        let a = self.armies.insert_with(|id| Army { id, owner: p, name, group: None, target_size: 0, disband_to: None, formed_turn: turn, domain, station: Station::None, carried: false, commissioned: false, muster_picks: Vec::new(), muster_progress: 0, muster_since: 0 });
        self.players[p].armies.push(a);
        a
    }

    /// Army `a` is gone. Its units belong to no army; the waypoints naming it are cleared.
    fn army_delete(&mut self, a: ArmyId) {
        let owner = self.armies[a].owner;
        // Its muster ends: its picks are withdrawn (muster.rs).
        self.army_muster_end(a, "the group is gone");
        self.army_waypoints_gone(a);
        self.armies.remove(a);
        self.players[owner].armies.retain(|&x| x != a);
        // Fleets escorting it wait where they are (docs/NAVAL.md, 7.2).
        self.fleet_target_gone(owner, a, None);
        for &u in &self.players[owner].units.clone() {
            if self.units[u].army == Some(a) {
                self.units[u].army = None;
            }
        }
    }

    /// Army `from` of `p` was merged into army `to`: the fleets escorting it escort `to`, and the
    /// waypoints naming it name `to`. Its muster ends (`to` keeps its own order).
    fn army_redirect(&mut self, p: PlayerId, from: ArmyId, to: ArmyId) {
        self.army_muster_end(from, "the group merged");
        self.fleet_target_gone(p, from, Some(to));
        self.army_waypoints_redirect(p, from, to);
    }

    /// Settles player `p`'s armies with its groups (see the module comment): every group of
    /// army units outside a garrison has one army; the oldest group with units of an army keeps it;
    /// a disbanded army in the city it marched to joins its garrison; armies without units go.
    pub fn player_army_sync(&mut self, p: PlayerId) {
        self.player_army_sync_armies(p);
        // Units on their way to a waypoint that stand on its plot arrive (waypoint.rs), once the
        // armies are settled with the groups; then the armies again.
        if !self.player_is_barbarian(p) && self.player_waypoint_arrivals(p) {
            self.player_army_sync_armies(p);
        }
        // Musters that no longer hold end (muster.rs).
        if !self.player_is_barbarian(p) {
            self.player_muster_check(p);
        }
        // The squads follow the armies (squad.rs).
        self.player_squad_sync(p);
        // Commissioned armies' soldiers take their pending promotions (commission.rs).
        self.player_commission_promotions(p);
        // Clear any vassal Support waypoint whose army no longer exists.
        self.vassals_clean_waypoints();
    }

    /// Armies of `p` whose units are all gone since the last sync (killed) are gone, before a new
    /// army takes the first free name (the starting squads' armies, docs/START.md, are the first a
    /// game has: killing their units leaves their names free).
    fn player_drop_unitless_armies(&mut self, p: PlayerId) {
        let held: BTreeSet<ArmyId> = self.players[p].units.iter().filter_map(|&u| self.units[u].army).collect();
        let empty: Vec<ArmyId> = self.players[p].armies.iter().copied().filter(|a| !held.contains(a)).collect();
        for a in empty {
            self.army_delete(a);
        }
    }

    fn player_army_sync_armies(&mut self, p: PlayerId) {
        if self.player_is_barbarian(p) {
            return;
        }
        self.player_drop_unitless_armies(p);
        // Units that are no army units (a hero now, a summon) belong to no army; nor does a unit
        // to an army that is gone or not its owner's or of another domain (a ship in an army, a
        // land unit in a fleet), nor a unit on its way to a waypoint.
        let mut hero_squads = BTreeSet::new();
        for u in self.players[p].units.clone() {
            if let Some(s) = self.units[u].squad.filter(|&s| self.squads.get(s).is_some_and(|sq| sq.hand_set) && self.unit_is_hero(u)) {
                hero_squads.insert(s);
            }
            if let Some(a) = self.units[u].army {
                if !self.armies.contains(a) || self.armies[a].owner != p || self.unit_army_domain(u) != Some(self.armies[a].domain) || self.units[u].waypoint.is_some() {
                    self.units[u].army = None;
                }
            }
        }
        // An army that was carried and has landed: its units on one plot back into one group.
        self.player_army_regroup_landed(p);
        let mut claimed: BTreeSet<ArmyId> = BTreeSet::new();
        // Armies whose units another army's group took (Civ4's grouping joined them): the first
        // army that took any.
        let mut absorbed: BTreeMap<ArmyId, ArmyId> = BTreeMap::new();
        // An order to the regular soldiers can leave just the hero's companions in
        // the older movement group. Give the regulars first claim on their army's
        // identity and commission, whichever group moved. Preserve other ordering.
        let mut groups = self.players[p].groups.clone();
        if !hero_squads.is_empty() {
            groups.sort_by_cached_key(|&grp| {
                let Some(group) = self.groups.get(grp) else { return false };
                let mut soldiers = group.units.iter().filter_map(|&u| self.units.get(u)).filter(|u| u.army.is_some()).peekable();
                soldiers.peek().is_some() && soldiers.all(|u| u.squad.is_some_and(|s| hero_squads.contains(&s)))
            });
        }
        for grp in groups {
            if !self.groups.contains(grp) {
                continue;
            }
            // (Units carried by a ship are settled below: each has a group of its own aboard.)
            let members: Vec<UnitId> = self.groups[grp].units.iter().copied().filter(|&u| self.units.contains(u) && self.unit_army_domain(u).is_some() && self.units[u].waypoint.is_none() && !self.unit_is_cargo(u)).collect();
            let Some(plot) = self.group_plot(grp) else { continue };
            if members.is_empty() {
                continue;
            }
            let domain = self.unit_army_domain(members[0]).expect("an army unit");
            let own_city = self.map.plots[plot].plot_city.filter(|&c| self.cities.contains(c) && self.cities[c].owner == p);
            // A group of garrison units stays the garrison.
            if own_city.is_some() && members.iter().all(|&u| self.units[u].army.is_none()) {
                continue;
            }
            // Its army: prefer an unclaimed commissioned army (so Civ4's Group does not silently
            // drop a commission when combining a legion with an older uncommissioned army), else
            // the first unclaimed army among its units', else a new one.
            let ok = |a: &ArmyId| self.armies.contains(*a) && !claimed.contains(a) && self.armies[*a].domain == domain;
            let a = match members
                .iter()
                .filter_map(|&u| self.units[u].army)
                .find(|a| ok(a) && self.armies[*a].commissioned)
                .or_else(|| members.iter().filter_map(|&u| self.units[u].army).find(ok))
            {
                Some(a) => a,
                None => self.army_create(p, domain),
            };
            claimed.insert(a);
            for &u in &members {
                if let Some(b) = self.units[u].army.filter(|&b| b != a) {
                    absorbed.entry(b).or_insert(a);
                }
                self.units[u].army = Some(a);
            }
            self.armies[a].group = Some(grp);
            // A disbanded army in its city: into the garrison.
            if let Some(c) = self.armies[a].disband_to {
                if own_city == Some(c) {
                    for &u in &members {
                        self.units[u].army = None;
                    }
                    claimed.remove(&a);
                }
            }
        }
        // Units carried by a ship keep their army while aboard (docs/NAVAL.md, 7.1: the cargo is
        // in its own army, never in the transport's fleet); an army all of whose units are aboard
        // has the group of its first carried unit.
        let mut carried: BTreeSet<ArmyId> = BTreeSet::new();
        for u in self.players[p].units.clone() {
            if !self.unit_is_cargo(u) || self.units[u].waypoint.is_some() {
                continue;
            }
            let Some(a) = self.units[u].army.filter(|&a| self.armies.contains(a)) else { continue };
            carried.insert(a);
            if claimed.insert(a) {
                self.armies[a].group = self.units[u].group;
            }
        }
        for a in self.players[p].armies.clone() {
            if !claimed.contains(&a) {
                if let Some(&to) = absorbed.get(&a).filter(|to| claimed.contains(to)) {
                    self.army_redirect(p, a, to);
                }
                self.army_delete(a);
            } else {
                self.armies[a].carried = carried.contains(&a);
            }
        }
    }

    /// Land units of `p` that landed from ships (their army was carried at the last sync, and each
    /// carried unit had a group of its own): the units of such an army that stand on one plot, in
    /// groups holding only units of that army, go back into one group, so that the landing does
    /// not split the army.
    fn player_army_regroup_landed(&mut self, p: PlayerId) {
        for a in self.players[p].armies.clone() {
            if !self.armies.contains(a) || !self.armies[a].carried || self.armies[a].domain != ArmyDomain::Land {
                continue;
            }
            // (plot, group) of its units ashore, in its owner's unit order.
            let mut by_plot: BTreeMap<PlotIdx, Vec<GroupId>> = BTreeMap::new();
            for u in self.army_units(a) {
                if self.unit_is_cargo(u) || self.units[u].waypoint.is_some() {
                    continue;
                }
                let (Some(plot), Some(grp)) = (self.unit_plot_opt(u), self.units[u].group.filter(|&gr| self.groups.contains(gr))) else { continue };
                let list = by_plot.entry(plot).or_default();
                if !list.contains(&grp) {
                    list.push(grp);
                }
            }
            for (plot, groups) in by_plot {
                if groups.len() < 2 || !groups.iter().all(|&gr| self.groups[gr].units.iter().all(|&o| self.units[o].army == Some(a))) {
                    continue;
                }
                let first = groups[0];
                for &gr in &groups[1..] {
                    for o in self.groups[gr].units.clone() {
                        if self.unit_can_join_group(o, plot, first) {
                            self.unit_join_group(o, Some(first), false);
                        }
                    }
                }
            }
        }
    }

    // ---------------------------------------------------------------------------------------
    // Commands (the human's buttons; the AI may use them too)
    // ---------------------------------------------------------------------------------------

    /// The plot all of `units` stand on, if they are `p`'s army units on one plot.
    pub fn army_units_plot(&self, p: PlayerId, units: &[UnitId]) -> Result<PlotIdx, &'static str> {
        let mut plot = None;
        for &u in units {
            if !self.units.contains(u) || self.units[u].owner != p {
                return Err("not your unit");
            }
            let Some(domain) = self.unit_army_domain(u) else {
                return Err("heroes, summons, animals and ships without a strength or cargo room are not in groups or fleets");
            };
            if units.first().is_some_and(|&f| self.unit_army_domain(f) != Some(domain)) {
                return Err("ships serve in fleets, land units in groups: not both at once");
            }
            let q = self.unit_plot_opt(u).ok_or("a unit is not on the map")?;
            if plot.is_some_and(|x| x != q) {
                return Err("the units are not on one plot");
            }
            plot = Some(q);
        }
        plot.ok_or("no units")
    }

    /// Forms a new army of `units` (army units of `p` on one plot), in one group of their own.
    pub fn army_form(&mut self, p: PlayerId, units: &[UnitId]) -> Result<ArmyId, &'static str> {
        let a = self.army_form_unsynced(p, units)?;
        self.player_army_sync(p);
        Ok(a)
    }

    /// [`Game::army_form`] without the army sync that follows it (the caller syncs): the starting
    /// squads form their armies before the other starting units get theirs, so they are the 1st
    /// and 2nd Army; the AI forms many at once (`armies::from_garrisons`).
    pub fn army_form_unsynced(&mut self, p: PlayerId, units: &[UnitId]) -> Result<ArmyId, &'static str> {
        self.army_units_plot(p, units)?;
        self.player_drop_unitless_armies(p);
        // An order: the units' waypoints end (waypoint.rs).
        for &u in units {
            self.unit_clear_waypoint(u);
        }
        let domain = self.unit_army_domain(units[0]).expect("army units");
        let a = self.army_create(p, domain);
        let first = units[0];
        // Units that are exactly one group already keep it (a ship or an army leaving port).
        let whole = self.units[first].group.filter(|&gr| self.groups.contains(gr)).filter(|&gr| {
            let members = &self.groups[gr].units;
            members.len() == units.len() && units.iter().all(|u| members.contains(u))
        });
        let grp = match whole {
            Some(gr) => gr,
            None => {
                self.unit_join_group(first, None, true);
                let grp = self.units[first].group.expect("joined a new group");
                for &u in &units[1..] {
                    self.unit_join_group(u, Some(grp), false);
                }
                grp
            }
        };
        for &u in units {
            self.units[u].army = Some(a);
        }
        self.armies[a].group = Some(grp);
        Ok(a)
    }

    /// Splits `units` (of one army) off into a new army.
    pub fn army_split(&mut self, p: PlayerId, units: &[UnitId]) -> Result<ArmyId, &'static str> {
        self.army_units_plot(p, units)?;
        self.army_form(p, units)
    }

    /// `units` (army units of `p`, from armies or a garrison) join army `into` on their plot. An
    /// army left without units is gone (the fleets escorting it escort `into`). A whole commissioned
    /// army joining one that is not takes it in instead: merging never ends a commission that no
    /// other army holds (docs/MUSTER.md, section 5).
    pub fn army_join(&mut self, p: PlayerId, units: &[UnitId], into: ArmyId) -> ArmyResult {
        self.army_check_join(p, units, into)?;
        if !self.armies[into].commissioned {
            let whole = units.iter().filter_map(|&u| self.units[u].army).find(|&a| {
                a != into && self.armies.get(a).is_some_and(|x| x.commissioned) && self.army_units(a).iter().all(|u| units.contains(u))
            });
            if let Some(a) = whole {
                let mut others: Vec<UnitId> = units.iter().copied().filter(|&u| self.units[u].army != Some(a)).collect();
                others.extend(self.army_units(into).into_iter().filter(|u| !units.contains(u)));
                return self.army_join(p, &others, a);
            }
        }
        // An order: the units' waypoints end (waypoint.rs).
        for &u in units {
            self.unit_clear_waypoint(u);
        }
        self.army_join_units(p, units, into)?;
        self.player_army_sync(p);
        Ok(())
    }

    /// Whether `units` may join army `into` ([`Game::army_join`]), else why not.
    fn army_check_join(&self, p: PlayerId, units: &[UnitId], into: ArmyId) -> ArmyResult {
        if !self.armies.contains(into) || self.armies[into].owner != p {
            return Err("no such group");
        }
        let plot = self.army_units_plot(p, units)?;
        if self.army_plot(into) != Some(plot) {
            return Err("the group is not on their plot");
        }
        if self.unit_army_domain(units[0]) != Some(self.armies[into].domain) {
            return Err("ships serve in fleets, land units in groups");
        }
        self.armies[into].group.ok_or("the group is not on the map")?;
        Ok(())
    }

    /// [`Game::army_join`] without the army sync (the caller settles the armies) and without
    /// ending waypoints: the explicit join, `into` keeping its name, order and counters.
    pub(crate) fn army_join_units(&mut self, p: PlayerId, units: &[UnitId], into: ArmyId) -> ArmyResult {
        if !self.armies.contains(into) || self.armies[into].owner != p {
            return Err("no such group");
        }
        let plot = self.army_units_plot(p, units)?;
        if self.army_plot(into) != Some(plot) {
            return Err("the group is not on their plot");
        }
        if self.unit_army_domain(units[0]) != Some(self.armies[into].domain) {
            return Err("ships serve in fleets, land units in groups");
        }
        let grp = self.armies[into].group.ok_or("the group is not on the map")?;
        let mut left: Vec<ArmyId> = Vec::new();
        for &u in units {
            if let Some(a) = self.units[u].army.filter(|&a| a != into) {
                if !left.contains(&a) {
                    left.push(a);
                }
            }
            self.unit_join_group(u, Some(grp), false);
            self.units[u].army = Some(into);
        }
        for a in left {
            if self.army_units(a).is_empty() {
                self.army_redirect(p, a, into);
            }
        }
        Ok(())
    }

    /// Merges army `from` into army `into` (both `p`'s, on one plot).
    pub fn army_merge(&mut self, p: PlayerId, from: ArmyId, into: ArmyId) -> ArmyResult {
        if from == into || !self.armies.contains(from) || self.armies[from].owner != p {
            return Err("no such groups");
        }
        let units = self.army_units(from);
        self.army_join(p, &units, into)
    }

    /// Moves `units` (army units of `p` in one of its cities) into that city's garrison.
    pub fn army_to_garrison(&mut self, p: PlayerId, units: &[UnitId]) -> ArmyResult {
        let plot = self.army_units_plot(p, units)?;
        if units.iter().any(|&u| self.unit_army_domain(u) == Some(ArmyDomain::Sea)) {
            return Err("ships have no garrison: disband the fleet in port");
        }
        let c = self.map.plots[plot].plot_city.filter(|&c| self.cities.contains(c) && self.cities[c].owner == p).ok_or("not in one of your cities")?;
        // An order: the units' waypoints end (waypoint.rs).
        for &u in units {
            self.unit_clear_waypoint(u);
        }
        // The garrison's own group (any group of garrison units there), else a new one.
        let garrison_group = self.city_garrison_units(c).into_iter().find(|u| !units.contains(u)).and_then(|u| self.units[u].group);
        for (i, &u) in units.iter().enumerate() {
            self.units[u].army = None;
            match garrison_group {
                Some(gr) => self.unit_join_group(u, Some(gr), false),
                None if i == 0 => self.unit_join_group(u, None, true),
                None => {
                    let gr = self.units[units[0]].group;
                    self.unit_join_group(u, gr, false);
                }
            }
        }
        self.player_army_sync(p);
        Ok(())
    }

    /// Renames army `a`.
    pub fn army_rename(&mut self, p: PlayerId, a: ArmyId, name: &str) -> ArmyResult {
        if !self.armies.contains(a) || self.armies[a].owner != p {
            return Err("no such group");
        }
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 40 {
            return Err("a name of 1 to 40 characters");
        }
        self.armies[a].name = name.to_string();
        Ok(())
    }

    /// Disbands army `a`: its units join the garrison of their city, or go to the nearest city of
    /// `p` they have a way to ([`Game::army_disband_city`]; a move order) and join its garrison
    /// there. A refusal changes nothing.
    pub fn army_disband(&mut self, p: PlayerId, a: ArmyId) -> ArmyResult {
        if !self.armies.contains(a) || self.armies[a].owner != p {
            return Err("no such group");
        }
        let c = self.army_disband_city(p, a)?;
        let here = self.army_plot(a) == Some(self.city_plot(c));
        let fleet = self.armies[a].domain == ArmyDomain::Sea;
        let units = self.army_units(a);
        if here && !fleet {
            // What `army_to_garrison` would refuse.
            self.army_units_plot(p, &units)?;
        }
        // Disbanded, it musters no more (muster.rs).
        self.army_muster_end(a, "the group disbanded");
        self.armies[a].station = Station::None;
        // Disbanded, it is no waypoint (waypoint.rs).
        self.army_waypoints_gone(a);
        if here {
            if fleet {
                // In port its ships are simply ships.
                for u in units {
                    self.units[u].army = None;
                }
                self.player_army_sync(p);
                return Ok(());
            }
            return self.army_to_garrison(p, &units);
        }
        self.armies[a].disband_to = Some(c);
        self.vassals_clean_waypoints();
        if let Some(grp) = self.armies[a].group {
            let (x, y) = (self.cities[c].x, self.cities[c].y);
            self.group_push_mission(grp, MissionType::MISSION_MOVE_TO, x, y, 0, false, false, None, None, None);
        }
        Ok(())
    }

    /// Unit `u`'s best upgrade (the highest rating, then the dearest): one it can afford now, or with
    /// `test_visible` one it could upgrade to with the gold.
    pub fn unit_best_upgrade(&self, u: UnitId, test_visible: bool) -> Option<UnitType> {
        self.d.units.keys().filter(|&t| self.unit_can_upgrade(u, Some(t), test_visible)).max_by_key(|&t| (self.d.units[t].rating(), self.d.units[t].production_cost, Reverse(t)))
    }

    /// Army `a`'s units in the order Upgrade all takes them: the most experienced first.
    pub fn army_upgrade_order(&self, a: ArmyId) -> Vec<UnitId> {
        let mut units = self.army_units(a);
        units.sort_by_key(|&u| (Reverse(self.units[u].experience), Reverse(self.units[u].level), u));
        units
    }

    /// Upgrades the units of army `a`, the most experienced first, each to its best upgrade while
    /// the gold lasts. Returns how many were upgraded.
    pub fn army_upgrade_all(&mut self, p: PlayerId, a: ArmyId) -> Result<i32, &'static str> {
        if !self.armies.contains(a) || self.armies[a].owner != p {
            return Err("no such group");
        }
        let mut done = 0;
        for u in self.army_upgrade_order(a) {
            if !self.units.contains(u) {
                continue;
            }
            if let Some(t) = self.unit_best_upgrade(u, false) {
                self.unit_upgrade(u, Some(t));
                done += 1;
            }
        }
        self.player_army_sync(p);
        Ok(done)
    }

    /// Where army `a` of `p` goes when disbanded: the city of `p` it stands in, else the nearest
    /// one (a fleet: the nearest port; plot distance, ties: the older city) that its group has a
    /// way to, of the nearest eight (a failed search covers all the ground the group can reach) and
    /// the nearest on its own land area or water beyond those; else why it cannot be disbanded.
    pub fn army_disband_city(&self, p: PlayerId, a: ArmyId) -> Result<CityId, &'static str> {
        const SEARCHED: usize = 8;
        let army = self.armies.get(a).filter(|ar| ar.owner == p).ok_or("no such group")?;
        let plot = self.army_plot(a).ok_or("the group is not on the map")?;
        if let Some(c) = self.map.plots[plot].plot_city.filter(|&c| self.cities.contains(c) && self.cities[c].owner == p) {
            return Ok(c);
        }
        let grp = army.group.ok_or("the group is not on the map")?;
        let fleet = army.domain == ArmyDomain::Sea;
        let (x, y) = self.map.xy(plot);
        let mut cities: Vec<(i32, CityId)> = self.players[p]
            .cities
            .iter()
            .filter(|&&c| self.cities.contains(c) && (!fleet || self.city_is_port(c)))
            .map(|&c| (self.plot_distance(x, y, self.cities[c].x, self.cities[c].y), c))
            .collect();
        if cities.is_empty() {
            return Err(if fleet { "You have no port." } else { "You have no city." });
        }
        cities.sort_unstable();
        // On the group's land area, or next to the fleet's water.
        let own_area = |c: CityId| {
            self.map.plots[plot].area.is_some_and(|ar| {
                let q = self.city_plot(c);
                if fleet { self.plot_is_adjacent_to_area(q, ar) } else { self.map.plots[q].area == Some(ar) }
            })
        };
        let near = cities.iter().take(SEARCHED).map(|&(_, c)| c);
        let beyond = cities.iter().skip(SEARCHED).map(|&(_, c)| c).find(|&c| own_area(c));
        let reached = near.chain(beyond).find(|&c| self.group_find_path(grp, plot, self.city_plot(c), 0).is_some());
        reached.ok_or(if fleet { "No way to your nearest ports." } else { "No way to your nearest cities." })
    }

    /// An army's name in messages ("the 2nd Army"; "a group" when it is gone).
    pub fn army_display_name(&self, a: ArmyId) -> String {
        match self.armies.get(a) {
            Some(army) => format!("the {}", army.name),
            None => "a group".to_string(),
        }
    }

    /// Whether units of `unit` are siege (`UNITCOMBAT_SIEGE`).
    pub fn unit_type_is_siege(&self, unit: UnitType) -> bool {
        let siege = self.d.ty::<UnitCombatType>("UNITCOMBAT_SIEGE");
        siege.is_some() && self.d.units[unit].unit_combat_type == siege
    }

    // ---------------------------------------------------------------------------------------
    // March estimates
    // ---------------------------------------------------------------------------------------

    /// The cost (in `MOVE_DENOMINATOR`ths of a move) for a unit of `unit_type` with `base_moves`
    /// of `team` to step from `from` to `to`: the rules' terrain and route costs without the
    /// unit's promotions (C++ `CvPlot::movementCost`, unit-free).
    fn march_step_cost(&self, team: TeamId, base_moves: i32, from: PlotIdx, to: PlotIdx) -> i32 {
        let d = self.d;
        let den = d.defines.move_denominator;
        let terrain = self.map.plots[to].terrain_type;
        let mut regular = match self.map.plots[to].feature_type {
            None => terrain.map_or(1, |t| d.terrains[t].movement_cost),
            Some(f) => d.features[f].movement_cost,
        };
        if self.plot_is_hills(to) {
            regular += d.defines.hills_extra_movement;
        }
        let regular = regular.clamp(1, base_moves.max(1)) * den;
        match (self.map.plots[from].route_type, self.map.plots[to].route_type) {
            (Some(a), Some(b)) => {
                let t = &self.teams[team];
                let route = (d.routes[a].movement_cost + t.route_change[a]).max(d.routes[b].movement_cost + t.route_change[b]);
                let flat = (d.routes[a].flat_movement_cost * base_moves).max(d.routes[b].flat_movement_cost * base_moves);
                regular.min(route.min(flat)).max(1)
            }
            _ => regular,
        }
    }

    /// An estimate of the march in turns of a unit of `unit_type` of `p` from `from` to `to` over
    /// land (terrain and roads; other units, borders and war ignored), or `None` when there is no
    /// land path. For choosing and showing; a unit's own moves follow the rules' path.
    pub fn march_turns(&self, p: PlayerId, unit_type: UnitType, from: PlotIdx, to: PlotIdx) -> Option<i32> {
        if from == to {
            return Some(0);
        }
        let team = self.players[p].team;
        let base_moves = self.d.units[unit_type].moves.max(1);
        let per_turn = base_moves * self.d.defines.move_denominator;
        // A ship (docs/NAVAL.md, 7.1): over water in its team's range, a move a plot.
        let sea = self.d.units[unit_type].domain_type == Some(DomainType::DOMAIN_SEA);
        // Dijkstra over land plots; ties by plot index (deterministic).
        let mut best: BTreeMap<PlotIdx, i32> = BTreeMap::new();
        let mut heap = BinaryHeap::new();
        best.insert(from, 0);
        heap.push(Reverse((0i32, from)));
        while let Some(Reverse((cost, q))) = heap.pop() {
            if q == to {
                // Whole turns: a march ends when the moves of its last turn run out.
                return Some((cost + per_turn - 1) / per_turn);
            }
            if best.get(&q).is_some_and(|&b| b < cost) {
                continue;
            }
            let (x, y) = self.map.xy(q);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let Some(n) = self.plot_xy(x, y, dx, dy) else { continue };
                    if sea {
                        let water = self.plot_is_water(n) && !self.plot_is_impassable(n) && self.plot_in_sea_range(team, n);
                        let port = self.map.plots[n].plot_city.is_some_and(|c| self.cities.contains(c) && self.players[self.cities[c].owner].team == team);
                        if !(water || port && n == to) {
                            continue;
                        }
                    } else if self.plot_is_water(n) || self.plot_is_impassable(n) {
                        continue;
                    }
                    let step = if sea { self.d.defines.move_denominator } else { self.march_step_cost(team, base_moves, q, n) };
                    let c = cost + step;
                    if best.get(&n).map_or(true, |&b| c < b) {
                        best.insert(n, c);
                        heap.push(Reverse((c, n)));
                    }
                }
            }
        }
        None
    }

    /// City `c` leaves its owner (captured, traded, flipped, razed: the start of `city_kill`): an
    /// army disbanding into it stays an army (its owner can disband it again; otherwise it would
    /// never reach a garrison), and it has no waypoint.
    pub fn city_army_lost(&mut self, c: CityId) {
        // The musters there end (muster.rs).
        self.city_musters_lost(c);
        let owner = self.cities[c].owner;
        for a in self.players[owner].armies.clone() {
            if self.armies[a].disband_to == Some(c) {
                self.armies[a].disband_to = None;
            }
        }
        // Its waypoint is not the new owner's (waypoint.rs).
        self.cities[c].waypoint = None;
    }
}

#[cfg(test)]
mod article_tests {
    use super::with_article;

    /// "a" takes the place of a name's own "The" (the audit's F1514).
    #[test]
    fn a_name_with_its_own_article_gets_no_second_one() {
        assert_eq!(with_article("Warrior"), "a Warrior");
        assert_eq!(with_article("Axeman"), "an Axeman");
        assert_eq!(with_article("The Black Wind"), "a Black Wind");
    }
}
