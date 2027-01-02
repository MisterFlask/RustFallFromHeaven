//! The great-person cards that act in battles and at walls (docs/CARDS.md; the batch "battle
//! arms"), on `Game`: what the defended city's buildings, the units' types and their promotions
//! give an engagement's fighters ([`Game::engage_arms_setup`], called at the end of every set-up,
//! so the real fight and the preview see the same), the defended city's pre-battle damage
//! ([`Game::engage_arms_opening`]), the guards' resistance a building gives, the attacker's first
//! round on an improvement, a unit's bombard range and the element of its attack. The resolver's side is
//! `formation::arms_cards`.
//!
//! | Card | Key | Here |
//! |---|---|---|
//! | Thunderhead Tower | `pre_battle_damage` | [`Game::engage_arms_opening`] |
//! | Arcane Fortress | `guard_ranged_resist` | the city's guards' `ranged_resist`; [`Game::city_guard_ranged_resist`] for map bombards |
//! | Moat | `hold_melee_passes` | the attackers' `hold_melee_passes` in the first battle at the city each turn |
//! | Trench | `engagement_attacker_first_round_percent` | [`Game::engage_arms_attacker_first_round`] |
//! | Siege Colossus | `engage_first_pass`, `bombard_range`, `bombard_besieges` | the fighter's `first_pass`; [`Game::unit_bombard_plots`] |
//! | Last Stand Hymn | `last_stand_damage` | the defenders' `last_stand_pct` |
//! | Wardance | `first_melee_pattern` | the fighter's `first_melee_pattern` |
//! | Templar | `heal_behind`, `unit_classes` | the fighter's `heal_behind` |
//! | The Unconquered City | `never_lost_damage` | the defenders' pairs' percentage |
//! | Elemental Forge | `attack_damage_type`, `exclusive_with` | [`Game::engage_arms_attack`] |

use ffh_data::*;

use super::engage::Setup;
use super::formation::{FighterIdx, Side};
use super::report::{LogEvent, LogFighter};
use super::sink::Sink;
use crate::game::Game;
use crate::ids::*;

/// The bonuses decided by the formation at deployment. A battle log records
/// those cells even if the unit has since moved or died.
#[derive(Clone, Copy, Debug, Default)]
pub struct AshDrill {
    officer: bool,
    same_lane: bool,
    battery: bool,
}

impl AshDrill {
    const OFFICER_ACCURACY: i32 = 15;
    const LANE_ACCURACY: i32 = 10;
    /// Points of magic defence.
    const MAGIC_DEFENSE: i32 = 3;
    /// Points of attack.
    const BATTERY: i32 = 4;

    pub fn accuracy(self) -> i32 {
        Self::OFFICER_ACCURACY * i32::from(self.officer) + Self::LANE_ACCURACY * i32::from(self.same_lane)
    }

    pub fn speed(self) -> i32 {
        i32::from(self.officer)
    }

    pub fn magic_defense_x100(self, base: i32) -> i32 {
        base + Self::MAGIC_DEFENSE * 100 * i32::from(self.officer)
    }

    pub fn attack_x100(self, base: i32) -> i32 {
        base + Self::BATTERY * 100 * i32::from(self.battery)
    }

    /// Explain the battle values, after both the unit's own modifiers and drill.
    pub fn calc(self, accuracy: i32) -> Vec<String> {
        if self.battery {
            return vec![
                format!("An Ashen Seraph directs the battery (+{} ATK).", Self::BATTERY),
                format!("Accuracy {accuracy} before evasion and the bombardment penalty."),
            ];
        }
        if self.accuracy() == 0 {
            return Vec::new();
        }
        let mut line = format!("Accuracy {}", accuracy - self.accuracy());
        if self.officer {
            line.push_str(&format!(" + {} (officer)", Self::OFFICER_ACCURACY));
        }
        if self.same_lane {
            line.push_str(&format!(" + {} (infantry in the same lane)", Self::LANE_ACCURACY));
        }
        let mut lines = vec![format!("{line} = {accuracy}.")];
        if self.officer {
            lines.push(format!("Officer drill also gives +{} Magic Defense and +{} Speed.", Self::MAGIC_DEFENSE, self.speed()));
        }
        lines
    }
}

impl Game {
    /// The city on plot `to`, if any.
    fn engage_arms_city(&self, to: PlotIdx) -> Option<CityId> {
        self.map.plots[to].plot_city.filter(|&c| self.cities.contains(c))
    }

    /// The most any building of city `c` gives of a battle key (`f`), 0 for none.
    pub fn city_battle_max(&self, c: CityId, f: impl Fn(&BuildingBattle) -> i32) -> i32 {
        let d = self.d;
        d.buildings.keys().filter(|&b| d.buildings[b].battle.any() && self.city_num_building(c, b) > 0).map(|b| f(&d.buildings[b].battle)).max().unwrap_or(0).max(0)
    }

    /// Whether city `c` has never changed hands: never lost, and its original owner owns it.
    pub fn city_never_lost(&self, c: CityId) -> bool {
        let city = &self.cities[c];
        city.never_lost && city.original_owner == city.owner
    }

    /// Whether no battle has been fought at city `c` this game turn (the battle reports of the
    /// current turn are always kept).
    pub fn city_first_battle_this_turn(&self, c: CityId) -> bool {
        let (plot, turn) = (self.city_plot(c), self.game_turn());
        !self.battle_reports.iter().rev().take_while(|r| r.turn >= turn).any(|r| r.turn == turn && r.plot == plot)
    }

    /// Percent less damage city `c`'s guards take from bombards, BOMBARD and SHOOT
    /// (`guard_ranged_resist`, the Arcane Fortress), at most 100.
    pub fn city_guard_ranged_resist(&self, c: CityId) -> i32 {
        self.city_battle_max(c, |b| b.guard_ranged_resist).min(100)
    }

    /// The battle keys of the cards on a set-up (module comment): each committed unit's type's
    /// first-pass action and its promotions' first melee pattern and heal behind; the defended
    /// city's hold on the attacker's melee (the first battle there this turn), its last stand,
    /// its guards' resistance to shots and bombards, and its defenders' damage while it has never
    /// changed hands.
    pub(crate) fn engage_arms_setup(&self, setup: &mut Setup) {
        let d = self.d;
        for i in 0..setup.units.len() {
            let u = setup.units[i];
            let unit = &self.units[u];
            let a = &mut setup.fighters[i].arms;
            a.first_pass = d.units[unit.unit_type].engage_first_pass;
            for p in d.battle_promotions.iter().copied().filter(|&p| unit.has_promotion[p]) {
                let info = &d.promotions[p];
                a.first_melee_pattern = a.first_melee_pattern.or(info.first_melee_pattern);
                a.heal_behind = a.heal_behind.max(info.heal_behind.max(0) * 100);
            }
        }
        self.engage_arms_weather(setup);
        self.engage_ash_drill(setup);
        let Some(c) = self.engage_arms_city(setup.ctx.to) else { return };
        let hold = if self.city_first_battle_this_turn(c) { self.city_battle_max(c, |b| b.hold_melee_passes) } else { 0 };
        let last = self.city_battle_max(c, |b| b.last_stand_damage);
        let resist = self.city_guard_ranged_resist(c);
        let never = if self.city_never_lost(c) { self.city_battle_max(c, |b| b.never_lost_damage) } else { 0 };
        let n = setup.fighters.len();
        for i in 0..n {
            let guard = self.unit_guard_city(setup.units[i]) == Some(c);
            let a = &mut setup.fighters[i].arms;
            match setup.sides[i] {
                Side::Attacker => a.hold_melee_passes = hold,
                Side::Defender => {
                    a.last_stand_pct = last;
                    // (With a Storm's resistance, the two combine.)
                    if guard {
                        a.ranged_resist = 100 - (100 - a.ranged_resist) * (100 - resist) / 100;
                    }
                }
            }
        }
        if never > 0 {
            for h in (0..n).filter(|&h| setup.sides[h] == Side::Defender) {
                for t in (0..n).filter(|&t| setup.sides[t] == Side::Attacker) {
                    let p = &mut setup.pairs[h * n + t];
                    p.pct = (p.pct.max(0) as i64 * (100 + never) as i64 / 100) as i32;
                }
            }
        }
    }

    /// Other committed fighters on this side, in their original lanes. Multiple
    /// officers or companions of the same kind never stack.
    fn ash_drill(&self, ty: UnitType, lane: u8, friends: impl Iterator<Item = (UnitType, u8)>) -> AshDrill {
        let mut drill = AshDrill::default();
        if !self.ash_ordnance(ty) {
            return drill;
        }
        let name = self.d.units[ty].base.type_.as_str();
        for (other, other_lane) in friends {
            let ally = self.d.units[other].base.type_.as_str();
            if name == "UNIT_PEOPLES_CANNON" {
                drill.battery |= ally == "UNIT_ASHEN_SERAPH";
            } else {
                drill.officer |= matches!(ally, "UNIT_SARIEL" | "UNIT_ASHEN_SERAPH" | "UNIT_CINDER_ANGEL");
                drill.same_lane |= name == "UNIT_FUSILIER" && other_lane == lane && self.ash_ordnance(other) && ally != "UNIT_PEOPLES_CANNON";
            }
        }
        drill
    }

    /// Read only the placed fighters known to the plan or recorded in the
    /// replay. A hidden defender or a reserve cannot lend a bonus here.
    pub fn engagement_drill(&self, fighters: &[LogFighter], i: usize) -> AshDrill {
        let f = &fighters[i];
        let Some((lane, _)) = f.place else { return AshDrill::default() };
        let friends = fighters
            .iter()
            .enumerate()
            .filter(|&(j, other)| j != i && other.side == f.side)
            .filter_map(|(_, other)| Some((other.unit_type, other.place?.0)));
        self.ash_drill(f.unit_type, lane, friends)
    }

    /// Pair strengths use ten units per point on a fighter's sheet. Apply the
    /// same drill once at deployment for the forecast and for the real battle.
    fn engage_ash_drill(&self, setup: &mut Setup) {
        let n = setup.units.len();
        for i in 0..n {
            let side = setup.sides[i];
            let ty = |j: usize| self.units[setup.units[j]].unit_type;
            let friends = setup.of(side).filter(|&j| j != i).map(|j| (ty(j), setup.places[j].0));
            let drill = self.ash_drill(ty(i), setup.places[i].0, friends);
            if drill.battery {
                setup.fighters[i].a = drill.attack_x100(setup.fighters[i].a);
                for j in setup.of(side.other()) {
                    let pair = &mut setup.pairs[i * n + j];
                    pair.a = drill.attack_x100(pair.a);
                }
            }
            if drill.officer {
                setup.fighters[i].speed += drill.speed();
                for j in setup.of(side.other()) {
                    let pair = &mut setup.pairs[j * n + i];
                    pair.md = drill.magic_defense_x100(pair.md);
                }
            }
            setup.fighters[i].accuracy += drill.accuracy();
        }
    }

    /// The Weather Engine's weathers on a set-up's battle plot (docs/CARDS.md): under a Storm every
    /// fighter takes half the damage of SHOOT and BOMBARD (an Arcane Fortress's guards combine it
    /// with theirs); under a Fog no fighter shoots in the battle's first pass.
    fn engage_arms_weather(&self, setup: &mut Setup) {
        use crate::structs::AreaEffectKind;
        if self.area_effects.is_empty() {
            return;
        }
        let to = setup.ctx.to;
        let storm = self.plot_has_weather(to, AreaEffectKind::Storm);
        let fog = self.plot_has_weather(to, AreaEffectKind::Fog);
        for f in setup.fighters.iter_mut() {
            if storm {
                f.arms.ranged_resist = 100 - (100 - f.arms.ranged_resist) * (100 - crate::ffh::cards::world_spells_2::STORM_RANGED_PERCENT) / 100;
            }
            if fog {
                f.arms.hold_shot_passes = f.arms.hold_shot_passes.max(1);
            }
        }
    }

    /// The defended city's pre-battle damage (`pre_battle_damage`, the Thunderhead Tower) on a
    /// set-up's battle, after the opening (not in a later battle of an assault: assault.rs): each building's row of the attacker's committed units
    /// that did not sit out loses its percent of max HP, less its resistance to the damage type,
    /// never below 1 HP. Lowers `hp` (centi-HP, by set-up index) and logs one event a building.
    /// Draws nothing.
    pub(crate) fn engage_arms_opening(&self, setup: &Setup, sat_out: &[bool], hp: &mut [i32], mut sink: Option<&mut Sink>) {
        let d = self.d;
        let Some(c) = self.engage_arms_city(setup.ctx.to) else { return };
        // An assault (assault.rs): the city's buildings strike its first battle only, so a squad
        // with a unit in a later battle of its assault there is not struck again.
        if setup.of(Side::Attacker).any(|i| self.unit_assault_left(setup.units[i], setup.ctx.to)) {
            return;
        }
        for b in d.buildings.keys() {
            let Some(pd) = d.buildings[b].battle.pre_battle_damage else { continue };
            if self.city_num_building(c, b) == 0 {
                continue;
            }
            let mut hits: Vec<(FighterIdx, i32)> = Vec::new();
            for i in setup.of(Side::Attacker) {
                if sat_out.get(i).copied().unwrap_or(false) || setup.places[i].1 as usize != pd.row {
                    continue;
                }
                let resist = pd.damage_type.map_or(0, |dt| self.unit_get_damage_type_resist(setup.units[i], dt));
                let pct = pd.percent.max(0) * (100 - resist).max(0) / 100;
                let dmg = (pct * setup.fighters[i].max_hp).min(hp[i] - 100).max(0);
                if dmg > 0 {
                    hp[i] -= dmg;
                    hits.push((i as FighterIdx, dmg));
                }
            }
            if let (Some(s), false) = (sink.as_deref_mut(), hits.is_empty()) {
                s.event(LogEvent::BuildingStrike { building: b, hits });
            }
        }
    }

    /// The percent the attacker's hits deal in round 1 (with one round: the battle) of a battle on plot `to` from its
    /// improvement (`engagement_attacker_first_round_percent`, the Trench), if any.
    pub fn engage_arms_attacker_first_round(&self, to: PlotIdx) -> Option<i32> {
        let i = self.map.plots[to].improvement_type?;
        let pct = self.d.improvements[i].engagement_attacker_first_round_percent;
        (pct != 0).then_some(pct)
    }

    /// The damage type unit `u`'s physical attack deals (`attack_damage_type`, the Elemental
    /// Forge's promotions; card: the Lantern of Lugus's unit type), if a promotion of it or its type
    /// gives one (the promotion's first).
    pub fn unit_attack_damage_type(&self, u: UnitId) -> Option<DamageType> {
        let d = self.d;
        let unit = &self.units[u];
        d.battle_promotions.iter().copied().filter(|&p| unit.has_promotion[p]).find_map(|p| d.promotions[p].attack_damage_type).or(d.units[unit.unit_type].attack_damage_type)
    }

    /// Unit `u`'s physical attack base `own` (x100) against `opponent`: cut by the opponent's
    /// resistance to the damage type its attack deals (none against nobody in particular).
    pub fn engage_arms_attack(&self, u: UnitId, opponent: Option<UnitId>, own: i32) -> i32 {
        match (opponent, self.unit_attack_damage_type(u)) {
            (Some(o), Some(dt)) => (own as i64 * (100 - self.unit_get_damage_type_resist(o, dt)).max(0) as i64 / 100) as i32,
            _ => own,
        }
    }

    /// How far unit `u` bombards: its type's `bombard_range`, at least 1.
    pub fn unit_bombard_range(&self, u: UnitId) -> i32 {
        self.d.units[self.units[u].unit_type].bombard_range.max(1)
    }

    /// The plots unit `u` on `(x, y)` could bombard a city on: the eight next to it (in direction
    /// order), then for a unit with a bombard range (the Siege Colossus) the plots further out to
    /// that range that its team has revealed, row by row.
    pub fn unit_bombard_plots(&self, u: UnitId, x: i32, y: i32) -> Vec<PlotIdx> {
        let mut out: Vec<PlotIdx> = (0..DirectionType::NUM).filter_map(|i| self.plot_direction(x, y, DirectionType::from_usize(i))).collect();
        let range = self.unit_bombard_range(u);
        if range > 1 {
            let team = self.unit_get_team(u);
            for dy in -range..=range {
                for dx in -range..=range {
                    if dx.abs().max(dy.abs()) < 2 {
                        continue;
                    }
                    if let Some(p) = self.map.plot_xy(x + dx, y + dy) {
                        if !out.contains(&p) && self.map.plots[p].revealed[team] {
                            out.push(p);
                        }
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
#[path = "arms_tests.rs"]
mod tests;
