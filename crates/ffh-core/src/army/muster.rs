//! The Muster order (this game's own rules; docs/MUSTER.md, section 3): a land army's standing
//! order to have units trained into it by the city it stands in, paid by that city.
//!
//! Rules as built:
//!
//! - **Who and where** ([`Game::army_muster_refusal`]): a land army (not a fleet, not disbanding,
//!   none of its units carried by ships) standing in a city of its owner that is not an outpost,
//!   not besieged and not in occupation. An army that already holds a Muster of that city may add
//!   picks there whatever the siege or occupation (one that begins after the order does not end
//!   it: the city trains as a besieged city does).
//! - **Picks** ([`Game::army_muster_pick_refusal`]): soldiers (`unit_type_is_army_unit`) the city
//!   can train; not while a ritual in progress leads its queue. Each pick is an order of the
//!   city's queue with `OrderData::muster` naming the army and `empire` set (in a governed city
//!   and in a city run by hand): it leads the queue, behind the lead orders already there, ahead
//!   of the city's own production, never repeats, and is paid and hurried as any order.
//! - **The order** ([`Game::army_muster`]): taken with at least one pick, or picks added to it. A
//!   command places all its picks or none. Taking it ends another standing order of the army
//!   (with that order's messages); the army's missions are cleared and its units sleep (their
//!   moves are not ended). `Station::Muster(city)` holds while the city is its owner's, the army
//!   stands on its tile and is not disbanding ([`Game::army_muster_city`]).
//! - **Delivery** (`city_pop_order`): a finished pick is created as any unit the city trains, then
//!   joins the army by the explicit join (the army keeps its name, group and order); it never
//!   follows the city's waypoint. If the muster no longer holds, it is an ordinary unit of the
//!   garrison. The last pick delivered ends the order (`muster complete`).
//! - **It ends** ([`Game::army_muster_end`]): a move order, its owner ending it
//!   (`army_set_station(.., Station::None)`), another standing order, the army leaving the city,
//!   disbanded, merged away or gone, the city leaving its owner, the last pick taken off
//!   ([`Game::army_muster_remove`]) or withdrawn otherwise. Its unfinished picks are withdrawn as
//!   any order is (the production put into the unit type stays in the city); the army is woken.
//! - **The check** ([`Game::player_muster_check`], in every army sync): a muster that no longer
//!   holds or has no pick left ends; a pick naming an army that no longer musters there is
//!   withdrawn.
//!
//! **The pool** (docs/MUSTER.md, section 6): a commissioned army's picks are its own
//! (`Army::muster_picks`, not in a city's queue), paid by every city of its owner:
//!
//! - **The levy** ([`Game::player_muster_update_levy`]): while a muster from the pool is active
//!   (it holds and is not paused: its city besieged, in occupation or in disorder), each city
//!   gives `Player::muster_levy_percent` of its production ([`Game::city_muster_levy`]):
//!   `MUSTER_POOL_PERCENT`, or the lower whole percent that covers what the musters still need.
//!   A city in disorder, an outpost, a city working a process and a player whose production is
//!   disabled give nothing. `city_production_difference` takes the levy off the city's hammers,
//!   and `city_do_production` adds it to `Player::muster_pool`.
//! - **Spending** ([`Game::player_muster_pool_turn`], after the cities produce): the active
//!   musters by (`muster_since`, army id), each taking what it still needs; a pick paid in full
//!   is trained by the muster's city ([`Game::city_train_unit`]) and joins the army, or is
//!   dropped when the city can no longer train it; the overflow goes on to the next pick. What
//!   is left of the pool is lost.
//! - Picks count in `Player::unit_class_making` as queued orders do. The army's units and picks
//!   together stay within its commission's places. Ending the muster drops the picks and the
//!   progress.

use ffh_data::*;

use super::{ArmyDomain, EscortTarget, Station};
use crate::game::Game;
use crate::ids::*;
use crate::structs::OrderKind;

/// Why a muster command is refused (bare rules text).
pub type MusterResult = Result<(), String>;

/// The class of unit type `unit`.
fn class_of(d: &GameData, unit: UnitType) -> UnitClassType {
    d.units[unit].unit_class_type.expect("a unit without a unit class")
}

impl Game {
    // ---------------------------------------------------------------------------------------
    // Queries
    // ---------------------------------------------------------------------------------------

    /// Why army `a`'s Muster of city `c` no longer holds; `None`: it holds.
    fn muster_end_reason(&self, a: ArmyId, c: CityId) -> Option<&'static str> {
        let Some(army) = self.armies.get(a) else { return Some("the group is gone") };
        if !self.cities.contains(c) || self.cities[c].owner != army.owner {
            return Some("the city is lost");
        }
        if army.disband_to.is_some() {
            return Some("the group disbanded");
        }
        if army.domain != ArmyDomain::Land || self.army_plot(a) != Some(self.city_plot(c)) {
            return Some("the group left the city");
        }
        None
    }

    /// The city of army `a`'s Muster order if it still holds: its station is `Muster(c)`, the
    /// city is its owner's and the army stands on its tile (and is not disbanding).
    pub fn army_muster_city(&self, a: ArmyId) -> Option<CityId> {
        match self.armies.get(a)?.station {
            Station::Muster(c) if self.muster_end_reason(a, c).is_none() => Some(c),
            _ => None,
        }
    }

    /// The city army `a` stands in, if it is its owner's.
    fn army_own_city(&self, a: ArmyId) -> Option<CityId> {
        let army = self.armies.get(a)?;
        let plot = self.army_plot(a)?;
        self.map.plots[plot].plot_city.filter(|&c| self.cities.contains(c) && self.cities[c].owner == army.owner)
    }

    /// Why army `a` cannot take the Muster order (or add picks to it) where it stands now; `None`
    /// if it can. An army that already holds a Muster of its city may add picks there even if the
    /// city has come under siege or occupation since.
    pub fn army_muster_refusal(&self, a: ArmyId) -> Option<&'static str> {
        let Some(army) = self.armies.get(a) else { return Some("No such group.") };
        if army.domain != ArmyDomain::Land {
            return Some("A fleet does not muster.");
        }
        if army.disband_to.is_some() {
            return Some("The group is disbanding.");
        }
        if self.army_units(a).iter().any(|&u| self.unit_is_cargo(u)) {
            return Some("The group is carried by ships.");
        }
        if self.army_plot(a).is_none() {
            return Some("The group is not on the map.");
        }
        let Some(c) = self.army_own_city(a) else { return Some("The group is not in one of your cities.") };
        if self.cities[c].outpost {
            return Some("An outpost trains no units.");
        }
        if self.army_muster_city(a) == Some(c) {
            return None;
        }
        if self.city_is_besieged(c) {
            return Some("The city is besieged.");
        }
        if self.city_is_occupation(c) {
            return Some("The city is in occupation.");
        }
        None
    }

    /// Why a unit of type `unit` cannot be picked now for army `a` in the city it stands in (the
    /// army's own refusal first); `None` if it can.
    pub fn army_muster_pick_refusal(&self, a: ArmyId, unit: UnitType) -> Option<String> {
        if let Some(why) = self.army_muster_refusal(a) {
            return Some(why.to_string());
        }
        let c = self.army_own_city(a)?;
        let name = self.d.text.name(&self.d.units[unit].base.description);
        if !self.unit_type_is_army_unit(unit) {
            return Some(format!("{name} does not serve in groups."));
        }
        if !self.city_can_train(c, unit, false, false, false, false) {
            return Some(format!("The city cannot train {name}."));
        }
        if self.armies[a].commissioned {
            // (The pool: the picks are not in the city's queue, and a ritual does not stop it.)
            let (cap, held) = (self.player_commission_places(self.armies[a].owner), self.army_muster_places(a));
            if held + 1 + self.d.units[unit].large as i32 > cap {
                return Some(format!("An army covers {cap} places. This army and its orders hold {held}."));
            }
            return None;
        }
        self.city_lead_order_refusal(c).map(str::to_owned)
    }

    /// The places army `a`'s units currently fill (a large unit 2).
    pub fn army_places(&self, a: ArmyId) -> i32 {
        self.army_units(a).iter().map(|&u| self.unit_squad_places(u)).sum()
    }

    /// The places army `a`'s units and its pool picks fill (a large unit 2).
    pub fn army_muster_places(&self, a: ArmyId) -> i32 {
        self.army_places(a) + self.armies[a].muster_picks.iter().map(|&(t, _)| 1 + self.d.units[t].large as i32).sum::<i32>()
    }

    /// Production cost of one unit of type `unit` in the city army `a` stands in (0 if not in one).
    pub fn army_muster_unit_cost(&self, a: ArmyId, unit: UnitType) -> i32 {
        let Some(c) = self.army_own_city(a) else { return 0 };
        self.city_production_needed_unit(c, unit)
    }

    /// Remaining instances of `unit`'s class that `a`'s owner may still queue/muster before hitting
    /// world, team, or national unit limits; `None` if unlimited.
    pub fn army_muster_unit_class_room(&self, a: ArmyId, unit: UnitType) -> Option<i32> {
        let p = self.armies.get(a)?.owner;
        let team = self.players[p].team;
        let class = class_of(self.d, unit);
        let uc = &self.d.unit_classes[class];
        let mut room: Option<i32> = None;
        let mut cap = |r: i32| {
            let r = r.max(0);
            room = Some(room.map_or(r, |cur| cur.min(r)));
        };
        if crate::utils::is_world_unit_class(self.d, class) {
            cap(uc.max_global_instances - (self.unit_class_created_count[class] + self.team_get_unit_class_making(team, class)));
        }
        if crate::utils::is_team_unit_class(self.d, class) {
            cap(uc.max_team_instances - (self.teams[team].unit_class_count[class] + self.team_get_unit_class_making(team, class)));
        }
        if crate::utils::is_national_unit_class(self.d, class) && !crate::utils::is_soft_limited_unit_class(self.d, class) {
            cap(uc.max_player_instances - (self.players[p].unit_class_count[class] + self.players[p].unit_class_making[class]));
        }
        room
    }

    /// Whether army `a` musters from the pool (docs/MUSTER.md, section 6): it is commissioned.
    pub fn army_muster_from_pool(&self, a: ArmyId) -> bool {
        self.armies.get(a).is_some_and(|ar| ar.commissioned)
    }

    /// Who pays army `a`'s muster, for the screens: `Paid by: Ithralia.` (the city it stands in)
    /// or `Paid by: the pool. Every city gives 30% of its production.`; empty when it is not in
    /// one of its owner's cities.
    pub fn army_muster_paid_by(&self, a: ArmyId) -> String {
        if self.army_muster_from_pool(a) {
            return format!("Paid by: the pool. Every city gives {}% of its production.", self.d.defines.muster_pool_percent);
        }
        match self.army_own_city(a) {
            Some(c) => format!("Paid by: {}.", self.d.text.name(&self.cities[c].name)),
            None => String::new(),
        }
    }

    /// The turns until the pool pays `cost` more production into a muster of player `p`
    /// (at `MUSTER_POOL_PERCENT`, at least 1); -1 when the pool would give nothing.
    pub fn muster_pool_turns(&self, p: PlayerId, cost: i32) -> i32 {
        let pool = self.player_muster_pool_full(p);
        if pool <= 0 {
            return -1;
        }
        ((cost.max(0) + pool - 1) / pool).max(1)
    }

    /// Standalone turns to train one unit of type `unit` for army `a`: from the full pool for a
    /// commissioned army, or from the city it stands in otherwise (-1 if no production or no city).
    pub fn army_muster_unit_turns(&self, a: ArmyId, unit: UnitType) -> i32 {
        let Some(c) = self.army_own_city(a) else { return -1 };
        if self.army_muster_from_pool(a) {
            return self.muster_pool_turns(self.armies[a].owner, self.city_production_needed_unit(c, unit));
        }
        self.city_production_turns_left_unit(c, unit, 0)
    }

    /// The turns the city army `a` stands in needs to train one unit of type `unit` (as the city
    /// screen's build list counts them); -1 when the army is not in one of its owner's cities.
    /// For an army that musters from the pool: the turns the pool takes to pay its picks so far
    /// and this one (-1: the pool gives nothing).
    pub fn army_muster_turns(&self, a: ArmyId, unit: UnitType) -> i32 {
        let Some(c) = self.army_own_city(a) else { return -1 };
        if self.army_muster_from_pool(a) {
            let army = &self.armies[a];
            let cost: i32 = army.muster_picks.iter().map(|&(t, _)| self.city_production_needed_unit(c, t)).sum::<i32>() + self.city_production_needed_unit(c, unit);
            return self.muster_pool_turns(army.owner, cost - army.muster_progress);
        }
        self.city_production_turns_left_unit(c, unit, 0)
    }

    /// Army `a`'s unfinished picks in queue order: (index in its city's queue, unit type, turns
    /// left). Empty when it holds no Muster order. For an army that musters from the pool: (its
    /// position in `Army::muster_picks`, unit type, the turns the pool takes to pay the picks up
    /// to and including it, -1: never).
    pub fn army_muster_picks(&self, a: ArmyId) -> Vec<(usize, UnitType, i32)> {
        let Some(Station::Muster(c)) = self.armies.get(a).map(|ar| ar.station) else { return Vec::new() };
        let Some(city) = self.cities.get(c) else { return Vec::new() };
        if self.army_muster_from_pool(a) {
            let army = &self.armies[a];
            let mut cost = -army.muster_progress;
            return army
                .muster_picks
                .iter()
                .enumerate()
                .map(|(i, &(t, _))| {
                    cost += self.city_production_needed_unit(c, t);
                    (i, t, self.muster_pool_turns(army.owner, cost))
                })
                .collect();
        }
        city.order_queue
            .iter()
            .enumerate()
            .filter(|(_, o)| o.muster == Some(a) && o.order_type == OrderType::ORDER_TRAIN)
            .map(|(i, o)| (i, UnitType::from_usize(o.data1 as usize), self.city_order_turns_left(c, i)))
            .collect()
    }

    /// Why a muster command of army `a` with `picks` is refused as a whole (all its picks are
    /// placed or none); `None` if it can be given. Each pick's own refusal
    /// ([`Game::army_muster_pick_refusal`]), then the picks together, each with the command's
    /// earlier picks counted: a unit class's limit, and for a commissioned army its commission's
    /// places.
    pub fn army_muster_command_refusal(&self, a: ArmyId, picks: &[UnitType]) -> Option<String> {
        if let Some(why) = self.army_muster_refusal(a) {
            return Some(why.to_string());
        }
        if picks.is_empty() {
            return Some("No units picked.".to_string());
        }
        let army = &self.armies[a];
        let (p, team) = (army.owner, self.players[army.owner].team);
        let (cap, held) = (self.player_commission_places(p), self.army_muster_places(a));
        let mut places = 0;
        let mut earlier: Vec<(UnitClassType, i32)> = Vec::new();
        for &unit in picks {
            if let Some(why) = self.army_muster_pick_refusal(a, unit) {
                return Some(why);
            }
            let name = self.d.text.name(&self.d.units[unit].base.description);
            let class = class_of(self.d, unit);
            let before = earlier.iter().find(|&&(k, _)| k == class).map_or(0, |&(_, n)| n);
            if before > 0 {
                let team_making = self.team_get_unit_class_making(team, class) + before;
                let player_making = self.players[p].unit_class_making[class] + before;
                if self.is_unit_class_maxed_out(class, team_making) || self.team_is_unit_class_maxed_out(team, class, team_making) || self.player_is_unit_class_maxed_out(p, class, player_making) {
                    return Some(format!("The unit limit does not allow {} more {name}.", before + 1));
                }
            }
            match earlier.iter_mut().find(|(k, _)| *k == class) {
                Some((_, n)) => *n += 1,
                None => earlier.push((class, 1)),
            }
            places += 1 + self.d.units[unit].large as i32;
            if army.commissioned && held + places > cap {
                return Some(format!("An army covers {cap} places. This army and its orders hold {held}."));
            }
        }
        None
    }

    // ---------------------------------------------------------------------------------------
    // Commands
    // ---------------------------------------------------------------------------------------

    /// Player `p`'s army `a` takes the Muster order in the city it stands in with `picks` (unit
    /// types, at least one; `ai`: the units' AI, `None` for each type's default), or adds them to
    /// the order it holds there. All the picks are placed or none.
    pub fn army_muster(&mut self, p: PlayerId, a: ArmyId, picks: &[UnitType], ai: Option<UnitAIType>) -> MusterResult {
        if !self.armies.contains(a) || self.armies[a].owner != p {
            return Err("No such group.".into());
        }
        if picks.is_empty() {
            return Err("No units picked.".into());
        }
        // (The whole command: a refused pick places none.)
        if let Some(why) = self.army_muster_command_refusal(a, picks) {
            return Err(why);
        }
        let c = self.army_own_city(a).ok_or_else(|| "The group is not in one of your cities.".to_string())?;
        let data2 = opt_to_i32(ai);
        if self.army_muster_from_pool(a) {
            // The pool's picks are the army's: each checked with the earlier ones counted (unit
            // class limits, the commission's places); a refused one drops those added.
            let before = self.armies[a].muster_picks.len();
            for &unit in picks {
                if let Some(why) = self.army_muster_pick_refusal(a, unit) {
                    for (t, _) in self.armies[a].muster_picks.split_off(before) {
                        self.players[p].unit_class_making[class_of(self.d, t)] -= 1;
                    }
                    return Err(why);
                }
                self.armies[a].muster_picks.push((unit, data2));
                self.players[p].unit_class_making[class_of(self.d, unit)] += 1;
            }
        } else {
            self.army_muster_place_in_queue(a, c, picks, data2)?;
        }
        for _ in picks {
            self.tel_muster(p, "ordered");
        }
        if self.armies[a].station == Station::Muster(c) {
            self.player_muster_update_levy(p);
            return Ok(());
        }
        // Taking it ends another standing order.
        match self.armies[a].station {
            Station::None => {}
            Station::Raid(rc) => {
                self.armies[a].station = Station::None;
                self.raid_order_ended(a, rc, "a muster order");
            }
            Station::Escort(target @ EscortTarget::Caravan(..)) => {
                self.armies[a].station = Station::None;
                self.caravan_escort_ended(a, target, "a muster order");
            }
            Station::Muster(_) => self.army_muster_end(a, "the group left the city"),
            _ => self.armies[a].station = Station::None,
        }
        self.armies[a].station = Station::Muster(c);
        self.armies[a].muster_since = self.game_turn();
        if let Some(grp) = self.armies[a].group.filter(|&g| self.groups.contains(g)) {
            self.group_clear_mission_queue(grp);
            self.group_set_activity_type(grp, ActivityType::ACTIVITY_SLEEP);
        }
        let (turn, at, name, city) = (self.game_turn(), (self.cities[c].x, self.cities[c].y), self.armies[a].name.clone(), self.d.text.name(&self.cities[c].name).to_string());
        self.log.msg_at(turn, Some(p), at, || format!("{name} musters in {city}."));
        self.player_muster_update_levy(p);
        Ok(())
    }

    /// The picks of a muster paid by city `c` (army `a`'s): lead orders of its queue, all or
    /// none.
    fn army_muster_place_in_queue(&mut self, a: ArmyId, c: CityId, picks: &[UnitType], data2: i32) -> MusterResult {
        for &unit in picks {
            if let Some(why) = self.army_muster_pick_refusal(a, unit) {
                return Err(why);
            }
        }
        // The picks first: a refused one withdraws those placed, with the order untouched.
        let mut placed: Vec<usize> = Vec::new();
        for &unit in picks {
            match self.city_push_order_kind(c, OrderType::ORDER_TRAIN, unit.i(), data2, false, false, false, false, OrderKind::Muster(a)) {
                Some(i) => placed.push(i),
                None => {
                    // (Each pick went behind the earlier ones: the last placed is the highest.)
                    for &i in placed.iter().rev() {
                        self.city_pop_order(c, i as i32, false, false);
                    }
                    let name = self.d.text.name(&self.d.units[unit].base.description);
                    return Err(format!("The city cannot train {name}."));
                }
            }
        }
        Ok(())
    }

    /// Player `p` takes the pick at index `index` of the queue of the city army `a` musters in
    /// off (for an army that musters from the pool: at position `index` of its picks; the
    /// progress stays with the muster); taking the last off ends the order.
    pub fn army_muster_remove(&mut self, p: PlayerId, a: ArmyId, index: usize) -> MusterResult {
        if !self.armies.contains(a) || self.armies[a].owner != p {
            return Err("No such group.".into());
        }
        let Station::Muster(c) = self.armies[a].station else { return Err("The group does not muster.".into()) };
        if !self.cities.contains(c) || self.cities[c].owner != p {
            return Err("The group does not muster.".into());
        }
        if self.army_muster_from_pool(a) {
            if index >= self.armies[a].muster_picks.len() {
                return Err("No such pick.".into());
            }
            let (t, _) = self.armies[a].muster_picks.remove(index);
            self.players[p].unit_class_making[class_of(self.d, t)] -= 1;
            self.tel_muster(p, "withdrawn");
            if self.armies[a].muster_picks.is_empty() {
                self.army_muster_end(a, "no orders left");
            }
            self.player_muster_update_levy(p);
            return Ok(());
        }
        if self.cities[c].order_queue.get(index).is_none_or(|o| o.muster != Some(a)) {
            return Err("No such pick.".into());
        }
        self.city_pop_order(c, index as i32, false, true);
        self.tel_muster(p, "withdrawn");
        if self.cities.contains(c) && !self.cities[c].order_queue.iter().any(|o| o.muster == Some(a)) {
            self.army_muster_end(a, "no orders left");
        }
        Ok(())
    }

    // ---------------------------------------------------------------------------------------
    // The end
    // ---------------------------------------------------------------------------------------

    /// Army `a`'s Muster order ends because of `why` ("a move order"): its station is none, every
    /// pick of it in its city's queue is withdrawn (the production put in stays with the unit
    /// type), its units are woken, and its owner is told. Nothing when it holds no Muster order.
    pub(crate) fn army_muster_end(&mut self, a: ArmyId, why: &str) {
        self.army_muster_end_as(a, why, true);
    }

    /// [`Game::army_muster_end`]; `choose`: a city whose queue the withdrawal empties chooses its
    /// production (not for a city leaving its owner).
    fn army_muster_end_as(&mut self, a: ArmyId, why: &str, choose: bool) {
        let Some(Station::Muster(c)) = self.armies.get(a).map(|ar| ar.station) else { return };
        let p = self.armies[a].owner;
        self.armies[a].station = Station::None;
        // The pool's picks are dropped, and the production put into the first is lost.
        let dropped = std::mem::take(&mut self.armies[a].muster_picks);
        self.armies[a].muster_progress = 0;
        for &(t, _) in &dropped {
            self.players[p].unit_class_making[class_of(self.d, t)] -= 1;
            self.tel_muster(p, "dropped");
        }
        let mut withdrawn = 0;
        if self.cities.contains(c) {
            // (From the back: the indices ahead stay valid.)
            let choose = choose && self.cities[c].owner == p;
            let mut i = self.cities[c].order_queue.len();
            while i > 0 {
                i -= 1;
                if !self.cities.contains(c) {
                    break;
                }
                if self.cities[c].order_queue.get(i).is_some_and(|o| o.muster == Some(a)) {
                    self.city_pop_order(c, i as i32, false, choose);
                    withdrawn += 1;
                }
            }
        }
        for _ in 0..withdrawn {
            self.tel_muster(p, "withdrawn");
        }
        // Its units wait for orders (a group that holds them still).
        if let Some(grp) = self.armies[a].group.filter(|&g| self.groups.contains(g)) {
            if self.groups[grp].units.iter().any(|&u| self.units[u].army == Some(a)) && self.groups[grp].activity_type == ActivityType::ACTIVITY_SLEEP {
                self.group_set_activity_type(grp, ActivityType::ACTIVITY_AWAKE);
            }
        }
        let name = self.armies[a].name.clone();
        let tail = match (withdrawn, dropped.len()) {
            (0, 0) => String::new(),
            (1, _) => " 1 order withdrawn.".to_string(),
            (0, 1) => " 1 order dropped.".to_string(),
            (0, n) => format!(" {n} orders dropped."),
            (n, _) => format!(" {n} orders withdrawn."),
        };
        let turn = self.game_turn();
        let why = why.to_string();
        match self.cities.get(c) {
            Some(city) => {
                let (at, city) = ((city.x, city.y), self.d.text.name(&city.name).to_string());
                self.log.msg_at(turn, Some(p), at, || format!("{name}: muster ended in {city} ({why}).{tail}"));
            }
            None => self.log.msg(turn, Some(p), || format!("{name}: muster ended ({why}).{tail}")),
        }
        if !dropped.is_empty() {
            self.player_muster_update_levy(p);
        }
    }

    /// Whether army `a` has a pick left of its Muster of city `c` (its own picks when it musters
    /// from the pool, else orders in the city's queue).
    fn army_muster_has_picks(&self, a: ArmyId, c: CityId) -> bool {
        if self.army_muster_from_pool(a) {
            return !self.armies[a].muster_picks.is_empty();
        }
        self.cities.get(c).is_some_and(|city| city.order_queue.iter().any(|o| o.muster == Some(a)))
    }

    // ---------------------------------------------------------------------------------------
    // Delivery (the train hook in `city_pop_order`)
    // ---------------------------------------------------------------------------------------

    /// Unit `u`, just trained by city `c` for army `a`'s muster: it joins the army if the muster
    /// holds there and it can serve in it (the explicit join); else it stays, an ordinary unit of
    /// the garrison. It never follows the city's waypoint.
    pub(crate) fn city_muster_deliver(&mut self, c: CityId, u: UnitId, a: ArmyId) {
        if self.army_muster_city(a) != Some(c) || self.units[u].owner != self.armies[a].owner || self.unit_army_domain(u) != Some(self.armies[a].domain) {
            return;
        }
        let p = self.units[u].owner;
        if self.army_join_units(p, &[u], a).is_ok() && self.units.contains(u) && self.units[u].army == Some(a) && self.units[u].group == self.armies[a].group {
            self.tel_muster(p, "delivered");
            let (turn, name, to) = (self.game_turn(), self.d.text.name(&self.d.units[self.units[u].unit_type].base.description).to_string(), self.army_display_name(a));
            let at = (self.cities[c].x, self.cities[c].y);
            self.log.msg_at(turn, Some(p), at, || format!("{name} joined {to}."));
        }
    }

    /// City `c` finished a pick of army `a` (after the order left its queue): with no pick of it
    /// left, a muster that holds is complete; the army wakes.
    pub(crate) fn city_muster_after_delivery(&mut self, c: CityId, a: ArmyId) {
        if self.army_muster_city(a) != Some(c) || self.army_muster_has_picks(a, c) {
            return;
        }
        self.armies[a].station = Station::None;
        self.armies[a].muster_progress = 0;
        if let Some(grp) = self.armies[a].group.filter(|&g| self.groups.contains(g)) {
            self.group_set_activity_type(grp, ActivityType::ACTIVITY_AWAKE);
        }
        let (turn, p, name, city) = (self.game_turn(), self.armies[a].owner, self.armies[a].name.clone(), self.d.text.name(&self.cities[c].name).to_string());
        let at = (self.cities[c].x, self.cities[c].y);
        self.log.msg_at(turn, Some(p), at, || format!("{name}: muster complete in {city}."));
    }

    // ---------------------------------------------------------------------------------------
    // The check (every army sync) and the hooks
    // ---------------------------------------------------------------------------------------

    /// Player `p`'s musters, checked in every army sync: a muster that no longer holds or has no
    /// pick left ends; a pick in one of its cities naming an army that does not muster there is
    /// withdrawn.
    pub(crate) fn player_muster_check(&mut self, p: PlayerId) {
        let musters: Vec<(ArmyId, CityId)> = self.players[p]
            .armies
            .iter()
            .filter_map(|&a| match self.armies.get(a).map(|ar| ar.station) {
                Some(Station::Muster(c)) => Some((a, c)),
                _ => None,
            })
            .collect();
        let tagged = self.players[p].cities.iter().any(|&c| self.cities.get(c).is_some_and(|city| city.order_queue.iter().any(|o| o.muster.is_some())));
        if musters.is_empty() && !tagged {
            return;
        }
        for (a, c) in musters {
            if let Some(why) = self.muster_end_reason(a, c) {
                self.army_muster_end(a, why);
            } else if !self.army_muster_has_picks(a, c) {
                self.army_muster_end(a, "no orders left");
            }
        }
        if !tagged {
            return;
        }
        for c in self.players[p].cities.clone() {
            let Some(city) = self.cities.get(c) else { continue };
            if city.owner != p {
                continue;
            }
            let mut i = city.order_queue.len();
            while i > 0 {
                i -= 1;
                if !self.cities.contains(c) {
                    break;
                }
                let Some(a) = self.cities[c].order_queue.get(i).and_then(|o| o.muster) else { continue };
                let holds = self.armies.get(a).is_some_and(|ar| ar.owner == p && ar.station == Station::Muster(c) && !ar.commissioned);
                if !holds {
                    self.city_pop_order(c, i as i32, false, true);
                    self.tel_muster(p, "withdrawn");
                }
            }
        }
    }

    /// Settles `p`'s armies if one that musters no longer stands in its city: for after the delayed
    /// deaths, which send an immortal to its capital and take a unit a rival bought or turned,
    /// also on another player's turn.
    pub(crate) fn player_settle_left_musters(&mut self, p: PlayerId) {
        let left = self.players[p].armies.iter().any(|&a| match self.armies.get(a).map(|ar| ar.station) {
            Some(Station::Muster(c)) => self.muster_end_reason(a, c).is_some(),
            _ => false,
        });
        if left {
            self.player_army_sync(p);
        }
    }

    /// City `c` leaves its owner (`city_army_lost`): the musters there end, their picks withdrawn
    /// (the city chooses nothing).
    pub(crate) fn city_musters_lost(&mut self, c: CityId) {
        let owner = self.cities[c].owner;
        for a in self.players[owner].armies.clone() {
            if self.armies.get(a).is_some_and(|ar| ar.station == Station::Muster(c)) {
                self.army_muster_end_as(a, "the city is lost", false);
            }
        }
        // (Any pick left over, of an army that no longer musters there.)
        let mut i = self.cities[c].order_queue.len();
        while i > 0 {
            i -= 1;
            if self.cities.contains(c) && self.cities[c].order_queue.get(i).is_some_and(|o| o.muster.is_some()) {
                self.city_pop_order(c, i as i32, false, false);
            }
        }
    }
}

// -------------------------------------------------------------------------------------------
// The pool (docs/MUSTER.md, section 6)
// -------------------------------------------------------------------------------------------

impl Game {
    /// Whether the muster of city `c` is paused: the city besieged, in occupation or in disorder.
    fn muster_paused(&self, c: CityId) -> bool {
        self.city_is_besieged(c) || self.city_is_occupation(c) || self.city_is_disorder(c)
    }

    /// Why army `a`'s pool muster is currently paused (`besieged`, `in occupation`, or `in
    /// disorder`), or `None` if it is not a paused pool muster.
    pub fn army_muster_paused(&self, a: ArmyId) -> Option<&'static str> {
        if !self.army_muster_from_pool(a) || self.armies[a].muster_picks.is_empty() {
            return None;
        }
        let c = self.army_muster_city(a)?;
        if self.city_is_besieged(c) {
            Some("besieged")
        } else if self.city_is_occupation(c) {
            Some("in occupation")
        } else if self.city_is_disorder(c) {
            Some("in disorder")
        } else {
            None
        }
    }

    /// Player `p`'s active musters from the pool, the oldest first (`muster_since`, then the
    /// army's id): commissioned armies with picks whose muster holds and is not paused.
    pub fn player_pool_musters(&self, p: PlayerId) -> Vec<ArmyId> {
        let mut musters: Vec<ArmyId> = self.players[p]
            .armies
            .iter()
            .copied()
            .filter(|&a| self.armies.get(a).is_some_and(|ar| ar.commissioned && !ar.muster_picks.is_empty()))
            .filter(|&a| self.army_muster_city(a).is_some_and(|c| !self.muster_paused(c)))
            .collect();
        musters.sort_by_key(|&a| (self.armies[a].muster_since, a));
        musters
    }

    /// Army `a`'s 1-based position in its owner's active pool queue and the queue length, or `None`
    /// if it is not actively mustering from the pool.
    pub fn army_muster_pool_position(&self, a: ArmyId) -> Option<(usize, usize)> {
        let p = self.armies.get(a)?.owner;
        let list = self.player_pool_musters(p);
        let pos = list.iter().position(|&x| x == a)?;
        Some((pos + 1, list.len()))
    }

    /// Remaining production needed by active pool musters older than army `a` (ahead of it in the
    /// pool queue). If `a` is not yet mustering from the pool, returns the total remaining need of
    /// all currently active pool musters.
    pub fn army_muster_pool_ahead_cost(&self, a: ArmyId) -> i32 {
        let Some(army) = self.armies.get(a) else { return 0 };
        if !army.commissioned {
            return 0;
        }
        let mut ahead = 0;
        for b in self.player_pool_musters(army.owner) {
            if b == a {
                break;
            }
            ahead += self.army_muster_need(b);
        }
        ahead
    }

    /// What army `a`'s muster from the pool still needs: its picks' cost in its city less its
    /// progress (0 when it does not muster).
    pub fn army_muster_need(&self, a: ArmyId) -> i32 {
        let Some(c) = self.army_muster_city(a) else { return 0 };
        let army = &self.armies[a];
        let cost: i32 = army.muster_picks.iter().map(|&(t, _)| self.city_production_needed_unit(c, t)).sum();
        (cost - army.muster_progress).max(0)
    }

    /// What city `c` gives the pool at `percent` of its production: nothing from a city in
    /// disorder, an outpost, a city working a process, or a player whose production is disabled;
    /// else `city_yield_rate` of production × `percent` / 100.
    fn city_muster_levy_at(&self, c: CityId, percent: i32) -> i32 {
        if percent <= 0 {
            return 0;
        }
        let city = &self.cities[c];
        if city.outpost || self.players[city.owner].disable_production > 0 || self.city_is_disorder(c) || self.city_is_production_process(c) {
            return 0;
        }
        self.city_yield_rate(c, YieldType::YIELD_PRODUCTION) * percent / 100
    }

    /// What city `c` gives the pool this turn (its owner's `muster_levy_percent`; 0 while no
    /// muster from the pool is active). `city_production_difference` takes it off its hammers.
    pub fn city_muster_levy(&self, c: CityId) -> i32 {
        let percent = self.players[self.cities[c].owner].muster_levy_percent;
        if percent <= 0 {
            return 0;
        }
        self.city_muster_levy_at(c, percent)
    }

    /// What player `p`'s cities would give the pool in a turn at the full percent
    /// (`MUSTER_POOL_PERCENT`).
    pub fn player_muster_pool_full(&self, p: PlayerId) -> i32 {
        let full = self.d.defines.muster_pool_percent;
        self.players[p].cities.iter().filter(|&&c| self.cities.contains(c)).map(|&c| self.city_muster_levy_at(c, full)).sum()
    }

    /// Sets player `p`'s `muster_levy_percent`: 0 with no active muster from the pool or nothing
    /// needed; else the lowest whole percent at which what the cities give (each city's rounded
    /// down) covers what the active musters need, at most `MUSTER_POOL_PERCENT` (the full percent
    /// when the cities would give nothing). Called after every muster and commission change and
    /// before its cities produce.
    pub fn player_muster_update_levy(&mut self, p: PlayerId) {
        let full = self.d.defines.muster_pool_percent;
        let need: i32 = self.player_pool_musters(p).iter().map(|&a| self.army_muster_need(a)).sum();
        let percent = if need <= 0 {
            0
        } else {
            // (What each city gives at 100%: its production, or 0 for a city that gives nothing.)
            let rates: Vec<i32> = self.players[p].cities.iter().filter(|&&c| self.cities.contains(c)).map(|&c| self.city_muster_levy_at(c, 100)).collect();
            (1..full).find(|&percent| rates.iter().map(|&r| r * percent / 100).sum::<i32>() >= need).unwrap_or(full)
        };
        self.players[p].muster_levy_percent = percent;
    }

    /// The pool's calculation for a tooltip (docs/PLAY_DESIGN.md 4.9): a line per giving city
    /// (`Ithralia: 30% × 24 = 7.`), then `Pool: 31 per turn.`; at the percent in play (the full
    /// one while no muster from the pool is active).
    pub fn player_muster_pool_calc(&self, p: PlayerId) -> Vec<String> {
        let percent = match self.players[p].muster_levy_percent {
            0 => self.d.defines.muster_pool_percent,
            n => n,
        };
        let mut lines = Vec::new();
        let mut total = 0;
        for &c in &self.players[p].cities {
            if !self.cities.contains(c) {
                continue;
            }
            let city = &self.cities[c];
            if city.outpost || self.players[p].disable_production > 0 || self.city_is_disorder(c) || self.city_is_production_process(c) {
                continue;
            }
            let rate = self.city_yield_rate(c, YieldType::YIELD_PRODUCTION);
            let give = rate * percent / 100;
            total += give;
            lines.push(format!("{}: {percent}% × {rate} = {give}.", self.d.text.name(&city.name)));
        }
        lines.push(format!("Pool: {total} per turn."));
        lines
    }

    /// Player `p`'s pool is spent (in its turn processing, after its cities produced): the active
    /// musters, the oldest first, each take what they still need; while a muster's progress
    /// covers its first pick, the pick is trained by its city and joins the army, or is dropped
    /// when the city can no longer train it (its production stays for the next pick). What is
    /// left of the pool is lost; then the levy is set again.
    pub fn player_muster_pool_turn(&mut self, p: PlayerId) {
        let mut pool = self.players[p].muster_pool;
        self.players[p].muster_pool = 0;
        if pool > 0 {
            for a in self.player_pool_musters(p) {
                if pool <= 0 {
                    break;
                }
                let take = pool.min(self.army_muster_need(a));
                if take <= 0 || !self.armies.contains(a) {
                    continue;
                }
                pool -= take;
                self.armies[a].muster_progress += take;
                self.army_muster_pool_deliver(p, a);
            }
        }
        self.player_muster_update_levy(p);
        self.player_commission_promotions(p);
    }

    /// Army `a`'s muster from the pool delivers the picks its progress covers, in order.
    fn army_muster_pool_deliver(&mut self, p: PlayerId, a: ArmyId) {
        loop {
            let Some(c) = self.army_muster_city(a) else { return };
            let Some(&(unit, ai)) = self.armies[a].muster_picks.first() else { return };
            let cost = self.city_production_needed_unit(c, unit);
            if self.armies[a].muster_progress < cost {
                return;
            }
            // (The pick is counted as in the making: `continue`.)
            let can = self.city_can_train(c, unit, true, false, false, false);
            self.armies[a].muster_picks.remove(0);
            self.players[p].unit_class_making[class_of(self.d, unit)] -= 1;
            if can {
                self.armies[a].muster_progress -= cost;
                let Some(u) = self.city_train_unit(c, unit, opt_from_i32(ai)) else { return };
                if self.units.contains(u) && self.cities.contains(c) && self.armies.contains(a) {
                    self.city_muster_deliver(c, u, a);
                }
            } else {
                self.tel_muster(p, "dropped");
                let (turn, at, name) = (self.game_turn(), (self.cities[c].x, self.cities[c].y), self.armies[a].name.clone());
                let (city, what) = (self.d.text.name(&self.cities[c].name).to_string(), self.d.text.name(&self.d.units[unit].base.description).to_string());
                self.log.msg_at(turn, Some(p), at, || format!("{name}: {city} cannot train {what}. The order is dropped."));
            }
            if !self.armies.contains(a) || !self.cities.contains(c) {
                return;
            }
            if self.armies[a].muster_picks.is_empty() {
                // The last pick delivered: the muster is complete (dropped: it ends).
                if can {
                    self.city_muster_after_delivery(c, a);
                } else {
                    self.army_muster_end(a, "no orders left");
                }
                return;
            }
        }
    }
}
