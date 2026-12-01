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

use ffh_data::*;

use super::{ArmyDomain, EscortTarget, Station};
use crate::game::Game;
use crate::ids::*;
use crate::structs::OrderKind;

/// Why a muster command is refused (bare rules text).
pub type MusterResult = Result<(), String>;

impl Game {
    // ---------------------------------------------------------------------------------------
    // Queries
    // ---------------------------------------------------------------------------------------

    /// Why army `a`'s Muster of city `c` no longer holds; `None`: it holds.
    fn muster_end_reason(&self, a: ArmyId, c: CityId) -> Option<&'static str> {
        let Some(army) = self.armies.get(a) else { return Some("the army is gone") };
        if !self.cities.contains(c) || self.cities[c].owner != army.owner {
            return Some("the city is lost");
        }
        if army.disband_to.is_some() {
            return Some("the army disbanded");
        }
        if army.domain != ArmyDomain::Land || self.army_plot(a) != Some(self.city_plot(c)) {
            return Some("the army left the city");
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
        let Some(army) = self.armies.get(a) else { return Some("No such army.") };
        if army.domain != ArmyDomain::Land {
            return Some("A fleet does not muster.");
        }
        if army.disband_to.is_some() {
            return Some("The army is disbanding.");
        }
        if self.army_units(a).iter().any(|&u| self.unit_is_cargo(u)) {
            return Some("The army is carried by ships.");
        }
        if self.army_plot(a).is_none() {
            return Some("The army is not on the map.");
        }
        let Some(c) = self.army_own_city(a) else { return Some("The army is not in one of your cities.") };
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
            return Some(format!("{name} does not serve in armies."));
        }
        if !self.city_can_train(c, unit, false, false, false, false) {
            return Some(format!("The city cannot train {name}."));
        }
        if self.city_ritual_in_progress(c).is_some() && self.city_lead_orders(c) == 0 {
            return Some("The city is performing a ritual.".to_string());
        }
        None
    }

    /// The turns the city army `a` stands in needs to train one unit of type `unit` (as the city
    /// screen's build list counts them); -1 when the army is not in one of its owner's cities.
    pub fn army_muster_turns(&self, a: ArmyId, unit: UnitType) -> i32 {
        match self.army_own_city(a) {
            Some(c) => self.city_production_turns_left_unit(c, unit, 0),
            None => -1,
        }
    }

    /// Army `a`'s unfinished picks in queue order: (index in its city's queue, unit type, turns
    /// left). Empty when it holds no Muster order.
    pub fn army_muster_picks(&self, a: ArmyId) -> Vec<(usize, UnitType, i32)> {
        let Some(Station::Muster(c)) = self.armies.get(a).map(|ar| ar.station) else { return Vec::new() };
        let Some(city) = self.cities.get(c) else { return Vec::new() };
        city.order_queue
            .iter()
            .enumerate()
            .filter(|(_, o)| o.muster == Some(a) && o.order_type == OrderType::ORDER_TRAIN)
            .map(|(i, o)| (i, UnitType::from_usize(o.data1 as usize), self.city_order_turns_left(c, i)))
            .collect()
    }

    // ---------------------------------------------------------------------------------------
    // Commands
    // ---------------------------------------------------------------------------------------

    /// Player `p`'s army `a` takes the Muster order in the city it stands in with `picks` (unit
    /// types, at least one; `ai`: the units' AI, `None` for each type's default), or adds them to
    /// the order it holds there. All the picks are placed or none.
    pub fn army_muster(&mut self, p: PlayerId, a: ArmyId, picks: &[UnitType], ai: Option<UnitAIType>) -> MusterResult {
        if !self.armies.contains(a) || self.armies[a].owner != p {
            return Err("No such army.".into());
        }
        if picks.is_empty() {
            return Err("No units picked.".into());
        }
        if let Some(why) = self.army_muster_refusal(a) {
            return Err(why.into());
        }
        let c = self.army_own_city(a).ok_or_else(|| "The army is not in one of your cities.".to_string())?;
        for &unit in picks {
            if let Some(why) = self.army_muster_pick_refusal(a, unit) {
                return Err(why);
            }
        }
        // The picks first: a refused one withdraws those placed, with the order untouched.
        let data2 = opt_to_i32(ai);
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
        for _ in &placed {
            self.tel_muster(p, "ordered");
        }
        if self.armies[a].station == Station::Muster(c) {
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
            Station::Muster(_) => self.army_muster_end(a, "the army left the city"),
            _ => self.armies[a].station = Station::None,
        }
        self.armies[a].station = Station::Muster(c);
        if let Some(grp) = self.armies[a].group.filter(|&g| self.groups.contains(g)) {
            self.group_clear_mission_queue(grp);
            self.group_set_activity_type(grp, ActivityType::ACTIVITY_SLEEP);
        }
        let (turn, at, name, city) = (self.game_turn(), (self.cities[c].x, self.cities[c].y), self.armies[a].name.clone(), self.d.text.name(&self.cities[c].name).to_string());
        self.log.msg_at(turn, Some(p), at, || format!("{name} musters in {city}."));
        Ok(())
    }

    /// Player `p` takes the pick at index `index` of the queue of the city army `a` musters in
    /// off; taking the last off ends the order.
    pub fn army_muster_remove(&mut self, p: PlayerId, a: ArmyId, index: usize) -> MusterResult {
        if !self.armies.contains(a) || self.armies[a].owner != p {
            return Err("No such army.".into());
        }
        let Station::Muster(c) = self.armies[a].station else { return Err("The army does not muster.".into()) };
        if !self.cities.contains(c) || self.cities[c].owner != p {
            return Err("The army does not muster.".into());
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
        let tail = match withdrawn {
            0 => String::new(),
            1 => " 1 order withdrawn.".to_string(),
            n => format!(" {n} orders withdrawn."),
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
        if self.army_muster_city(a) != Some(c) || self.cities[c].order_queue.iter().any(|o| o.muster == Some(a)) {
            return;
        }
        self.armies[a].station = Station::None;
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
            } else if !self.cities[c].order_queue.iter().any(|o| o.muster == Some(a)) {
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
                let holds = self.armies.get(a).is_some_and(|ar| ar.owner == p && ar.station == Station::Muster(c));
                if !holds {
                    self.city_pop_order(c, i as i32, false, true);
                    self.tel_muster(p, "withdrawn");
                }
            }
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
